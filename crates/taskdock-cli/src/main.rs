use chrono::{NaiveDate, Utc};
use clap::{Parser, Subcommand};
use serde_json::json;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use taskdock_core::ai_intake::{extract_tasks_with_ai, MAX_TOTAL_IMAGE_BYTES};
use taskdock_core::config::{db_path, load_app_config, load_local_vars, local_api_discovery_path};
use taskdock_core::db::Database;
use taskdock_core::dpapi::load_ai_api_key;
use taskdock_core::local_api::{mask_token, read_discovery_file};
use taskdock_core::mcp::{serve_stdio, McpConfig};
use taskdock_core::mirror::export_all;
use taskdock_core::models::{
    now_utc_iso, slugify, Cluster, IntakeInput, Priority, RunTrigger, TodoItem, TodoStatus,
};
use taskdock_core::runner::run_zero_llm_job;
use taskdock_core::scheduler::vn_today_str;
use taskdock_core::sync::git_sync::GitSyncProvider;
use taskdock_core::sync::SyncProvider;
use uuid::Uuid;

#[derive(Parser)]
#[command(
    name = "taskdock-cli",
    about = "Safe CLI for AI agents and scripts to interact with TaskDock"
)]
struct Cli {
    /// Override SQLite database path
    #[arg(long, global = true)]
    db: Option<PathBuf>,

    /// Override Private Hub directory
    #[arg(long, global = true)]
    data_dir: Option<PathBuf>,

    /// Output compact JSON for scripting
    #[arg(long, global = true)]
    json: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// List open todos (or all with --all)
    List {
        #[arg(long)]
        cluster: Option<String>,
        #[arg(long)]
        all: bool,
    },
    /// Add a new todo item safely via SQLite WAL
    Add {
        title: String,
        #[arg(long, default_value = "default")]
        cluster: String,
        #[arg(long, default_value = "normal")]
        priority: String,
        #[arg(long)]
        due: Option<String>,
        #[arg(long, default_value = "")]
        notes: String,
    },
    /// Mark a todo done by id or unique title prefix
    Done { id_or_title: String },
    /// Pin a todo to focus today (or an explicit YYYY-MM-DD date) without altering due_date
    Focus {
        id_or_title: String,
        #[arg(long)]
        date: Option<String>,
    },
    /// Clear focus_date pin from a todo
    Unfocus { id_or_title: String },
    /// Defer a todo's due_date to a new YYYY-MM-DD date with Undo
    Defer {
        id_or_title: String,
        due_date: String,
    },
    /// Extract draft task proposals using configured Local/LAN AI (never auto-commits)
    Intake {
        #[arg(long)]
        text: Option<String>,
        #[arg(long)]
        stdin: bool,
        #[arg(long)]
        hint: Option<String>,
        #[arg(long = "image")]
        images: Vec<PathBuf>,
    },
    /// Inspect Local Agent API discovery info (token masked unless --show-token)
    ApiInfo {
        #[arg(long)]
        show_token: bool,
        #[arg(long)]
        discovery_path: Option<PathBuf>,
    },
    /// Run a zero-dependency MCP (Model Context Protocol) JSON-RPC 2.0 stdio server
    Mcp {
        /// Override local-api.json discovery file path (env: TASKDOCK_DISCOVERY_FILE)
        #[arg(long)]
        discovery: Option<PathBuf>,
        /// Lock write operations to a single project cluster slug (env: TASKDOCK_MCP_CLUSTER)
        #[arg(long)]
        cluster: Option<String>,
        /// Optional JSON config file containing `taskdock_cluster` (env: TASKDOCK_MCP_CLUSTER_CONFIG)
        #[arg(long)]
        cluster_config: Option<PathBuf>,
        /// Disable direct SQLite WAL fallback when TaskDock.exe is closed (strict HTTP-only)
        #[arg(long)]
        no_fallback_cli: bool,
    },
    /// List clusters
    Clusters,
    /// List recurring jobs
    Jobs,
    /// Trigger a Zero-LLM script job manually
    Run { job_id_or_slug: String },
    /// Export mirror files and run fail-closed Git sync
    Sync,
}

