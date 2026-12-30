use crate::models::{
    contains_forbidden_ai_secret_value, is_forbidden_ai_header_name, AiConfig, AiHealthReport,
    Cluster, IntakeInput, IntakeResult, Priority, ProposedTask, TodoItem, TodoStatus,
    DEFAULT_AI_MODEL,
};
use chrono::{Datelike, NaiveDate, Weekday};
use regex::{Captures, Regex};
use reqwest::blocking::{Client, RequestBuilder};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, AUTHORIZATION};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

pub const REDACTED_PLACEHOLDER: &str = "[REDACTED_SECRET]";
pub const MAX_TOTAL_IMAGE_BYTES: usize = 10 * 1024 * 1024;
const MAX_IMAGE_COUNT: usize = 6;
const MAX_OPEN_TODOS_IN_PROMPT: usize = 40;
const LAN_CONNECT_TIMEOUT_MS: u64 = 2_500;
const WAN_CONNECT_TIMEOUT_MS: u64 = 8_000;
const RETRY_BACKOFF_MS: &[u64] = &[2_000, 5_000];

const PUBLIC_CLOUD_AI_HOSTS: &[&str] = &[
    "api.openai.com",
    "api.anthropic.com",
    "generativelanguage.googleapis.com",
    "api.deepseek.com",
    "openrouter.ai",
    "api.groq.com",
    "api.mistral.ai",
    "api.together.xyz",
    "api.x.ai",
    "api.cohere.com",
    "api.cohere.ai",
    "api.perplexity.ai",
    "api.fireworks.ai",
    "api.cerebras.ai",
    "api.replicate.com",
    "inference.huggingface.co",
    "api-inference.huggingface.co",
];

static AI_INTAKE_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

/// Validates an OpenAI-compatible AI endpoint URL and enforces the public-cloud blocklist
/// when `private_ai_only` is `true`.
pub fn validate_ai_endpoint(url: &str, private_ai_only: bool) -> Result<(), String> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err("AI endpoint URL cannot be empty.".to_string());
    }
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("AI endpoint URL contains whitespace or control characters.".to_string());
    }

    let parsed = reqwest::Url::parse(trimmed)
        .map_err(|e| format!("Invalid AI endpoint URL '{trimmed}': {e}"))?;
    let scheme = parsed.scheme();
    if scheme != "http" && scheme != "https" {
        return Err(format!(
            "AI endpoint URL must use http:// or https:// (found '{scheme}://')."
        ));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(
            "AI endpoint URL rejected: embedded credentials (user:pass@) are forbidden."
                .to_string(),
        );
    }

    let host_raw = parsed
        .host_str()
        .ok_or_else(|| "AI endpoint URL is missing a hostname.".to_string())?;
    let host = host_raw.trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() {
        return Err("AI endpoint URL is missing a hostname.".to_string());
    }

    if private_ai_only && is_blocked_public_cloud_ai_host(&host) {
        return Err(format!(
            "Public cloud AI host '{host}' is blocked because private_ai_only is enabled."
        ));
    }

    Ok(())
}

fn is_blocked_public_cloud_ai_host(host: &str) -> bool {
    if PUBLIC_CLOUD_AI_HOSTS
        .iter()
        .any(|blocked| host == *blocked || host.ends_with(&format!(".{blocked}")))
    {
        return true;
    }
    if host == "openai.azure.com" || host.ends_with(".openai.azure.com") {
        return true;
    }
    if (host.starts_with("bedrock-runtime.") || host.starts_with("bedrock."))
        && host.ends_with(".amazonaws.com")
    {
        return true;
    }
    if host == "aiplatform.googleapis.com" || host.ends_with(".aiplatform.googleapis.com") {
        return true;
    }
    false
}

struct RedactionRules {
    pem_block: Regex,
    pem_header: Regex,
    db_uri: Regex,
    ado_conn: Regex,
    anthropic_key: Regex,
    openai_key: Regex,
    github_token: Regex,
    github_pat: Regex,
    google_key: Regex,
    aws_key: Regex,
    slack_token: Regex,
    bearer_token: Regex,
    kv_assignment: Regex,
}

fn redaction_rules() -> &'static RedactionRules {
    static RULES: OnceLock<RedactionRules> = OnceLock::new();
    RULES.get_or_init(|| {
        let pem_block_pat = format!(
            "(?s)-----BEGIN {}-----.*?-----END {}-----",
            r"[A-Z0-9 ]*PRIVATE KEY", r"[A-Z0-9 ]*PRIVATE KEY"
        );
        let pem_header_pat = format!("-----BEGIN {}-----", r"[A-Z0-9 ]*PRIVATE KEY");
        RedactionRules {
            pem_block: Regex::new(&pem_block_pat).expect("pem_block regex"),
            pem_header: Regex::new(&pem_header_pat).expect("pem_header regex"),
            db_uri: Regex::new(
                r"(?i)\b(?:postgres(?:ql)?|mysql|mariadb|mongodb(?:\+srv)?|mssql|sqlserver|redis|rediss|amqp|amqps)://[^\s'<>`]+",
            )
            .expect("db_uri regex"),
            ado_conn: Regex::new(
                r#"(?i)\b(?:Server|Data Source)\s*=[^;\r\n]+(?:;[^;\r\n]*)*;\s*(?:Password|Pwd)\s*=[^;\s\r\n"']+(?:;\s*[A-Za-z0-9 _.-]+\s*=[^;\s\r\n"']+)*"#,
            )
            .expect("ado_conn regex"),
            anthropic_key: Regex::new(r"\bsk-ant-[A-Za-z0-9_-]{20,}\b").expect("anthropic regex"),
            openai_key: Regex::new(r"\bsk-(?:proj-|live-|test-|svcacct-)?[A-Za-z0-9_-]{20,}\b")
                .expect("openai regex"),
            github_token: Regex::new(r"\b(?:ghp|gho|ghu|ghs|ghr)_[A-Za-z0-9]{20,}\b")
                .expect("github token regex"),
            github_pat: Regex::new(r"\bgithub_pat_[A-Za-z0-9_]{20,}\b").expect("github pat regex"),
            google_key: Regex::new(r"\bAIza[0-9A-Za-z_-]{30,}\b").expect("google key regex"),
            aws_key: Regex::new(r"\b(?:AKIA|ASIA)[0-9A-Z]{16}\b").expect("aws key regex"),
            slack_token: Regex::new(r"\bxox[baprs]-[0-9A-Za-z-]{12,}\b").expect("slack regex"),
            bearer_token: Regex::new(r"(?i)\b(Bearer\s+)([A-Za-z0-9._~+/=-]{16,})")
                .expect("bearer regex"),
            kv_assignment: Regex::new(
                r#"(?i)\b(password|passwd|pwd|secret|client_secret|api[_-]?key|access[_-]?token|refresh[_-]?token|auth[_-]?token|token)(["']?\s*[:=]\s*)(?:"([^"\r\n]+)"|'([^'\r\n]+)'|([^\s,;'"\)\]\}\r\n]+))"#,
            )
            .expect("kv_assignment regex"),
        }
    })
}

fn push_unique_kind(kinds: &mut Vec<String>, kind: &str) {
    if !kinds.iter().any(|k| k == kind) {
        kinds.push(kind.to_string());
    }
}

fn replace_whole(
    text: String,
    re: &Regex,
    kind: &str,
    total: &mut usize,
    kinds: &mut Vec<String>,
) -> String {
    let mut matched = 0usize;
    let out = re
        .replace_all(&text, |_caps: &Captures| {
            matched += 1;
            REDACTED_PLACEHOLDER
        })
        .into_owned();
    if matched > 0 {
        *total += matched;
        push_unique_kind(kinds, kind);
    }
    out
}

