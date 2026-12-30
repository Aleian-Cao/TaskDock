use crate::ai_intake::extract_tasks_with_ai;
use crate::config::local_api_discovery_path;
use crate::db::Database;
use crate::dpapi::load_ai_api_key;
use crate::models::{
    now_utc_iso, slugify, AppConfig, Cluster, IntakeInput, LocalApiInfo, Priority, TodoItem,
    TodoStatus, UndoEntry,
};
use crate::scheduler::{vn_date_plus_days, vn_today_str};
use crate::sync::git_sync::GitSyncProvider;
use crate::sync::{SyncProvider, SyncReport};
use chrono::{NaiveDate, Utc};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::thread;
use std::time::Duration;
use uuid::Uuid;

pub const LOCAL_API_VERSION: &str = env!("CARGO_PKG_VERSION");
const TOKEN_PREFIX: &str = "tdk_";
const TOKEN_HEX_LEN: usize = 64;
const MAX_HEADER_BYTES: usize = 64 * 1024;
const MAX_BODY_BYTES_DEFAULT: usize = 1024 * 1024;
const MAX_BODY_BYTES_INTAKE: usize = 12 * 1024 * 1024;
const MAX_CONCURRENT_CONNS: usize = 32;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalApiDiscovery {
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub running: bool,
    pub base_url: String,
    pub port: u16,
    pub token: String,
    pub pid: u32,
    pub version: String,
}

fn default_true() -> bool {
    true
}

pub struct LocalApiContext {
    pub db: Arc<Mutex<Database>>,
    pub config: Arc<Mutex<AppConfig>>,
    pub preferred_port: u16,
    pub discovery_path: PathBuf,
    pub on_mutation: Arc<dyn Fn() + Send + Sync>,
    pub on_sync: Option<Arc<dyn Fn(SyncReport) + Send + Sync>>,
    pub api_key_override: Option<String>,
}

struct SharedServerState {
    db: Arc<Mutex<Database>>,
    config: Arc<Mutex<AppConfig>>,
    token: Arc<RwLock<String>>,
    on_mutation: Arc<dyn Fn() + Send + Sync>,
    on_sync: Option<Arc<dyn Fn(SyncReport) + Send + Sync>>,
    api_key_override: Option<String>,
}

pub struct LocalApiHandle {
    port: u16,
    discovery_path: PathBuf,
    token: Arc<RwLock<String>>,
    shutdown: Arc<AtomicBool>,
    running: Arc<AtomicBool>,
    join_handle: Mutex<Option<thread::JoinHandle<()>>>,
}

impl LocalApiHandle {
    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn base_url(&self) -> String {
        format!("http://127.0.0.1:{}/v1", self.port)
    }

