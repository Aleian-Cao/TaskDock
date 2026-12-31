//! Pure-Rust MCP (Model Context Protocol) stdio server for TaskDock.
//!
//! Exposes a clean, zero-Python, drop-in compatible 6-tool stdio JSON-RPC 2.0 server
//! (`taskdock-cli mcp`) backed by the loopback Local Agent API (`127.0.0.1`) with
//! optional direct SQLite WAL fallback when `TaskDock.exe` is closed.
//!
//! Security boundaries:
//! - Connects ONLY to loopback `http://127.0.0.1:<port>` / `http://localhost:<port>`
//!   discovered dynamically from `%LOCALAPPDATA%\TaskDock\local-api.json` (`no_proxy`).
//! - Never returns, echoes, or logs the Bearer token.
//! - Zero `DELETE` and zero shell `/run` tools.
//! - Mandatory title deduplication on `taskdock_upsert`.
//! - Strict cluster boundary enforcement on `taskdock_done` and optional server-level
//!   cluster locking via `--cluster` / `TASKDOCK_MCP_CLUSTER` / `--cluster-config`.
//! - Fail-open: returns structured `{"status": "OFFLINE", ...}` when unavailable.

use crate::config::{db_path, load_app_config, local_api_discovery_path};
use crate::db::Database;
use crate::local_api::{read_discovery_file, LocalApiDiscovery, LOCAL_API_VERSION};
use crate::mirror::export_all;
use crate::models::{now_utc_iso, slugify, Cluster, Priority, TodoItem, TodoStatus};
use crate::scheduler::vn_today_str;
use crate::sync::git_sync::GitSyncProvider;
use crate::sync::SyncProvider;
use chrono::{DateTime, Duration as ChronoDuration, NaiveDate, Utc};
use regex::Regex;
use reqwest::blocking::Client;
use reqwest::Url;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;
use uuid::Uuid;

const SUPPORTED_PROTOCOL_VERSIONS: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];
const DEFAULT_PROTOCOL_VERSION: &str = "2024-11-05";

#[derive(Debug, Clone)]
pub struct McpConfig {
    pub discovery_path: PathBuf,
    pub locked_cluster: Option<String>,
    pub allow_fallback: bool,
    pub db_override: Option<PathBuf>,
    pub data_dir_override: Option<PathBuf>,
    pub fallback_cli_label: Option<String>,
}

impl McpConfig {
    pub fn from_env_and_args(
        discovery_override: Option<PathBuf>,
        cluster_override: Option<String>,
        cluster_config_path: Option<PathBuf>,
        no_fallback: bool,
        db_override: Option<PathBuf>,
        data_dir_override: Option<PathBuf>,
    ) -> Result<Self, String> {
        let discovery_path = discovery_override
            .or_else(|| {
                env::var("TASKDOCK_DISCOVERY_FILE")
                    .ok()
                    .filter(|s| !s.trim().is_empty())
                    .map(PathBuf::from)
            })
            .unwrap_or_else(local_api_discovery_path);

        let locked_cluster = resolve_locked_cluster(cluster_override, cluster_config_path)?;
        let fallback_cli_label = if no_fallback {
            None
        } else {
            env::current_exe()
                .ok()
                .map(|p| p.to_string_lossy().into_owned())
        };

        Ok(Self {
            discovery_path,
            locked_cluster,
            allow_fallback: !no_fallback,
            db_override,
            data_dir_override,
            fallback_cli_label,
        })
    }
}