/// Redacts private keys, cloud/API tokens, inline secret assignments, and database connection
/// strings before sending user text to an AI endpoint.
/// Returns `(redacted_text, redacted_count, redacted_kinds)`.
pub fn redact_secrets_for_ai(input: &str) -> (String, usize, Vec<String>) {
    let rules = redaction_rules();
    let mut total = 0usize;
    let mut kinds = Vec::new();
    let mut text = input.to_string();

    text = replace_whole(text, &rules.pem_block, "PEM_PRIVATE_KEY", &mut total, &mut kinds);
    text = replace_whole(text, &rules.pem_header, "PEM_PRIVATE_KEY", &mut total, &mut kinds);
    text = replace_whole(text, &rules.db_uri, "DB_CONNECTION_STRING", &mut total, &mut kinds);
    text = replace_whole(text, &rules.ado_conn, "DB_CONNECTION_STRING", &mut total, &mut kinds);
    text = replace_whole(text, &rules.anthropic_key, "ANTHROPIC_KEY", &mut total, &mut kinds);
    text = replace_whole(text, &rules.openai_key, "OPENAI_KEY", &mut total, &mut kinds);
    text = replace_whole(text, &rules.github_token, "GITHUB_TOKEN", &mut total, &mut kinds);
    text = replace_whole(text, &rules.github_pat, "GITHUB_PAT", &mut total, &mut kinds);
    text = replace_whole(text, &rules.google_key, "GOOGLE_API_KEY", &mut total, &mut kinds);
    text = replace_whole(text, &rules.aws_key, "AWS_ACCESS_KEY", &mut total, &mut kinds);
    text = replace_whole(text, &rules.slack_token, "SLACK_TOKEN", &mut total, &mut kinds);

    // Bearer tokens (keep "Bearer " prefix, replace token value).
    {
        let mut matched = 0usize;
        text = rules
            .bearer_token
            .replace_all(&text, |caps: &Captures| {
                let prefix = caps.get(1).map(|m| m.as_str()).unwrap_or("Bearer ");
                let val = caps.get(2).map(|m| m.as_str()).unwrap_or("");
                if val.contains("REDACTED") {
                    caps.get(0).map(|m| m.as_str()).unwrap_or("").to_string()
                } else {
                    matched += 1;
                    format!("{prefix}{REDACTED_PLACEHOLDER}")
                }
            })
            .into_owned();
        if matched > 0 {
            total += matched;
            push_unique_kind(&mut kinds, "BEARER_TOKEN");
        }
    }

    // Inline key=value / key: value credential assignments.
    {
        let mut matched = 0usize;
        text = rules
            .kv_assignment
            .replace_all(&text, |caps: &Captures| {
                let full = caps.get(0).map(|m| m.as_str()).unwrap_or("");
                let key = caps.get(1).map(|m| m.as_str()).unwrap_or("");
                let sep = caps.get(2).map(|m| m.as_str()).unwrap_or("=");
                let val = caps
                    .get(3)
                    .or_else(|| caps.get(4))
                    .or_else(|| caps.get(5))
                    .map(|m| m.as_str())
                    .unwrap_or("");
                if val.is_empty() || val.contains("REDACTED") {
                    full.to_string()
                } else {
                    matched += 1;
                    if caps.get(3).is_some() {
                        format!(r#"{key}{sep}"{REDACTED_PLACEHOLDER}""#)
                    } else if caps.get(4).is_some() {
                        format!("{key}{sep}'{REDACTED_PLACEHOLDER}'")
                    } else {
                        format!("{key}{sep}{REDACTED_PLACEHOLDER}")
                    }
                }
            })
            .into_owned();
        if matched > 0 {
            total += matched;
            push_unique_kind(&mut kinds, "CREDENTIAL_ASSIGNMENT");
        }
    }

    (text, total, kinds)
}

fn normalize_base_url(raw: &str) -> String {
    raw.trim().trim_end_matches('/').to_string()
}

fn root_url_for_ready(base_url: &str) -> String {
    let trimmed = normalize_base_url(base_url);
    if trimmed.len() >= 3 && trimmed[trimmed.len() - 3..].eq_ignore_ascii_case("/v1") {
        trimmed[..trimmed.len() - 3].trim_end_matches('/').to_string()
    } else {
        trimmed
    }
}

fn endpoint_candidates(cfg: &AiConfig) -> Result<Vec<(&'static str, String)>, String> {
    let mut out = Vec::new();
    if let Some(lan) = cfg
        .lan_base_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        validate_ai_endpoint(lan, cfg.private_ai_only)?;
        out.push(("lan", normalize_base_url(lan)));
    }
    if let Some(wan) = cfg
        .wan_base_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        validate_ai_endpoint(wan, cfg.private_ai_only)?;
        out.push(("wan", normalize_base_url(wan)));
    }
    if out.is_empty() {
        return Err(
            "No AI endpoint configured. Set a LAN or WAN OpenAI-compatible URL in Settings."
                .to_string(),
        );
    }
    Ok(out)
}

fn build_http_client(
    endpoint_kind: &str,
    connect_timeout: Duration,
    request_timeout: Duration,
) -> Result<Client, String> {
    let mut builder = Client::builder()
        .connect_timeout(connect_timeout)
        .timeout(request_timeout);
    if endpoint_kind == "lan" {
        builder = builder.no_proxy();
    }
    builder
        .build()
        .map_err(|e| format!("Failed to initialize HTTP client: {e}"))
}

fn apply_custom_headers(mut req: RequestBuilder, cfg: &AiConfig) -> RequestBuilder {
    for (k, v) in &cfg.custom_headers {
        let kt = k.trim();
        let vt = v.trim();
        if kt.is_empty()
            || is_forbidden_ai_header_name(kt)
            || contains_forbidden_ai_secret_value(vt)
        {
            continue;
        }
        if let (Ok(name), Ok(val)) = (
            HeaderName::from_bytes(kt.as_bytes()),
            HeaderValue::from_str(vt),
        ) {
            req = req.header(name, val);
        }
    }
    req
}

fn apply_bearer_auth(req: RequestBuilder, api_key: Option<&str>) -> Result<RequestBuilder, String> {
    let Some(key) = api_key.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(req);
    };
    let val = HeaderValue::from_str(&format!("Bearer {key}"))
        .map_err(|_| "API key contains invalid HTTP header characters.".to_string())?;
    Ok(req.header(AUTHORIZATION, val))
}

fn extract_request_id(headers: &HeaderMap) -> Option<String> {
    headers
        .get("x-request-id")
        .or_else(|| headers.get("request-id"))
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
}

fn parse_available_models(body: &str) -> Vec<String> {
    let Ok(val) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let arr = val
        .get("data")
        .and_then(Value::as_array)
        .or_else(|| val.as_array());
    let Some(items) = arr else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            item.get("id")
                .and_then(Value::as_str)
                .or_else(|| item.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string)
        })
        .collect()
}