    pub fn discovery_path(&self) -> &Path {
        &self.discovery_path
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    pub fn info(&self, include_token: bool) -> LocalApiInfo {
        let tok = self
            .token
            .read()
            .map(|g| g.clone())
            .unwrap_or_default();
        let running = self.running.load(Ordering::SeqCst);
        LocalApiInfo {
            enabled: running,
            running,
            base_url: if running { Some(self.base_url()) } else { None },
            port: if running { Some(self.port) } else { None },
            discovery_path: self.discovery_path.to_string_lossy().into_owned(),
            token_preview: mask_token(&tok),
            token: if include_token && !tok.is_empty() {
                Some(tok)
            } else {
                None
            },
        }
    }

    pub fn rotate_token(&self) -> Result<LocalApiInfo, String> {
        let new_token = generate_bearer_token();
        {
            let mut guard = self
                .token
                .write()
                .map_err(|_| "Local API token lock poisoned".to_string())?;
            *guard = new_token.clone();
        }
        let running = self.running.load(Ordering::SeqCst);
        let disc = LocalApiDiscovery {
            enabled: running,
            running,
            base_url: self.base_url(),
            port: self.port,
            token: new_token,
            pid: if running { std::process::id() } else { 0 },
            version: LOCAL_API_VERSION.to_string(),
        };
        write_discovery_file(&self.discovery_path, &disc)?;
        Ok(self.info(false))
    }

    pub fn stop(&self) {
        let already_stopped = self.shutdown.swap(true, Ordering::SeqCst);
        self.running.store(false, Ordering::SeqCst);
        if !already_stopped {
            // Best-effort connect to unblock accept immediately if needed.
            let _ = TcpStream::connect_timeout(
                &SocketAddr::from(([127, 0, 0, 1], self.port)),
                Duration::from_millis(50),
            );
            if let Ok(mut jh) = self.join_handle.lock() {
                if let Some(handle) = jh.take() {
                    let _ = handle.join();
                }
            }
            let tok = self
                .token
                .read()
                .map(|g| g.clone())
                .unwrap_or_default();
            let disc = LocalApiDiscovery {
                enabled: false,
                running: false,
                base_url: self.base_url(),
                port: self.port,
                token: tok,
                pid: 0,
                version: LOCAL_API_VERSION.to_string(),
            };
            let _ = write_discovery_file(&self.discovery_path, &disc);
        }
    }
}

impl Drop for LocalApiHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

pub fn is_valid_token_format(token: &str) -> bool {
    token.starts_with(TOKEN_PREFIX)
        && token.len() == TOKEN_PREFIX.len() + TOKEN_HEX_LEN
        && token[TOKEN_PREFIX.len()..]
            .bytes()
            .all(|b| b.is_ascii_hexdigit())
}

pub fn mask_token(token: &str) -> String {
    let trimmed = token.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed.len() <= 14 {
        return "••••".to_string();
    }
    format!(
        "{}••••{}",
        &trimmed[..8],
        &trimmed[trimmed.len() - 4..]
    )
}

#[cfg(windows)]
fn fill_secure_random(buf: &mut [u8]) -> bool {
    #[link(name = "bcrypt")]
    extern "system" {
        fn BCryptGenRandom(
            h_algorithm: *mut std::ffi::c_void,
            pb_buffer: *mut u8,
            cb_buffer: u32,
            dw_flags: u32,
        ) -> i32;
    }
    const BCRYPT_USE_SYSTEM_PREFERRED_RNG: u32 = 0x0000_0002;
    let status = unsafe {
        BCryptGenRandom(
            std::ptr::null_mut(),
            buf.as_mut_ptr(),
            buf.len() as u32,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    status == 0
}

#[cfg(not(windows))]
fn fill_secure_random(_buf: &mut [u8]) -> bool {
    false
}

pub fn generate_bearer_token() -> String {
    let mut bytes = [0u8; 32];
    if !fill_secure_random(&mut bytes) {
        let u1 = Uuid::new_v4();
        let u2 = Uuid::new_v4();
        bytes[..16].copy_from_slice(u1.as_bytes());
        bytes[16..].copy_from_slice(u2.as_bytes());
    }
    let mut out = String::with_capacity(TOKEN_PREFIX.len() + TOKEN_HEX_LEN);
    out.push_str(TOKEN_PREFIX);
    const HEX: &[u8; 16] = b"0123456789abcdef";
    for b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    let mut diff = (a.len() ^ b.len()) as u8;
    let max_len = a.len().max(b.len());
    for i in 0..max_len {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        diff |= x ^ y;
    }
    diff == 0 && a.len() == b.len()
}

pub fn read_discovery_file(path: &Path) -> Result<LocalApiDiscovery, String> {
    let text = fs::read_to_string(path)
        .map_err(|e| format!("Cannot read Local API discovery file {}: {e}", path.display()))?;
    serde_json::from_str::<LocalApiDiscovery>(&text)
        .map_err(|e| format!("Invalid Local API discovery JSON {}: {e}", path.display()))
}

fn write_discovery_file(path: &Path, disc: &LocalApiDiscovery) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Cannot create discovery folder {}: {e}", parent.display()))?;
    }
    let mut json = serde_json::to_string_pretty(disc)
        .map_err(|e| format!("Failed to serialize discovery JSON: {e}"))?;
    json.push('\n');
    let tmp_name = format!(
        "{}.tmp",
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("local-api.json")
    );
    let tmp = path.with_file_name(tmp_name);
    fs::write(&tmp, json.as_bytes())
        .map_err(|e| format!("Failed to write discovery temp file: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
    }
    fs::rename(&tmp, path)
        .map_err(|e| format!("Failed to update discovery file {}: {e}", path.display()))?;
    Ok(())
}

/// Updates an existing discovery file (if present) to mark the server as stopped while preserving its token.
pub fn mark_discovery_stopped(path: &Path, enabled: bool) {
    if let Ok(mut disc) = read_discovery_file(path) {
        disc.enabled = enabled;
        disc.running = false;
        disc.pid = 0;
        let _ = write_discovery_file(path, &disc);
    }
}

/// Rotates the persisted discovery token even when the Local API server is currently stopped.
pub fn rotate_discovery_token_offline(path: &Path, enabled: bool) -> Result<LocalApiInfo, String> {
    let new_token = generate_bearer_token();
    let existing = read_discovery_file(path).ok();
    let port = existing.as_ref().map(|d| d.port).unwrap_or(0);
    let base_url = existing
        .as_ref()
        .map(|d| d.base_url.clone())
        .unwrap_or_default();
    let disc = LocalApiDiscovery {
        enabled,
        running: false,
        base_url,
        port,
        token: new_token.clone(),
        pid: 0,
        version: LOCAL_API_VERSION.to_string(),
    };
    write_discovery_file(path, &disc)?;
    Ok(LocalApiInfo {
        enabled,
        running: false,
        base_url: None,
        port: None,
        discovery_path: path.to_string_lossy().into_owned(),
        token_preview: mask_token(&new_token),
        token: None,
    })
}

/// Returns status info from disk when no active [`LocalApiHandle`] is currently running.
pub fn offline_local_api_info(path: &Path, enabled: bool, include_token: bool) -> LocalApiInfo {
    let tok = read_discovery_file(path)
        .ok()
        .map(|d| d.token)
        .filter(|t| is_valid_token_format(t))
        .unwrap_or_default();
    LocalApiInfo {
        enabled,
        running: false,
        base_url: None,
        port: None,
        discovery_path: path.to_string_lossy().into_owned(),
        token_preview: mask_token(&tok),
        token: if include_token && !tok.is_empty() {
            Some(tok)
        } else {
            None
        },
    }
}

fn load_or_create_token(discovery_path: &Path) -> String {
    if let Ok(existing) = read_discovery_file(discovery_path) {
        if is_valid_token_format(&existing.token) {
            return existing.token;
        }
    }
    generate_bearer_token()
}

/// Starts the pure-Rust HTTP/1.1 Local Agent API strictly bound to `127.0.0.1`.
pub fn start_local_api_server(ctx: LocalApiContext) -> Result<LocalApiHandle, String> {
    let listener = if ctx.preferred_port > 0 {
        TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], ctx.preferred_port)))
            .or_else(|_| TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0))))
    } else {
        TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0)))
    }
    .map_err(|e| format!("Failed to bind TaskDock Local API on 127.0.0.1: {e}"))?;

    let actual_port = listener
        .local_addr()
        .map_err(|e| format!("Failed to inspect Local API bound address: {e}"))?
        .port();

    listener
        .set_nonblocking(true)
        .map_err(|e| format!("Failed to configure non-blocking Local API socket: {e}"))?;

    let discovery_path = if ctx.discovery_path.as_os_str().is_empty() {
        local_api_discovery_path()
    } else {
        ctx.discovery_path
    };

    let initial_token = load_or_create_token(&discovery_path);
    let base_url = format!("http://127.0.0.1:{actual_port}/v1");
    let discovery = LocalApiDiscovery {
        enabled: true,
        running: true,
        base_url,
        port: actual_port,
        token: initial_token.clone(),
        pid: std::process::id(),
        version: LOCAL_API_VERSION.to_string(),
    };
    write_discovery_file(&discovery_path, &discovery)?;

    let token_arc = Arc::new(RwLock::new(initial_token));
    let shutdown = Arc::new(AtomicBool::new(false));
    let running = Arc::new(AtomicBool::new(true));
    let active_conns = Arc::new(AtomicUsize::new(0));

    let shared = Arc::new(SharedServerState {
        db: ctx.db,
        config: ctx.config,
        token: Arc::clone(&token_arc),
        on_mutation: ctx.on_mutation,
        on_sync: ctx.on_sync,
        api_key_override: ctx.api_key_override,
    });

    let shutdown_loop = Arc::clone(&shutdown);
    let running_loop = Arc::clone(&running);
    let join_handle = thread::Builder::new()
        .name("taskdock-local-api".to_string())
        .spawn(move || {
            while !shutdown_loop.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((stream, _peer)) => {
                        if shutdown_loop.load(Ordering::SeqCst) {
                            break;
                        }
                        if active_conns.load(Ordering::SeqCst) >= MAX_CONCURRENT_CONNS {
                            let _ = stream.set_nonblocking(false);
                            let mut s = stream;
                            write_json_response(
                                &mut s,
                                503,
                                "Service Unavailable",
                                &json!({
                                    "error": "busy",
                                    "message": "Too many concurrent local API connections."
                                }),
                            );
                            continue;
                        }
                        active_conns.fetch_add(1, Ordering::SeqCst);
                        let state_c = Arc::clone(&shared);
                        let conns_c = Arc::clone(&active_conns);
                        let _ = thread::spawn(move || {
                            handle_connection(stream, &state_c);
                            conns_c.fetch_sub(1, Ordering::SeqCst);
                        });
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(20));
                    }
                    Err(_) => {
                        thread::sleep(Duration::from_millis(50));
                    }
                }
            }
            running_loop.store(false, Ordering::SeqCst);
        })
        .map_err(|e| format!("Failed to spawn Local API listener thread: {e}"))?;

    Ok(LocalApiHandle {
        port: actual_port,
        discovery_path,
        token: token_arc,
        shutdown,
        running,
        join_handle: Mutex::new(Some(join_handle)),
    })
}