/// Reads an optional cluster boundary lock from explicit CLI flag, `TASKDOCK_MCP_CLUSTER`,
/// or a JSON config file (`--cluster-config` / `TASKDOCK_MCP_CLUSTER_CONFIG`) containing
/// `taskdock_cluster` or `cluster`.
pub fn resolve_locked_cluster(
    cluster_override: Option<String>,
    cluster_config_path: Option<PathBuf>,
) -> Result<Option<String>, String> {
    if let Some(raw) = cluster_override.filter(|s| !s.trim().is_empty()) {
        return Ok(Some(raw.trim().to_string()));
    }
    if let Ok(env_cluster) = env::var("TASKDOCK_MCP_CLUSTER") {
        if !env_cluster.trim().is_empty() {
            return Ok(Some(env_cluster.trim().to_string()));
        }
    }
    let cfg_path = cluster_config_path.or_else(|| {
        env::var("TASKDOCK_MCP_CLUSTER_CONFIG")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
    });
    if let Some(path) = cfg_path {
        let text = fs::read_to_string(&path).map_err(|e| {
            format!(
                "Cannot read MCP cluster config file {}: {e}",
                path.display()
            )
        })?;
        let parsed: Value = serde_json::from_str(&text).map_err(|e| {
            format!(
                "Invalid JSON in MCP cluster config file {}: {e}",
                path.display()
            )
        })?;
        let slug = parsed
            .get("taskdock_cluster")
            .or_else(|| parsed.get("cluster"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
        return Ok(slug);
    }
    Ok(None)
}

#[derive(Debug)]
enum ApiError {
    Offline(String),
    Http(String),
}

struct LoopbackApiClient {
    discovery_path: PathBuf,
    http: Client,
}

impl LoopbackApiClient {
    fn new(discovery_path: PathBuf) -> Self {
        let http = Client::builder()
            .no_proxy()
            .connect_timeout(Duration::from_secs(2))
            .timeout(Duration::from_secs(15))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self {
            discovery_path,
            http,
        }
    }

    fn load_valid_discovery(&self) -> Result<LocalApiDiscovery, ApiError> {
        let disc = read_discovery_file(&self.discovery_path).map_err(ApiError::Offline)?;
        if !disc.enabled || !disc.running {
            return Err(ApiError::Offline(
                "TaskDock Local Agent API is stopped or disabled.".to_string(),
            ));
        }
        validate_loopback_base_url(&disc.base_url).map_err(ApiError::Offline)?;
        Ok(disc)
    }

    fn request(
        &self,
        method: reqwest::Method,
        path: &str,
        query: &[(&str, &str)],
        body: Option<&Value>,
        auth: bool,
    ) -> Result<Value, ApiError> {
        let disc = self.load_valid_discovery()?;
        let base = disc.base_url.trim_end_matches('/');
        let mut url = Url::parse(&format!("{base}{path}")).map_err(|e| {
            ApiError::Offline(sanitize_token(&format!("Invalid local API URL: {e}"), &disc.token))
        })?;
        if !query.is_empty() {
            let mut pairs = url.query_pairs_mut();
            for (k, v) in query {
                pairs.append_pair(k, v);
            }
        }

        let mut req = self
            .http
            .request(method.clone(), url)
            .header("Accept", "application/json");
        if auth {
            if disc.token.trim().is_empty() {
                return Err(ApiError::Offline(
                    "TaskDock Local API token missing in discovery file.".to_string(),
                ));
            }
            req = req.header("Authorization", format!("Bearer {}", disc.token.trim()));
        }
        if let Some(payload) = body {
            req = req.json(payload);
        }

        let resp = req.send().map_err(|e| {
            ApiError::Offline(sanitize_token(
                &format!("TaskDock API unreachable ({method} {path}): {e}"),
                &disc.token,
            ))
        })?;
        let status = resp.status();
        let text = resp.text().unwrap_or_default();
        if !status.is_success() {
            let snippet: String = text.chars().take(300).collect();
            return Err(ApiError::Http(sanitize_token(
                &format!("HTTP {} on {method} {path}: {snippet}", status.as_u16()),
                &disc.token,
            )));
        }
        if text.trim().is_empty() {
            return Ok(json!({}));
        }
        serde_json::from_str::<Value>(&text).map_err(|e| {
            ApiError::Http(sanitize_token(
                &format!("Invalid JSON response from {method} {path}: {e}"),
                &disc.token,
            ))
        })
    }

    fn health(&self) -> Result<(LocalApiDiscovery, Value), ApiError> {
        let disc = self.load_valid_discovery()?;
        let res = self.request(reqwest::Method::GET, "/health", &[], None, false)?;
        Ok((disc, res))
    }

    fn summary(&self) -> Result<Value, ApiError> {
        self.request(reqwest::Method::GET, "/summary", &[], None, true)
    }

    fn clusters(&self) -> Result<Vec<Value>, ApiError> {
        let res = self.request(reqwest::Method::GET, "/clusters", &[], None, true)?;
        if let Some(arr) = res.as_array() {
            return Ok(arr.clone());
        }
        Ok(res
            .get("clusters")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default())
    }

    fn list_todos(
        &self,
        status: &str,
        cluster: Option<&str>,
    ) -> Result<Value, ApiError> {
        let mut query = vec![("status", status)];
        if let Some(c) = cluster.map(str::trim).filter(|s| !s.is_empty()) {
            query.push(("cluster", c));
        }
        self.request(reqwest::Method::GET, "/todos", &query, None, true)
    }

    fn create_todo(&self, payload: &Value) -> Result<Value, ApiError> {
        self.request(reqwest::Method::POST, "/todos", &[], Some(payload), true)
    }

    fn patch_todo(&self, todo_id: &str, payload: &Value) -> Result<Value, ApiError> {
        let encoded = encode_path_segment(todo_id);
        self.request(
            reqwest::Method::PATCH,
            &format!("/todos/{encoded}"),
            &[],
            Some(payload),
            true,
        )
    }

    fn done_todo(&self, todo_id: &str, source_agent: &str) -> Result<Value, ApiError> {
        let encoded = encode_path_segment(todo_id);
        let body = json!({ "source_agent": source_agent });
        self.request(
            reqwest::Method::POST,
            &format!("/todos/{encoded}/done"),
            &[],
            Some(&body),
            true,
        )
    }

    fn focus_todo(&self, todo_id: &str, date: Option<&str>) -> Result<Value, ApiError> {
        let encoded = encode_path_segment(todo_id);
        let body = match date {
            Some(d) => json!({ "date": d }),
            None => json!({}),
        };
        self.request(
            reqwest::Method::POST,
            &format!("/todos/{encoded}/focus"),
            &[],
            Some(&body),
            true,
        )
    }

    fn sync(&self) -> Result<Value, ApiError> {
        self.request(reqwest::Method::POST, "/sync", &[], Some(&json!({})), true)
    }
}

fn validate_loopback_base_url(raw: &str) -> Result<(), String> {
    let url = Url::parse(raw.trim()).map_err(|e| format!("Invalid discovery base_url: {e}"))?;
    if url.scheme() != "http" {
        return Err(format!(
            "Refusing non-http Local API scheme '{}': loopback http only.",
            url.scheme()
        ));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("Refusing discovery base_url with embedded credentials.".to_string());
    }
    match url.host_str() {
        Some("127.0.0.1") | Some("localhost") => Ok(()),
        other => Err(format!(
            "Refusing non-loopback Local API host '{other:?}': only 127.0.0.1/localhost allowed."
        )),
    }
}

fn sanitize_token(message: &str, token: &str) -> String {
    let trimmed = token.trim();
    if trimmed.is_empty() {
        return message.to_string();
    }
    message.replace(trimmed, "[REDACTED]")
}

fn encode_path_segment(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for b in raw.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn norm_title(title: &str) -> String {
    title
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn validate_ymd(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    NaiveDate::parse_from_str(trimmed, "%Y-%m-%d")
        .map(|_| trimmed.to_string())
        .map_err(|_| format!("Invalid date '{trimmed}': expected YYYY-MM-DD."))
}

fn parse_iso_utc(raw: Option<&str>) -> Option<DateTime<Utc>> {
    let s = raw?.trim();
    if s.is_empty() {
        return None;
    }
    DateTime::parse_from_rfc3339(s)
        .ok()
        .map(|dt| dt.with_timezone(&Utc))
}

fn extract_via_tags(notes: &str) -> Vec<String> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"\[via [^\]]+\]").expect("valid via regex"));
    re.find_iter(notes).map(|m| m.as_str().to_string()).collect()
}

fn append_source_agent_note(notes: &str, source_agent: &str) -> String {
    let clean: String = source_agent
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(64)
        .collect();
    if clean.is_empty() {
        return notes.to_string();
    }
    let tag = format!("[via {clean}]");
    if notes.contains(&tag) {
        return notes.to_string();
    }
    let trimmed = notes.trim_end();
    if trimmed.is_empty() {
        tag
    } else {
        format!("{trimmed}\n{tag}")
    }
}

fn merge_notes(old_notes: &str, new_notes: Option<&str>) -> Option<String> {
    let incoming = new_notes?.trim();
    if incoming.is_empty() {
        return None;
    }
    let existing = old_notes.trim();
    if existing.contains(incoming) {
        return None;
    }
    if existing.is_empty() {
        Some(incoming.to_string())
    } else {
        Some(format!("{existing}\n{incoming}"))
    }
}

fn check_locked_cluster(cfg: &McpConfig, requested: &str) -> Result<(), String> {
    if let Some(locked) = cfg.locked_cluster.as_deref() {
        if !locked.eq_ignore_ascii_case(requested.trim()) {
            return Err(format!(
                "Cluster boundary violation: this MCP server is locked to cluster `{locked}`, refusing operation on `{requested}`."
            ));
        }
    }
    Ok(())
}

fn effective_read_cluster<'a>(cfg: &'a McpConfig, requested: Option<&'a str>) -> Option<&'a str> {
    requested
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or(cfg.locked_cluster.as_deref())
}

// --------------------------------------------------------------------------- Direct SQLite fallback helpers
fn open_fallback_context(
    cfg: &McpConfig,
) -> Result<(Database, Option<PathBuf>, String), String> {
    if !cfg.allow_fallback {
        return Err("Fallback SQLite mode disabled (--no-fallback-cli).".to_string());
    }
    let app_cfg = load_app_config();
    let db_file = cfg.db_override.clone().unwrap_or_else(db_path);
    if !db_file.exists() && cfg.db_override.is_none() {
        return Err(format!(
            "Local TaskDock database not found at {}",
            db_file.display()
        ));
    }
    let db = Database::open(&db_file)?;
    let data_dir = if let Some(explicit) = cfg.data_dir_override.clone() {
        Some(explicit)
    } else if cfg.db_override.is_some() {
        None
    } else {
        app_cfg.data_dir.as_deref().map(PathBuf::from)
    };
    Ok((db, data_dir, app_cfg.machine_name))
}

fn maybe_export(db: &Database, data_dir: Option<&PathBuf>) {
    if let Some(dir) = data_dir {
        if dir.is_dir() {
            let _ = export_all(db, dir);
        }
    }
}

fn filter_cluster_ids(clusters: &[Cluster], filter: &str) -> Vec<String> {
    let f = filter.trim().to_ascii_lowercase();
    clusters
        .iter()
        .filter(|c| {
            c.id.to_ascii_lowercase() == f
                || c.slug.to_ascii_lowercase() == f
                || c.name.to_ascii_lowercase() == f
        })
        .map(|c| c.id.clone())
        .collect()
}

fn resolve_or_create_cluster_db(
    db: &Database,
    requested: &str,
    host: &str,
) -> Result<String, String> {
    let clusters = db.list_clusters(false)?;
    let req = requested.trim();
    let req_l = req.to_ascii_lowercase();
    if let Some(found) = clusters.iter().find(|c| {
        c.id.to_ascii_lowercase() == req_l
            || c.slug.to_ascii_lowercase() == req_l
            || c.name.to_ascii_lowercase() == req_l
    }) {
        return Ok(found.id.clone());
    }
    let base_slug = slugify(req);
    let mut id = base_slug.clone();
    let mut suffix = 2usize;
    while db.get_cluster(&id)?.is_some() {
        id = format!("{base_slug}-{suffix}");
        suffix += 1;
    }
    let new_cluster = Cluster {
        id: id.clone(),
        slug: id.clone(),
        name: req.to_string(),
        description: String::new(),
        color: "#0ea5e9".to_string(),
        sort_order: clusters.len() as i32,
        updated_at_utc: now_utc_iso(),
        updated_by_host: host.to_string(),
        deleted_at_utc: None,
    };
    db.upsert_cluster(&new_cluster)?;
    Ok(id)
}

// --------------------------------------------------------------------------- 6 MCP Tool Implementations
fn tool_health(cfg: &McpConfig) -> Value {
    let client = LoopbackApiClient::new(cfg.discovery_path.clone());
    match client.health() {
        Ok((disc, h)) => {
            let version = h
                .get("version")
                .and_then(Value::as_str)
                .unwrap_or(&disc.version);
            json!({
                "status": "ONLINE",
                "mode": "local_api",
                "base_url": disc.base_url,
                "version": version,
                "fallback_cli": cfg.fallback_cli_label,
                "locked_cluster": cfg.locked_cluster,
            })
        }
        Err(ApiError::Offline(reason) | ApiError::Http(reason)) => {
            let fallback_ready = open_fallback_context(cfg).is_ok();
            json!({
                "status": "OFFLINE",
                "mode": if fallback_ready { "fallback_cli" } else { "unavailable" },
                "reason": reason,
                "fallback_cli": cfg.fallback_cli_label,
                "locked_cluster": cfg.locked_cluster,
            })
        }
    }
}

fn tool_today(cfg: &McpConfig, args: &Map<String, Value>) -> Value {
    let req_cluster = args.get("cluster").and_then(Value::as_str);
    let cluster = effective_read_cluster(cfg, req_cluster);
    let client = LoopbackApiClient::new(cfg.discovery_path.clone());

    match (client.summary(), client.list_todos("open", cluster)) {
        (Ok(summary), Ok(todos_res)) => {
            let todos = todos_res
                .get("todos")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let today_vn = todos_res
                .get("today_vn")
                .and_then(Value::as_str)
                .or_else(|| summary.get("today_vn").and_then(Value::as_str))
                .map(ToString::to_string)
                .unwrap_or_else(|| vn_today_str(Utc::now()));
            let urgent = todos
                .iter()
                .filter(|t| {
                    t.get("due_date")
                        .and_then(Value::as_str)
                        .is_some_and(|d| !d.is_empty() && d <= today_vn.as_str())
                })
                .count();
            let focused = todos
                .iter()
                .filter(|t| {
                    t.get("focus_date")
                        .and_then(Value::as_str)
                        .is_some_and(|f| !f.is_empty() && f <= today_vn.as_str())
                })
                .count();
            let global_open = summary
                .get("counts")
                .and_then(|c| c.get("total_open"))
                .cloned()
                .unwrap_or(Value::Null);
            let global_overdue = summary
                .get("counts")
                .and_then(|c| c.get("overdue"))
                .cloned()
                .unwrap_or(Value::Null);

            let projected: Vec<Value> = todos
                .iter()
                .map(|t| {
                    json!({
                        "id": t.get("id").cloned().unwrap_or(Value::Null),
                        "title": t.get("title").cloned().unwrap_or(Value::Null),
                        "priority": t.get("priority").cloned().unwrap_or(Value::Null),
                        "due_date": t.get("due_date").cloned().unwrap_or(Value::Null),
                        "focus_date": t.get("focus_date").cloned().unwrap_or(Value::Null),
                        "cluster_id": t.get("cluster_id").cloned().unwrap_or(Value::Null),
                    })
                })
                .collect();

            let archived_todos: Vec<Value> = client
                .list_todos("archived", cluster)
                .ok()
                .and_then(|r| r.get("todos").and_then(Value::as_array).cloned())
                .unwrap_or_default();
            let skipped_by_owner: Vec<Value> = archived_todos
                .iter()
                .map(|t| {
                    json!({
                        "id": t.get("id").cloned().unwrap_or(Value::Null),
                        "title": t.get("title").cloned().unwrap_or(Value::Null),
                        "updated_at_utc": t.get("updated_at_utc").cloned().unwrap_or(Value::Null),
                        "cluster_id": t.get("cluster_id").cloned().unwrap_or(Value::Null),
                    })
                })
                .collect();

            json!({
                "status": "OK",
                "mode": "local_api",
                "today_vn": today_vn,
                "cluster": cluster.unwrap_or("ALL"),
                "counts": {
                    "open": projected.len(),
                    "urgent": urgent,
                    "focused": focused,
                    "skipped": skipped_by_owner.len(),
                    "global_open": global_open,
                    "global_overdue": global_overdue,
                },
                "todos": projected,
                "skipped_by_owner": skipped_by_owner,
            })
        }
        (Err(ApiError::Http(err)), _) | (_, Err(ApiError::Http(err))) => {
            json!({ "status": "ERROR", "error": err })
        }
        (Err(ApiError::Offline(reason)), _) | (_, Err(ApiError::Offline(reason))) => {
            let Ok((db, _, _)) = open_fallback_context(cfg) else {
                return json!({
                    "status": "OFFLINE",
                    "mode": "unavailable",
                    "reason": reason,
                });
            };
            let now = Utc::now();
            let today_vn = vn_today_str(now);
            let global_counts = db.compute_counts(now).ok();
            let clusters = db.list_clusters(false).unwrap_or_default();
            let all_non_deleted = db.list_todos(false).unwrap_or_default();
            let mut todos: Vec<TodoItem> = all_non_deleted
                .iter()
                .filter(|t| t.status == TodoStatus::Open && t.deleted_at_utc.is_none())
                .cloned()
                .collect();
            let mut skipped: Vec<TodoItem> = all_non_deleted
                .into_iter()
                .filter(|t| t.status == TodoStatus::Archived && t.deleted_at_utc.is_none())
                .collect();
            if let Some(cf) = cluster {
                let ids = filter_cluster_ids(&clusters, cf);
                todos.retain(|t| ids.contains(&t.cluster_id) || t.cluster_id.eq_ignore_ascii_case(cf));
                skipped.retain(|t| ids.contains(&t.cluster_id) || t.cluster_id.eq_ignore_ascii_case(cf));
            }
            let urgent = todos
                .iter()
                .filter(|t| {
                    t.due_date
                        .as_deref()
                        .is_some_and(|d| !d.is_empty() && d <= today_vn.as_str())
                })
                .count();
            let focused = todos
                .iter()
                .filter(|t| {
                    t.focus_date
                        .as_deref()
                        .is_some_and(|f| !f.is_empty() && f <= today_vn.as_str())
                })
                .count();
            let projected: Vec<Value> = todos
                .iter()
                .map(|t| {
                    json!({
                        "id": t.id,
                        "title": t.title,
                        "priority": t.priority,
                        "due_date": t.due_date,
                        "focus_date": t.focus_date,
                        "cluster_id": t.cluster_id,
                    })
                })
                .collect();
            let skipped_by_owner: Vec<Value> = skipped
                .iter()
                .map(|t| {
                    json!({
                        "id": t.id,
                        "title": t.title,
                        "updated_at_utc": t.updated_at_utc,
                        "cluster_id": t.cluster_id,
                    })
                })
                .collect();
            json!({
                "status": "OK",
                "mode": "fallback_cli",
                "today_vn": today_vn,
                "cluster": cluster.unwrap_or("ALL"),
                "counts": {
                    "open": projected.len(),
                    "urgent": urgent,
                    "focused": focused,
                    "skipped": skipped_by_owner.len(),
                    "global_open": global_counts.as_ref().map(|c| c.total_open),
                    "global_overdue": global_counts.as_ref().map(|c| c.overdue),
                },
                "todos": projected,
                "skipped_by_owner": skipped_by_owner,
            })
        }
    }
}

fn tool_upsert(cfg: &McpConfig, args: &Map<String, Value>) -> Value {
    let cluster = match args.get("cluster").and_then(Value::as_str).map(str::trim) {
        Some(s) if !s.is_empty() => s,
        _ => return json!({ "status": "ERROR", "error": "Field 'cluster' is required." }),
    };
    if let Err(e) = check_locked_cluster(cfg, cluster) {
        return json!({ "status": "ERROR", "error": e });
    }
    let title = match args.get("title").and_then(Value::as_str).map(str::trim) {
        Some(s) if !s.is_empty() => s,
        _ => return json!({ "status": "ERROR", "error": "Field 'title' cannot be empty." }),
    };
    let source_agent = match args
        .get("source_agent")
        .and_then(Value::as_str)
        .map(str::trim)
    {
        Some(s) if !s.is_empty() => s,
        _ => return json!({ "status": "ERROR", "error": "Field 'source_agent' is required." }),
    };
    let priority = args
        .get("priority")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("normal");
    if !matches!(priority, "high" | "normal" | "low") {
        return json!({
            "status": "ERROR",
            "error": format!("Invalid priority `{priority}`: expected high|normal|low")
        });
    }
    let due_date = match args
        .get("due_date")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(raw) => match validate_ymd(raw) {
            Ok(d) => Some(d),
            Err(e) => return json!({ "status": "ERROR", "error": e }),
        },
        None => None,
    };
    let focus_date = match args
        .get("focus_date")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(raw) => match validate_ymd(raw) {
            Ok(d) => Some(d),
            Err(e) => return json!({ "status": "ERROR", "error": e }),
        },
        None => None,
    };
    let focus_today = args
        .get("focus_today")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let notes = args
        .get("notes")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let do_sync = args.get("sync").and_then(Value::as_bool).unwrap_or(false);

    let target_norm = norm_title(title);
    let client = LoopbackApiClient::new(cfg.discovery_path.clone());

    match client.list_todos("open", Some(cluster)) {
        Ok(existing_res) => {
            let existing = existing_res
                .get("todos")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let matched = existing.iter().find(|t| {
                t.get("title")
                    .and_then(Value::as_str)
                    .map(norm_title)
                    .is_some_and(|nt| nt == target_norm)
            });

            let (action, todo_id, final_title) = if let Some(m) = matched {
                let id = m
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                let mut patch = Map::new();
                patch.insert("source_agent".into(), json!(source_agent));
                patch.insert("priority".into(), json!(priority));
                if let Some(d) = due_date.as_deref() {
                    patch.insert("due_date".into(), json!(d));
                }
                let old_notes = m.get("notes").and_then(Value::as_str).unwrap_or("");
                if let Some(merged) = merge_notes(old_notes, notes) {
                    patch.insert("notes".into(), json!(merged));
                }
                match client.patch_todo(&id, &Value::Object(patch)) {
                    Ok(res) => {
                        let t_title = res
                            .get("todo")
                            .and_then(|t| t.get("title"))
                            .and_then(Value::as_str)
                            .unwrap_or(title)
                            .to_string();
                        ("updated", id, t_title)
                    }
                    Err(ApiError::Http(e) | ApiError::Offline(e)) => {
                        return json!({ "status": "ERROR", "error": e });
                    }
                }
            } else {
                // Respect Owner's explicit "Skip / Won't Do (X)" decision: never recreate an archived task as a zombie.
                if let Ok(arch_res) = client.list_todos("archived", Some(cluster)) {
                    let archived = arch_res
                        .get("todos")
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default();
                    if let Some(skipped_hit) = archived.iter().find(|t| {
                        t.get("title")
                            .and_then(Value::as_str)
                            .map(norm_title)
                            .is_some_and(|nt| nt == target_norm)
                    }) {
                        return json!({
                            "status": "OK",
                            "mode": "local_api",
                            "action": "skipped_by_owner",
                            "id": skipped_hit.get("id").cloned().unwrap_or(Value::Null),
                            "cluster": cluster,
                            "title": skipped_hit.get("title").and_then(Value::as_str).unwrap_or(title),
                            "reason": "Owner marked this task as skipped/won't do; not recreating.",
                            "synced": false,
                        });
                    }
                }
                let mut create = Map::new();
                create.insert("title".into(), json!(title));
                create.insert("cluster".into(), json!(cluster));
                create.insert("priority".into(), json!(priority));
                create.insert("source_agent".into(), json!(source_agent));
                if let Some(d) = due_date.as_deref() {
                    create.insert("due_date".into(), json!(d));
                }
                if let Some(f) = focus_date.as_deref() {
                    create.insert("focus_date".into(), json!(f));
                }
                if let Some(n) = notes {
                    create.insert("notes".into(), json!(n));
                }
                match client.create_todo(&Value::Object(create)) {
                    Ok(res) => {
                        let todo_obj = res.get("todo").unwrap_or(&Value::Null);
                        let id = todo_obj
                            .get("id")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string();
                        let t_title = todo_obj
                            .get("title")
                            .and_then(Value::as_str)
                            .unwrap_or(title)
                            .to_string();
                        ("created", id, t_title)
                    }
                    Err(ApiError::Http(e) | ApiError::Offline(e)) => {
                        return json!({ "status": "ERROR", "error": e });
                    }
                }
            };

            if focus_today && !todo_id.is_empty() {
                if let Err(ApiError::Http(e) | ApiError::Offline(e)) =
                    client.focus_todo(&todo_id, None)
                {
                    return json!({ "status": "ERROR", "error": e });
                }
            } else if let (Some(fd), "updated") = (focus_date.as_deref(), action) {
                if !todo_id.is_empty() {
                    if let Err(ApiError::Http(e) | ApiError::Offline(e)) =
                        client.focus_todo(&todo_id, Some(fd))
                    {
                        return json!({ "status": "ERROR", "error": e });
                    }
                }
            }

            let mut synced = false;
            if do_sync {
                if let Err(ApiError::Http(e) | ApiError::Offline(e)) = client.sync() {
                    return json!({ "status": "ERROR", "error": e });
                }
                synced = true;
            }

            json!({
                "status": "OK",
                "mode": "local_api",
                "action": action,
                "id": todo_id,
                "cluster": cluster,
                "title": final_title,
                "synced": synced,
            })
        }
        Err(ApiError::Http(err)) => json!({ "status": "ERROR", "error": err }),
        Err(ApiError::Offline(reason)) => {
            let Ok((db, data_dir, host)) = open_fallback_context(cfg) else {
                return json!({
                    "status": "OFFLINE",
                    "mode": "unavailable",
                    "reason": reason,
                });
            };
            let clusters = db.list_clusters(false).unwrap_or_default();
            let cid_matches = filter_cluster_ids(&clusters, cluster);
            let open_todos: Vec<TodoItem> = db
                .list_todos(false)
                .unwrap_or_default()
                .into_iter()
                .filter(|t| {
                    t.status == TodoStatus::Open
                        && t.deleted_at_utc.is_none()
                        && (cid_matches.contains(&t.cluster_id)
                            || t.cluster_id.eq_ignore_ascii_case(cluster))
                })
                .collect();

            let today_vn = vn_today_str(Utc::now());
            let desired_focus = if focus_today {
                Some(today_vn)
            } else {
                focus_date.clone()
            };

            let (action, todo_id, final_title) = if let Some(mut item) = open_todos
                .into_iter()
                .find(|t| norm_title(&t.title) == target_norm)
            {
                let prev_json = serde_json::to_string(&item).unwrap_or_default();
                item.priority = Priority::from_str_lossy(priority);
                if let Some(d) = due_date {
                    item.due_date = Some(d);
                }
                if let Some(fd) = desired_focus {
                    item.focus_date = Some(fd);
                }
                if let Some(merged) = merge_notes(&item.notes, notes) {
                    item.notes = merged;
                }
                item.notes = append_source_agent_note(&item.notes, source_agent);
                item.updated_at_utc = now_utc_iso();
                item.updated_by_host = host.clone();
                if let Err(e) = db.upsert_todo(&item) {
                    return json!({ "status": "ERROR", "error": e });
                }
                let _ = db.record_undo(
                    "todo",
                    &item.id,
                    "mcp_patch",
                    &prev_json,
                    &format!("Đã cập nhật qua MCP: {}", item.title),
                    &format!("Updated via MCP: {}", item.title),
                );
                ("updated", item.id, item.title)
            } else {
                if let Some(skipped_hit) = db
                    .list_todos(false)
                    .unwrap_or_default()
                    .into_iter()
                    .find(|t| {
                        t.status == TodoStatus::Archived
                            && t.deleted_at_utc.is_none()
                            && (cid_matches.contains(&t.cluster_id)
                                || t.cluster_id.eq_ignore_ascii_case(cluster))
                            && norm_title(&t.title) == target_norm
                    })
                {
                    return json!({
                        "status": "OK",
                        "mode": "fallback_cli",
                        "action": "skipped_by_owner",
                        "id": skipped_hit.id,
                        "cluster": cluster,
                        "title": skipped_hit.title,
                        "reason": "Owner marked this task as skipped/won't do; not recreating.",
                        "synced": false,
                    });
                }
                let cluster_id = match resolve_or_create_cluster_db(&db, cluster, &host) {
                    Ok(id) => id,
                    Err(e) => return json!({ "status": "ERROR", "error": e }),
                };
                let now = now_utc_iso();
                let item = TodoItem {
                    id: Uuid::new_v4().to_string(),
                    cluster_id,
                    title: title.to_string(),
                    notes: append_source_agent_note(notes.unwrap_or(""), source_agent),
                    priority: Priority::from_str_lossy(priority),
                    status: TodoStatus::Open,
                    due_date,
                    due_time_vn: None,
                    focus_date: desired_focus,
                    source_job_id: None,
                    sort_order: 0,
                    created_at_utc: now.clone(),
                    completed_at_utc: None,
                    updated_at_utc: now.clone(),
                    updated_by_host: host.clone(),
                    deleted_at_utc: None,
                };
                if let Err(e) = db.upsert_todo(&item) {
                    return json!({ "status": "ERROR", "error": e });
                }
                let mut undo_prev = item.clone();
                undo_prev.deleted_at_utc = Some(now);
                let prev_json = serde_json::to_string(&undo_prev).unwrap_or_default();
                let _ = db.record_undo(
                    "todo",
                    &item.id,
                    "mcp_create",
                    &prev_json,
                    &format!("Đã thêm qua MCP: {}", item.title),
                    &format!("Added via MCP: {}", item.title),
                );
                ("created", item.id, item.title)
            };

            maybe_export(&db, data_dir.as_ref());
            let mut synced = false;
            if do_sync {
                if let Some(dir) = data_dir.as_ref() {
                    let _ = GitSyncProvider.sync_now(&db, dir, &host);
                    synced = true;
                }
            }

            json!({
                "status": "OK",
                "mode": "fallback_cli",
                "action": action,
                "id": todo_id,
                "cluster": cluster,
                "title": final_title,
                "synced": synced,
            })
        }
    }
}