fn resolve_paths(cli: &Cli) -> (PathBuf, Option<PathBuf>, String, String) {
    let cfg = load_app_config();
    let db = cli.db.clone().unwrap_or_else(db_path);
    // Avoid accidentally exporting to the configured Private Hub when testing against an override --db.
    let data = if let Some(explicit) = cli.data_dir.clone() {
        Some(explicit)
    } else if cli.db.is_some() {
        None
    } else {
        cfg.data_dir.as_deref().map(PathBuf::from)
    };
    (db, data, cfg.machine_role, cfg.machine_name)
}

fn maybe_export(db: &Database, data_dir: Option<&PathBuf>) {
    if let Some(dir) = data_dir {
        if dir.is_dir() {
            let _ = export_all(db, dir);
        }
    }
}

fn validate_ymd(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    NaiveDate::parse_from_str(trimmed, "%Y-%m-%d")
        .map(|_| trimmed.to_string())
        .map_err(|_| format!("Invalid date '{trimmed}': expected YYYY-MM-DD."))
}

fn find_todo_by_id_or_prefix(db: &Database, id_or_title: &str) -> Result<TodoItem, String> {
    let needle = id_or_title.trim().to_ascii_lowercase();
    let todos = db.list_todos(false)?;
    todos
        .iter()
        .find(|t| t.id == id_or_title.trim())
        .or_else(|| {
            todos.iter().find(|t| {
                t.status == TodoStatus::Open && t.title.to_ascii_lowercase().starts_with(&needle)
            })
        })
        .cloned()
        .ok_or_else(|| format!("Todo not found: {id_or_title}"))
}

fn exec_focus(
    db: &Database,
    id_or_title: &str,
    date_opt: Option<&str>,
    host: &str,
) -> Result<TodoItem, String> {
    let target_date = match date_opt {
        Some(d) => validate_ymd(d)?,
        None => vn_today_str(Utc::now()),
    };
    let item = find_todo_by_id_or_prefix(db, id_or_title)?;
    let (updated, _) = db.set_todo_focus_with_undo(&item.id, Some(&target_date), host)?;
    Ok(updated)
}

fn exec_unfocus(db: &Database, id_or_title: &str, host: &str) -> Result<TodoItem, String> {
    let item = find_todo_by_id_or_prefix(db, id_or_title)?;
    let (updated, _) = db.set_todo_focus_with_undo(&item.id, None, host)?;
    Ok(updated)
}

fn exec_defer(
    db: &Database,
    id_or_title: &str,
    due_date_raw: &str,
    host: &str,
) -> Result<TodoItem, String> {
    let due_date = validate_ymd(due_date_raw)?;
    let mut item = find_todo_by_id_or_prefix(db, id_or_title)?;
    let prev_json = serde_json::to_string(&item).map_err(|e| e.to_string())?;
    item.due_date = Some(due_date.clone());
    item.updated_at_utc = now_utc_iso();
    item.updated_by_host = host.to_string();
    db.upsert_todo(&item)?;
    db.record_undo(
        "todo",
        &item.id,
        "defer",
        &prev_json,
        &format!("Đã dời sang {due_date}: {}", item.title),
        &format!("Moved to {due_date}: {}", item.title),
    )?;
    Ok(item)
}

fn base64_standard_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    let mut chunks = input.chunks_exact(3);
    for chunk in &mut chunks {
        let n = ((chunk[0] as u32) << 16) | ((chunk[1] as u32) << 8) | (chunk[2] as u32);
        out.push(TABLE[((n >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3f) as usize] as char);
        out.push(TABLE[((n >> 6) & 0x3f) as usize] as char);
        out.push(TABLE[(n & 0x3f) as usize] as char);
    }
    let rem = chunks.remainder();
    match rem.len() {
        1 => {
            let n = (rem[0] as u32) << 16;
            out.push(TABLE[((n >> 18) & 0x3f) as usize] as char);
            out.push(TABLE[((n >> 12) & 0x3f) as usize] as char);
            out.push('=');
            out.push('=');
        }
        2 => {
            let n = ((rem[0] as u32) << 16) | ((rem[1] as u32) << 8);
            out.push(TABLE[((n >> 18) & 0x3f) as usize] as char);
            out.push(TABLE[((n >> 12) & 0x3f) as usize] as char);
            out.push(TABLE[((n >> 6) & 0x3f) as usize] as char);
            out.push('=');
        }
        _ => {}
    }
    out
}