struct HttpRequest {
    method: String,
    path: String,
    query: BTreeMap<String, String>,
    headers: BTreeMap<String, String>,
    body: Vec<u8>,
}

enum ParseError {
    BadRequest(String),
    HeadersTooLarge,
    PayloadTooLarge(usize),
    Empty,
}

fn handle_connection(stream: TcpStream, state: &SharedServerState) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(15)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));

    let mut write_stream = match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    };

    let req = match read_http_request(stream, &mut write_stream) {
        Ok(r) => r,
        Err(ParseError::Empty) => return,
        Err(ParseError::BadRequest(msg)) => {
            write_json_response(
                &mut write_stream,
                400,
                "Bad Request",
                &json!({ "error": "bad_request", "message": msg }),
            );
            graceful_close_early_reject(&mut write_stream);
            return;
        }
        Err(ParseError::HeadersTooLarge) => {
            write_json_response(
                &mut write_stream,
                431,
                "Request Header Fields Too Large",
                &json!({ "error": "headers_too_large", "message": "HTTP headers exceed safety limit." }),
            );
            graceful_close_early_reject(&mut write_stream);
            return;
        }
        Err(ParseError::PayloadTooLarge(limit)) => {
            write_json_response(
                &mut write_stream,
                413,
                "Payload Too Large",
                &json!({
                    "error": "payload_too_large",
                    "message": format!("Request body exceeds maximum allowed size of {} bytes.", limit)
                }),
            );
            graceful_close_early_reject(&mut write_stream);
            return;
        }
    };

    let (status, reason, payload) = route_request(&req, state);
    write_json_response(&mut write_stream, status, reason, &payload);
    let _ = write_stream.shutdown(Shutdown::Write);
}

/// Prevents Windows Winsock from issuing a TCP RST that clobbers an early 413/431/400 response
/// while the client is still transmitting its request body (RFC 9112 §9.6).
fn graceful_close_early_reject(stream: &mut TcpStream) {
    let _ = stream.shutdown(Shutdown::Write);
    let _ = stream.set_read_timeout(Some(Duration::from_millis(150)));
    let mut drain = [0u8; 8192];
    let mut total = 0usize;
    while total < 2 * 1024 * 1024 {
        match stream.read(&mut drain) {
            Ok(0) | Err(_) => break,
            Ok(n) => total += n,
        }
    }
}

fn read_http_request(
    stream: TcpStream,
    write_stream: &mut TcpStream,
) -> Result<HttpRequest, ParseError> {
    let mut reader = BufReader::new(stream);
    let mut request_line = String::new();
    let n = reader
        .read_line(&mut request_line)
        .map_err(|_| ParseError::Empty)?;
    if n == 0 {
        return Err(ParseError::Empty);
    }
    if request_line.len() > MAX_HEADER_BYTES {
        return Err(ParseError::HeadersTooLarge);
    }

    let trimmed_line = request_line.trim_end_matches(['\r', '\n']);
    let mut parts = trimmed_line.split_whitespace();
    let method = parts
        .next()
        .ok_or_else(|| ParseError::BadRequest("Missing HTTP method.".into()))?
        .to_ascii_uppercase();
    let target = parts
        .next()
        .ok_or_else(|| ParseError::BadRequest("Missing HTTP request target.".into()))?;
    let _version = parts
        .next()
        .ok_or_else(|| ParseError::BadRequest("Missing HTTP version.".into()))?;

    let (raw_path, raw_query) = match target.split_once('?') {
        Some((p, q)) => (p, Some(q)),
        None => (target, None),
    };
    let path = if raw_path.len() > 1 {
        raw_path.trim_end_matches('/').to_string()
    } else {
        raw_path.to_string()
    };
    let query = raw_query.map(parse_query_string).unwrap_or_default();

    let mut headers = BTreeMap::new();
    let mut total_header_bytes = request_line.len();
    loop {
        let mut line = String::new();
        let read = reader
            .read_line(&mut line)
            .map_err(|e| ParseError::BadRequest(format!("Failed reading headers: {e}")))?;
        if read == 0 {
            break;
        }
        total_header_bytes = total_header_bytes.saturating_add(read);
        if total_header_bytes > MAX_HEADER_BYTES {
            return Err(ParseError::HeadersTooLarge);
        }
        let clean = line.trim_end_matches(['\r', '\n']);
        if clean.is_empty() {
            break;
        }
        if let Some((k, v)) = clean.split_once(':') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim().to_string();
            headers.insert(key, val);
        }
    }

    let body_limit = if path == "/v1/ai/intake" {
        MAX_BODY_BYTES_INTAKE
    } else {
        MAX_BODY_BYTES_DEFAULT
    };

    let is_chunked = headers
        .get("transfer-encoding")
        .map(|v| v.to_ascii_lowercase().contains("chunked"))
        .unwrap_or(false);

    if !is_chunked {
        if let Some(cl_raw) = headers.get("content-length") {
            let content_len = cl_raw
                .trim()
                .parse::<usize>()
                .map_err(|_| ParseError::BadRequest("Invalid Content-Length header.".into()))?;
            if content_len > body_limit {
                return Err(ParseError::PayloadTooLarge(body_limit));
            }
            if headers
                .get("expect")
                .is_some_and(|v| v.eq_ignore_ascii_case("100-continue"))
            {
                let _ = write_stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
                let _ = write_stream.flush();
            }
            let mut body = vec![0u8; content_len];
            if content_len > 0 {
                reader
                    .read_exact(&mut body)
                    .map_err(|e| ParseError::BadRequest(format!("Incomplete request body: {e}")))?;
            }
            return Ok(HttpRequest {
                method,
                path,
                query,
                headers,
                body,
            });
        }
        return Ok(HttpRequest {
            method,
            path,
            query,
            headers,
            body: Vec::new(),
        });
    }

    // Chunked transfer-encoding with strict cap enforcement.
    if headers
        .get("expect")
        .is_some_and(|v| v.eq_ignore_ascii_case("100-continue"))
    {
        let _ = write_stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
        let _ = write_stream.flush();
    }
    let mut body = Vec::new();
    loop {
        let mut size_line = String::new();
        let read = reader
            .read_line(&mut size_line)
            .map_err(|e| ParseError::BadRequest(format!("Malformed chunk size: {e}")))?;
        if read == 0 {
            break;
        }
        let hex = size_line
            .trim()
            .split(';')
            .next()
            .unwrap_or("")
            .trim();
        let chunk_size = usize::from_str_radix(hex, 16)
            .map_err(|_| ParseError::BadRequest("Invalid chunked hex size.".into()))?;
        if chunk_size == 0 {
            break;
        }
        if body.len().saturating_add(chunk_size) > body_limit {
            return Err(ParseError::PayloadTooLarge(body_limit));
        }
        let start = body.len();
        body.resize(start + chunk_size, 0);
        reader
            .read_exact(&mut body[start..])
            .map_err(|e| ParseError::BadRequest(format!("Truncated chunk data: {e}")))?;
        let mut crlf = [0u8; 2];
        let _ = reader.read_exact(&mut crlf);
    }

    Ok(HttpRequest {
        method,
        path,
        query,
        headers,
        body,
    })
}