/// Checks AI endpoint health using LAN-first -> WAN-fallback:
/// calls `GET <root>/ready` (no key) and `GET <base>/models` (with Bearer key + custom headers).
pub fn check_ai_health(cfg: &AiConfig, api_key: Option<&str>) -> AiHealthReport {
    let candidates = match endpoint_candidates(cfg) {
        Ok(c) => c,
        Err(err) => {
            return AiHealthReport {
                ok: false,
                endpoint_kind: "none".to_string(),
                active_url: None,
                model_found: false,
                available_models: Vec::new(),
                latency_ms: 0,
                request_id: None,
                message_vi: format!("Cấu hình AI chưa hợp lệ: {err}"),
                message_en: format!("Invalid AI configuration: {err}"),
            };
        }
    };

    let target_model = {
        let m = cfg.model.trim();
        if m.is_empty() {
            DEFAULT_AI_MODEL
        } else {
            m
        }
    };

    let mut last_err_vi = String::new();
    let mut last_err_en = String::new();
    let mut last_req_id: Option<String> = None;
    let mut last_latency_ms = 0u64;

    for (idx, (kind, base_url)) in candidates.iter().enumerate() {
        let has_fallback = idx + 1 < candidates.len();
        let connect_timeout = if *kind == "lan" {
            Duration::from_millis(LAN_CONNECT_TIMEOUT_MS)
        } else {
            Duration::from_millis(WAN_CONNECT_TIMEOUT_MS)
        };
        let req_timeout = if *kind == "lan" {
            Duration::from_secs(6)
        } else {
            Duration::from_secs(15)
        };
        let client = match build_http_client(kind, connect_timeout, req_timeout) {
            Ok(c) => c,
            Err(e) => {
                last_err_vi = format!("Không khởi tạo được HTTP client: {e}");
                last_err_en = e;
                continue;
            }
        };

        let started = Instant::now();
        let kind_upper = kind.to_ascii_uppercase();

        // Step 1: GET <root>/ready without API key.
        let ready_url = format!("{}/ready", root_url_for_ready(base_url));
        let ready_req = apply_custom_headers(client.get(&ready_url), cfg);
        let ready_req_id = match ready_req.send() {
            Ok(resp) => {
                let req_id = extract_request_id(resp.headers());
                let status = resp.status();
                if status.is_server_error() {
                    last_req_id = req_id.clone();
                    last_latency_ms = started.elapsed().as_millis() as u64;
                    let rid_tag = req_id
                        .as_deref()
                        .map(|r| format!(" (Request-ID: {r})"))
                        .unwrap_or_default();
                    last_err_vi = format!(
                        "Cổng {kind_upper} chưa sẵn sàng (/ready HTTP {}){rid_tag}.",
                        status.as_u16()
                    );
                    last_err_en = format!(
                        "{kind_upper} endpoint is not ready (/ready HTTP {}){rid_tag}.",
                        status.as_u16()
                    );
                    if has_fallback {
                        continue;
                    }
                    return AiHealthReport {
                        ok: false,
                        endpoint_kind: (*kind).to_string(),
                        active_url: Some(base_url.clone()),
                        model_found: false,
                        available_models: Vec::new(),
                        latency_ms: last_latency_ms,
                        request_id: last_req_id,
                        message_vi: last_err_vi,
                        message_en: last_err_en,
                    };
                }
                req_id
            }
            Err(e) => {
                last_latency_ms = started.elapsed().as_millis() as u64;
                last_err_vi = format!("Không kết nối được {kind_upper} ({base_url}): {e}");
                last_err_en = format!("Failed to reach {kind_upper} ({base_url}): {e}");
                if has_fallback {
                    continue;
                }
                break;
            }
        };

        // Step 2: GET <base>/models with Bearer key + custom headers.
        let models_url = format!("{base_url}/models");
        let models_req = apply_custom_headers(client.get(&models_url), cfg);
        let models_req = match apply_bearer_auth(models_req, api_key) {
            Ok(r) => r,
            Err(e) => {
                return AiHealthReport {
                    ok: false,
                    endpoint_kind: (*kind).to_string(),
                    active_url: Some(base_url.clone()),
                    model_found: false,
                    available_models: Vec::new(),
                    latency_ms: started.elapsed().as_millis() as u64,
                    request_id: ready_req_id,
                    message_vi: format!("API Key không hợp lệ: {e}"),
                    message_en: format!("Invalid API key: {e}"),
                };
            }
        };

        match models_req.send() {
            Ok(resp) => {
                let latency_ms = started.elapsed().as_millis() as u64;
                let status = resp.status();
                let req_id = extract_request_id(resp.headers()).or(ready_req_id);
                let body = resp.text().unwrap_or_default();
                let rid_tag = req_id
                    .as_deref()
                    .map(|r| format!(" (Request-ID: {r})"))
                    .unwrap_or_default();

                if status.as_u16() == 401 || status.as_u16() == 403 {
                    return AiHealthReport {
                        ok: false,
                        endpoint_kind: (*kind).to_string(),
                        active_url: Some(base_url.clone()),
                        model_found: false,
                        available_models: Vec::new(),
                        latency_ms,
                        request_id: req_id,
                        message_vi: format!(
                            "Kết nối được {kind_upper} nhưng API Key bị từ chối (HTTP {}){rid_tag}.",
                            status.as_u16()
                        ),
                        message_en: format!(
                            "Reached {kind_upper}, but API key was rejected (HTTP {}){rid_tag}.",
                            status.as_u16()
                        ),
                    };
                }

                if status.is_server_error() && has_fallback {
                    last_req_id = req_id;
                    last_latency_ms = latency_ms;
                    last_err_vi = format!(
                        "{kind_upper} trả về lỗi máy chủ HTTP {}{rid_tag}.",
                        status.as_u16()
                    );
                    last_err_en = format!(
                        "{kind_upper} returned server error HTTP {}{rid_tag}.",
                        status.as_u16()
                    );
                    continue;
                }

                if !status.is_success() {
                    return AiHealthReport {
                        ok: false,
                        endpoint_kind: (*kind).to_string(),
                        active_url: Some(base_url.clone()),
                        model_found: false,
                        available_models: Vec::new(),
                        latency_ms,
                        request_id: req_id,
                        message_vi: format!(
                            "Cổng {kind_upper} trả về lỗi HTTP {}{rid_tag}.",
                            status.as_u16()
                        ),
                        message_en: format!(
                            "{kind_upper} endpoint returned HTTP {}{rid_tag}.",
                            status.as_u16()
                        ),
                    };
                }

                let available_models = parse_available_models(&body);
                let model_found = available_models
                    .iter()
                    .any(|m| m.eq_ignore_ascii_case(target_model));

                let (message_vi, message_en) = if model_found {
                    (
                        format!(
                            "Kết nối {kind_upper} thành công ({latency_ms}ms) · Model {target_model} sẵn sàng."
                        ),
                        format!(
                            "Connected via {kind_upper} ({latency_ms}ms) · Model {target_model} is ready."
                        ),
                    )
                } else if available_models.is_empty() {
                    (
                        format!(
                            "Kết nối {kind_upper} thành công ({latency_ms}ms) · Server không liệt kê danh sách model."
                        ),
                        format!(
                            "Connected via {kind_upper} ({latency_ms}ms) · Server returned an empty model list."
                        ),
                    )
                } else {
                    let preview = available_models
                        .iter()
                        .take(4)
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(", ");
                    (
                        format!(
                            "Kết nối {kind_upper} thành công ({latency_ms}ms), nhưng không thấy model '{target_model}' (hiện có: {preview})."
                        ),
                        format!(
                            "Connected via {kind_upper} ({latency_ms}ms), but model '{target_model}' was not found (available: {preview})."
                        ),
                    )
                };

                return AiHealthReport {
                    ok: true,
                    endpoint_kind: (*kind).to_string(),
                    active_url: Some(base_url.clone()),
                    model_found,
                    available_models,
                    latency_ms,
                    request_id: req_id,
                    message_vi,
                    message_en,
                };
            }
            Err(e) => {
                last_latency_ms = started.elapsed().as_millis() as u64;
                last_req_id = ready_req_id;
                last_err_vi = format!("Không gọi được {kind_upper}/models: {e}");
                last_err_en = format!("Failed calling {kind_upper}/models: {e}");
                if has_fallback {
                    continue;
                }
            }
        }
    }

    AiHealthReport {
        ok: false,
        endpoint_kind: "none".to_string(),
        active_url: None,
        model_found: false,
        available_models: Vec::new(),
        latency_ms: last_latency_ms,
        request_id: last_req_id,
        message_vi: if last_err_vi.is_empty() {
            "Không thể kết nối tới cổng AI nội bộ.".to_string()
        } else {
            last_err_vi
        },
        message_en: if last_err_en.is_empty() {
            "Unable to connect to the configured AI endpoint.".to_string()
        } else {
            last_err_en
        },
    }
}

fn validate_intake_images(images: &[String]) -> Result<Vec<String>, String> {
    if images.len() > MAX_IMAGE_COUNT {
        return Err(format!(
            "Too many images attached (maximum {MAX_IMAGE_COUNT} images per request)."
        ));
    }

    let mut clean = Vec::with_capacity(images.len());
    let mut total_decoded_bytes = 0usize;
    let mut total_raw_bytes = 0usize;

    for (idx, raw) in images.iter().enumerate() {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        let valid_prefix = lower.starts_with("data:image/jpeg;base64,")
            || lower.starts_with("data:image/jpg;base64,")
            || lower.starts_with("data:image/png;base64,")
            || lower.starts_with("data:image/webp;base64,")
            || lower.starts_with("data:image/gif;base64,");
        if !valid_prefix {
            return Err(format!(
                "Image #{} rejected: only inline base64 data:image/* attachments are permitted.",
                idx + 1
            ));
        }
        let b64_part = trimmed.split_once(',').map(|(_, rhs)| rhs).unwrap_or("");
        if b64_part.is_empty() {
            return Err(format!("Image #{} has empty base64 payload.", idx + 1));
        }
        let estimated_bytes = (b64_part.len() * 3) / 4;
        total_decoded_bytes = total_decoded_bytes.saturating_add(estimated_bytes);
        total_raw_bytes = total_raw_bytes.saturating_add(trimmed.len());
        if total_decoded_bytes > MAX_TOTAL_IMAGE_BYTES || total_raw_bytes > MAX_TOTAL_IMAGE_BYTES * 2
        {
            return Err(format!(
                "Total attached image payload exceeds the {} MB safety limit.",
                MAX_TOTAL_IMAGE_BYTES / (1024 * 1024)
            ));
        }
        clean.push(trimmed.to_string());
    }

    Ok(clean)
}