fn select_target_in_cluster<T, FId, FTitle>(
    scoped: &[T],
    cluster: &str,
    todo_id: Option<&str>,
    title: Option<&str>,
    get_id: FId,
    get_title: FTitle,
) -> Result<usize, String>
where
    FId: Fn(&T) -> &str,
    FTitle: Fn(&T) -> &str,
{
    if let Some(id_q) = todo_id {
        if let Some(pos) = scoped.iter().position(|t| get_id(t) == id_q) {
            return Ok(pos);
        }
        let prefix_hits: Vec<usize> = scoped
            .iter()
            .enumerate()
            .filter(|(_, t)| get_id(t).starts_with(id_q))
            .map(|(i, _)| i)
            .collect();
        return match prefix_hits.len() {
            1 => Ok(prefix_hits[0]),
            n if n > 1 => Err(format!(
                "Ambiguous todo_id prefix `{id_q}` in cluster `{cluster}` ({n} matches); pass full todo_id."
            )),
            _ => Err(format!(
                "No open todo matching target inside cluster `{cluster}` (cross-cluster modification is forbidden)."
            )),
        };
    }

    if let Some(title_q) = title {
        let nt = norm_title(title_q);
        if let Some(pos) = scoped.iter().position(|t| norm_title(get_title(t)) == nt) {
            return Ok(pos);
        }
        let sub_hits: Vec<usize> = scoped
            .iter()
            .enumerate()
            .filter(|(_, t)| norm_title(get_title(t)).contains(&nt))
            .map(|(i, _)| i)
            .collect();
        return match sub_hits.len() {
            1 => Ok(sub_hits[0]),
            n if n > 1 => Err(format!(
                "Ambiguous title match in cluster `{cluster}` ({n} matches); specify exact todo_id."
            )),
            _ => Err(format!(
                "No open todo matching target inside cluster `{cluster}` (cross-cluster modification is forbidden)."
            )),
        };
    }

    Err("Provide either 'todo_id' or 'title'.".to_string())
}