fn write_json_response(stream: &mut TcpStream, status: u16, reason: &str, body_val: &Value) {
    let body = serde_json::to_string(body_val).unwrap_or_else(|_| "{}".to_string());
    // Intentionally emits ZERO Access-Control-Allow-* (CORS) headers.
    let resp = format!(
        "HTTP/1.1 {status} {reason}\r\n\
         Content-Type: application/json; charset=utf-8\r\n\
         Content-Length: {}\r\n\
         Cache-Control: no-store\r\n\
         X-Content-Type-Options: nosniff\r\n\
         Connection: close\r\n\
         \r\n\
         {body}",
        body.len()
    );
    let _ = stream.write_all(resp.as_bytes());
    let _ = stream.flush();
}

fn percent_decode(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let h1 = (bytes[i + 1] as char).to_digit(16);
                let h2 = (bytes[i + 2] as char).to_digit(16);
                if let (Some(a), Some(b)) = (h1, h2) {
                    out.push(((a << 4) | b) as u8);
                    i += 3;
                } else {
                    out.push(bytes[i]);
                    i += 1;
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn parse_query_string(raw: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for pair in raw.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = match pair.split_once('=') {
            Some((a, b)) => (percent_decode(a), percent_decode(b)),
            None => (percent_decode(pair), String::new()),
        };
        if !k.is_empty() {
            map.insert(k.to_ascii_lowercase(), v);
        }
    }
    map
}

fn is_authorized(req: &HttpRequest, expected_token: &str) -> bool {
    if expected_token.is_empty() {
        return false;
    }
    let Some(auth_val) = req.headers.get("authorization") else {
        return false;
    };
    let trimmed = auth_val.trim();
    if trimmed.len() <= 7 {
        return false;
    }
    let (scheme, rest) = trimmed.split_at(7);
    if !scheme.eq_ignore_ascii_case("bearer ") {
        return false;
    }
    constant_time_eq(rest.trim().as_bytes(), expected_token.as_bytes())
}

fn validate_ymd(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    NaiveDate::parse_from_str(trimmed, "%Y-%m-%d")
        .map(|_| trimmed.to_string())
        .map_err(|_| format!("Invalid date '{trimmed}': expected YYYY-MM-DD."))
}

fn append_source_agent_note(notes: &str, source_agent: Option<&str>) -> String {
    let Some(raw_agent) = source_agent else {
        return notes.to_string();
    };
    let clean_agent: String = raw_agent
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(64)
        .collect();
    if clean_agent.is_empty() {
        return notes.to_string();
    }
    let tag = format!("[via {clean_agent}]");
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

fn deserialize_double_option<'de, D>(deserializer: D) -> Result<Option<Option<String>>, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(Some(Option::<String>::deserialize(deserializer)?))
}

#[derive(Debug, Deserialize)]
struct CreateTodoBody {
    title: String,
    #[serde(default)]
    cluster: Option<String>,
    #[serde(default)]
    cluster_id: Option<String>,
    #[serde(default)]
    priority: Option<String>,
    #[serde(default)]
    due_date: Option<String>,
    #[serde(default)]
    due_time_vn: Option<String>,
    #[serde(default)]
    focus_date: Option<String>,
    #[serde(default)]
    notes: Option<String>,
    #[serde(default)]
    source_agent: Option<String>,
}

#[derive(Debug, Deserialize)]
struct PatchTodoBody {
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    notes: Option<String>,
    #[serde(default)]
    priority: Option<String>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    due_date: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    due_time_vn: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    focus_date: Option<Option<String>>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    cluster: Option<String>,
    #[serde(default)]
    cluster_id: Option<String>,
    #[serde(default)]
    source_agent: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct DoneTodoBody {
    #[serde(default)]
    source_agent: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct FocusTodoBody {
    #[serde(default, deserialize_with = "deserialize_double_option")]
    date: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    focus_date: Option<Option<String>>,
    #[serde(default)]
    source_agent: Option<String>,
}

#[derive(Debug, Deserialize)]
struct DeferTodoBody {
    #[serde(default)]
    due_date: Option<String>,
    #[serde(default)]
    target_date: Option<String>,
    #[serde(default)]
    source_agent: Option<String>,
}

fn is_shell_run_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower == "/v1/run"
        || lower == "/run"
        || lower.ends_with("/run")
        || lower.contains("/jobs/") && lower.contains("/run")
}

fn route_request(req: &HttpRequest, state: &SharedServerState) -> (u16, &'static str, Value) {
    // 1. Minimal unauthenticated health check.
    if req.method == "GET" && req.path == "/v1/health" {
        return (
            200,
            "OK",
            json!({
                "ok": true,
                "version": LOCAL_API_VERSION,
                "app": "TaskDock"
            }),
        );
    }

    // 2. Constant-time Bearer auth on every other route.
    let expected = state
        .token
        .read()
        .map(|g| g.clone())
        .unwrap_or_default();
    if !is_authorized(req, &expected) {
        return (
            401,
            "Unauthorized",
            json!({
                "error": "unauthorized",
                "message": "Missing or invalid Bearer token."
            }),
        );
    }

    // 3. Hard-block permanent DELETE and shell job execution routes.
    if req.method == "DELETE" {
        return (
            405,
            "Method Not Allowed",
            json!({
                "error": "method_not_allowed",
                "message": "Permanent DELETE is disabled on the TaskDock Local API."
            }),
        );
    }
    if is_shell_run_path(&req.path) {
        return (
            403,
            "Forbidden",
            json!({
                "error": "forbidden",
                "message": "Shell execution (/run) is disabled on the TaskDock Local API."
            }),
        );
    }

    let segments: Vec<&str> = req
        .path
        .trim_start_matches('/')
        .split('/')
        .filter(|s| !s.is_empty())
        .collect();

    match (req.method.as_str(), segments.as_slice()) {
        ("GET", ["v1", "summary"]) => handle_summary(state),
        ("GET", ["v1", "clusters"]) => handle_clusters(state),
        ("GET", ["v1", "todos"]) => handle_list_todos(req, state),
        ("POST", ["v1", "todos"]) => handle_create_todo(req, state),
        ("PATCH", ["v1", "todos", raw_id]) => {
            let id = percent_decode(raw_id);
            handle_patch_todo(&id, req, state)
        }
        ("POST", ["v1", "todos", raw_id, "done"]) => {
            let id = percent_decode(raw_id);
            handle_done_todo(&id, req, state)
        }
        ("POST", ["v1", "todos", raw_id, "focus"]) => {
            let id = percent_decode(raw_id);
            handle_focus_todo(&id, req, state)
        }
        ("POST", ["v1", "todos", raw_id, "defer"]) => {
            let id = percent_decode(raw_id);
            handle_defer_todo(&id, req, state)
        }
        ("POST", ["v1", "ai", "intake"]) => handle_ai_intake(req, state),
        ("POST", ["v1", "sync"]) => handle_sync(state),
        _ => (
            404,
            "Not Found",
            json!({
                "error": "not_found",
                "message": format!("Unknown route: {} {}", req.method, req.path)
            }),
        ),
    }
}

fn handle_summary(state: &SharedServerState) -> (u16, &'static str, Value) {
    let now = Utc::now();
    let today_vn = vn_today_str(now);
    let plus_7d = vn_date_plus_days(now, 7);

    let (counts, clusters, todos) = {
        let Ok(db) = state.db.lock() else {
            return (
                500,
                "Internal Server Error",
                json!({ "error": "db_lock", "message": "Database lock poisoned." }),
            );
        };
        let counts = match db.compute_counts(now) {
            Ok(c) => c,
            Err(e) => {
                return (
                    500,
                    "Internal Server Error",
                    json!({ "error": "db_error", "message": e }),
                );
            }
        };
        let clusters = db.list_clusters(false).unwrap_or_default();
        let todos = db.list_todos(false).unwrap_or_default();
        (counts, clusters, todos)
    };

    let open_todos: Vec<TodoItem> = todos
        .into_iter()
        .filter(|t| t.status == TodoStatus::Open && t.deleted_at_utc.is_none())
        .collect();

    let urgent: Vec<&TodoItem> = open_todos
        .iter()
        .filter(|t| {
            t.due_date
                .as_deref()
                .is_some_and(|d| !d.is_empty() && d <= today_vn.as_str())
        })
        .collect();

    let focused_today: Vec<&TodoItem> = open_todos
        .iter()
        .filter(|t| {
            t.focus_date
                .as_deref()
                .is_some_and(|f| !f.is_empty() && f <= today_vn.as_str())
        })
        .collect();

    let due_soon_7d: Vec<&TodoItem> = open_todos
        .iter()
        .filter(|t| {
            t.due_date
                .as_deref()
                .is_some_and(|d| d > today_vn.as_str() && d <= plus_7d.as_str())
        })
        .collect();

    (
        200,
        "OK",
        json!({
            "counts": counts,
            "today_vn": today_vn,
            "clusters": clusters,
            "buckets": {
                "urgent": urgent,
                "focused_today": focused_today,
                "due_soon_7d": due_soon_7d,
            }
        }),
    )
}

fn handle_clusters(state: &SharedServerState) -> (u16, &'static str, Value) {
    let clusters = {
        let Ok(db) = state.db.lock() else {
            return (
                500,
                "Internal Server Error",
                json!({ "error": "db_lock", "message": "Database lock poisoned." }),
            );
        };
        match db.list_clusters(false) {
            Ok(v) => v,
            Err(e) => {
                return (
                    500,
                    "Internal Server Error",
                    json!({ "error": "db_error", "message": e }),
                );
            }
        }
    };
    (200, "OK", json!({ "clusters": clusters }))
}

fn handle_list_todos(req: &HttpRequest, state: &SharedServerState) -> (u16, &'static str, Value) {
    let now = Utc::now();
    let today_vn = vn_today_str(now);
    let plus_7d = vn_date_plus_days(now, 7);

    let (clusters, mut todos) = {
        let Ok(db) = state.db.lock() else {
            return (
                500,
                "Internal Server Error",
                json!({ "error": "db_lock", "message": "Database lock poisoned." }),
            );
        };
        let clusters = db.list_clusters(false).unwrap_or_default();
        let todos = match db.list_todos(false) {
            Ok(v) => v,
            Err(e) => {
                return (
                    500,
                    "Internal Server Error",
                    json!({ "error": "db_error", "message": e }),
                );
            }
        };
        (clusters, todos)
    };

    let status_filter = req
        .query
        .get("status")
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_else(|| "open".to_string());
    match status_filter.as_str() {
        "" | "open" => todos.retain(|t| t.status == TodoStatus::Open),
        "done" => todos.retain(|t| t.status == TodoStatus::Done),
        "archived" => todos.retain(|t| t.status == TodoStatus::Archived),
        "all" => {}
        other => {
            return (
                400,
                "Bad Request",
                json!({
                    "error": "invalid_query",
                    "message": format!("Invalid status filter '{other}': expected open|done|archived|all.")
                }),
            );
        }
    }

    if let Some(cf) = req.query.get("cluster").map(|s| s.trim()).filter(|s| !s.is_empty()) {
        let cf_l = cf.to_ascii_lowercase();
        let match_ids: Vec<String> = clusters
            .iter()
            .filter(|c| {
                c.id.to_ascii_lowercase() == cf_l
                    || c.slug.to_ascii_lowercase() == cf_l
                    || c.name.to_ascii_lowercase() == cf_l
            })
            .map(|c| c.id.clone())
            .collect();
        todos.retain(|t| match_ids.contains(&t.cluster_id) || t.cluster_id.eq_ignore_ascii_case(cf));
    }

    if let Some(bucket) = req.query.get("bucket").map(|s| s.trim().to_ascii_lowercase()).filter(|s| !s.is_empty()) {
        match bucket.as_str() {
            "urgent" => todos.retain(|t| {
                t.status == TodoStatus::Open
                    && t.due_date
                        .as_deref()
                        .is_some_and(|d| !d.is_empty() && d <= today_vn.as_str())
            }),
            "focused" | "focused_today" => todos.retain(|t| {
                t.status == TodoStatus::Open
                    && t.focus_date
                        .as_deref()
                        .is_some_and(|f| !f.is_empty() && f <= today_vn.as_str())
            }),
            "soon7d" | "due_soon_7d" => todos.retain(|t| {
                t.status == TodoStatus::Open
                    && t.due_date
                        .as_deref()
                        .is_some_and(|d| d > today_vn.as_str() && d <= plus_7d.as_str())
            }),
            other => {
                return (
                    400,
                    "Bad Request",
                    json!({
                        "error": "invalid_query",
                        "message": format!("Invalid bucket filter '{other}': expected urgent|focused|soon7d.")
                    }),
                );
            }
        }
    }

    let count = todos.len();
    (
        200,
        "OK",
        json!({
            "todos": todos,
            "count": count,
            "today_vn": today_vn
        }),
    )
}

fn resolve_or_create_cluster(
    db: &Database,
    requested: Option<&str>,
    host: &str,
) -> Result<String, String> {
    let clusters = db.list_clusters(false)?;
    let trimmed = requested.map(str::trim).filter(|s| !s.is_empty());
    if let Some(req) = trimmed {
        let req_l = req.to_ascii_lowercase();
        if let Some(found) = clusters.iter().find(|c| {
            c.id.to_ascii_lowercase() == req_l
                || c.slug.to_ascii_lowercase() == req_l
                || c.name.to_ascii_lowercase() == req_l
        }) {
            return Ok(found.id.clone());
        }
        if req_l == "default" {
            if let Some(first) = clusters.first() {
                return Ok(first.id.clone());
            }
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
        return Ok(new_cluster.id);
    }

    if let Some(first) = clusters.first() {
        return Ok(first.id.clone());
    }
    let fallback = Cluster {
        id: "default".to_string(),
        slug: "default".to_string(),
        name: "General".to_string(),
        description: String::new(),
        color: "#0ea5e9".to_string(),
        sort_order: 0,
        updated_at_utc: now_utc_iso(),
        updated_by_host: host.to_string(),
        deleted_at_utc: None,
    };
    db.upsert_cluster(&fallback)?;
    Ok(fallback.id)
}

fn handle_create_todo(req: &HttpRequest, state: &SharedServerState) -> (u16, &'static str, Value) {
    let body: CreateTodoBody = match serde_json::from_slice(&req.body) {
        Ok(b) => b,
        Err(e) => {
            return (
                400,
                "Bad Request",
                json!({ "error": "invalid_json", "message": format!("Invalid JSON body: {e}") }),
            );
        }
    };
    let title = body.title.trim();
    if title.is_empty() {
        return (
            400,
            "Bad Request",
            json!({ "error": "invalid_input", "message": "Field 'title' cannot be empty." }),
        );
    }

    let due_date = match body.due_date.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => match validate_ymd(raw) {
            Ok(d) => Some(d),
            Err(e) => {
                return (
                    400,
                    "Bad Request",
                    json!({ "error": "invalid_date", "message": e }),
                );
            }
        },
        None => None,
    };

    let focus_date = match body.focus_date.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => match validate_ymd(raw) {
            Ok(d) => Some(d),
            Err(e) => {
                return (
                    400,
                    "Bad Request",
                    json!({ "error": "invalid_date", "message": e }),
                );
            }
        },
        None => None,
    };

    let host = state
        .config
        .lock()
        .map(|c| c.machine_name.clone())
        .unwrap_or_else(|_| "local".to_string());
    let cluster_hint = body.cluster.as_deref().or(body.cluster_id.as_deref());
    let notes = append_source_agent_note(
        body.notes.as_deref().unwrap_or(""),
        body.source_agent.as_deref(),
    );

    let (todo, undo): (TodoItem, UndoEntry) = {
        let Ok(db) = state.db.lock() else {
            return (
                500,
                "Internal Server Error",
                json!({ "error": "db_lock", "message": "Database lock poisoned." }),
            );
        };
        let cluster_id = match resolve_or_create_cluster(&db, cluster_hint, &host) {
            Ok(id) => id,
            Err(e) => {
                return (
                    500,
                    "Internal Server Error",
                    json!({ "error": "db_error", "message": e }),
                );
            }
        };
        let now = now_utc_iso();
        let todo = TodoItem {
            id: Uuid::new_v4().to_string(),
            cluster_id,
            title: title.to_string(),
            notes,
            priority: Priority::from_str_lossy(body.priority.as_deref().unwrap_or("normal")),
            status: TodoStatus::Open,
            due_date,
            due_time_vn: body
                .due_time_vn
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string),
            focus_date,
            source_job_id: None,
            sort_order: 0,
            created_at_utc: now.clone(),
            completed_at_utc: None,
            updated_at_utc: now.clone(),
            updated_by_host: host,
            deleted_at_utc: None,
        };
        if let Err(e) = db.upsert_todo(&todo) {
            return (
                500,
                "Internal Server Error",
                json!({ "error": "db_error", "message": e }),
            );
        }
        // Record tombstone as prev_json so apply_undo() cleanly removes the created todo.
        let mut undo_prev = todo.clone();
        undo_prev.deleted_at_utc = Some(now);
        let prev_json = serde_json::to_string(&undo_prev).unwrap_or_default();
        let undo = match db.record_undo(
            "todo",
            &todo.id,
            "api_create",
            &prev_json,
            &format!("Đã thêm qua Local API: {}", todo.title),
            &format!("Added via Local API: {}", todo.title),
        ) {
            Ok(u) => u,
            Err(e) => {
                return (
                    500,
                    "Internal Server Error",
                    json!({ "error": "db_error", "message": e }),
                );
            }
        };
        (todo, undo)
    };

    (state.on_mutation)();
    (201, "Created", json!({ "todo": todo, "undo": undo }))
}

