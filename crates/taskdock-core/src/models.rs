use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const DEFAULT_TIMEZONE: &str = "Asia/Ho_Chi_Minh";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Priority {
    High,
    Normal,
    Low,
}

impl Priority {
    pub fn as_str(self) -> &'static str {
        match self {
            Priority::High => "high",
            Priority::Normal => "normal",
            Priority::Low => "low",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "high" => Priority::High,
            "low" => Priority::Low,
            _ => Priority::Normal,
        }
    }

    pub fn rank(self) -> u8 {
        match self {
            Priority::High => 0,
            Priority::Normal => 1,
            Priority::Low => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TodoStatus {
    Open,
    Done,
    Archived,
}

impl TodoStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            TodoStatus::Open => "open",
            TodoStatus::Done => "done",
            TodoStatus::Archived => "archived",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "done" => TodoStatus::Done,
            "archived" => TodoStatus::Archived,
            _ => TodoStatus::Open,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Cluster {
    pub id: String,
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_cluster_color")]
    pub color: String,
    #[serde(default)]
    pub sort_order: i32,
    pub updated_at_utc: String,
    #[serde(default = "default_host")]
    pub updated_by_host: String,
    #[serde(default)]
    pub deleted_at_utc: Option<String>,
}

fn default_cluster_color() -> String {
    "#0ea5e9".to_string()
}

fn default_host() -> String {
    "local".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TodoItem {
    pub id: String,
    pub cluster_id: String,
    pub title: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default = "default_priority")]
    pub priority: Priority,
    #[serde(default = "default_todo_status")]
    pub status: TodoStatus,
    #[serde(default)]
    pub due_date: Option<String>, // YYYY-MM-DD in Asia/Ho_Chi_Minh
    #[serde(default)]
    pub due_time_vn: Option<String>, // HH:MM in Asia/Ho_Chi_Minh
    #[serde(default)]
    pub focus_date: Option<String>, // YYYY-MM-DD in Asia/Ho_Chi_Minh (pinned work focus, never alters due_date)
    #[serde(default)]
    pub source_job_id: Option<String>,
    #[serde(default)]
    pub sort_order: i32,
    pub created_at_utc: String,
    #[serde(default)]
    pub completed_at_utc: Option<String>,
    pub updated_at_utc: String,
    #[serde(default = "default_host")]
    pub updated_by_host: String,
    #[serde(default)]
    pub deleted_at_utc: Option<String>,
}

fn default_priority() -> Priority {
    Priority::Normal
}

fn default_todo_status() -> TodoStatus {
    TodoStatus::Open
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum JobSchedule {
    Daily {
        hour: u8,
        minute: u8,
    },
    Weekly {
        /// ISO weekday numbers: 1 = Mon .. 7 = Sun
        weekdays: Vec<u8>,
        hour: u8,
        minute: u8,
    },
    Monthly {
        /// 1..=28 (or clamped to last day of month)
        day_of_month: u8,
        hour: u8,
        minute: u8,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobKind {
    ZeroLlmScript,
    ReminderOnly,
    Composite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RiskTier {
    G1,
    G2,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct JobAction {
    #[serde(default)]
    pub command: Option<String>,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub working_dir: Option<String>,
    #[serde(default = "default_timeout_secs")]
    pub timeout_secs: u64,
    #[serde(default)]
    pub copy_prompt: Option<String>,
    #[serde(default)]
    pub open_path: Option<String>,
}

fn default_timeout_secs() -> u64 {
    300
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct JobDef {
    pub id: String,
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub cluster_id: Option<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_tz")]
    pub timezone: String,
    pub schedule: JobSchedule,
    pub kind: JobKind,
    pub risk_tier: RiskTier,
    #[serde(default)]
    pub auto_run: bool,
    #[serde(default = "default_allowed_hosts")]
    pub allowed_hosts: Vec<String>,
    #[serde(default)]
    pub create_todo_on_trigger: bool,
    #[serde(default)]
    pub todo_title_template: Option<String>,
    #[serde(default)]
    pub action: JobAction,
    #[serde(default)]
    pub last_triggered_slot: Option<String>,
    #[serde(default)]
    pub last_run_at_utc: Option<String>,
    #[serde(default)]
    pub last_run_status: Option<String>,
    #[serde(default)]
    pub snoozed_until_utc: Option<String>,
    pub updated_at_utc: String,
    #[serde(default = "default_host")]
    pub updated_by_host: String,
    #[serde(default)]
    pub deleted_at_utc: Option<String>,
}

fn default_true() -> bool {
    true
}

fn default_tz() -> String {
    DEFAULT_TIMEZONE.to_string()
}

fn default_allowed_hosts() -> Vec<String> {
    vec!["all".to_string()]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunTrigger {
    Scheduled,
    Manual,
    CatchUp,
    Cli,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    Running,
    Success,
    Failed,
    StoppedByUser,
    Missed,
    SkippedHost,
    ReminderReady,
    Dismissed,
}

impl RunStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            RunStatus::Running => "running",
            RunStatus::Success => "success",
            RunStatus::Failed => "failed",
            RunStatus::StoppedByUser => "stopped_by_user",
            RunStatus::Missed => "missed",
            RunStatus::SkippedHost => "skipped_host",
            RunStatus::ReminderReady => "reminder_ready",
            RunStatus::Dismissed => "dismissed",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "running" => RunStatus::Running,
            "success" => RunStatus::Success,
            "failed" => RunStatus::Failed,
            "stopped_by_user" => RunStatus::StoppedByUser,
            "missed" => RunStatus::Missed,
            "skipped_host" => RunStatus::SkippedHost,
            "reminder_ready" => RunStatus::ReminderReady,
            "dismissed" => RunStatus::Dismissed,
            _ => RunStatus::Failed,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RunRecord {
    pub id: String,
    pub job_id: String,
    pub job_name: String,
    #[serde(default)]
    pub slot_key: Option<String>,
    pub trigger: RunTrigger,
    pub status: RunStatus,
    pub started_at_utc: String,
    #[serde(default)]
    pub ended_at_utc: Option<String>,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(default)]
    pub summary_vi: String,
    #[serde(default)]
    pub summary_en: String,
    #[serde(default)]
    pub exit_code: Option<i32>,
    #[serde(default)]
    pub log_excerpt: String,
    #[serde(default = "default_host")]
    pub host_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UndoEntry {
    pub id: String,
    pub entity_type: String,
    pub entity_id: String,
    pub action: String,
    pub prev_json: String,
    pub label_vi: String,
    pub label_en: String,
    pub created_at_utc: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardCounts {
    pub overdue: usize,
    pub due_today: usize,
    pub upcoming: usize,
    pub focused_today: usize,
    pub due_soon_7d: usize,
    pub done_today: usize,
    pub total_open: usize,
    pub missed_jobs: usize,
    pub running_jobs: usize,
    pub reminder_ready: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SyncDiagnostics {
    pub data_dir_valid: bool,
    pub has_git_dir: bool,
    pub has_remote: bool,
    pub has_upstream: bool,
    pub branch: String,
    pub remote_url: Option<String>,
    pub git_available: bool,
    pub gh_available: bool,
    pub missing_local_vars: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SyncJoinInfo {
    pub code: String,
    pub remote_url: String,
    pub branch: String,
    pub suggested_role: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct SyncJoinPayload {
    version: u8,
    remote_url: String,
    branch: String,
    suggested_role: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClusterFile {
    pub schema_version: u32,
    pub cluster: Cluster,
    pub todos: Vec<TodoItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobFile {
    pub schema_version: u32,
    pub job: JobDef,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalVars {
    #[serde(default = "default_machine_role")]
    pub machine_role: String,
    #[serde(default = "default_host")]
    pub machine_name: String,
    #[serde(default)]
    pub vars: BTreeMap<String, String>,
}

fn default_machine_role() -> String {
    "personal-pc".to_string()
}

impl Default for LocalVars {
    fn default() -> Self {
        Self {
            machine_role: default_machine_role(),
            machine_name: default_host(),
            vars: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub data_dir: Option<String>,
    #[serde(default = "default_machine_role")]
    pub machine_role: String,
    #[serde(default = "default_host")]
    pub machine_name: String,
    #[serde(default = "default_theme", deserialize_with = "deserialize_tolerant_theme")]
    pub theme: String,
    #[serde(default = "default_lang")]
    pub lang: String,
    #[serde(default = "default_dock_mode")]
    pub dock_mode: String,
    #[serde(default)]
    pub pill_offset_x: i32,
    #[serde(default = "default_true")]
    pub hide_on_fullscreen: bool,
    #[serde(default)]
    pub autostart: bool,
    #[serde(default = "default_hotkey")]
    pub hotkey: String,
    #[serde(default = "default_debounce")]
    pub sync_debounce_secs: u64,
    #[serde(default = "default_true")]
    pub toast_enabled: bool,
    #[serde(default = "default_true")]
    pub pill_visible: bool,
    #[serde(default = "default_true", deserialize_with = "deserialize_tolerant_true")]
    pub seasonal_ui: bool,
    #[serde(default)]
    pub seasonal_preview: Option<String>,
    #[serde(default)]
    pub ai: AiConfig,
    #[serde(default = "default_true", deserialize_with = "deserialize_tolerant_true")]
    pub local_api_enabled: bool,
    #[serde(default = "default_local_api_port")]
    pub local_api_port: u16,
}

pub const DEFAULT_AI_MODEL: &str = "local-model";
pub const DEFAULT_AI_TIMEOUT_SECS: u64 = 45;
pub const DEFAULT_LOCAL_API_PORT: u16 = 47821;
pub const AI_PROFILE_PREFIX: &str = "TDAI1:";

fn default_ai_model() -> String {
    DEFAULT_AI_MODEL.to_string()
}

fn default_ai_timeout_secs() -> u64 {
    DEFAULT_AI_TIMEOUT_SECS
}

fn default_local_api_port() -> u16 {
    DEFAULT_LOCAL_API_PORT
}

fn default_confidence() -> String {
    "medium".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AiConfig {
    #[serde(default)]
    pub profile_name: String,
    #[serde(default)]
    pub lan_base_url: Option<String>,
    #[serde(default)]
    pub wan_base_url: Option<String>,
    #[serde(default = "default_ai_model")]
    pub model: String,
    #[serde(default)]
    pub custom_headers: BTreeMap<String, String>,
    #[serde(default = "default_true", deserialize_with = "deserialize_tolerant_true")]
    pub private_ai_only: bool,
    #[serde(default)]
    pub from_sidecar: bool,
    #[serde(default = "default_ai_timeout_secs")]
    pub timeout_secs: u64,
}

impl Default for AiConfig {
    fn default() -> Self {
        Self {
            profile_name: String::new(),
            lan_base_url: None,
            wan_base_url: None,
            model: default_ai_model(),
            custom_headers: BTreeMap::new(),
            private_ai_only: true,
            from_sidecar: false,
            timeout_secs: default_ai_timeout_secs(),
        }
    }
}

impl AiConfig {
    pub fn has_endpoint(&self) -> bool {
        self.lan_base_url
            .as_deref()
            .map(str::trim)
            .is_some_and(|s| !s.is_empty())
            || self
                .wan_base_url
                .as_deref()
                .map(str::trim)
                .is_some_and(|s| !s.is_empty())
    }

    pub fn effective_timeout_secs(&self) -> u64 {
        if self.timeout_secs == 0 {
            DEFAULT_AI_TIMEOUT_SECS
        } else {
            self.timeout_secs.clamp(5, 300)
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AiProfileInfo {
    pub code: String,
    pub profile_name: String,
    pub lan_base_url: Option<String>,
    pub wan_base_url: Option<String>,
    pub model: String,
    pub custom_headers: BTreeMap<String, String>,
    pub private_ai_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
struct AiProfilePayload {
    version: u8,
    #[serde(default)]
    profile_name: String,
    #[serde(default)]
    lan_base_url: Option<String>,
    #[serde(default)]
    wan_base_url: Option<String>,
    #[serde(default = "default_ai_model")]
    model: String,
    #[serde(default)]
    custom_headers: BTreeMap<String, String>,
    #[serde(default = "default_true", deserialize_with = "deserialize_tolerant_true")]
    private_ai_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AiHealthReport {
    pub ok: bool,
    pub endpoint_kind: String,
    pub active_url: Option<String>,
    pub model_found: bool,
    pub available_models: Vec<String>,
    pub latency_ms: u64,
    pub request_id: Option<String>,
    pub message_vi: String,
    pub message_en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct IntakeInput {
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub hint: Option<String>,
    #[serde(default)]
    pub images: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProposedTask {
    pub title: String,
    pub cluster_id: String,
    #[serde(default)]
    pub suggested_new_cluster: Option<String>,
    #[serde(default = "default_priority")]
    pub priority: Priority,
    #[serde(default)]
    pub due_date: Option<String>,
    #[serde(default)]
    pub focus_today: bool,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub duplicate_of_todo_id: Option<String>,
    #[serde(default)]
    pub duplicate_of_title: Option<String>,
    #[serde(default)]
    pub duplicate_reason: Option<String>,
    #[serde(default = "default_confidence")]
    pub confidence: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct IntakeResult {
    pub tasks: Vec<ProposedTask>,
    pub endpoint_kind: String,
    pub active_url: String,
    pub model: String,
    pub duration_ms: u64,
    pub redacted_count: usize,
    pub redacted_kinds: Vec<String>,
    pub request_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CommitIntakeItem {
    pub title: String,
    pub cluster_id: String,
    #[serde(default)]
    pub new_cluster_name: Option<String>,
    #[serde(default = "default_priority")]
    pub priority: Priority,
    #[serde(default)]
    pub due_date: Option<String>,
    #[serde(default)]
    pub focus_today: bool,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitIntakeResult {
    pub created_count: usize,
    pub created_clusters: usize,
    pub last_undo: Option<UndoEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LocalApiInfo {
    pub enabled: bool,
    pub running: bool,
    pub base_url: Option<String>,
    pub port: Option<u16>,
    pub discovery_path: String,
    pub token_preview: String,
    pub token: Option<String>,
}

fn deserialize_tolerant_true<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let val = serde_json::Value::deserialize(deserializer)?;
    Ok(val.as_bool().unwrap_or(true))
}

fn deserialize_tolerant_theme<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let val = serde_json::Value::deserialize(deserializer)?;
    let raw = val.as_str().unwrap_or("dark").trim().to_ascii_lowercase();
    match raw.as_str() {
        "dark" | "light" | "ins" | "system" => Ok(raw),
        _ => Ok("dark".to_string()),
    }
}

fn default_theme() -> String {
    "dark".to_string()
}
fn default_lang() -> String {
    "vi".to_string()
}
fn default_dock_mode() -> String {
    "taskbar_left".to_string()
}
fn default_hotkey() -> String {
    "Ctrl+Alt+T".to_string()
}
fn default_debounce() -> u64 {
    120
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            data_dir: None,
            machine_role: default_machine_role(),
            machine_name: std::env::var("COMPUTERNAME")
                .or_else(|_| std::env::var("HOSTNAME"))
                .unwrap_or_else(|_| "local-pc".to_string()),
            theme: default_theme(),
            lang: default_lang(),
            dock_mode: default_dock_mode(),
            pill_offset_x: 0,
            hide_on_fullscreen: true,
            autostart: false,
            hotkey: default_hotkey(),
            sync_debounce_secs: default_debounce(),
            toast_enabled: true,
            pill_visible: true,
            seasonal_ui: true,
            seasonal_preview: None,
            ai: AiConfig::default(),
            local_api_enabled: true,
            local_api_port: DEFAULT_LOCAL_API_PORT,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobNextInfo {
    pub job_id: String,
    pub next_run_utc: Option<String>,
    pub next_run_vn: Option<String>,
    pub next_run_local: Option<String>,
    pub host_allowed: bool,
    pub is_missed: bool,
    pub missed_slot_key: Option<String>,
}

pub fn now_utc_iso() -> String {
    Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

pub fn parse_utc(raw: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(raw)
        .ok()
        .map(|d| d.with_timezone(&Utc))
}

pub fn slugify(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut last_dash = false;
    for ch in input.trim().to_ascii_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    let trimmed = out.trim_end_matches('-');
    if trimmed.is_empty() {
        "item".to_string()
    } else {
        trimmed.to_string()
    }
}

pub const SYNC_JOIN_PREFIX: &str = "TD1:";

const BASE64URL_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn base64url_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity((input.len() * 4).div_ceil(3));
    let mut chunks = input.chunks_exact(3);
    for chunk in &mut chunks {
        let n = ((chunk[0] as u32) << 16) | ((chunk[1] as u32) << 8) | (chunk[2] as u32);
        out.push(BASE64URL_ALPHABET[((n >> 18) & 0x3f) as usize] as char);
        out.push(BASE64URL_ALPHABET[((n >> 12) & 0x3f) as usize] as char);
        out.push(BASE64URL_ALPHABET[((n >> 6) & 0x3f) as usize] as char);
        out.push(BASE64URL_ALPHABET[(n & 0x3f) as usize] as char);
    }
    let rem = chunks.remainder();
    match rem.len() {
        1 => {
            let n = (rem[0] as u32) << 16;
            out.push(BASE64URL_ALPHABET[((n >> 18) & 0x3f) as usize] as char);
            out.push(BASE64URL_ALPHABET[((n >> 12) & 0x3f) as usize] as char);
        }
        2 => {
            let n = ((rem[0] as u32) << 16) | ((rem[1] as u32) << 8);
            out.push(BASE64URL_ALPHABET[((n >> 18) & 0x3f) as usize] as char);
            out.push(BASE64URL_ALPHABET[((n >> 12) & 0x3f) as usize] as char);
            out.push(BASE64URL_ALPHABET[((n >> 6) & 0x3f) as usize] as char);
        }
        _ => {}
    }
    out
}

fn base64url_val(b: u8) -> Option<u8> {
    match b {
        b'A'..=b'Z' => Some(b - b'A'),
        b'a'..=b'z' => Some(b - b'a' + 26),
        b'0'..=b'9' => Some(b - b'0' + 52),
        b'-' => Some(62),
        b'_' => Some(63),
        _ => None,
    }
}

fn base64url_decode(input: &str) -> Result<Vec<u8>, String> {
    let trimmed = input.trim().trim_end_matches('=');
    if trimmed.is_empty() {
        return Err("Empty sync join code payload.".to_string());
    }
    let bytes = trimmed.as_bytes();
    if bytes.len() % 4 == 1 {
        return Err("Invalid base64url length in sync join code.".to_string());
    }
    let mut vals = Vec::with_capacity(bytes.len());
    for &b in bytes {
        match base64url_val(b) {
            Some(v) => vals.push(v),
            None => return Err("Invalid character in sync join code.".to_string()),
        }
    }
    let mut out = Vec::with_capacity((vals.len() * 3) / 4);
    let mut chunks = vals.chunks_exact(4);
    for c in &mut chunks {
        let n = ((c[0] as u32) << 18)
            | ((c[1] as u32) << 12)
            | ((c[2] as u32) << 6)
            | (c[3] as u32);
        out.push(((n >> 16) & 0xff) as u8);
        out.push(((n >> 8) & 0xff) as u8);
        out.push((n & 0xff) as u8);
    }
    let rem = chunks.remainder();
    match rem.len() {
        2 => {
            if (rem[1] & 0x0f) != 0 {
                return Err("Invalid trailing bits in sync join code.".to_string());
            }
            let n = ((rem[0] as u32) << 18) | ((rem[1] as u32) << 12);
            out.push(((n >> 16) & 0xff) as u8);
        }
        3 => {
            if (rem[2] & 0x03) != 0 {
                return Err("Invalid trailing bits in sync join code.".to_string());
            }
            let n = ((rem[0] as u32) << 18) | ((rem[1] as u32) << 12) | ((rem[2] as u32) << 6);
            out.push(((n >> 16) & 0xff) as u8);
            out.push(((n >> 8) & 0xff) as u8);
        }
        _ => {}
    }
    Ok(out)
}

pub fn validate_branch_name(raw: &str) -> Result<String, String> {
    let b = raw.trim();
    if b.is_empty() {
        return Err("Branch name cannot be empty.".to_string());
    }
    if b.starts_with('-')
        || b.starts_with('/')
        || b.ends_with('/')
        || b.ends_with('.')
        || b.contains("..")
        || b.contains("//")
        || b.contains("@{")
        || b.chars().any(|c| {
            c.is_control()
                || c.is_whitespace()
                || matches!(c, '~' | '^' | ':' | '?' | '*' | '[' | '\\')
        })
    {
        return Err(format!("Invalid Git branch name: '{b}'"));
    }
    Ok(b.to_string())
}

/// Strictly validates a Git remote URL and rejects any embedded credentials or tokens.
pub fn validate_safe_remote_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Remote URL cannot be empty.".to_string());
    }
    if trimmed.starts_with('-') {
        return Err("Remote URL cannot start with '-'.".to_string());
    }
    if trimmed.chars().any(|c| c.is_control()) {
        return Err("Remote URL contains invalid control characters.".to_string());
    }

    let lower = trimmed.to_ascii_lowercase();
    const FORBIDDEN_SUBSTRINGS: &[&str] = &[
        "ghp_",
        "gho_",
        "ghu_",
        "ghs_",
        "ghr_",
        "github_pat_",
        "glpat-",
        "x-access-token",
        "oauth2:",
        "token=",
        "access_token=",
        "password=",
        "passwd=",
        "secret=",
        "api_key=",
        "apikey=",
        "auth=",
    ];
    for needle in FORBIDDEN_SUBSTRINGS {
        if lower.contains(needle) {
            return Err(
                "Remote URL rejected: embedded credentials or access tokens are strictly forbidden."
                    .to_string(),
            );
        }
    }

    if !crate::sync::secret_scan::scan_text("remote_url", trimmed).is_empty() {
        return Err(
            "Remote URL rejected: detected embedded token or secret pattern.".to_string(),
        );
    }

    if lower.starts_with("http://") {
        return Err(
            "Insecure http:// remote URL is not allowed. Use https:// or SSH (git@ / ssh://)."
                .to_string(),
        );
    }

    if lower.starts_with("https://") {
        if trimmed.chars().any(|c| c.is_whitespace()) {
            return Err("HTTPS remote URL cannot contain whitespace.".to_string());
        }
        let rest = &trimmed[8..];
        let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
        if authority.is_empty() {
            return Err("HTTPS remote URL is missing host.".to_string());
        }
        if authority.contains('@') {
            return Err(
                "Remote URL rejected: embedded credentials before '@' in HTTPS URL are forbidden."
                    .to_string(),
            );
        }
        return Ok(trimmed.to_string());
    }

    if lower.starts_with("ssh://") {
        if trimmed.chars().any(|c| c.is_whitespace()) {
            return Err("SSH remote URL cannot contain whitespace.".to_string());
        }
        let rest = &trimmed[6..];
        let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
        if authority.is_empty() {
            return Err("SSH remote URL is missing host.".to_string());
        }
        if let Some((userinfo, host)) = authority.split_once('@') {
            if userinfo.contains(':') || userinfo.is_empty() || host.is_empty() {
                return Err(
                    "Remote URL rejected: embedded password in SSH URL is forbidden.".to_string(),
                );
            }
        }
        return Ok(trimmed.to_string());
    }

    if lower.starts_with("git@") {
        if trimmed.chars().any(|c| c.is_whitespace()) {
            return Err("SSH remote URL cannot contain whitespace.".to_string());
        }
        let Some((user, host_and_path)) = trimmed.split_once('@') else {
            return Err("Invalid git@ SSH remote URL.".to_string());
        };
        if user.contains(':') || !host_and_path.contains(':') {
            return Err(
                "Invalid git@ SSH URL (expected git@host:owner/repo.git without embedded password)."
                    .to_string(),
            );
        }
        return Ok(trimmed.to_string());
    }

    if let Some(scheme_pos) = trimmed.find("://") {
        let rest = &trimmed[scheme_pos + 3..];
        let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
        if authority.contains('@') {
            return Err(
                "Remote URL rejected: embedded credentials before '@' are forbidden.".to_string(),
            );
        }
        return Err(
            "Remote URL must be https://, git@, ssh://, or an existing local bare repo path."
                .to_string(),
        );
    }

    if let Some((before_at, _)) = trimmed.split_once('@') {
        if !before_at.contains('\\') && !before_at.contains('/') && before_at.contains(':') {
            return Err(
                "Remote URL rejected: embedded credentials are forbidden.".to_string(),
            );
        }
    }

    if std::path::Path::new(trimmed).exists() {
        return Ok(trimmed.to_string());
    }

    Err(
        "Remote URL must be https://, git@, ssh://, or an existing local bare repo path."
            .to_string(),
    )
}

/// Encode a non-secret `TD1:<base64url>` join code for connecting another device.
pub fn encode_sync_join_code(
    remote_url: &str,
    branch: &str,
    suggested_role: &str,
) -> Result<String, String> {
    let clean_url = validate_safe_remote_url(remote_url)?;
    let clean_branch = if branch.trim().is_empty() {
        "main".to_string()
    } else {
        validate_branch_name(branch)?
    };
    let clean_role = {
        let r = suggested_role.trim();
        if r.is_empty() {
            "personal-pc".to_string()
        } else {
            r.to_string()
        }
    };
    let payload = SyncJoinPayload {
        version: 1,
        remote_url: clean_url,
        branch: clean_branch,
        suggested_role: clean_role,
    };
    let json = serde_json::to_vec(&payload).map_err(|e| format!("Failed to encode join code: {e}"))?;
    Ok(format!("{SYNC_JOIN_PREFIX}{}", base64url_encode(&json)))
}

/// Decode and strictly validate a `TD1:<base64url>` join code.
pub fn decode_sync_join_code(code: &str) -> Result<SyncJoinInfo, String> {
    let trimmed = code.trim();
    let Some(encoded) = trimmed.strip_prefix(SYNC_JOIN_PREFIX) else {
        return Err("Sync join code must start with 'TD1:'.".to_string());
    };
    let raw = base64url_decode(encoded)?;
    let payload: SyncJoinPayload = serde_json::from_slice(&raw)
        .map_err(|e| format!("Corrupt sync join code payload: {e}"))?;
    if payload.version != 1 {
        return Err(format!(
            "Unsupported sync join code version: {}",
            payload.version
        ));
    }
    let clean_url = validate_safe_remote_url(&payload.remote_url)?;
    let clean_branch = validate_branch_name(&payload.branch)?;
    let clean_role = {
        let r = payload.suggested_role.trim();
        if r.is_empty() {
            "personal-pc".to_string()
        } else {
            r.to_string()
        }
    };
    let canonical = encode_sync_join_code(&clean_url, &clean_branch, &clean_role)?;
    Ok(SyncJoinInfo {
        code: canonical,
        remote_url: clean_url,
        branch: clean_branch,
        suggested_role: clean_role,
    })
}

pub(crate) fn is_forbidden_ai_header_name(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "authorization"
            | "proxy-authorization"
            | "x-api-key"
            | "api-key"
            | "apikey"
            | "x-auth-token"
            | "cookie"
            | "set-cookie"
    ) || lower.contains("authorization")
        || lower.contains("api-key")
        || lower.contains("api_key")
        || lower.contains("apikey")
}

fn contains_token_boundary_sk_prefix(lower: &str) -> bool {
    let bytes = lower.as_bytes();
    let mut i = 0;
    while i + 3 <= bytes.len() {
        if &bytes[i..i + 3] == b"sk-" {
            let preceded_by_alnum = i > 0 && bytes[i - 1].is_ascii_alphanumeric();
            if !preceded_by_alnum {
                return true;
            }
        }
        i += 1;
    }
    false
}

pub(crate) fn contains_forbidden_ai_secret_value(raw: &str) -> bool {
    let lower = raw.to_ascii_lowercase();
    const FORBIDDEN_NEEDLES: &[&str] = &[
        "ghp_",
        "gho_",
        "ghu_",
        "ghs_",
        "ghr_",
        "github_pat_",
        "glpat-",
        "bearer ",
        "basic ",
        "authorization",
        "x-api-key",
        "api_key=",
        "apikey=",
        "token=",
        "access_token=",
        "password=",
        "passwd=",
        "secret=",
        "x-access-token",
        "oauth2:",
    ];
    if FORBIDDEN_NEEDLES.iter().any(|needle| lower.contains(needle)) {
        return true;
    }
    if contains_token_boundary_sk_prefix(&lower) {
        return true;
    }
    if let Some(scheme_pos) = raw.find("://") {
        let rest = &raw[scheme_pos + 3..];
        let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
        if authority.contains('@') {
            return true;
        }
    }
    !crate::sync::secret_scan::scan_text("ai_profile", raw).is_empty()
}

pub(crate) fn validate_safe_ai_profile_url(
    raw: &str,
    private_ai_only: bool,
) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("AI endpoint URL cannot be empty.".to_string());
    }
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("AI endpoint URL cannot contain whitespace or control characters.".to_string());
    }
    if contains_forbidden_ai_secret_value(trimmed) {
        return Err(
            "AI endpoint URL rejected: embedded credentials or API tokens are strictly forbidden."
                .to_string(),
        );
    }
    crate::ai_intake::validate_ai_endpoint(trimmed, private_ai_only)?;
    Ok(trimmed.trim_end_matches('/').to_string())
}

fn validate_ai_profile_headers(
    headers: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>, String> {
    let mut clean = BTreeMap::new();
    for (raw_k, raw_v) in headers {
        let k = raw_k.trim();
        let v = raw_v.trim();
        if k.is_empty() {
            return Err("AI profile custom header name cannot be empty.".to_string());
        }
        if k.chars().any(|c| c.is_control() || c.is_whitespace() || c == ':') {
            return Err(format!("Invalid AI profile header name: '{k}'"));
        }
        if v.chars().any(|c| c.is_control()) {
            return Err(format!("Invalid control characters in AI profile header '{k}'."));
        }
        if is_forbidden_ai_header_name(k) {
            return Err(format!(
                "AI profile header '{k}' rejected: authentication headers cannot be embedded in shareable profiles."
            ));
        }
        if contains_forbidden_ai_secret_value(v) {
            return Err(format!(
                "AI profile header '{k}' rejected: embedded credentials or tokens are strictly forbidden."
            ));
        }
        clean.insert(k.to_string(), v.to_string());
    }
    Ok(clean)
}

fn normalize_optional_ai_url(
    raw: Option<&str>,
    private_ai_only: bool,
) -> Result<Option<String>, String> {
    let Some(val) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    Ok(Some(validate_safe_ai_profile_url(val, private_ai_only)?))
}

fn validate_profile_text_field(label: &str, raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.chars().any(|c| c.is_control()) {
        return Err(format!("AI profile {label} contains invalid control characters."));
    }
    if contains_forbidden_ai_secret_value(trimmed) {
        return Err(format!(
            "AI profile {label} rejected: embedded credentials or tokens are strictly forbidden."
        ));
    }
    Ok(trimmed.to_string())
}

/// Encodes a non-secret `TDAI1:<base64url>` shareable AI profile code (strictly rejects embedded secrets).
pub fn encode_ai_profile_code(cfg: &AiConfig) -> Result<AiProfileInfo, String> {
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use base64::Engine;

    let profile_name = validate_profile_text_field("profile_name", &cfg.profile_name)?;
    let lan_base_url = normalize_optional_ai_url(cfg.lan_base_url.as_deref(), cfg.private_ai_only)?;
    let wan_base_url = normalize_optional_ai_url(cfg.wan_base_url.as_deref(), cfg.private_ai_only)?;
    if lan_base_url.is_none() && wan_base_url.is_none() {
        return Err("AI profile requires at least one LAN or WAN base URL.".to_string());
    }
    let model_raw = validate_profile_text_field("model", &cfg.model)?;
    let model = if model_raw.is_empty() {
        default_ai_model()
    } else {
        model_raw
    };
    let custom_headers = validate_ai_profile_headers(&cfg.custom_headers)?;

    let payload = AiProfilePayload {
        version: 1,
        profile_name: profile_name.clone(),
        lan_base_url: lan_base_url.clone(),
        wan_base_url: wan_base_url.clone(),
        model: model.clone(),
        custom_headers: custom_headers.clone(),
        private_ai_only: cfg.private_ai_only,
    };
    let json = serde_json::to_vec(&payload)
        .map_err(|e| format!("Failed to encode AI profile code: {e}"))?;
    let code = format!("{AI_PROFILE_PREFIX}{}", URL_SAFE_NO_PAD.encode(&json));

    Ok(AiProfileInfo {
        code,
        profile_name,
        lan_base_url,
        wan_base_url,
        model,
        custom_headers,
        private_ai_only: cfg.private_ai_only,
    })
}

/// Decodes and strictly validates a `TDAI1:<base64url>` shareable AI profile code.
pub fn decode_ai_profile_code(code: &str) -> Result<AiProfileInfo, String> {
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use base64::Engine;

    let trimmed = code.trim();
    let Some(encoded) = trimmed.strip_prefix(AI_PROFILE_PREFIX) else {
        return Err("AI profile code must start with 'TDAI1:'.".to_string());
    };
    let unpadded = encoded.trim().trim_end_matches('=');
    if unpadded.is_empty() {
        return Err("Empty AI profile code payload.".to_string());
    }
    let raw = URL_SAFE_NO_PAD
        .decode(unpadded)
        .map_err(|_| "Invalid base64url payload in AI profile code.".to_string())?;

    let raw_val: serde_json::Value = serde_json::from_slice(&raw)
        .map_err(|e| format!("Corrupt AI profile code payload: {e}"))?;
    let Some(obj) = raw_val.as_object() else {
        return Err("AI profile code payload must be a JSON object.".to_string());
    };
    for key in obj.keys() {
        let lower = key.trim().to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "api_key"
                | "apikey"
                | "secret"
                | "token"
                | "password"
                | "passwd"
                | "authorization"
                | "x-api-key"
                | "x_api_key"
        ) {
            return Err(format!(
                "AI profile code rejected: forbidden credential field '{key}' is not allowed."
            ));
        }
    }

    let payload: AiProfilePayload = serde_json::from_value(raw_val)
        .map_err(|e| format!("Invalid AI profile code structure: {e}"))?;
    if payload.version != 1 {
        return Err(format!(
            "Unsupported AI profile code version: {}",
            payload.version
        ));
    }

    let cfg = AiConfig {
        profile_name: payload.profile_name,
        lan_base_url: payload.lan_base_url,
        wan_base_url: payload.wan_base_url,
        model: payload.model,
        custom_headers: payload.custom_headers,
        private_ai_only: payload.private_ai_only,
        from_sidecar: false,
        timeout_secs: default_ai_timeout_secs(),
    };
    encode_ai_profile_code(&cfg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_config_tolerant_theme_and_seasonal_ui() {
        let raw = r#"{"theme":"ins","lang":"en","seasonal_ui":"not-a-bool","seasonal_preview":"tet"}"#;
        let cfg: AppConfig = serde_json::from_str(raw).expect("tolerant parse");
        assert_eq!(cfg.theme, "ins");
        assert_eq!(cfg.lang, "en");
        assert!(cfg.seasonal_ui, "invalid seasonal_ui must safely default to true");
        assert_eq!(cfg.seasonal_preview.as_deref(), Some("tet"));

        let bad_theme = r#"{"theme":"rainbow-invalid","seasonal_ui":false}"#;
        let cfg2: AppConfig = serde_json::from_str(bad_theme).expect("invalid theme fallback");
        assert_eq!(cfg2.theme, "dark");
        assert!(!cfg2.seasonal_ui);
        assert_eq!(cfg2.seasonal_preview, None);
    }

    #[test]
    fn sync_join_code_roundtrip_and_strict_secret_rejection() {
        let code = encode_sync_join_code(
            "https://github.com/example-user/TaskDock-Data.git",
            "main",
            "personal-pc",
        )
        .expect("valid https url encodes");
        assert!(code.starts_with("TD1:"));
        assert!(!code.contains('='), "URL-safe base64 should omit padding");

        let decoded = decode_sync_join_code(&code).expect("valid code decodes");
        assert_eq!(decoded.remote_url, "https://github.com/example-user/TaskDock-Data.git");
        assert_eq!(decoded.branch, "main");
        assert_eq!(decoded.suggested_role, "personal-pc");
        assert_eq!(decoded.code, code);

        // SSH git@ format also works cleanly.
        let ssh_code = encode_sync_join_code(
            "git@github.com:example-user/TaskDock-Data.git",
            "main",
            "work-pc",
        )
        .expect("valid git@ url encodes");
        let ssh_decoded = decode_sync_join_code(&ssh_code).expect("valid git@ decodes");
        assert_eq!(ssh_decoded.remote_url, "git@github.com:example-user/TaskDock-Data.git");
        assert_eq!(ssh_decoded.suggested_role, "work-pc");

        // Strictly reject embedded credentials and tokens.
        let fake_ghp = format!("https://{}_{}@github.com/u/r.git", "ghp", "A1b2C3d4E5f6G7h8I9j0K1l2M3n4");
        let fake_gho = format!("https://github.com/u/r.git?x={}_abc123", "gho");
        let fake_pat = format!("https://github.com/u/{}_abc1234567890.git", "github_pat");
        let bad_urls = [
            "https://user:pass@github.com/example/repo.git".to_string(),
            "https://token@github.com/example/repo.git".to_string(),
            "ssh://user:pass@github.com/example/repo.git".to_string(),
            "https://github.com/example/repo.git?token=secret123".to_string(),
            "https://github.com/example/repo.git?access_token=abc".to_string(),
            "http://github.com/example/repo.git".to_string(),
            fake_ghp,
            fake_gho,
            fake_pat,
        ];
        for bad in &bad_urls {
            assert!(
                encode_sync_join_code(bad, "main", "personal-pc").is_err(),
                "must reject unsafe url: {bad}"
            );
            // Also verify forged TD1: payload containing bad URL is rejected on decode!
            let forged_payload = SyncJoinPayload {
                version: 1,
                remote_url: bad.clone(),
                branch: "main".to_string(),
                suggested_role: "personal-pc".to_string(),
            };
            let forged_code = format!(
                "TD1:{}",
                base64url_encode(&serde_json::to_vec(&forged_payload).unwrap())
            );
            assert!(
                decode_sync_join_code(&forged_code).is_err(),
                "decode must reject forged unsafe url: {bad}"
            );
        }

        // Reject invalid prefix and branch injection.
        assert!(decode_sync_join_code("TD2:abc").is_err());
        assert!(encode_sync_join_code("https://github.com/u/r.git", "--upload-pack=evil", "work-pc").is_err());
    }

    #[test]
    fn app_config_defaults_and_ai_config_tolerance() {
        // Legacy v0.2.0 config JSON without ai / local_api fields must parse cleanly.
        let legacy = r#"{"theme":"dark","lang":"vi"}"#;
        let cfg: AppConfig = serde_json::from_str(legacy).expect("legacy v0.2 config parses");
        assert!(cfg.local_api_enabled);
        assert_eq!(cfg.local_api_port, DEFAULT_LOCAL_API_PORT);
        assert!(cfg.ai.private_ai_only);
        assert_eq!(cfg.ai.model, DEFAULT_AI_MODEL);
        assert_eq!(cfg.ai.timeout_secs, DEFAULT_AI_TIMEOUT_SECS);
        assert!(!cfg.ai.from_sidecar);
        assert!(!cfg.ai.has_endpoint());

        // Invalid boolean type in private_ai_only must fail-safe to true.
        let weird = r#"{"ai":{"private_ai_only":"nope","model":"custom-4b"}}"#;
        let cfg2: AppConfig = serde_json::from_str(weird).expect("tolerant ai parse");
        assert!(cfg2.ai.private_ai_only);
        assert_eq!(cfg2.ai.model, "custom-4b");
    }

    #[test]
    fn ai_profile_code_roundtrip_and_strict_secret_rejection() {
        use base64::engine::general_purpose::URL_SAFE_NO_PAD;
        use base64::Engine;

        let mut headers = BTreeMap::new();
        headers.insert("x-gateway-mode".to_string(), "internal".to_string());
        let cfg = AiConfig {
            profile_name: "Team Local AI".to_string(),
            lan_base_url: Some("http://192.168.1.10:8443/v1/".to_string()),
            wan_base_url: Some("https://ai-gateway.example.com/v1".to_string()),
            model: "Qwen3.5-4B".to_string(),
            custom_headers: headers,
            private_ai_only: true,
            from_sidecar: false,
            timeout_secs: 45,
        };

        let encoded = encode_ai_profile_code(&cfg).expect("valid profile encodes");
        assert!(encoded.code.starts_with("TDAI1:"));
        assert!(!encoded.code.contains('='));
        assert_eq!(
            encoded.lan_base_url.as_deref(),
            Some("http://192.168.1.10:8443/v1")
        );

        let decoded = decode_ai_profile_code(&encoded.code).expect("valid profile decodes");
        assert_eq!(decoded, encoded);

        // Hostname containing "task-" (has substring "sk-" mid-word) must NOT be falsely rejected!
        let task_host_cfg = AiConfig {
            lan_base_url: Some("https://task-gateway.example.com/v1".to_string()),
            ..AiConfig::default()
        };
        assert!(encode_ai_profile_code(&task_host_cfg).is_ok());

        // Reject embedded credentials in URLs.
        let fake_sk = format!("{}-{}", "sk", "test1234567890abcdefghijklmnop");
        let fake_ghp = format!("{}_{}", "ghp", "A1b2C3d4E5f6G7h8I9j0K1l2M3n4");
        let fake_gho = format!("{}_{}", "gho", "Z9y8X7w6V5u4T3s2R1q0P9o8N7m6");
        for bad_url in [
            "http://user:pass@192.168.1.10:8443/v1".to_string(),
            format!("https://ai.example.com/v1?k={fake_sk}"),
            format!("https://ai.example.com/v1?t={fake_ghp}"),
            format!("https://ai.example.com/v1?t={fake_gho}"),
            "https://ai.example.com/v1?Authorization=abc".to_string(),
            "https://ai.example.com/v1?X-API-Key=abc".to_string(),
        ] {
            let bad_cfg = AiConfig {
                lan_base_url: Some(bad_url.clone()),
                ..AiConfig::default()
            };
            assert!(
                encode_ai_profile_code(&bad_cfg).is_err(),
                "must reject unsafe AI url: {bad_url}"
            );
        }

        // Reject auth headers and secret header values.
        for (hk, hv) in [
            ("Authorization", "Bearer abc123"),
            ("X-API-Key", "my-secret-key"),
            ("X-Custom", "Bearer secret-token-123"),
            ("X-Custom", &fake_sk),
            ("X-Custom", &fake_ghp),
        ] {
            let mut bad_headers = BTreeMap::new();
            bad_headers.insert(hk.to_string(), hv.to_string());
            let bad_cfg = AiConfig {
                lan_base_url: Some("http://192.168.1.10:8443/v1".to_string()),
                custom_headers: bad_headers,
                ..AiConfig::default()
            };
            assert!(
                encode_ai_profile_code(&bad_cfg).is_err(),
                "must reject unsafe header {hk}: {hv}"
            );
        }

        // Reject forged TDAI1 payload containing top-level api_key field.
        let forged_json = r#"{"version":1,"lan_base_url":"http://192.168.1.10:8443/v1","api_key":"secret-leaked"}"#;
        let forged_code = format!("TDAI1:{}", URL_SAFE_NO_PAD.encode(forged_json.as_bytes()));
        assert!(decode_ai_profile_code(&forged_code).is_err());

        // Reject public cloud host when private_ai_only == true.
        let cloud_cfg = AiConfig {
            wan_base_url: Some("https://api.openai.com/v1".to_string()),
            private_ai_only: true,
            ..AiConfig::default()
        };
        assert!(encode_ai_profile_code(&cloud_cfg).is_err());

        // Reject bad prefix / version / empty endpoints.
        assert!(decode_ai_profile_code("TD1:abc").is_err());
        assert!(encode_ai_profile_code(&AiConfig::default()).is_err());
    }
}