fn tool_done(cfg: &McpConfig, args: &Map<String, Value>) -> Value {
    let cluster = match args.get("cluster").and_then(Value::as_str).map(str::trim) {
        Some(s) if !s.is_empty() => s,
        _ => return json!({ "status": "ERROR", "error": "Field 'cluster' is required." }),
    };
    if let Err(e) = check_locked_cluster(cfg, cluster) {
        return json!({ "status": "ERROR", "error": e });
    }
    let source_agent = match args
        .get("source_agent")
        .and_then(Value::as_str)
        .map(str::trim)
    {
        Some(s) if !s.is_empty() => s,
        _ => return json!({ "status": "ERROR", "error": "Field 'source_agent' is required." }),
    };
    let todo_id = args
        .get("todo_id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let title = args
        .get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if todo_id.is_none() && title.is_none() {
        return json!({ "status": "ERROR", "error": "Provide either 'todo_id' or 'title'." });
    }
    let do_sync = args.get("sync").and_then(Value::as_bool).unwrap_or(false);

    let client = LoopbackApiClient::new(cfg.discovery_path.clone());
    match client.list_todos("open", Some(cluster)) {
        Ok(res) => {
            let scoped = res
                .get("todos")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let idx = match select_target_in_cluster(
                &scoped,
                cluster,
                todo_id,
                title,
                |t| t.get("id").and_then(Value::as_str).unwrap_or(""),
                |t| t.get("title").and_then(Value::as_str).unwrap_or(""),
            ) {
                Ok(i) => i,
                Err(e) => return json!({ "status": "ERROR", "error": e }),
            };
            let target_id = scoped[idx]
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();

            let done_res = match client.done_todo(&target_id, source_agent) {
                Ok(r) => r,
                Err(ApiError::Http(e) | ApiError::Offline(e)) => {
                    return json!({ "status": "ERROR", "error": e });
                }
            };
            let todo_obj = done_res.get("todo").unwrap_or(&scoped[idx]);
            let mut synced = false;
            if do_sync {
                if let Err(ApiError::Http(e) | ApiError::Offline(e)) = client.sync() {
                    return json!({ "status": "ERROR", "error": e });
                }
                synced = true;
            }
            json!({
                "status": "OK",
                "mode": "local_api",
                "id": todo_obj.get("id").cloned().unwrap_or(json!(target_id)),
                "title": todo_obj.get("title").cloned().unwrap_or(Value::Null),
                "cluster": cluster,
                "completed_at_utc": todo_obj.get("completed_at_utc").cloned().unwrap_or(Value::Null),
                "synced": synced,
            })
        }
        Err(ApiError::Http(err)) => json!({ "status": "ERROR", "error": err }),
        Err(ApiError::Offline(reason)) => {
            let Ok((db, data_dir, host)) = open_fallback_context(cfg) else {
                return json!({
                    "status": "OFFLINE",
                    "mode": "unavailable",
                    "reason": reason,
                });
            };
            let clusters = db.list_clusters(false).unwrap_or_default();
            let cid_matches = filter_cluster_ids(&clusters, cluster);
            let scoped: Vec<TodoItem> = db
                .list_todos(false)
                .unwrap_or_default()
                .into_iter()
                .filter(|t| {
                    t.status == TodoStatus::Open
                        && t.deleted_at_utc.is_none()
                        && (cid_matches.contains(&t.cluster_id)
                            || t.cluster_id.eq_ignore_ascii_case(cluster))
                })
                .collect();
            let idx = match select_target_in_cluster(
                &scoped,
                cluster,
                todo_id,
                title,
                |t| t.id.as_str(),
                |t| t.title.as_str(),
            ) {
                Ok(i) => i,
                Err(e) => return json!({ "status": "ERROR", "error": e }),
            };
            let mut item = scoped[idx].clone();
            let prev_json = serde_json::to_string(&item).unwrap_or_default();
            let now = now_utc_iso();
            item.status = TodoStatus::Done;
            item.completed_at_utc = Some(now.clone());
            item.notes = append_source_agent_note(&item.notes, source_agent);
            item.updated_at_utc = now;
            item.updated_by_host = host.clone();
            if let Err(e) = db.upsert_todo(&item) {
                return json!({ "status": "ERROR", "error": e });
            }
            let _ = db.record_undo(
                "todo",
                &item.id,
                "status",
                &prev_json,
                &format!("Đã hoàn thành: {}", item.title),
                &format!("Completed: {}", item.title),
            );
            maybe_export(&db, data_dir.as_ref());
            let mut synced = false;
            if do_sync {
                if let Some(dir) = data_dir.as_ref() {
                    let _ = GitSyncProvider.sync_now(&db, dir, &host);
                    synced = true;
                }
            }
            json!({
                "status": "OK",
                "mode": "fallback_cli",
                "id": item.id,
                "title": item.title,
                "cluster": cluster,
                "completed_at_utc": item.completed_at_utc,
                "synced": synced,
            })
        }
    }
}

fn format_weekly_markdown(
    today_vn: &str,
    window_days: i64,
    cluster_filter: &str,
    done_recent: &[Value],
    open_by_cluster: &BTreeMap<String, Vec<Value>>,
    skipped_recent: &[Value],
) -> String {
    let open_count: usize = open_by_cluster.values().map(Vec::len).sum();
    let mut lines = vec![
        format!("## TaskDock Weekly Review ({window_days} ngày tính đến {today_vn} · cụm: {cluster_filter})"),
        format!(
            "- **Hoàn thành trong kỳ:** {} · **Đang mở:** {} · **Bỏ qua (không làm):** {}",
            done_recent.len(),
            open_count,
            skipped_recent.len()
        ),
        String::new(),
        "### 1. Đã hoàn thành trong kỳ".to_string(),
    ];
    if done_recent.is_empty() {
        lines.push("- *(Không có việc nào hoàn thành trong khung ngày này)*".to_string());
    } else {
        for item in done_recent {
            let c = item.get("cluster").and_then(Value::as_str).unwrap_or("");
            let t = item.get("title").and_then(Value::as_str).unwrap_or("");
            let comp: String = item
                .get("completed_at_utc")
                .and_then(Value::as_str)
                .unwrap_or("")
                .chars()
                .take(10)
                .collect();
            let via = item
                .get("via")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .unwrap_or_default();
            let suffix = if via.is_empty() {
                String::new()
            } else {
                format!(" {via}")
            };
            lines.push(format!("- **[{c}]** {t} — Xong ({comp}){suffix}"));
        }
    }

    lines.push(String::new());
    lines.push("### 2. Việc đang mở theo cụm".to_string());
    if open_by_cluster.is_empty() {
        lines.push("- *(Không có việc mở)*".to_string());
    } else {
        for (c_slug, items) in open_by_cluster {
            lines.push(format!("#### `{c_slug}` ({})", items.len()));
            for item in items {
                let t = item.get("title").and_then(Value::as_str).unwrap_or("");
                let prio = item
                    .get("priority")
                    .and_then(Value::as_str)
                    .filter(|p| !p.is_empty() && *p != "normal")
                    .map(|p| format!(" · `{p}`"))
                    .unwrap_or_default();
                let due = item
                    .get("due_date")
                    .and_then(Value::as_str)
                    .filter(|d| !d.is_empty())
                    .map(|d| format!(" · hạn `{d}`"))
                    .unwrap_or_default();
                let via = item
                    .get("via")
                    .and_then(Value::as_array)
                    .map(|arr| {
                        let s = arr
                            .iter()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join(" ");
                        if s.is_empty() {
                            String::new()
                        } else {
                            format!(" {s}")
                        }
                    })
                    .unwrap_or_default();
                lines.push(format!("- {t}{prio}{due}{via}"));
            }
        }
    }
    if !skipped_recent.is_empty() {
        lines.push(String::new());
        lines.push("### 3. Đã bỏ qua / Không làm (Owner bấm X)".to_string());
        for item in skipped_recent {
            let c = item.get("cluster").and_then(Value::as_str).unwrap_or("");
            let t = item.get("title").and_then(Value::as_str).unwrap_or("");
            let upd: String = item
                .get("updated_at_utc")
                .and_then(Value::as_str)
                .unwrap_or("")
                .chars()
                .take(10)
                .collect();
            lines.push(format!("- **[{c}]** {t} — Bỏ qua ({upd})"));
        }
    }
    lines.join("\n")
}

fn build_weekly_review_payload(
    mode: &str,
    today_vn: String,
    window_days: i64,
    cluster_filter: &str,
    cluster_map: &BTreeMap<String, String>,
    todos: &[Value],
    include_markdown: bool,
) -> Value {
    let cutoff = Utc::now() - ChronoDuration::days(window_days);
    let mut done_recent: Vec<Value> = Vec::new();
    let mut skipped_recent: Vec<Value> = Vec::new();
    let mut open_by_cluster: BTreeMap<String, Vec<Value>> = BTreeMap::new();

    for t in todos {
        let cid = t.get("cluster_id").and_then(Value::as_str).unwrap_or("");
        let c_slug = cluster_map
            .get(cid)
            .cloned()
            .unwrap_or_else(|| {
                if cid.is_empty() {
                    "uncategorized".to_string()
                } else {
                    cid.to_string()
                }
            });
        let status = t
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        let notes = t.get("notes").and_then(Value::as_str).unwrap_or("");
        let via = extract_via_tags(notes);
        let row = json!({
            "id": t.get("id").cloned().unwrap_or(Value::Null),
            "cluster": c_slug,
            "title": t.get("title").cloned().unwrap_or(Value::Null),
            "priority": t.get("priority").cloned().unwrap_or(Value::Null),
            "due_date": t.get("due_date").cloned().unwrap_or(Value::Null),
            "focus_date": t.get("focus_date").cloned().unwrap_or(Value::Null),
            "completed_at_utc": t.get("completed_at_utc").cloned().unwrap_or(Value::Null),
            "updated_at_utc": t.get("updated_at_utc").cloned().unwrap_or(Value::Null),
            "via": via,
        });
        if status == "done" {
            if let Some(comp_dt) = parse_iso_utc(t.get("completed_at_utc").and_then(Value::as_str)) {
                if comp_dt >= cutoff {
                    done_recent.push(row);
                }
            }
        } else if status == "archived" {
            if let Some(upd_dt) = parse_iso_utc(t.get("updated_at_utc").and_then(Value::as_str)) {
                if upd_dt >= cutoff {
                    skipped_recent.push(row);
                }
            }
        } else if status == "open" {
            open_by_cluster.entry(c_slug).or_default().push(row);
        }
    }

    let open_count: usize = open_by_cluster.values().map(Vec::len).sum();
    let mut out = Map::new();
    out.insert("status".into(), json!("OK"));
    out.insert("mode".into(), json!(mode));
    out.insert("today_vn".into(), json!(today_vn));
    out.insert("window_days".into(), json!(window_days));
    out.insert("cluster_filter".into(), json!(cluster_filter));
    out.insert("done_recent_count".into(), json!(done_recent.len()));
    out.insert("open_count".into(), json!(open_count));
    out.insert("skipped_recent_count".into(), json!(skipped_recent.len()));
    if include_markdown {
        let md = format_weekly_markdown(
            out["today_vn"].as_str().unwrap_or(""),
            window_days,
            cluster_filter,
            &done_recent,
            &open_by_cluster,
            &skipped_recent,
        );
        out.insert("markdown".into(), json!(md));
    }
    out.insert("done_recent".into(), Value::Array(done_recent));
    out.insert("skipped_recent".into(), Value::Array(skipped_recent));
    let mut grouped = Map::new();
    for (k, v) in open_by_cluster {
        grouped.insert(k, Value::Array(v));
    }
    out.insert("open_by_cluster".into(), Value::Object(grouped));
    Value::Object(out)
}

fn tool_weekly_review(cfg: &McpConfig, args: &Map<String, Value>) -> Value {
    let days = args
        .get("days")
        .and_then(Value::as_i64)
        .unwrap_or(7)
        .clamp(1, 365);
    let req_cluster = args.get("cluster").and_then(Value::as_str);
    let cluster = effective_read_cluster(cfg, req_cluster);
    let include_markdown = args
        .get("include_markdown")
        .and_then(Value::as_bool)
        .unwrap_or(true);

    let client = LoopbackApiClient::new(cfg.discovery_path.clone());
    match (client.list_todos("all", cluster), client.clusters()) {
        (Ok(all_res), Ok(clusters_list)) => {
            let todos = all_res
                .get("todos")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let today_vn = all_res
                .get("today_vn")
                .and_then(Value::as_str)
                .map(ToString::to_string)
                .unwrap_or_else(|| vn_today_str(Utc::now()));
            let mut cluster_map = BTreeMap::new();
            for c in clusters_list {
                if let Some(id) = c.get("id").and_then(Value::as_str) {
                    let slug = c
                        .get("slug")
                        .and_then(Value::as_str)
                        .filter(|s| !s.is_empty())
                        .or_else(|| c.get("name").and_then(Value::as_str))
                        .unwrap_or(id);
                    cluster_map.insert(id.to_string(), slug.to_string());
                }
            }
            build_weekly_review_payload(
                "local_api",
                today_vn,
                days,
                cluster.unwrap_or("ALL"),
                &cluster_map,
                &todos,
                include_markdown,
            )
        }
        (Err(ApiError::Http(err)), _) | (_, Err(ApiError::Http(err))) => {
            json!({ "status": "ERROR", "error": err })
        }
        (Err(ApiError::Offline(reason)), _) | (_, Err(ApiError::Offline(reason))) => {
            let Ok((db, _, _)) = open_fallback_context(cfg) else {
                return json!({
                    "status": "OFFLINE",
                    "mode": "unavailable",
                    "reason": reason,
                });
            };
            let clusters = db.list_clusters(false).unwrap_or_default();
            let mut cluster_map = BTreeMap::new();
            for c in &clusters {
                let slug = if !c.slug.is_empty() {
                    c.slug.clone()
                } else if !c.name.is_empty() {
                    c.name.clone()
                } else {
                    c.id.clone()
                };
                cluster_map.insert(c.id.clone(), slug);
            }
            let mut todos = db.list_todos(false).unwrap_or_default();
            todos.retain(|t| t.deleted_at_utc.is_none());
            if let Some(cf) = cluster {
                let ids = filter_cluster_ids(&clusters, cf);
                todos.retain(|t| ids.contains(&t.cluster_id) || t.cluster_id.eq_ignore_ascii_case(cf));
            }
            let todos_val: Vec<Value> = todos
                .into_iter()
                .filter_map(|t| serde_json::to_value(t).ok())
                .collect();
            build_weekly_review_payload(
                "fallback_cli",
                vn_today_str(Utc::now()),
                days,
                cluster.unwrap_or("ALL"),
                &cluster_map,
                &todos_val,
                include_markdown,
            )
        }
    }
}

fn tool_sync(cfg: &McpConfig) -> Value {
    let client = LoopbackApiClient::new(cfg.discovery_path.clone());
    match client.sync() {
        Ok(report) => json!({
            "status": "OK",
            "mode": "local_api",
            "report": report,
        }),
        Err(ApiError::Http(err)) => json!({ "status": "ERROR", "error": err }),
        Err(ApiError::Offline(reason)) => {
            let Ok((db, Some(data_dir), host)) = open_fallback_context(cfg) else {
                return json!({
                    "status": "OFFLINE",
                    "mode": "unavailable",
                    "reason": reason,
                });
            };
            let report = GitSyncProvider.sync_now(&db, &data_dir, &host);
            json!({
                "status": "OK",
                "mode": "fallback_cli",
                "report": report,
            })
        }
    }
}

// --------------------------------------------------------------------------- MCP Tool Definitions & JSON-RPC 2.0 Dispatcher
pub fn mcp_tools_list() -> Value {
    json!([
        {
            "name": "taskdock_health",
            "description": "Check whether the local TaskDock Agent API (127.0.0.1) or local SQLite fallback is available. Never returns or logs the Bearer token.",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "additionalProperties": false
            },
            "annotations": {
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            }
        },
        {
            "name": "taskdock_today",
            "description": "List open, urgent, and focused tasks for a project cluster slug (or all clusters if omitted).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "cluster": {
                        "type": ["string", "null"],
                        "description": "Optional project cluster slug or name. Omit to inspect all clusters (or server-locked cluster)."
                    }
                },
                "additionalProperties": false
            },
            "annotations": {
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            }
        },
        {
            "name": "taskdock_upsert",
            "description": "Idempotently create or update a task inside `cluster` with mandatory title deduplication. Checks open tasks in `cluster` first; if a normalized title match exists, updates priority/due_date/notes instead of creating a duplicate.",
            "inputSchema": {
                "type": "object",
                "required": ["cluster", "title", "source_agent"],
                "properties": {
                    "cluster": {
                        "type": "string",
                        "description": "Target project cluster slug (e.g. `general` or project slug)."
                    },
                    "title": {
                        "type": "string",
                        "description": "Task title (deduplicated case-insensitively with collapsed whitespace among open tasks in `cluster`)."
                    },
                    "source_agent": {
                        "type": "string",
                        "description": "Identifier of the calling agent/script (recorded as `[via <source_agent>]` in task notes)."
                    },
                    "priority": {
                        "type": "string",
                        "enum": ["high", "normal", "low"],
                        "default": "normal",
                        "description": "Task priority (`high`, `normal`, or `low`)."
                    },
                    "due_date": {
                        "type": ["string", "null"],
                        "description": "Optional due date in `YYYY-MM-DD` format."
                    },
                    "focus_today": {
                        "type": "boolean",
                        "default": false,
                        "description": "Pin the task to today's focus queue without altering `due_date`."
                    },
                    "focus_date": {
                        "type": ["string", "null"],
                        "description": "Optional explicit focus pin date (`YYYY-MM-DD`)."
                    },
                    "notes": {
                        "type": ["string", "null"],
                        "description": "Optional notes to attach or append (skipped if already present)."
                    },
                    "sync": {
                        "type": "boolean",
                        "default": false,
                        "description": "When true, trigger fail-closed Private Hub Git sync after saving."
                    }
                },
                "additionalProperties": false
            },
            "annotations": {
                "readOnlyHint": false,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            }
        },
        {
            "name": "taskdock_done",
            "description": "Mark an open task done strictly inside `cluster` (cross-cluster modification is forbidden). Provide either `todo_id` (full ID or unique prefix) or `title` (exact or unique substring in `cluster`). Records Undo.",
            "inputSchema": {
                "type": "object",
                "required": ["cluster", "source_agent"],
                "properties": {
                    "cluster": {
                        "type": "string",
                        "description": "Project cluster slug owning the task."
                    },
                    "source_agent": {
                        "type": "string",
                        "description": "Identifier of the calling agent/script."
                    },
                    "todo_id": {
                        "type": ["string", "null"],
                        "description": "Full task UUID or unique prefix inside `cluster`."
                    },
                    "title": {
                        "type": ["string", "null"],
                        "description": "Exact title or unique case-insensitive substring inside `cluster`."
                    },
                    "sync": {
                        "type": "boolean",
                        "default": false,
                        "description": "When true, trigger fail-closed Private Hub Git sync after completing."
                    }
                },
                "additionalProperties": false
            },
            "annotations": {
                "readOnlyHint": false,
                "destructiveHint": false,
                "idempotentHint": false,
                "openWorldHint": false
            }
        },
        {
            "name": "taskdock_weekly_review",
            "description": "Retrieve tasks completed within the last `days` days and open tasks grouped by cluster, with an optional Markdown summary for weekly review.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "days": {
                        "type": "integer",
                        "minimum": 1,
                        "maximum": 365,
                        "default": 7,
                        "description": "Lookback window in days for completed tasks (default 7)."
                    },
                    "cluster": {
                        "type": ["string", "null"],
                        "description": "Optional cluster slug filter; omit for all clusters (or server-locked cluster)."
                    },
                    "include_markdown": {
                        "type": "boolean",
                        "default": true,
                        "description": "Include a ready-to-paste Markdown summary block in the response."
                    }
                },
                "additionalProperties": false
            },
            "annotations": {
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            }
        },
        {
            "name": "taskdock_sync",
            "description": "Trigger fail-closed Private Hub Git sync in TaskDock (`POST /v1/sync`, with direct fallback when configured).",
            "inputSchema": {
                "type": "object",
                "properties": {},
                "additionalProperties": false
            },
            "annotations": {
                "readOnlyHint": false,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            }
        }
    ])
}