fn handle_patch_todo(
    todo_id: &str,
    req: &HttpRequest,
    state: &SharedServerState,
) -> (u16, &'static str, Value) {
    let body: PatchTodoBody = match serde_json::from_slice(&req.body) {
        Ok(b) => b,
        Err(e) => {
            return (
                400,
                "Bad Request",
                json!({ "error": "invalid_json", "message": format!("Invalid JSON body: {e}") }),
            );
        }
    };

    if let Some(ref t) = body.title {
        if t.trim().is_empty() {
            return (
                400,
                "Bad Request",
                json!({ "error": "invalid_input", "message": "Field 'title' cannot be empty." }),
            );
        }
    }

    let parsed_due = match body.due_date {
        None => None,
        Some(None) => Some(None),
        Some(Some(ref raw)) if raw.trim().is_empty() => Some(None),
        Some(Some(ref raw)) => match validate_ymd(raw) {
            Ok(d) => Some(Some(d)),
            Err(e) => {
                return (
                    400,
                    "Bad Request",
                    json!({ "error": "invalid_date", "message": e }),
                );
            }
        },
    };

    let parsed_focus = match body.focus_date {
        None => None,
        Some(None) => Some(None),
        Some(Some(ref raw)) if raw.trim().is_empty() => Some(None),
        Some(Some(ref raw)) => match validate_ymd(raw) {
            Ok(d) => Some(Some(d)),
            Err(e) => {
                return (
                    400,
                    "Bad Request",
                    json!({ "error": "invalid_date", "message": e }),
                );
            }
        },
    };

    let host = state
        .config
        .lock()
        .map(|c| c.machine_name.clone())
        .unwrap_or_else(|_| "local".to_string());

    let (updated, undo) = {
        let Ok(db) = state.db.lock() else {
            return (
                500,
                "Internal Server Error",
                json!({ "error": "db_lock", "message": "Database lock poisoned." }),
            );
        };
        let Some(mut item) = db.get_todo(todo_id).ok().flatten().filter(|t| t.deleted_at_utc.is_none()) else {
            return (
                404,
                "Not Found",
                json!({ "error": "not_found", "message": format!("Todo not found: {todo_id}") }),
            );
        };
        let prev_json = serde_json::to_string(&item).unwrap_or_default();
        let now = now_utc_iso();

        if let Some(title) = body.title {
            item.title = title.trim().to_string();
        }
        if let Some(notes) = body.notes {
            item.notes = notes;
        }
        if let Some(priority) = body.priority {
            item.priority = Priority::from_str_lossy(&priority);
        }
        if let Some(due) = parsed_due {
            item.due_date = due;
        }
        if let Some(due_time) = body.due_time_vn {
            item.due_time_vn = due_time
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string);
        }
        if let Some(focus) = parsed_focus {
            item.focus_date = focus;
        }
        if let Some(cluster_req) = body.cluster.as_deref().or(body.cluster_id.as_deref()) {
            match resolve_or_create_cluster(&db, Some(cluster_req), &host) {
                Ok(cid) => item.cluster_id = cid,
                Err(e) => {
                    return (
                        500,
                        "Internal Server Error",
                        json!({ "error": "db_error", "message": e }),
                    );
                }
            }
        }
        if let Some(status_raw) = body.status {
            let next_status = TodoStatus::from_str_lossy(&status_raw);
            item.status = next_status;
            if next_status == TodoStatus::Done {
                if item.completed_at_utc.is_none() {
                    item.completed_at_utc = Some(now.clone());
                }
            } else {
                item.completed_at_utc = None;
            }
        }

        item.notes = append_source_agent_note(&item.notes, body.source_agent.as_deref());
        item.updated_at_utc = now;
        item.updated_by_host = host;

        if let Err(e) = db.upsert_todo(&item) {
            return (
                500,
                "Internal Server Error",
                json!({ "error": "db_error", "message": e }),
            );
        }
        let undo = match db.record_undo(
            "todo",
            &item.id,
            "api_patch",
            &prev_json,
            &format!("Đã cập nhật qua Local API: {}", item.title),
            &format!("Updated via Local API: {}", item.title),
        ) {
            Ok(u) => u,
            Err(e) => {
                return (
                    500,
                    "Internal Server Error",
                    json!({ "error": "db_error", "message": e }),
                );
            }
        };
        (item, undo)
    };

    (state.on_mutation)();
    (200, "OK", json!({ "todo": updated, "undo": undo }))
}

