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
    pub done_today: usize,
    pub total_open: usize,
    pub missed_jobs: usize,
    pub running_jobs: usize,
    pub reminder_ready: usize,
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
}