fn dispatch_tool(name: &str, args: &Map<String, Value>, cfg: &McpConfig) -> Result<Value, String> {
    match name {
        "taskdock_health" => Ok(tool_health(cfg)),
        "taskdock_today" => Ok(tool_today(cfg, args)),
        "taskdock_upsert" => Ok(tool_upsert(cfg, args)),
        "taskdock_done" => Ok(tool_done(cfg, args)),
        "taskdock_weekly_review" => Ok(tool_weekly_review(cfg, args)),
        "taskdock_sync" => Ok(tool_sync(cfg)),
        other => Err(format!("Unknown tool: {other}")),
    }
}

fn jsonrpc_ok(id: Value, result: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result,
    })
}

fn jsonrpc_err(id: Value, code: i64, message: impl Into<String>) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {
            "code": code,
            "message": message.into(),
        }
    })
}

/// Processes a single JSON-RPC 2.0 request/notification line.
/// Returns `None` for notifications (requests without an `id`) or blank lines.
pub fn handle_jsonrpc_line(line: &str, cfg: &McpConfig) -> Option<Value> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }

    let msg: Value = match serde_json::from_str(trimmed) {
        Ok(v) => v,
        Err(e) => {
            return Some(jsonrpc_err(
                Value::Null,
                -32700,
                format!("Parse error: {e}"),
            ));
        }
    };

    let Some(obj) = msg.as_object() else {
        return Some(jsonrpc_err(
            Value::Null,
            -32600,
            "Invalid Request: expected JSON object.",
        ));
    };

    let id = obj.get("id").cloned();
    let Some(method) = obj.get("method").and_then(Value::as_str) else {
        // Ignore responses or malformed notifications without id
        return id.map(|req_id| jsonrpc_err(req_id, -32600, "Invalid Request: missing 'method'."));
    };

    // Notifications have no `id` and MUST NOT receive a JSON-RPC response.
    let Some(req_id) = id else {
        return None;
    };

    let params = obj.get("params").and_then(Value::as_object);

    let resp = match method {
        "initialize" => {
            let requested_ver = params
                .and_then(|p| p.get("protocolVersion"))
                .and_then(Value::as_str)
                .unwrap_or(DEFAULT_PROTOCOL_VERSION);
            let negotiated = if SUPPORTED_PROTOCOL_VERSIONS.contains(&requested_ver) {
                requested_ver
            } else {
                DEFAULT_PROTOCOL_VERSION
            };
            jsonrpc_ok(
                req_id,
                json!({
                    "protocolVersion": negotiated,
                    "capabilities": {
                        "tools": {
                            "listChanged": false
                        }
                    },
                    "serverInfo": {
                        "name": "taskdock",
                        "version": LOCAL_API_VERSION
                    },
                    "instructions": "TaskDock Local MCP server (127.0.0.1 loopback, zero-token-leak, no DELETE or shell execution). Use taskdock_upsert for deduplicated creates/updates and keep taskdock_done strictly within your assigned cluster."
                }),
            )
        }
        "ping" => jsonrpc_ok(req_id, json!({})),
        "tools/list" => jsonrpc_ok(req_id, json!({ "tools": mcp_tools_list() })),
        "resources/list" => jsonrpc_ok(req_id, json!({ "resources": [] })),
        "prompts/list" => jsonrpc_ok(req_id, json!({ "prompts": [] })),
        "tools/call" => {
            let Some(tool_name) = params.and_then(|p| p.get("name")).and_then(Value::as_str) else {
                return Some(jsonrpc_err(
                    req_id,
                    -32602,
                    "Invalid params: missing tool 'name'.",
                ));
            };
            let empty_map = Map::new();
            let tool_args = params
                .and_then(|p| p.get("arguments"))
                .and_then(Value::as_object)
                .unwrap_or(&empty_map);

            match dispatch_tool(tool_name, tool_args, cfg) {
                Ok(payload) => {
                    let text = serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_string());
                    jsonrpc_ok(
                        req_id,
                        json!({
                            "content": [
                                {
                                    "type": "text",
                                    "text": text
                                }
                            ],
                            "structuredContent": payload,
                            "isError": false
                        }),
                    )
                }
                Err(msg) => jsonrpc_err(req_id, -32602, msg),
            }
        }
        other => jsonrpc_err(req_id, -32601, format!("Method not found: {other}")),
    };

    Some(resp)
}