fn handle_done_todo(
    todo_id: &str,
    req: &HttpRequest,
    state: &SharedServerState,
) -> (u16, &'static str, Value) {
    let body: DoneTodoBody = if req.body.is_empty() {
        DoneTodoBody::default()
    } else {
        match serde_json::from_slice(&req.body) {
            Ok(b) => b,
            Err(e) => {
                return (
                    400,
                    "Bad Request",
                    json!({ "error": "invalid_json", "message": format!("Invalid JSON body: {e}") }),
                );
            }
        }
    };

    let host = state
        .config
        .lock()
        .map(|c| c.machine_name.clone())
        .unwrap_or_else(|_| "local".to_string());

    let (updated, undo) = {
        let Ok(db) = state.db.lock() else {
            return (
                500,
                "Internal Server Error",
                json!({ "error": "db_lock", "message": "Database lock poisoned." }),
            );
        };
        let Some(mut item) = db.get_todo(todo_id).ok().flatten().filter(|t| t.deleted_at_utc.is_none()) else {
            return (
                404,
                "Not Found",
                json!({ "error": "not_found", "message": format!("Todo not found: {todo_id}") }),
            );
        };
        let prev_json = serde_json::to_string(&item).unwrap_or_default();
        let now = now_utc_iso();
        item.status = TodoStatus::Done;
        item.completed_at_utc = Some(now.clone());
        item.notes = append_source_agent_note(&item.notes, body.source_agent.as_deref());
        item.updated_at_utc = now;
        item.updated_by_host = host;

        if let Err(e) = db.upsert_todo(&item) {
            return (
                500,
                "Internal Server Error",
                json!({ "error": "db_error", "message": e }),
            );
        }
        let undo = match db.record_undo(
            "todo",
            &item.id,
            "status",
            &prev_json,
            &format!("Đã hoàn thành: {}", item.title),
            &format!("Completed: {}", item.title),
        ) {
            Ok(u) => u,
            Err(e) => {
                return (
                    500,
                    "Internal Server Error",
                    json!({ "error": "db_error", "message": e }),
                );
            }
        };
        (item, undo)
    };

    (state.on_mutation)();
    (200, "OK", json!({ "todo": updated, "undo": undo }))
}

