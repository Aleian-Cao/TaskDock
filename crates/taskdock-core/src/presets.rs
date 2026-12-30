use crate::models::{
    now_utc_iso, Cluster, JobAction, JobDef, JobKind, JobSchedule, RiskTier,
};

/// Neutral sample presets shipped with the Public Hub repository.
/// Contains zero private paths, credentials, or internal project names.
pub fn neutral_demo_clusters(host: &str) -> Vec<Cluster> {
    let now = now_utc_iso();
    vec![Cluster {
        id: "demo-general".to_string(),
        slug: "demo-general".to_string(),
        name: "Getting Started".to_string(),
        description: "Sample cluster. Connect your Private Hub folder in Settings to sync your real workspace.".to_string(),
        color: "#0ea5e9".to_string(),
        sort_order: 0,
        updated_at_utc: now,
        updated_by_host: host.to_string(),
        deleted_at_utc: None,
    }]
}

pub fn neutral_demo_jobs(host: &str) -> Vec<JobDef> {
    let now = now_utc_iso();
    vec![
        JobDef {
            id: "demo-daily-standup".to_string(),
            slug: "daily-standup-check".to_string(),
            name: "Daily Standup Check".to_string(),
            description: "Neutral reminder template: reviews top 3 open priorities every weekday morning.".to_string(),
            cluster_id: Some("demo-general".to_string()),
            enabled: false,
            timezone: "Asia/Ho_Chi_Minh".to_string(),
            schedule: JobSchedule::Weekly {
                weekdays: vec![1, 2, 3, 4, 5],
                hour: 9,
                minute: 0,
            },
            kind: JobKind::ReminderOnly,
            risk_tier: RiskTier::G2,
            auto_run: false,
            allowed_hosts: vec!["all".to_string()],
            create_todo_on_trigger: true,
            todo_title_template: Some("Review top 3 priorities for today".to_string()),
            action: JobAction {
                copy_prompt: Some("Summarize my open tasks due today and highlight any overdue items.".to_string()),
                ..Default::default()
            },
            last_triggered_slot: None,
            last_run_at_utc: None,
            last_run_status: None,
            snoozed_until_utc: None,
            updated_at_utc: now.clone(),
            updated_by_host: host.to_string(),
            deleted_at_utc: None,
        },
        JobDef {
            id: "demo-weekly-backup".to_string(),
            slug: "weekly-local-backup".to_string(),
            name: "Weekly Local Backup Script".to_string(),
            description: "Neutral Zero-LLM script template using ${BACKUP_DIR} from local-vars.json.".to_string(),
            cluster_id: Some("demo-general".to_string()),
            enabled: false,
            timezone: "Asia/Ho_Chi_Minh".to_string(),
            schedule: JobSchedule::Weekly {
                weekdays: vec![1],
                hour: 8,
                minute: 30,
            },
            kind: JobKind::ZeroLlmScript,
            risk_tier: RiskTier::G1,
            auto_run: false,
            allowed_hosts: vec!["all".to_string()],
            create_todo_on_trigger: false,
            todo_title_template: None,
            action: JobAction {
                command: Some("${PYTHON_EXE}".to_string()),
                args: vec!["-c".to_string(), "print('OK: backup check complete')".to_string()],
                working_dir: Some("${BACKUP_DIR}".to_string()),
                timeout_secs: 120,
                ..Default::default()
            },
            last_triggered_slot: None,
            last_run_at_utc: None,
            last_run_status: None,
            snoozed_until_utc: None,
            updated_at_utc: now,
            updated_by_host: host.to_string(),
            deleted_at_utc: None,
        },
    ]
}