/// Runs the MCP JSON-RPC 2.0 stdio transport loop until EOF on `reader`.
/// Strictly writes ONLY line-delimited JSON-RPC frames to `writer`.
pub fn serve_stdio<R: BufRead, W: Write>(
    mut reader: R,
    mut writer: W,
    cfg: &McpConfig,
) -> io::Result<()> {
    let mut line = String::new();
    loop {
        line.clear();
        let n = reader.read_line(&mut line)?;
        if n == 0 {
            break;
        }
        if let Some(resp) = handle_jsonrpc_line(&line, cfg) {
            let encoded = serde_json::to_string(&resp)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
            writer.write_all(encoded.as_bytes())?;
            writer.write_all(b"\n")?;
            writer.flush()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::local_api::{start_local_api_server, LocalApiContext, LocalApiHandle};
    use crate::models::AppConfig;
    use std::io::Cursor;
    use std::sync::{Arc, Mutex};
    use tempfile::TempDir;

    fn start_test_api() -> (TempDir, LocalApiHandle, PathBuf, PathBuf) {
        let dir = TempDir::new().unwrap();
        let db_file = dir.path().join("taskdock.db");
        let disc_file = dir.path().join("local-api.json");
        let db = Database::open(&db_file).unwrap();
        let now = now_utc_iso();
        for (slug, name) in [("alpha", "Alpha Project"), ("beta", "Beta Project")] {
            db.upsert_cluster(&Cluster {
                id: slug.into(),
                slug: slug.into(),
                name: name.into(),
                description: String::new(),
                color: "#2563eb".into(),
                sort_order: 0,
                updated_at_utc: now.clone(),
                updated_by_host: "mcp-test".into(),
                deleted_at_utc: None,
            })
            .unwrap();
        }
        let mut cfg = AppConfig::default();
        cfg.machine_name = "mcp-test".into();
        let ctx = LocalApiContext {
            db: Arc::new(Mutex::new(db)),
            config: Arc::new(Mutex::new(cfg)),
            preferred_port: 0,
            discovery_path: disc_file.clone(),
            on_mutation: Arc::new(|| {}),
            on_sync: None,
            api_key_override: None,
        };
        let handle = start_local_api_server(ctx).unwrap();
        (dir, handle, disc_file, db_file)
    }

    fn call_tool(cfg: &McpConfig, name: &str, args: Value) -> Value {
        let req = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": { "name": name, "arguments": args }
        });
        let resp = handle_jsonrpc_line(&req.to_string(), cfg).expect("response expected");
        assert!(resp.get("error").is_none(), "unexpected rpc error: {resp}");
        let result = &resp["result"];
        assert_eq!(result["isError"], false);
        let text = result["content"][0]["text"].as_str().unwrap();
        let parsed: Value = serde_json::from_str(text).unwrap();
        assert_eq!(parsed, result["structuredContent"]);
        parsed
    }

    #[test]
    fn mcp_lifecycle_and_six_tool_contract() {
        let cfg = McpConfig {
            discovery_path: PathBuf::from("Z:/nonexistent/local-api.json"),
            locked_cluster: None,
            allow_fallback: false,
            db_override: None,
            data_dir_override: None,
            fallback_cli_label: None,
        };

        // initialize negotiates protocol version
        let init_resp = handle_jsonrpc_line(
            &json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": { "protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": { "name": "test", "version": "1.0" } }
            })
            .to_string(),
            &cfg,
        )
        .unwrap();
        assert_eq!(init_resp["result"]["protocolVersion"], "2025-03-26");
        assert_eq!(init_resp["result"]["serverInfo"]["name"], "taskdock");

        // notifications/initialized returns None (no response on stdout)
        assert!(handle_jsonrpc_line(
            &json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }).to_string(),
            &cfg
        )
        .is_none());

        // ping returns {}
        let ping_resp = handle_jsonrpc_line(
            &json!({ "jsonrpc": "2.0", "id": 2, "method": "ping" }).to_string(),
            &cfg,
        )
        .unwrap();
        assert_eq!(ping_resp["result"], json!({}));

        // tools/list returns exact 6 compatible tools, zero DELETE or shell /run tools
        let list_resp = handle_jsonrpc_line(
            &json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/list" }).to_string(),
            &cfg,
        )
        .unwrap();
        let tools = list_resp["result"]["tools"].as_array().unwrap();
        let names: Vec<&str> = tools
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            names,
            vec![
                "taskdock_health",
                "taskdock_today",
                "taskdock_upsert",
                "taskdock_done",
                "taskdock_weekly_review",
                "taskdock_sync",
            ]
        );
        for t in tools {
            assert_eq!(t["annotations"]["destructiveHint"], false);
        }
    }

    #[test]
    fn mcp_e2e_over_live_local_api_dedup_cluster_guard_weekly_and_rotation() {
        let (_dir, handle, disc_file, _db_file) = start_test_api();
        let secret_token = read_discovery_file(&disc_file).unwrap().token;

        let cfg = McpConfig {
            discovery_path: disc_file.clone(),
            locked_cluster: None,
            allow_fallback: false,
            db_override: None,
            data_dir_override: None,
            fallback_cli_label: Some("taskdock-cli.exe".into()),
        };

        // 1. Health online & zero Bearer token leakage
        let h = call_tool(&cfg, "taskdock_health", json!({}));
        assert_eq!(h["status"], "ONLINE");
        assert_eq!(h["mode"], "local_api");
        assert!(
            !h.to_string().contains(&secret_token),
            "Bearer token MUST NEVER appear in health payload"
        );

        // 2. Upsert creates new task in alpha + pins focus_today
        let created = call_tool(
            &cfg,
            "taskdock_upsert",
            json!({
                "cluster": "alpha",
                "title": "Verify MCP stdio contract",
                "source_agent": "master-alpha",
                "priority": "high",
                "due_date": "2027-01-10",
                "focus_today": true,
                "notes": "Initial spec check"
            }),
        );
        assert_eq!(created["status"], "OK");
        assert_eq!(created["action"], "created");
        let alpha_id = created["id"].as_str().unwrap().to_string();
        assert!(!alpha_id.is_empty());

        // 3. Upsert with normalized-equivalent title deduplicates -> PATCH instead of duplicate
        let updated = call_tool(
            &cfg,
            "taskdock_upsert",
            json!({
                "cluster": "alpha",
                "title": "  verify   mcp STDIO contract ",
                "source_agent": "master-alpha",
                "priority": "normal",
                "notes": "Added second note"
            }),
        );
        assert_eq!(updated["status"], "OK");
        assert_eq!(updated["action"], "updated");
        assert_eq!(updated["id"], alpha_id);

        // Create a second task in beta to test strict cross-cluster protection
        let beta_created = call_tool(
            &cfg,
            "taskdock_upsert",
            json!({
                "cluster": "beta",
                "title": "Beta private milestone",
                "source_agent": "master-beta"
            }),
        );
        let beta_id = beta_created["id"].as_str().unwrap().to_string();

        // 4. Today filter checks counts cleanly
        let today_alpha = call_tool(&cfg, "taskdock_today", json!({ "cluster": "alpha" }));
        assert_eq!(today_alpha["status"], "OK");
        assert_eq!(today_alpha["counts"]["open"], 1);
        assert_eq!(today_alpha["counts"]["focused"], 1);
        assert_eq!(today_alpha["counts"]["global_open"], 2);

        // 5. Cross-cluster done MUST fail (alpha agent cannot close beta todo by ID or title)
        let cross_by_id = call_tool(
            &cfg,
            "taskdock_done",
            json!({
                "cluster": "alpha",
                "source_agent": "master-alpha",
                "todo_id": beta_id
            }),
        );
        assert_eq!(cross_by_id["status"], "ERROR");
        assert!(cross_by_id["error"]
            .as_str()
            .unwrap()
            .contains("cross-cluster"));

        let cross_by_title = call_tool(
            &cfg,
            "taskdock_done",
            json!({
                "cluster": "alpha",
                "source_agent": "master-alpha",
                "title": "Beta private milestone"
            }),
        );
        assert_eq!(cross_by_title["status"], "ERROR");

        // 6. Rotate Bearer token live — MCP must seamlessly pick up new token from local-api.json
        handle.rotate_token().unwrap();
        let new_token = read_discovery_file(&disc_file).unwrap().token;
        assert_ne!(new_token, secret_token);

        // 7. Done inside own cluster using unique title substring succeeds after rotation
        let done_ok = call_tool(
            &cfg,
            "taskdock_done",
            json!({
                "cluster": "alpha",
                "source_agent": "master-alpha",
                "title": "stdio contract"
            }),
        );
        assert_eq!(done_ok["status"], "OK");
        assert_eq!(done_ok["id"], alpha_id);
        assert!(done_ok["completed_at_utc"].as_str().is_some());

        // 8. Weekly review sees 1 completed in window (alpha) and 1 open (beta) + Markdown
        let weekly = call_tool(
            &cfg,
            "taskdock_weekly_review",
            json!({ "days": 7, "include_markdown": true }),
        );
        assert_eq!(weekly["status"], "OK");
        assert_eq!(weekly["done_recent_count"], 1);
        assert_eq!(weekly["open_count"], 1);
        let md = weekly["markdown"].as_str().unwrap();
        assert!(md.contains("Verify MCP stdio contract"));
        assert!(md.contains("[via master-alpha]"));
        assert!(md.contains("Beta private milestone"));
        assert!(!weekly.to_string().contains(&new_token));

        // 9. Server-level locked_cluster blocks writes to other clusters
        let locked_cfg = McpConfig {
            locked_cluster: Some("alpha".into()),
            ..cfg
        };
        let blocked = call_tool(
            &locked_cfg,
            "taskdock_upsert",
            json!({
                "cluster": "beta",
                "title": "Should be blocked",
                "source_agent": "master-alpha"
            }),
        );
        assert_eq!(blocked["status"], "ERROR");
        assert!(blocked["error"]
            .as_str()
            .unwrap()
            .contains("locked to cluster `alpha`"));

        handle.stop();
    }

    #[test]
    fn mcp_security_non_loopback_blocked_and_fail_open_offline_and_sqlite_fallback() {
        let dir = TempDir::new().unwrap();
        let bad_disc = dir.path().join("bad-api.json");
        let fake_tok = format!("tdk_{}", "deadbeef".repeat(8));
        fs::write(
            &bad_disc,
            serde_json::to_string(&LocalApiDiscovery {
                enabled: true,
                running: true,
                base_url: "http://192.168.1.99:47821/v1".into(),
                port: 47821,
                token: fake_tok.clone(),
                pid: 999,
                version: "0.3.0".into(),
            })
            .unwrap(),
        )
        .unwrap();

        // Non-loopback host is rejected as OFFLINE when fallback disabled; token never leaked
        let strict_cfg = McpConfig {
            discovery_path: bad_disc.clone(),
            locked_cluster: None,
            allow_fallback: false,
            db_override: None,
            data_dir_override: None,
            fallback_cli_label: None,
        };
        let h = call_tool(&strict_cfg, "taskdock_health", json!({}));
        assert_eq!(h["status"], "OFFLINE");
        assert_eq!(h["mode"], "unavailable");
        assert!(h["reason"].as_str().unwrap().contains("non-loopback"));
        assert!(!h.to_string().contains(&fake_tok));

        // Direct SQLite WAL fallback works seamlessly when API is offline
        let db_file = dir.path().join("fallback.db");
        let _seed = Database::open(&db_file).unwrap();
        let fb_cfg = McpConfig {
            discovery_path: dir.path().join("missing.json"),
            locked_cluster: None,
            allow_fallback: true,
            db_override: Some(db_file.clone()),
            data_dir_override: None,
            fallback_cli_label: Some("taskdock-cli.exe".into()),
        };

        let fb_h = call_tool(&fb_cfg, "taskdock_health", json!({}));
        assert_eq!(fb_h["status"], "OFFLINE");
        assert_eq!(fb_h["mode"], "fallback_cli");

        let fb_up1 = call_tool(
            &fb_cfg,
            "taskdock_upsert",
            json!({
                "cluster": "ops",
                "title": "Offline fallback task",
                "source_agent": "master-ops",
                "priority": "high"
            }),
        );
        assert_eq!(fb_up1["status"], "OK");
        assert_eq!(fb_up1["mode"], "fallback_cli");
        assert_eq!(fb_up1["action"], "created");
        let fb_id = fb_up1["id"].as_str().unwrap().to_string();

        // Dedup works in fallback mode too
        let fb_up2 = call_tool(
            &fb_cfg,
            "taskdock_upsert",
            json!({
                "cluster": "ops",
                "title": "  offline FALLBACK task ",
                "source_agent": "master-ops",
                "notes": "Updated offline"
            }),
        );
        assert_eq!(fb_up2["action"], "updated");
        assert_eq!(fb_up2["id"], fb_id);

        // Cross-cluster done blocked in fallback mode too
        let fb_cross = call_tool(
            &fb_cfg,
            "taskdock_done",
            json!({
                "cluster": "other",
                "source_agent": "master-other",
                "todo_id": fb_id
            }),
        );
        assert_eq!(fb_cross["status"], "ERROR");

        // Own-cluster done succeeds in fallback mode
        let fb_done = call_tool(
            &fb_cfg,
            "taskdock_done",
            json!({
                "cluster": "ops",
                "source_agent": "master-ops",
                "todo_id": fb_id
            }),
        );
        assert_eq!(fb_done["status"], "OK");
        assert_eq!(fb_done["mode"], "fallback_cli");

        // Weekly review works in fallback mode
        let fb_weekly = call_tool(
            &fb_cfg,
            "taskdock_weekly_review",
            json!({ "days": 7, "cluster": "ops", "include_markdown": true }),
        );
        assert_eq!(fb_weekly["status"], "OK");
        assert_eq!(fb_weekly["mode"], "fallback_cli");
        assert_eq!(fb_weekly["done_recent_count"], 1);
    }

    #[test]
    fn mcp_stdio_framing_and_cluster_config_loader() {
        let dir = TempDir::new().unwrap();
        let cluster_cfg_file = dir.path().join("cluster-lock.json");
        fs::write(&cluster_cfg_file, r#"{ "taskdock_cluster": "project-alpha" }"#).unwrap();
        assert_eq!(
            resolve_locked_cluster(None, Some(cluster_cfg_file)).unwrap(),
            Some("project-alpha".into())
        );

        let cfg = McpConfig {
            discovery_path: dir.path().join("missing.json"),
            locked_cluster: None,
            allow_fallback: false,
            db_override: None,
            data_dir_override: None,
            fallback_cli_label: None,
        };

        let input = [
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05"}}"#,
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            "",
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
            r#"not-json"#,
            r#"{"jsonrpc":"2.0","id":3,"method":"unknown/method"}"#,
        ]
        .join("\n")
            + "\n";

        let mut output = Vec::new();
        serve_stdio(Cursor::new(input.as_bytes()), &mut output, &cfg).unwrap();
        let out_str = String::from_utf8(output).unwrap();
        let lines: Vec<&str> = out_str.lines().collect();
        // Expect exactly 4 responses: id=1, id=2, parse error (-32700), method not found (-32601)
        assert_eq!(lines.len(), 4, "got lines: {lines:?}");
        let r1: Value = serde_json::from_str(lines[0]).unwrap();
        let r2: Value = serde_json::from_str(lines[1]).unwrap();
        let r3: Value = serde_json::from_str(lines[2]).unwrap();
        let r4: Value = serde_json::from_str(lines[3]).unwrap();
        assert_eq!(r1["id"], 1);
        assert_eq!(r2["id"], 2);
        assert_eq!(r2["result"]["tools"].as_array().unwrap().len(), 6);
        assert_eq!(r3["error"]["code"], -32700);
        assert_eq!(r4["id"], 3);
        assert_eq!(r4["error"]["code"], -32601);
    }

    #[test]
    fn mcp_owner_skipped_archived_surfaced_and_prevents_zombie_recreate() {
        let (_dir, handle, disc_file, db_file) = start_test_api();
        let cfg = McpConfig {
            discovery_path: disc_file,
            locked_cluster: None,
            allow_fallback: false,
            db_override: None,
            data_dir_override: None,
            fallback_cli_label: None,
        };

        // Create a task via MCP, then Owner clicks X (archives it via DB/UI)
        let created = call_tool(
            &cfg,
            "taskdock_upsert",
            json!({
                "cluster": "alpha",
                "title": "Low value busywork task",
                "source_agent": "master-alpha"
            }),
        );
        let id = created["id"].as_str().unwrap().to_string();

        {
            let db = Database::open(&db_file).unwrap();
            let (archived, undo) = db
                .set_todo_status_with_undo(&id, TodoStatus::Archived, "owner-pc")
                .unwrap();
            assert_eq!(archived.status, TodoStatus::Archived);
            assert!(undo.label_vi.contains("bỏ qua"));
        }

        // 1. taskdock_today surfaces skipped_by_owner so AI-master sees Owner pressed X
        let today = call_tool(&cfg, "taskdock_today", json!({ "cluster": "alpha" }));
        assert_eq!(today["counts"]["open"], 0);
        assert_eq!(today["counts"]["skipped"], 1);
        assert_eq!(today["skipped_by_owner"][0]["id"], id);

        // 2. taskdock_upsert refuses to recreate zombie task when Owner already skipped it
        let retry = call_tool(
            &cfg,
            "taskdock_upsert",
            json!({
                "cluster": "alpha",
                "title": "  low value BUSYWORK task ",
                "source_agent": "master-alpha"
            }),
        );
        assert_eq!(retry["status"], "OK");
        assert_eq!(retry["action"], "skipped_by_owner");
        assert_eq!(retry["id"], id);

        // Confirm open count stayed 0 (no zombie duplicate created)
        let today2 = call_tool(&cfg, "taskdock_today", json!({ "cluster": "alpha" }));
        assert_eq!(today2["counts"]["open"], 0);

        // 3. taskdock_weekly_review includes skipped_recent + Markdown Section 3
        let weekly = call_tool(
            &cfg,
            "taskdock_weekly_review",
            json!({ "days": 7, "cluster": "alpha", "include_markdown": true }),
        );
        assert_eq!(weekly["skipped_recent_count"], 1);
        assert!(weekly["markdown"]
            .as_str()
            .unwrap()
            .contains("Low value busywork task"));

        handle.stop();
    }
}