fn handle_focus_todo(
    todo_id: &str,
    req: &HttpRequest,
    state: &SharedServerState,
) -> (u16, &'static str, Value) {
    let body: FocusTodoBody = if req.body.is_empty() {
        FocusTodoBody::default()
    } else {
        match serde_json::from_slice(&req.body) {
            Ok(b) => b,
            Err(e) => {
                return (
                    400,
                    "Bad Request",
                    json!({ "error": "invalid_json", "message": format!("Invalid JSON body: {e}") }),
                );
            }
        }
    };

    let specified = body.date.or(body.focus_date);
    let target_focus: Option<String> = match specified {
        // Omitted -> default to Vietnam today.
        None => Some(vn_today_str(Utc::now())),
        // Explicit null or empty string -> unpin.
        Some(None) => None,
        Some(Some(ref raw)) if raw.trim().is_empty() => None,
        Some(Some(ref raw)) => match validate_ymd(raw) {
            Ok(d) => Some(d),
            Err(e) => {
                return (
                    400,
                    "Bad Request",
                    json!({ "error": "invalid_date", "message": e }),
                );
            }
        },
    };

    let host = state
        .config
        .lock()
        .map(|c| c.machine_name.clone())
        .unwrap_or_else(|_| "local".to_string());

    let (updated, undo) = {
        let Ok(db) = state.db.lock() else {
            return (
                500,
                "Internal Server Error",
                json!({ "error": "db_lock", "message": "Database lock poisoned." }),
            );
        };
        let Some(mut item) = db.get_todo(todo_id).ok().flatten().filter(|t| t.deleted_at_utc.is_none()) else {
            return (
                404,
                "Not Found",
                json!({ "error": "not_found", "message": format!("Todo not found: {todo_id}") }),
            );
        };
        let prev_json = serde_json::to_string(&item).unwrap_or_default();
        item.focus_date = target_focus.clone();
        item.notes = append_source_agent_note(&item.notes, body.source_agent.as_deref());
        item.updated_at_utc = now_utc_iso();
        item.updated_by_host = host;

        if let Err(e) = db.upsert_todo(&item) {
            return (
                500,
                "Internal Server Error",
                json!({ "error": "db_error", "message": e }),
            );
        }
        let (label_vi, label_en) = if target_focus.is_some() {
            (
                format!("Đã ghim làm hôm nay: {}", item.title),
                format!("Pinned for today: {}", item.title),
            )
        } else {
            (
                format!("Đã bỏ ghim hôm nay: {}", item.title),
                format!("Unpinned from today: {}", item.title),
            )
        };
        let undo = match db.record_undo("todo", &item.id, "focus", &prev_json, &label_vi, &label_en) {
            Ok(u) => u,
            Err(e) => {
                return (
                    500,
                    "Internal Server Error",
                    json!({ "error": "db_error", "message": e }),
                );
            }
        };
        (item, undo)
    };

    (state.on_mutation)();
    (200, "OK", json!({ "todo": updated, "undo": undo }))
}