fn weekday_hint(today_vn: &str) -> String {
    let Ok(d) = NaiveDate::parse_from_str(today_vn.trim(), "%Y-%m-%d") else {
        return today_vn.trim().to_string();
    };
    let (en, vi) = match d.weekday() {
        Weekday::Mon => ("Monday", "Thứ 2"),
        Weekday::Tue => ("Tuesday", "Thứ 3"),
        Weekday::Wed => ("Wednesday", "Thứ 4"),
        Weekday::Thu => ("Thursday", "Thứ 5"),
        Weekday::Fri => ("Friday", "Thứ 6"),
        Weekday::Sat => ("Saturday", "Thứ 7"),
        Weekday::Sun => ("Sunday", "Chủ nhật"),
    };
    format!("{} ({en} / {vi})", d.format("%Y-%m-%d"))
}

fn select_top_open_todos<'a>(open_todos: &'a [TodoItem], today_vn: &str) -> Vec<&'a TodoItem> {
    let mut items: Vec<&TodoItem> = open_todos
        .iter()
        .filter(|t| t.deleted_at_utc.is_none() && t.status == TodoStatus::Open)
        .collect();

    items.sort_by(|a, b| {
        let a_urgent = a
            .due_date
            .as_deref()
            .is_some_and(|d| d <= today_vn)
            || a.focus_date.as_deref() == Some(today_vn);
        let b_urgent = b
            .due_date
            .as_deref()
            .is_some_and(|d| d <= today_vn)
            || b.focus_date.as_deref() == Some(today_vn);
        b_urgent
            .cmp(&a_urgent)
            .then_with(|| a.priority.rank().cmp(&b.priority.rank()))
            .then_with(|| match (&a.due_date, &b.due_date) {
                (Some(da), Some(db)) => da.cmp(db),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => std::cmp::Ordering::Equal,
            })
            .then_with(|| b.updated_at_utc.cmp(&a.updated_at_utc))
    });

    items.truncate(MAX_OPEN_TODOS_IN_PROMPT);
    items
}

fn build_intake_prompts(
    clean_text: &str,
    clean_hint: Option<&str>,
    clusters: &[Cluster],
    top_todos: &[&TodoItem],
    today_vn: &str,
) -> (String, String) {
    let system_prompt = concat!(
        "You are TaskDock's local task extraction assistant. ",
        "Extract concrete, actionable tasks from the user's message, notes, email, or attached screenshots. ",
        "Respond with a single strict JSON object matching this schema and NO extra commentary:\n",
        "{\n",
        "  \"tasks\": [\n",
        "    {\n",
        "      \"title\": \"concise actionable title in the same language as the input\",\n",
        "      \"cluster_id\": \"exact id from the Clusters list, or empty string if suggesting a new cluster\",\n",
        "      \"suggested_new_cluster\": \"short new cluster name if none fits, otherwise null\",\n",
        "      \"priority\": \"high\" | \"normal\" | \"low\",\n",
        "      \"due_date\": \"YYYY-MM-DD or null\",\n",
        "      \"focus_today\": true | false,\n",
        "      \"notes\": \"short context/details without repeating title\",\n",
        "      \"duplicate_of_todo_id\": \"exact id from Open Todos if duplicate or near-duplicate, else null\",\n",
        "      \"duplicate_reason\": \"short reason why duplicate, else null\",\n",
        "      \"confidence\": \"high\" | \"medium\" | \"low\"\n",
        "    }\n",
        "  ]\n",
        "}\n",
        "Rules:\n",
        "1. Anchor ALL relative dates (today/hôm nay, tomorrow/ngày mai, Friday/thứ 6, next week/tuần sau) strictly to Today (Asia/Ho_Chi_Minh).\n",
        "2. Match cluster_id strictly to an id from Clusters; only set suggested_new_cluster if no existing cluster fits.\n",
        "3. Check Open Todos carefully; if an extracted task duplicates an existing open todo, set duplicate_of_todo_id and duplicate_reason.\n",
        "4. Never invent tasks not grounded in the input. If no actionable task exists, return {\"tasks\": []}."
    )
    .to_string();

    let active_clusters: Vec<Value> = clusters
        .iter()
        .filter(|c| c.deleted_at_utc.is_none())
        .map(|c| {
            json!({
                "id": c.id,
                "name": c.name,
                "slug": c.slug
            })
        })
        .collect();

    let todo_index: Vec<Value> = top_todos
        .iter()
        .map(|t| {
            json!({
                "id": t.id,
                "title": t.title,
                "due_date": t.due_date,
                "cluster_id": t.cluster_id
            })
        })
        .collect();

    let mut user_prompt = format!(
        "Today (Asia/Ho_Chi_Minh): {}\nClusters: {}\nOpen Todos (duplicate check): {}\n",
        weekday_hint(today_vn),
        serde_json::to_string(&active_clusters).unwrap_or_else(|_| "[]".to_string()),
        serde_json::to_string(&todo_index).unwrap_or_else(|_| "[]".to_string()),
    );
    if let Some(hint) = clean_hint.map(str::trim).filter(|s| !s.is_empty()) {
        user_prompt.push_str(&format!("User Hint: {hint}\n"));
    }
    if !clean_text.trim().is_empty() {
        user_prompt.push_str("Input Content:\n");
        user_prompt.push_str(clean_text.trim());
    } else {
        user_prompt.push_str("Input Content: Extract all actionable tasks visible in the attached screenshot(s).");
    }

    (system_prompt, user_prompt)
}

fn is_retriable_status(code: u16) -> bool {
    matches!(code, 429 | 502 | 503 | 504)
}

fn is_fail_fast_status(code: u16) -> bool {
    matches!(code, 400 | 401 | 403 | 413 | 422) || (400..500).contains(&code)
}