fn detect_image_mime(path: &Path, bytes: &[u8]) -> Result<&'static str, String> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]) {
        return Ok("image/png");
    }
    if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        return Ok("image/jpeg");
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Ok("image/webp");
    }
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return Ok("image/gif");
    }
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => Ok("image/png"),
        Some("jpg" | "jpeg") => Ok("image/jpeg"),
        Some("webp") => Ok("image/webp"),
        Some("gif") => Ok("image/gif"),
        _ => Err(format!(
            "Unsupported image format for {} (supported: png, jpg, jpeg, webp, gif).",
            path.display()
        )),
    }
}

fn encode_image_file_data_url(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path)
        .map_err(|e| format!("Cannot read image file {}: {e}", path.display()))?;
    if bytes.is_empty() {
        return Err(format!("Image file is empty: {}", path.display()));
    }
    if bytes.len() > MAX_TOTAL_IMAGE_BYTES {
        return Err(format!(
            "Image file {} exceeds {} MB limit.",
            path.display(),
            MAX_TOTAL_IMAGE_BYTES / (1024 * 1024)
        ));
    }
    let mime = detect_image_mime(path, &bytes)?;
    Ok(format!("data:{mime};base64,{}", base64_standard_encode(&bytes)))
}

fn format_api_info(path: &Path, show_token: bool, as_json: bool) -> Result<String, String> {
    let disc = read_discovery_file(path)?;
    let token_preview = mask_token(&disc.token);
    if as_json {
        let payload = json!({
            "enabled": disc.enabled,
            "running": disc.running,
            "base_url": disc.base_url,
            "port": disc.port,
            "pid": disc.pid,
            "version": disc.version,
            "discovery_path": path.to_string_lossy(),
            "token_preview": token_preview,
            "token": if show_token { Some(disc.token) } else { None },
        });
        serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())
    } else {
        let status = if disc.running { "running" } else { "stopped" };
        let shown_token = if show_token {
            disc.token
        } else {
            token_preview
        };
        Ok(format!(
            "Local Agent API ({status})\n  Discovery : {}\n  Base URL  : {}\n  Port      : {}\n  PID       : {}\n  Version   : {}\n  Token     : {}",
            path.display(),
            disc.base_url,
            disc.port,
            disc.pid,
            disc.version,
            shown_token
        ))
    }
}