fn handle_defer_todo(
    todo_id: &str,
    req: &HttpRequest,
    state: &SharedServerState,
) -> (u16, &'static str, Value) {
    let body: DeferTodoBody = match serde_json::from_slice(&req.body) {
        Ok(b) => b,
        Err(e) => {
            return (
                400,
                "Bad Request",
                json!({ "error": "invalid_json", "message": format!("Invalid JSON body: {e}") }),
            );
        }
    };

    let raw_date = body
        .due_date
        .as_deref()
        .or(body.target_date.as_deref())
        .unwrap_or("");
    let due_date = match validate_ymd(raw_date) {
        Ok(d) => d,
        Err(e) => {
            return (
                400,
                "Bad Request",
                json!({ "error": "invalid_date", "message": e }),
            );
        }
    };

    let host = state
        .config
        .lock()
        .map(|c| c.machine_name.clone())
        .unwrap_or_else(|_| "local".to_string());

    let (updated, undo) = {
        let Ok(db) = state.db.lock() else {
            return (
                500,
                "Internal Server Error",
                json!({ "error": "db_lock", "message": "Database lock poisoned." }),
            );
        };
        let Some(mut item) = db.get_todo(todo_id).ok().flatten().filter(|t| t.deleted_at_utc.is_none()) else {
            return (
                404,
                "Not Found",
                json!({ "error": "not_found", "message": format!("Todo not found: {todo_id}") }),
            );
        };
        let prev_json = serde_json::to_string(&item).unwrap_or_default();
        item.due_date = Some(due_date.clone());
        item.notes = append_source_agent_note(&item.notes, body.source_agent.as_deref());
        item.updated_at_utc = now_utc_iso();
        item.updated_by_host = host;

        if let Err(e) = db.upsert_todo(&item) {
            return (
                500,
                "Internal Server Error",
                json!({ "error": "db_error", "message": e }),
            );
        }
        let undo = match db.record_undo(
            "todo",
            &item.id,
            "defer",
            &prev_json,
            &format!("Đã dời sang {due_date}: {}", item.title),
            &format!("Moved to {due_date}: {}", item.title),
        ) {
            Ok(u) => u,
            Err(e) => {
                return (
                    500,
                    "Internal Server Error",
                    json!({ "error": "db_error", "message": e }),
                );
            }
        };
        (item, undo)
    };

    (state.on_mutation)();
    (200, "OK", json!({ "todo": updated, "undo": undo }))
}

fn handle_ai_intake(req: &HttpRequest, state: &SharedServerState) -> (u16, &'static str, Value) {
    let input: IntakeInput = match serde_json::from_slice(&req.body) {
        Ok(i) => i,
        Err(e) => {
            return (
                400,
                "Bad Request",
                json!({ "error": "invalid_json", "message": format!("Invalid IntakeInput JSON: {e}") }),
            );
        }
    };

    let ai_cfg = match state.config.lock() {
        Ok(c) => c.ai.clone(),
        Err(_) => {
            return (
                500,
                "Internal Server Error",
                json!({ "error": "config_lock", "message": "Config lock poisoned." }),
            );
        }
    };
    if !ai_cfg.has_endpoint() {
        return (
            400,
            "Bad Request",
            json!({ "error": "ai_not_configured", "message": "AI endpoint is not configured." }),
        );
    }
    let Some(api_key) = state
        .api_key_override
        .clone()
        .or_else(load_ai_api_key)
    else {
        return (
            400,
            "Bad Request",
            json!({ "error": "ai_key_missing", "message": "AI API key is not configured in Windows DPAPI." }),
        );
    };

    let (clusters, open_todos) = {
        let Ok(db) = state.db.lock() else {
            return (
                500,
                "Internal Server Error",
                json!({ "error": "db_lock", "message": "Database lock poisoned." }),
            );
        };
        let clusters = db.list_clusters(false).unwrap_or_default();
        let open_todos: Vec<TodoItem> = db
            .list_todos(false)
            .unwrap_or_default()
            .into_iter()
            .filter(|t| t.status == TodoStatus::Open)
            .collect();
        (clusters, open_todos)
    };

    let today_vn = vn_today_str(Utc::now());
    // Draft-only extraction: NEVER auto-commits extracted tasks.
    match extract_tasks_with_ai(&ai_cfg, &api_key, &input, &clusters, &open_todos, &today_vn) {
        Ok(result) => match serde_json::to_value(result) {
            Ok(v) => (200, "OK", v),
            Err(e) => (
                500,
                "Internal Server Error",
                json!({ "error": "serialize_error", "message": e.to_string() }),
            ),
        },
        Err(e) => (
            502,
            "Bad Gateway",
            json!({ "error": "ai_intake_failed", "message": e }),
        ),
    }
}

fn handle_sync(state: &SharedServerState) -> (u16, &'static str, Value) {
    let (data_dir, host) = match state.config.lock() {
        Ok(c) => (
            c.data_dir
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(PathBuf::from),
            c.machine_name.clone(),
        ),
        Err(_) => {
            return (
                500,
                "Internal Server Error",
                json!({ "error": "config_lock", "message": "Config lock poisoned." }),
            );
        }
    };

    let Some(dir) = data_dir.filter(|d| d.is_dir()) else {
        return (
            400,
            "Bad Request",
            json!({ "error": "data_dir_missing", "message": "Private Hub data_dir is not configured." }),
        );
    };

    let report = {
        let Ok(db) = state.db.lock() else {
            return (
                500,
                "Internal Server Error",
                json!({ "error": "db_lock", "message": "Database lock poisoned." }),
            );
        };
        GitSyncProvider.sync_now(&db, &dir, &host)
    };

    if let Some(cb) = state.on_sync.as_ref() {
        cb(report.clone());
    }

    match serde_json::to_value(report) {
        Ok(v) => (200, "OK", v),
        Err(e) => (
            500,
            "Internal Server Error",
            json!({ "error": "serialize_error", "message": e.to_string() }),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bearer_token_format_masking_and_constant_time_compare() {
        let tok = generate_bearer_token();
        assert!(is_valid_token_format(&tok), "token={tok}");
        assert_eq!(tok.len(), 68);
        assert!(mask_token(&tok).contains("••••"));
        assert!(constant_time_eq(tok.as_bytes(), tok.as_bytes()));
        let mut altered = tok.clone().into_bytes();
        altered[10] ^= 0x01;
        assert!(!constant_time_eq(tok.as_bytes(), &altered));
        assert!(!constant_time_eq(tok.as_bytes(), b"short"));
    }

    #[test]
    fn source_agent_attribution_is_clean_and_idempotent() {
        assert_eq!(
            append_source_agent_note("", Some("agent-alpha")),
            "[via agent-alpha]"
        );
        let once = append_source_agent_note("Check draft", Some("agent-alpha"));
        assert_eq!(once, "Check draft\n[via agent-alpha]");
        let twice = append_source_agent_note(&once, Some("agent-alpha"));
        assert_eq!(twice, once);
    }
}