fn summarize_error_body(body: &str) -> String {
    if let Ok(val) = serde_json::from_str::<Value>(body) {
        if let Some(msg) = val
            .get("error")
            .and_then(|e| e.get("message").or(Some(e)))
            .and_then(Value::as_str)
        {
            return truncate_chars(msg.trim(), 220);
        }
        if let Some(msg) = val.get("detail").and_then(Value::as_str) {
            return truncate_chars(msg.trim(), 220);
        }
    }
    let clean = body.split_whitespace().collect::<Vec<_>>().join(" ");
    truncate_chars(&clean, 220)
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for (idx, ch) in s.chars().enumerate() {
        if idx >= max_chars {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}

fn extract_assistant_content(response_body: &str) -> Result<String, String> {
    let val: Value = serde_json::from_str(response_body)
        .map_err(|e| format!("AI response is not valid JSON: {e}"))?;
    let Some(msg) = val
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
        .and_then(|choice| choice.get("message"))
    else {
        return Err("AI response is missing choices[0].message.".to_string());
    };

    let Some(content) = msg.get("content") else {
        return Err("AI response is missing choices[0].message.content.".to_string());
    };

    if let Some(s) = content.as_str() {
        return Ok(s.to_string());
    }
    if let Some(parts) = content.as_array() {
        let joined: String = parts
            .iter()
            .filter_map(|p| p.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n");
        if !joined.trim().is_empty() {
            return Ok(joined);
        }
    }
    Err("AI response returned empty message content.".to_string())
}

fn strip_think_and_fences(raw: &str) -> String {
    let mut text = raw.trim().to_string();

    // Strip any leaked <think>...</think> blocks defensively.
    while let Some(start) = text.find("<think>") {
        if let Some(end_rel) = text[start..].find("</think>") {
            let end = start + end_rel + "</think>".len();
            text.replace_range(start..end, "");
        } else {
            text.truncate(start);
            break;
        }
    }

    let trimmed = text.trim();
    if let Some(after_open) = trimmed.strip_prefix("```") {
        let after_lang = match after_open.find('\n') {
            Some(pos) => &after_open[pos + 1..],
            None => after_open,
        };
        if let Some(close_pos) = after_lang.rfind("```") {
            return after_lang[..close_pos].trim().to_string();
        }
        return after_lang.trim().to_string();
    }

    trimmed.to_string()
}

fn parse_json_defensively(raw: &str) -> Result<Value, String> {
    let cleaned = strip_think_and_fences(raw);
    if let Ok(val) = serde_json::from_str::<Value>(&cleaned) {
        return Ok(val);
    }

    // Try extracting the outermost JSON object `{ ... }`.
    if let (Some(start), Some(end)) = (cleaned.find('{'), cleaned.rfind('}')) {
        if start < end {
            if let Ok(val) = serde_json::from_str::<Value>(&cleaned[start..=end]) {
                return Ok(val);
            }
        }
    }

    // Try extracting a bare JSON array `[ ... ]`.
    if let (Some(start), Some(end)) = (cleaned.find('['), cleaned.rfind(']')) {
        if start < end {
            if let Ok(val) = serde_json::from_str::<Value>(&cleaned[start..=end]) {
                return Ok(val);
            }
        }
    }

    Err("AI returned output that could not be parsed as valid JSON.".to_string())
}

#[derive(Debug, Deserialize)]
struct RawProposedTask {
    #[serde(default)]
    title: String,
    #[serde(default, alias = "clusterId")]
    cluster_id: Option<String>,
    #[serde(default, alias = "suggestedNewCluster")]
    suggested_new_cluster: Option<String>,
    #[serde(default)]
    priority: Option<String>,
    #[serde(default, alias = "dueDate")]
    due_date: Option<String>,
    #[serde(default, alias = "focusToday")]
    focus_today: Option<bool>,
    #[serde(default)]
    notes: Option<String>,
    #[serde(default, alias = "duplicateOfTodoId")]
    duplicate_of_todo_id: Option<String>,
    #[serde(default, alias = "duplicateReason")]
    duplicate_reason: Option<String>,
    #[serde(default)]
    confidence: Option<String>,
}

fn find_cluster_match<'a>(clusters: &'a [Cluster], query: &str) -> Option<&'a Cluster> {
    let q = query.trim();
    if q.is_empty() {
        return None;
    }
    clusters
        .iter()
        .find(|c| c.deleted_at_utc.is_none() && c.id == q)
        .or_else(|| {
            clusters
                .iter()
                .find(|c| c.deleted_at_utc.is_none() && c.slug.eq_ignore_ascii_case(q))
        })
        .or_else(|| {
            clusters
                .iter()
                .find(|c| c.deleted_at_utc.is_none() && c.name.eq_ignore_ascii_case(q))
        })
}

fn normalize_due_date(raw: Option<&str>) -> Option<String> {
    let s = raw?.trim();
    if s.len() != 10 {
        return None;
    }
    NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .ok()
        .map(|d| d.format("%Y-%m-%d").to_string())
}

fn normalize_confidence(raw: Option<&str>) -> String {
    match raw.unwrap_or("medium").trim().to_ascii_lowercase().as_str() {
        "high" => "high".to_string(),
        "low" => "low".to_string(),
        _ => "medium".to_string(),
    }
}

fn normalize_title_key(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn parse_and_normalize_tasks(
    assistant_content: &str,
    clusters: &[Cluster],
    open_todos: &[TodoItem],
) -> Result<Vec<ProposedTask>, String> {
    let parsed = parse_json_defensively(assistant_content)?;
    let raw_items_val = if let Some(arr) = parsed.get("tasks").and_then(Value::as_array) {
        arr.clone()
    } else if let Some(arr) = parsed.get("items").and_then(Value::as_array) {
        arr.clone()
    } else if let Some(arr) = parsed.as_array() {
        arr.clone()
    } else {
        return Err("AI JSON payload is missing a 'tasks' array.".to_string());
    };

    let active_open_todos: Vec<&TodoItem> = open_todos
        .iter()
        .filter(|t| t.deleted_at_utc.is_none() && t.status == TodoStatus::Open)
        .collect();
    let fallback_cluster_id = clusters
        .iter()
        .find(|c| c.deleted_at_utc.is_none())
        .map(|c| c.id.clone())
        .unwrap_or_default();

    let mut tasks = Vec::new();
    let mut seen_titles = HashSet::new();

    for item_val in raw_items_val {
        let Ok(raw) = serde_json::from_value::<RawProposedTask>(item_val) else {
            continue;
        };
        let title = truncate_chars(raw.title.trim(), 240);
        if title.is_empty() {
            continue;
        }
        let title_key = normalize_title_key(&title);
        if !seen_titles.insert(title_key.clone()) {
            continue;
        }

        let suggested_raw = raw
            .suggested_new_cluster
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());

        let (cluster_id, suggested_new_cluster) =
            if let Some(matched) = raw
                .cluster_id
                .as_deref()
                .and_then(|cid| find_cluster_match(clusters, cid))
            {
                (matched.id.clone(), None)
            } else if let Some(sug) = suggested_raw {
                if let Some(matched) = find_cluster_match(clusters, sug) {
                    (matched.id.clone(), None)
                } else {
                    (String::new(), Some(truncate_chars(sug, 60)))
                }
            } else {
                (fallback_cluster_id.clone(), None)
            };

        let priority = raw
            .priority
            .as_deref()
            .map(Priority::from_str_lossy)
            .unwrap_or(Priority::Normal);
        let due_date = normalize_due_date(raw.due_date.as_deref());
        let focus_today = raw.focus_today.unwrap_or(false);
        let notes = raw
            .notes
            .as_deref()
            .map(str::trim)
            .unwrap_or("")
            .to_string();

        // Resolve duplicate_of_todo_id against actual open_todos (never allow phantom IDs).
        let model_dup_match = raw
            .duplicate_of_todo_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .and_then(|dup_id| {
                active_open_todos
                    .iter()
                    .copied()
                    .find(|t| t.id == dup_id)
                    .or_else(|| {
                        let key = normalize_title_key(dup_id);
                        active_open_todos
                            .iter()
                            .copied()
                            .find(|t| normalize_title_key(&t.title) == key)
                    })
            });

        let exact_title_dup = if model_dup_match.is_none() {
            active_open_todos
                .iter()
                .copied()
                .find(|t| normalize_title_key(&t.title) == title_key)
        } else {
            None
        };

        let (duplicate_of_todo_id, duplicate_of_title, duplicate_reason) =
            if let Some(existing) = model_dup_match {
                let reason = raw
                    .duplicate_reason
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToString::to_string)
                    .unwrap_or_else(|| "Matches existing open task".to_string());
                (
                    Some(existing.id.clone()),
                    Some(existing.title.clone()),
                    Some(reason),
                )
            } else if let Some(existing) = exact_title_dup {
                (
                    Some(existing.id.clone()),
                    Some(existing.title.clone()),
                    Some("Exact title match with existing open task".to_string()),
                )
            } else {
                (None, None, None)
            };

        let confidence = normalize_confidence(raw.confidence.as_deref());

        tasks.push(ProposedTask {
            title,
            cluster_id,
            suggested_new_cluster,
            priority,
            due_date,
            focus_today,
            notes,
            duplicate_of_todo_id,
            duplicate_of_title,
            duplicate_reason,
            confidence,
        });
    }

    Ok(tasks)
}

/// Extracts structured task proposals from free text and/or inline base64 screenshots using the
/// configured OpenAI-compatible AI endpoint (LAN-first -> WAN-fallback).
pub fn extract_tasks_with_ai(
    cfg: &AiConfig,
    api_key: &str,
    input: &IntakeInput,
    clusters: &[Cluster],
    open_todos: &[TodoItem],
    today_vn: &str,
) -> Result<IntakeResult, String> {
    extract_tasks_with_ai_with_backoff(
        cfg,
        api_key,
        input,
        clusters,
        open_todos,
        today_vn,
        RETRY_BACKOFF_MS,
    )
}