fn main() {
    let cli = Cli::parse();

    // `api-info` and `mcp` do not eagerly open SQLite.
    if let Commands::ApiInfo {
        show_token,
        discovery_path,
    } = &cli.command
    {
        let path = discovery_path
            .clone()
            .unwrap_or_else(local_api_discovery_path);
        match format_api_info(&path, *show_token, cli.json) {
            Ok(out) => {
                println!("{out}");
                return;
            }
            Err(e) => {
                eprintln!("ERROR: {e}");
                std::process::exit(1);
            }
        }
    }

    if let Commands::Mcp {
        discovery,
        cluster,
        cluster_config,
        no_fallback_cli,
    } = &cli.command
    {
        let cfg = match McpConfig::from_env_and_args(
            discovery.clone(),
            cluster.clone(),
            cluster_config.clone(),
            *no_fallback_cli,
            cli.db.clone(),
            cli.data_dir.clone(),
        ) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("ERROR: {e}");
                std::process::exit(1);
            }
        };
        let stdin = std::io::stdin();
        let stdout = std::io::stdout();
        if let Err(e) = serve_stdio(stdin.lock(), stdout.lock(), &cfg) {
            eprintln!("ERROR: MCP stdio transport failed: {e}");
            std::process::exit(1);
        }
        return;
    }

    let (db_file, data_dir, role, host) = resolve_paths(&cli);
    let db = match Database::open(&db_file) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("ERROR: {e}");
            std::process::exit(1);
        }
    };

    match &cli.command {
        Commands::ApiInfo { .. } | Commands::Mcp { .. } => unreachable!(),
        Commands::List { cluster, all } => {
            let clusters = db.list_clusters(false).unwrap_or_default();
            let mut todos = db.list_todos(false).unwrap_or_default();
            if !all {
                todos.retain(|t| t.status == TodoStatus::Open);
            }
            if let Some(cf) = cluster {
                let cf_l = cf.to_ascii_lowercase();
                let match_ids: Vec<String> = clusters
                    .iter()
                    .filter(|c| {
                        c.id.to_ascii_lowercase() == cf_l
                            || c.slug.to_ascii_lowercase() == cf_l
                            || c.name.to_ascii_lowercase().contains(&cf_l)
                    })
                    .map(|c| c.id.clone())
                    .collect();
                todos.retain(|t| match_ids.contains(&t.cluster_id));
            }
            if cli.json {
                let counts = db.compute_counts(Utc::now()).unwrap();
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({ "counts": counts, "todos": todos }))
                        .unwrap()
                );
            } else {
                for t in todos {
                    let cname = clusters
                        .iter()
                        .find(|c| c.id == t.cluster_id)
                        .map(|c| c.name.as_str())
                        .unwrap_or(&t.cluster_id);
                    let mark = if t.status == TodoStatus::Done { "x" } else { " " };
                    let due = t.due_date.as_deref().unwrap_or("-");
                    let focus_tag = t
                        .focus_date
                        .as_deref()
                        .map(|f| format!(" [focus={f}]"))
                        .unwrap_or_default();
                    println!(
                        "[{mark}] ({cname}) {}{focus_tag} | due={due} | id={}",
                        t.title, t.id
                    );
                }
            }
        }
        Commands::Add {
            title,
            cluster,
            priority,
            due,
            notes,
        } => {
            let clusters = db.list_clusters(false).unwrap_or_default();
            let cl_l = cluster.to_ascii_lowercase();
            let cluster_id = if let Some(c) = clusters.iter().find(|c| {
                c.id.to_ascii_lowercase() == cl_l
                    || c.slug.to_ascii_lowercase() == cl_l
                    || c.name.to_ascii_lowercase() == cl_l
            }) {
                c.id.clone()
            } else if let Some(first) = clusters.first().filter(|_| cluster == "default") {
                first.id.clone()
            } else {
                let slug = slugify(cluster);
                let new_c = Cluster {
                    id: slug.clone(),
                    slug,
                    name: cluster.clone(),
                    description: String::new(),
                    color: "#0ea5e9".to_string(),
                    sort_order: clusters.len() as i32,
                    updated_at_utc: now_utc_iso(),
                    updated_by_host: host.clone(),
                    deleted_at_utc: None,
                };
                if let Err(e) = db.upsert_cluster(&new_c) {
                    eprintln!("ERROR: {e}");
                    std::process::exit(1);
                }
                new_c.id
            };

            let now = now_utc_iso();
            let todo = TodoItem {
                id: Uuid::new_v4().to_string(),
                cluster_id,
                title: title.trim().to_string(),
                notes: notes.clone(),
                priority: Priority::from_str_lossy(priority),
                status: TodoStatus::Open,
                due_date: due.clone(),
                due_time_vn: None,
                focus_date: None,
                source_job_id: None,
                sort_order: 0,
                created_at_utc: now.clone(),
                completed_at_utc: None,
                updated_at_utc: now,
                updated_by_host: host.clone(),
                deleted_at_utc: None,
            };
            if let Err(e) = db.upsert_todo(&todo) {
                eprintln!("ERROR: {e}");
                std::process::exit(1);
            }
            maybe_export(&db, data_dir.as_ref());
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&todo).unwrap());
            } else {
                println!("Added: {} (id={})", todo.title, todo.id);
            }
        }
        Commands::Done { id_or_title } => {
            let item = match find_todo_by_id_or_prefix(&db, id_or_title) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("ERROR: {e}");
                    std::process::exit(1);
                }
            };
            match db.set_todo_status_with_undo(&item.id, TodoStatus::Done, &host) {
                Ok((updated, _)) => {
                    maybe_export(&db, data_dir.as_ref());
                    if cli.json {
                        println!("{}", serde_json::to_string_pretty(&updated).unwrap());
                    } else {
                        println!("Done: {}", updated.title);
                    }
                }
                Err(e) => {
                    eprintln!("ERROR: {e}");
                    std::process::exit(1);
                }
            }
        }
        Commands::Focus { id_or_title, date } => {
            match exec_focus(&db, id_or_title, date.as_deref(), &host) {
                Ok(updated) => {
                    maybe_export(&db, data_dir.as_ref());
                    if cli.json {
                        println!("{}", serde_json::to_string_pretty(&updated).unwrap());
                    } else {
                        println!(
                            "Focused ({}): {} (id={})",
                            updated.focus_date.as_deref().unwrap_or("-"),
                            updated.title,
                            updated.id
                        );
                    }
                }
                Err(e) => {
                    eprintln!("ERROR: {e}");
                    std::process::exit(1);
                }
            }
        }
        Commands::Unfocus { id_or_title } => match exec_unfocus(&db, id_or_title, &host) {
            Ok(updated) => {
                maybe_export(&db, data_dir.as_ref());
                if cli.json {
                    println!("{}", serde_json::to_string_pretty(&updated).unwrap());
                } else {
                    println!("Unfocused: {} (id={})", updated.title, updated.id);
                }
            }
            Err(e) => {
                eprintln!("ERROR: {e}");
                std::process::exit(1);
            }
        },
        Commands::Defer {
            id_or_title,
            due_date,
        } => match exec_defer(&db, id_or_title, due_date, &host) {
            Ok(updated) => {
                maybe_export(&db, data_dir.as_ref());
                if cli.json {
                    println!("{}", serde_json::to_string_pretty(&updated).unwrap());
                } else {
                    println!(
                        "Deferred to {}: {} (id={})",
                        updated.due_date.as_deref().unwrap_or("-"),
                        updated.title,
                        updated.id
                    );
                }
            }
            Err(e) => {
                eprintln!("ERROR: {e}");
                std::process::exit(1);
            }
        },
        Commands::Intake {
            text,
            stdin,
            hint,
            images,
        } => {
            let mut combined_text = text.clone().unwrap_or_default();
            if *stdin {
                let mut buf = String::new();
                if let Err(e) = std::io::stdin().read_to_string(&mut buf) {
                    eprintln!("ERROR: Failed reading stdin: {e}");
                    std::process::exit(1);
                }
                if !combined_text.trim().is_empty() && !buf.trim().is_empty() {
                    combined_text.push('\n');
                }
                combined_text.push_str(&buf);
            }
            let mut encoded_images = Vec::with_capacity(images.len());
            for img_path in images {
                match encode_image_file_data_url(img_path) {
                    Ok(url) => encoded_images.push(url),
                    Err(e) => {
                        eprintln!("ERROR: {e}");
                        std::process::exit(1);
                    }
                }
            }
            if combined_text.trim().is_empty() && encoded_images.is_empty() {
                eprintln!("ERROR: Provide --text <str>, --stdin, or at least one --image <path>.");
                std::process::exit(1);
            }

            let cfg = load_app_config();
            if !cfg.ai.has_endpoint() {
                eprintln!("ERROR: AI endpoint is not configured in app-config.json or sidecar ai-profile.json.");
                std::process::exit(1);
            }
            let Some(api_key) = load_ai_api_key() else {
                eprintln!("ERROR: AI API key is not configured in Windows DPAPI. Save your key in TaskDock Settings first.");
                std::process::exit(1);
            };
            let clusters = db.list_clusters(false).unwrap_or_default();
            let open_todos: Vec<TodoItem> = db
                .list_todos(false)
                .unwrap_or_default()
                .into_iter()
                .filter(|t| t.status == TodoStatus::Open)
                .collect();
            let today_vn = vn_today_str(Utc::now());
            let input = IntakeInput {
                text: combined_text,
                hint: hint.clone(),
                images: encoded_images,
            };

            match extract_tasks_with_ai(&cfg.ai, &api_key, &input, &clusters, &open_todos, &today_vn)
            {
                Ok(result) => {
                    if cli.json {
                        println!("{}", serde_json::to_string_pretty(&result).unwrap());
                    } else {
                        println!(
                            "Smart Intake Draft ({} · {} · {}ms · redacted={})",
                            result.endpoint_kind.to_ascii_uppercase(),
                            result.model,
                            result.duration_ms,
                            result.redacted_count
                        );
                        if result.tasks.is_empty() {
                            println!("  (no actionable tasks extracted)");
                        } else {
                            for (idx, t) in result.tasks.iter().enumerate() {
                                let due = t.due_date.as_deref().unwrap_or("-");
                                let cluster = t
                                    .suggested_new_cluster
                                    .as_deref()
                                    .map(|n| format!("+NEW:{n}"))
                                    .unwrap_or_else(|| t.cluster_id.clone());
                                let focus = if t.focus_today { " [FOCUS]" } else { "" };
                                let dup = t
                                    .duplicate_of_title
                                    .as_deref()
                                    .map(|d| format!(" [DUP: {d}]"))
                                    .unwrap_or_default();
                                println!(
                                    "  {}. [{}] ({cluster}) {}{focus}{dup} | due={due}",
                                    idx + 1,
                                    t.priority.as_str().to_ascii_uppercase(),
                                    t.title
                                );
                            }
                        }
                    }
                }
                Err(e) => {
                    eprintln!("ERROR: {e}");
                    std::process::exit(1);
                }
            }
        }
        Commands::Clusters => {
            let clusters = db.list_clusters(false).unwrap_or_default();
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&clusters).unwrap());
            } else {
                for c in clusters {
                    println!("{} ({}) — {}", c.name, c.slug, c.description);
                }
            }
        }
        Commands::Jobs => {
            let jobs = db.list_jobs(false).unwrap_or_default();
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&jobs).unwrap());
            } else {
                for j in jobs {
                    println!(
                        "{} | slug={} | enabled={} | hosts={}",
                        j.name,
                        j.slug,
                        j.enabled,
                        j.allowed_hosts.join(",")
                    );
                }
            }
        }
        Commands::Run { job_id_or_slug } => {
            let jobs = db.list_jobs(false).unwrap_or_default();
            let Some(job) = jobs
                .iter()
                .find(|j| j.id == *job_id_or_slug || j.slug == *job_id_or_slug)
            else {
                eprintln!("ERROR: Job not found: {job_id_or_slug}");
                std::process::exit(1);
            };
            let local_vars = load_local_vars(data_dir.as_deref(), &role, &host);
            let cancel = Arc::new(AtomicBool::new(false));
            let is_json = cli.json;
            let record = run_zero_llm_job(
                job,
                &local_vars,
                RunTrigger::Cli,
                None,
                &host,
                cancel,
                move |stream, line| {
                    if !is_json {
                        eprintln!("[{stream}] {line}");
                    }
                },
            );
            let _ = db.insert_run(&record);
            maybe_export(&db, data_dir.as_ref());
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&record).unwrap());
            } else {
                println!("{} — {}", record.status.as_str(), record.summary_en);
            }
        }
        Commands::Sync => {
            let Some(dir) = data_dir.as_ref() else {
                eprintln!("ERROR: No Private Hub data_dir configured.");
                std::process::exit(1);
            };
            let report = GitSyncProvider.sync_now(&db, dir, &host);
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&report).unwrap());
            } else {
                println!("{:?}: {}", report.status, report.message_en);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use taskdock_core::local_api::LocalApiDiscovery;

    fn seed_db_with_todo() -> Database {
        let db = Database::open_in_memory().unwrap();
        db.upsert_cluster(&Cluster {
            id: "work".into(),
            slug: "work".into(),
            name: "Work".into(),
            description: String::new(),
            color: "#0ea5e9".into(),
            sort_order: 0,
            updated_at_utc: "2026-12-30T00:00:00Z".into(),
            updated_by_host: "cli-test".into(),
            deleted_at_utc: None,
        })
        .unwrap();
        db.upsert_todo(&TodoItem {
            id: "t-cli-1".into(),
            cluster_id: "work".into(),
            title: "Prepare v0.3 release checklist".into(),
            notes: String::new(),
            priority: Priority::High,
            status: TodoStatus::Open,
            due_date: Some("2027-01-05".into()),
            due_time_vn: None,
            focus_date: None,
            source_job_id: None,
            sort_order: 0,
            created_at_utc: "2026-12-30T00:00:00Z".into(),
            completed_at_utc: None,
            updated_at_utc: "2026-12-30T00:00:00Z".into(),
            updated_by_host: "cli-test".into(),
            deleted_at_utc: None,
        })
        .unwrap();
        db
    }

    #[test]
    fn cli_focus_unfocus_and_defer_preserve_undo_and_validate_dates() {
        let db = seed_db_with_todo();

        // Focus by title prefix with explicit date never alters due_date.
        let focused = exec_focus(&db, "Prepare v0.3", Some("2026-12-30"), "cli-test").unwrap();
        assert_eq!(focused.focus_date.as_deref(), Some("2026-12-30"));
        assert_eq!(focused.due_date.as_deref(), Some("2027-01-05"));

        // Focus with omitted date defaults to VN today.
        let focused_today = exec_focus(&db, "t-cli-1", None, "cli-test").unwrap();
        assert_eq!(
            focused_today.focus_date.as_deref(),
            Some(vn_today_str(Utc::now()).as_str())
        );

        // Unfocus clears focus_date.
        let unfocused = exec_unfocus(&db, "t-cli-1", "cli-test").unwrap();
        assert_eq!(unfocused.focus_date, None);

        // Defer updates due_date and records Undo cleanly.
        let deferred = exec_defer(&db, "Prepare v0.3", "2027-01-20", "cli-test").unwrap();
        assert_eq!(deferred.due_date.as_deref(), Some("2027-01-20"));
        let undone = db.apply_undo(None, "cli-test").unwrap();
        assert!(undone.is_some());
        assert_eq!(
            db.get_todo("t-cli-1").unwrap().unwrap().due_date.as_deref(),
            Some("2027-01-05")
        );

        // Invalid date rejected.
        assert!(exec_focus(&db, "t-cli-1", Some("not-a-date"), "cli-test").is_err());
        assert!(exec_defer(&db, "t-cli-1", "2027/01/20", "cli-test").is_err());
    }

    #[test]
    fn cli_api_info_masks_token_unless_show_token_and_image_base64_encodes() {
        let dir = std::env::temp_dir().join(format!("taskdock-cli-test-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let disc_path = dir.join("local-api.json");
        let full_token = format!("tdk_{}", "a1b2c3d4".repeat(8));
        let disc = LocalApiDiscovery {
            enabled: true,
            running: true,
            base_url: "http://127.0.0.1:47821/v1".into(),
            port: 47821,
            token: full_token.clone(),
            pid: 1234,
            version: "0.3.0".into(),
        };
        fs::write(&disc_path, serde_json::to_string_pretty(&disc).unwrap()).unwrap();

        let masked = format_api_info(&disc_path, false, true).unwrap();
        assert!(!masked.contains(&full_token), "token must be masked by default");
        assert!(masked.contains("tdk_a1b2••••c3d4"));

        let revealed = format_api_info(&disc_path, true, true).unwrap();
        assert!(revealed.contains(&full_token));

        // Image data URL encoding.
        let png_path = dir.join("sample.png");
        let png_bytes = [0x89u8, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 1, 2, 3];
        fs::write(&png_path, png_bytes).unwrap();
        let data_url = encode_image_file_data_url(&png_path).unwrap();
        assert!(data_url.starts_with("data:image/png;base64,"));

        // Verify clap parses all new subcommands cleanly.
        assert!(Cli::try_parse_from(["taskdock-cli", "focus", "abc", "--date", "2026-12-30"]).is_ok());
        assert!(Cli::try_parse_from(["taskdock-cli", "unfocus", "abc"]).is_ok());
        assert!(Cli::try_parse_from(["taskdock-cli", "defer", "abc", "2027-01-10"]).is_ok());
        assert!(Cli::try_parse_from(["taskdock-cli", "intake", "--text", "Fix report", "--hint", "urgent"]).is_ok());
        assert!(Cli::try_parse_from(["taskdock-cli", "api-info", "--show-token"]).is_ok());
        assert!(Cli::try_parse_from([
            "taskdock-cli",
            "mcp",
            "--cluster",
            "project-alpha",
            "--no-fallback-cli"
        ])
        .is_ok());

        let _ = fs::remove_dir_all(&dir);
    }
}