fn extract_tasks_with_ai_with_backoff(
    cfg: &AiConfig,
    api_key: &str,
    input: &IntakeInput,
    clusters: &[Cluster],
    open_todos: &[TodoItem],
    today_vn: &str,
    backoff_ms: &[u64],
) -> Result<IntakeResult, String> {
    let trimmed_key = api_key.trim();
    if trimmed_key.is_empty() {
        return Err(
            "AI API key is not configured. Save your personal API key in Settings first."
                .to_string(),
        );
    }

    let clean_images = validate_intake_images(&input.images)?;
    if input.text.trim().is_empty() && clean_images.is_empty() {
        return Err("Provide text or attach at least one screenshot to extract tasks.".to_string());
    }

    let candidates = endpoint_candidates(cfg)?;

    // Enforce single-flight concurrency lock to protect local GPU/4B inference queues.
    let _single_flight = AI_INTAKE_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|e| e.into_inner());

    let started = Instant::now();

    let (clean_text, text_redacted_count, mut redacted_kinds) = redact_secrets_for_ai(&input.text);
    let (clean_hint, hint_redacted_count) = match input.hint.as_deref() {
        Some(h) if !h.trim().is_empty() => {
            let (rh, cnt, hkinds) = redact_secrets_for_ai(h);
            for k in hkinds {
                push_unique_kind(&mut redacted_kinds, &k);
            }
            (Some(rh), cnt)
        }
        _ => (None, 0),
    };
    let redacted_count = text_redacted_count + hint_redacted_count;

    let top_todos = select_top_open_todos(open_todos, today_vn);
    let (system_prompt, user_prompt) = build_intake_prompts(
        &clean_text,
        clean_hint.as_deref(),
        clusters,
        &top_todos,
        today_vn,
    );

    let model = {
        let m = cfg.model.trim();
        if m.is_empty() {
            DEFAULT_AI_MODEL.to_string()
        } else {
            m.to_string()
        }
    };

    let user_content: Value = if clean_images.is_empty() {
        Value::String(user_prompt)
    } else {
        let mut parts = vec![json!({ "type": "text", "text": user_prompt })];
        for img in &clean_images {
            parts.push(json!({
                "type": "image_url",
                "image_url": { "url": img }
            }));
        }
        Value::Array(parts)
    };

    let payload = json!({
        "model": model,
        "temperature": 0.0,
        "max_tokens": 1600,
        "response_format": { "type": "json_object" },
        "chat_template_kwargs": { "enable_thinking": false },
        "messages": [
            { "role": "system", "content": system_prompt },
            { "role": "user", "content": user_content }
        ]
    });

    let req_timeout = Duration::from_secs(cfg.effective_timeout_secs());
    let mut last_error = String::new();

    for (idx, (kind, base_url)) in candidates.iter().enumerate() {
        let has_fallback = idx + 1 < candidates.len();
        let connect_timeout = if *kind == "lan" {
            Duration::from_millis(LAN_CONNECT_TIMEOUT_MS)
        } else {
            Duration::from_millis(WAN_CONNECT_TIMEOUT_MS)
        };
        let client = build_http_client(kind, connect_timeout, req_timeout)?;
        let completions_url = format!("{base_url}/chat/completions");

        let max_attempts = backoff_ms.len() + 1;
        for attempt in 0..max_attempts {
            let req = apply_custom_headers(client.post(&completions_url), cfg);
            let req = apply_bearer_auth(req, Some(trimmed_key))?;
            match req.json(&payload).send() {
                Ok(resp) => {
                    let status = resp.status();
                    let code = status.as_u16();
                    let request_id = extract_request_id(resp.headers());
                    let body = resp.text().unwrap_or_default();
                    let rid_suffix = request_id
                        .as_deref()
                        .map(|r| format!(" [X-Request-ID: {r}]"))
                        .unwrap_or_default();

                    if status.is_success() {
                        let assistant_text = extract_assistant_content(&body)?;
                        let tasks =
                            parse_and_normalize_tasks(&assistant_text, clusters, open_todos)?;
                        return Ok(IntakeResult {
                            tasks,
                            endpoint_kind: (*kind).to_string(),
                            active_url: base_url.clone(),
                            model,
                            duration_ms: started.elapsed().as_millis() as u64,
                            redacted_count,
                            redacted_kinds,
                            request_id,
                        });
                    }

                    let detail = summarize_error_body(&body);
                    let err_msg = if detail.is_empty() {
                        format!(
                            "AI endpoint ({kind}) returned HTTP {code}{rid_suffix}."
                        )
                    } else {
                        format!(
                            "AI endpoint ({kind}) returned HTTP {code}{rid_suffix}: {detail}"
                        )
                    };

                    if is_retriable_status(code) {
                        last_error = err_msg;
                        if attempt < backoff_ms.len() {
                            thread::sleep(Duration::from_millis(backoff_ms[attempt]));
                            continue;
                        }
                        if has_fallback && code != 429 {
                            break;
                        }
                        return Err(last_error);
                    }

                    if is_fail_fast_status(code) {
                        return Err(err_msg);
                    }

                    last_error = err_msg;
                    if has_fallback {
                        break;
                    }
                    return Err(last_error);
                }
                Err(e) => {
                    last_error = format!("Failed to reach AI endpoint ({kind} {base_url}): {e}");
                    // Immediately fall back to WAN if LAN cannot connect / timed out.
                    if has_fallback {
                        break;
                    }
                    if attempt < backoff_ms.len() && e.is_timeout() {
                        thread::sleep(Duration::from_millis(backoff_ms[attempt]));
                        continue;
                    }
                    return Err(last_error);
                }
            }
        }
    }

    Err(if last_error.is_empty() {
        "All configured AI endpoints failed.".to_string()
    } else {
        last_error
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex as StdMutex};

    #[derive(Debug, Clone)]
    struct CapturedRequest {
        method_and_path: String,
        headers: BTreeMap<String, String>,
        body: String,
    }

    fn spawn_mock_http_server<F>(max_requests: usize, handler: F) -> (String, Arc<StdMutex<Vec<CapturedRequest>>>)
    where
        F: Fn(usize, &CapturedRequest) -> (u16, Vec<(String, String)>, String) + Send + 'static,
    {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock server");
        let addr = listener.local_addr().expect("local_addr");
        let captured = Arc::new(StdMutex::new(Vec::new()));
        let captured_clone = Arc::clone(&captured);

        thread::spawn(move || {
            for seq in 0..max_requests {
                let Ok((mut stream, _)) = listener.accept() else {
                    break;
                };
                let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));

                // Read HTTP/1.1 request headers + exact Content-Length body.
                let mut raw = Vec::new();
                let mut buf = [0u8; 4096];
                let header_end;
                loop {
                    match stream.read(&mut buf) {
                        Ok(0) => {
                            header_end = None;
                            break;
                        }
                        Ok(n) => {
                            raw.extend_from_slice(&buf[..n]);
                            if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                                header_end = Some(pos + 4);
                                break;
                            }
                        }
                        Err(_) => {
                            header_end = None;
                            break;
                        }
                    }
                }
                let Some(head_end) = header_end else {
                    continue;
                };
                let head_str = String::from_utf8_lossy(&raw[..head_end]).to_string();
                let mut lines = head_str.split("\r\n");
                let request_line = lines.next().unwrap_or("").to_string();
                let method_and_path = request_line
                    .split_whitespace()
                    .take(2)
                    .collect::<Vec<_>>()
                    .join(" ");

                let mut headers = BTreeMap::new();
                let mut content_length = 0usize;
                for line in lines {
                    if let Some((k, v)) = line.split_once(':') {
                        let kl = k.trim().to_ascii_lowercase();
                        let vt = v.trim().to_string();
                        if kl == "content-length" {
                            content_length = vt.parse::<usize>().unwrap_or(0);
                        }
                        headers.insert(kl, vt);
                    }
                }

                while raw.len() < head_end + content_length {
                    match stream.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => raw.extend_from_slice(&buf[..n]),
                    }
                }
                let body = String::from_utf8_lossy(
                    &raw[head_end..(head_end + content_length).min(raw.len())],
                )
                .to_string();

                let req = CapturedRequest {
                    method_and_path,
                    headers,
                    body,
                };
                captured_clone.lock().unwrap().push(req.clone());

                let (status, resp_headers, resp_body) = handler(seq, &req);
                let reason = match status {
                    200 => "OK",
                    400 => "Bad Request",
                    401 => "Unauthorized",
                    429 => "Too Many Requests",
                    503 => "Service Unavailable",
                    _ => "Status",
                };
                let mut resp = format!(
                    "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n",
                    resp_body.len()
                );
                for (hk, hv) in resp_headers {
                    resp.push_str(&format!("{hk}: {hv}\r\n"));
                }
                resp.push_str("\r\n");
                resp.push_str(&resp_body);
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
            }
        });

        (format!("http://127.0.0.1:{}/v1", addr.port()), captured)
    }

    fn sample_clusters() -> Vec<Cluster> {
        vec![
            Cluster {
                id: "cluster-eng".to_string(),
                slug: "engineering".to_string(),
                name: "Engineering".to_string(),
                description: String::new(),
                color: "#0ea5e9".to_string(),
                sort_order: 0,
                updated_at_utc: "2026-12-30T00:00:00Z".to_string(),
                updated_by_host: "local".to_string(),
                deleted_at_utc: None,
            },
            Cluster {
                id: "cluster-ops".to_string(),
                slug: "operations".to_string(),
                name: "Operations".to_string(),
                description: String::new(),
                color: "#22c55e".to_string(),
                sort_order: 1,
                updated_at_utc: "2026-12-30T00:00:00Z".to_string(),
                updated_by_host: "local".to_string(),
                deleted_at_utc: None,
            },
        ]
    }

    fn sample_todos() -> Vec<TodoItem> {
        vec![TodoItem {
            id: "todo-existing-1".to_string(),
            cluster_id: "cluster-eng".to_string(),
            title: "Review relay protection calculation sheet".to_string(),
            notes: String::new(),
            priority: Priority::High,
            status: TodoStatus::Open,
            due_date: Some("2026-12-31".to_string()),
            due_time_vn: None,
            focus_date: None,
            source_job_id: None,
            sort_order: 0,
            created_at_utc: "2026-12-29T00:00:00Z".to_string(),
            completed_at_utc: None,
            updated_at_utc: "2026-12-29T00:00:00Z".to_string(),
            updated_by_host: "local".to_string(),
            deleted_at_utc: None,
        }]
    }

    #[test]
    fn cloud_blocklist_enforced_when_private_ai_only_enabled() {
        let blocked = [
            "https://api.openai.com/v1",
            "https://API.OPENAI.COM./v1",
            "https://api.anthropic.com/v1",
            "https://generativelanguage.googleapis.com/v1beta",
            "https://api.deepseek.com/v1",
            "https://openrouter.ai/api/v1",
            "https://api.groq.com/openai/v1",
            "https://api.mistral.ai/v1",
            "https://api.together.xyz/v1",
            "https://api.x.ai/v1",
            "https://api.cohere.com/v1",
            "https://bedrock-runtime.us-east-1.amazonaws.com",
            "https://my-org.openai.azure.com/openai/deployments/gpt4",
        ];
        for url in blocked {
            assert!(
                validate_ai_endpoint(url, true).is_err(),
                "must block public cloud AI host when private_ai_only=true: {url}"
            );
            assert!(
                validate_ai_endpoint(url, false).is_ok(),
                "must allow when private_ai_only=false: {url}"
            );
        }

        // Private LAN, loopback, and generic company gateways are allowed when private_ai_only=true.
        for allowed in [
            "http://127.0.0.1:8080/v1",
            "http://192.168.1.10:8443/v1",
            "https://ai-gateway.example.com/v1",
        ] {
            assert!(
                validate_ai_endpoint(allowed, true).is_ok(),
                "must allow private/gateway url: {allowed}"
            );
        }

        // Non-HTTP schemes and embedded credentials are always rejected.
        assert!(validate_ai_endpoint("ftp://192.168.1.10/v1", false).is_err());
        assert!(validate_ai_endpoint("https://user:pass@ai.example.com/v1", false).is_err());
    }

    #[test]
    fn secret_redactor_scrubs_keys_pem_kv_and_db_strings() {
        let fake_pem = format!(
            "-----BEGIN {}-----\nMIIEpAIBAAKCAQEA123456\n-----END {}-----",
            "RSA PRIVATE KEY", "RSA PRIVATE KEY"
        );
        let fake_openai = format!("{}-{}", "sk", "proj-1234567890abcdefghijklmnop");
        let fake_ant = format!("{}-{}", "sk-ant", "1234567890abcdefghijklmnop");
        let fake_gh = format!("{}_{}", "ghp", "A1b2C3d4E5f6G7h8I9j0K1l2M3n4");
        let fake_google = format!("{}{}", "AIza", "SyA1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6");
        let fake_aws = format!("{}{}", "AKIA", "IOSFODNN7EXAMPLE");
        let fake_slack = format!("{}-{}", "xoxb", "1234567890-1234567890-abcdef");
        let input = format!(
            "Rotate certs:\n{fake_pem}\nKeys: {fake_openai} {fake_ant} {fake_gh} {fake_google} {fake_aws} {fake_slack}\n\
             Config: password=TopSecret99 api_key=\"my-secret-999\" token=abcdef123456\n\
             DB1: postgres://admin:superpass@db.internal:5432/prod\n\
             DB2: Server=sql.internal;User Id=sa;Password=SqlPass!23;Database=app"
        );

        let (clean, count, kinds) = redact_secrets_for_ai(&input);
        assert!(count >= 11, "expected >= 11 redactions, got {count} ({kinds:?})");
        assert!(clean.contains(REDACTED_PLACEHOLDER));
        for forbidden in [
            "MIIEpAIBAAKCAQEA",
            &fake_openai,
            &fake_ant,
            &fake_gh,
            &fake_google,
            &fake_aws,
            &fake_slack,
            "TopSecret99",
            "my-secret-999",
            "abcdef123456",
            "superpass",
            "SqlPass!23",
        ] {
            assert!(
                !clean.contains(forbidden),
                "redacted output leaked secret '{forbidden}': {clean}"
            );
        }
        assert!(kinds.contains(&"PEM_PRIVATE_KEY".to_string()));
        assert!(kinds.contains(&"DB_CONNECTION_STRING".to_string()));
        assert!(kinds.contains(&"GITHUB_TOKEN".to_string()));
        assert!(kinds.contains(&"CREDENTIAL_ASSIGNMENT".to_string()));
    }

    #[test]
    fn health_check_and_intake_lan_fail_wan_fallback_multimodal_fences_and_duplicates() {
        // Reserve a closed port to guarantee deterministic LAN connection refused.
        let closed_port = {
            let l = TcpListener::bind("127.0.0.1:0").expect("temp bind");
            l.local_addr().unwrap().port()
        };
        let dead_lan = format!("http://127.0.0.1:{closed_port}/v1");

        // Mock WAN server handling:
        // 0: GET /ready
        // 1: GET /v1/models
        // 2: POST /v1/chat/completions -> 503 (triggers retry)
        // 3: POST /v1/chat/completions -> 200 with markdown-fenced JSON + duplicate + new cluster
        let (wan_url, captured) = spawn_mock_http_server(4, |seq, req| match seq {
            0 => {
                assert_eq!(req.method_and_path, "GET /ready");
                assert!(!req.headers.contains_key("authorization"));
                (
                    200,
                    vec![("X-Request-ID".to_string(), "req-ready-01".to_string())],
                    r#"{"status":"ready"}"#.to_string(),
                )
            }
            1 => {
                assert_eq!(req.method_and_path, "GET /v1/models");
                (
                    200,
                    vec![("X-Request-ID".to_string(), "req-models-02".to_string())],
                    r#"{"data":[{"id":"Qwen3.5-4B"},{"id":"other-model"}]}"#.to_string(),
                )
            }
            2 => (
                503,
                vec![("X-Request-ID".to_string(), "req-retry-03".to_string())],
                r#"{"error":{"message":"busy"}}"#.to_string(),
            ),
            _ => {
                let model_json = r#"```json
{
  "tasks": [
    {
      "title": "Review relay protection calculation sheet",
      "cluster_id": "cluster-eng",
      "suggested_new_cluster": null,
      "priority": "high",
      "due_date": "2026-12-31",
      "focus_today": true,
      "notes": "Confirmed via screenshot",
      "duplicate_of_todo_id": "todo-existing-1",
      "duplicate_reason": "Already tracked in Engineering",
      "confidence": "high"
    },
    {
      "title": "Prepare Q1 switchgear checklist",
      "cluster_id": "",
      "suggested_new_cluster": "Switchgear QA",
      "priority": "normal",
      "due_date": "2027-01-05",
      "focus_today": false,
      "notes": "From meeting notes",
      "duplicate_of_todo_id": "non-existent-id",
      "duplicate_reason": "phantom",
      "confidence": "medium"
    }
  ]
}
```"#;
                let resp = json!({
                    "choices": [{
                        "message": {
                            "role": "assistant",
                            "content": model_json
                        }
                    }]
                })
                .to_string();
                (
                    200,
                    vec![("X-Request-ID".to_string(), "req-intake-04".to_string())],
                    resp,
                )
            }
        });

        let mut custom_headers = BTreeMap::new();
        custom_headers.insert("x-gateway-bypass".to_string(), "1".to_string());

        let cfg = AiConfig {
            profile_name: "Mock Local Gateway".to_string(),
            lan_base_url: Some(dead_lan),
            wan_base_url: Some(wan_url.clone()),
            model: "Qwen3.5-4B".to_string(),
            custom_headers,
            private_ai_only: true,
            from_sidecar: false,
            timeout_secs: 15,
        };

        // 1. Health check falls back from dead LAN -> WAN cleanly.
        let health = check_ai_health(&cfg, Some("mock-api-key-123"));
        assert!(health.ok, "health check must succeed via WAN: {health:?}");
        assert_eq!(health.endpoint_kind, "wan");
        assert_eq!(health.active_url.as_deref(), Some(wan_url.as_str()));
        assert!(health.model_found);
        assert_eq!(health.request_id.as_deref(), Some("req-models-02"));

        // 2. Intake falls back to WAN, retries 503 -> 200, forwards custom headers & multimodal image,
        //    redacts inline secret before sending, recovers fenced JSON, and resolves duplicates.
        let fake_secret = format!("{}_{}", "ghp", "A1b2C3d4E5f6G7h8I9j0K1l2M3n4");
        let input = IntakeInput {
            text: format!("Please review relay sheet and prepare checklist. Token: {fake_secret}"),
            hint: Some("password=HiddenValue42".to_string()),
            images: vec!["data:image/jpeg;base64,/9j/4AAQSkZJRgABAQ==".to_string()],
        };

        let result = extract_tasks_with_ai_with_backoff(
            &cfg,
            "mock-api-key-123",
            &input,
            &sample_clusters(),
            &sample_todos(),
            "2026-12-30",
            &[10, 20],
        )
        .expect("intake succeeds via WAN fallback");

        assert_eq!(result.endpoint_kind, "wan");
        assert_eq!(result.active_url, wan_url);
        assert_eq!(result.request_id.as_deref(), Some("req-intake-04"));
        assert_eq!(result.redacted_count, 2);
        assert_eq!(result.tasks.len(), 2);

        // Task 1: existing cluster + verified duplicate title resolved from open_todos.
        let t0 = &result.tasks[0];
        assert_eq!(t0.cluster_id, "cluster-eng");
        assert_eq!(t0.priority, Priority::High);
        assert_eq!(t0.due_date.as_deref(), Some("2026-12-31"));
        assert!(t0.focus_today);
        assert_eq!(t0.duplicate_of_todo_id.as_deref(), Some("todo-existing-1"));
        assert_eq!(
            t0.duplicate_of_title.as_deref(),
            Some("Review relay protection calculation sheet")
        );

        // Task 2: suggested new cluster preserved, phantom duplicate ID stripped.
        let t1 = &result.tasks[1];
        assert_eq!(t1.cluster_id, "");
        assert_eq!(t1.suggested_new_cluster.as_deref(), Some("Switchgear QA"));
        assert_eq!(t1.duplicate_of_todo_id, None);
        assert_eq!(t1.duplicate_of_title, None);

        // Verify wire request had custom header, Bearer key, multimodal image_url, and NO raw secret!
        let reqs = captured.lock().unwrap();
        assert_eq!(reqs.len(), 4);
        assert_eq!(
            reqs[1].headers.get("authorization").map(String::as_str),
            Some("Bearer mock-api-key-123")
        );
        assert_eq!(
            reqs[1].headers.get("x-gateway-bypass").map(String::as_str),
            Some("1")
        );
        let chat_req = &reqs[3];
        assert_eq!(chat_req.method_and_path, "POST /v1/chat/completions");
        assert_eq!(
            chat_req.headers.get("x-gateway-bypass").map(String::as_str),
            Some("1")
        );
        assert!(
            !chat_req.body.contains(&fake_secret) && !chat_req.body.contains("HiddenValue42"),
            "raw secrets must never leave the client!"
        );
        let sent_json: Value = serde_json::from_str(&chat_req.body).expect("valid request json");
        assert_eq!(sent_json["temperature"], json!(0.0));
        assert_eq!(sent_json["max_tokens"], json!(1600));
        assert_eq!(
            sent_json["chat_template_kwargs"]["enable_thinking"],
            json!(false)
        );
        assert_eq!(
            sent_json["response_format"]["type"],
            json!("json_object")
        );
        let content_arr = sent_json["messages"][1]["content"]
            .as_array()
            .expect("multimodal content array");
        assert_eq!(content_arr.len(), 2);
        assert_eq!(content_arr[1]["type"], json!("image_url"));
        assert_eq!(
            content_arr[1]["image_url"]["url"],
            json!("data:image/jpeg;base64,/9j/4AAQSkZJRgABAQ==")
        );
    }

    #[test]
    fn intake_fails_fast_on_401_with_request_id_and_rejects_oversized_images() {
        let (url, captured) = spawn_mock_http_server(1, |_seq, _req| {
            (
                401,
                vec![("X-Request-ID".to_string(), "req-auth-fail-99".to_string())],
                r#"{"error":{"message":"Invalid API key"}}"#.to_string(),
            )
        });

        let cfg = AiConfig {
            lan_base_url: Some(url),
            private_ai_only: true,
            ..AiConfig::default()
        };

        let input = IntakeInput {
            text: "Prepare weekly summary".to_string(),
            hint: None,
            images: Vec::new(),
        };

        let err = extract_tasks_with_ai_with_backoff(
            &cfg,
            "bad-key",
            &input,
            &sample_clusters(),
            &sample_todos(),
            "2026-12-30",
            &[10, 20],
        )
        .expect_err("401 must fail fast");

        assert!(err.contains("401"), "error should mention 401: {err}");
        assert!(
            err.contains("req-auth-fail-99"),
            "error should include X-Request-ID: {err}"
        );
        assert_eq!(
            captured.lock().unwrap().len(),
            1,
            "401 must not retry"
        );

        // Oversized image (> 10 MB decoded) is rejected before network call.
        let huge_b64 = "A".repeat(14 * 1024 * 1024);
        let huge_input = IntakeInput {
            text: String::new(),
            hint: None,
            images: vec![format!("data:image/jpeg;base64,{huge_b64}")],
        };
        let img_err = extract_tasks_with_ai(
            &cfg,
            "any-key",
            &huge_input,
            &sample_clusters(),
            &sample_todos(),
            "2026-12-30",
        )
        .expect_err("oversized image rejected");
        assert!(img_err.contains("10 MB"));

        // Public cloud URL rejected when private_ai_only == true.
        let cloud_cfg = AiConfig {
            wan_base_url: Some("https://api.openai.com/v1".to_string()),
            private_ai_only: true,
            ..AiConfig::default()
        };
        assert!(extract_tasks_with_ai(
            &cloud_cfg,
            "any-key",
            &input,
            &sample_clusters(),
            &sample_todos(),
            "2026-12-30"
        )
        .is_err());
    }
}
