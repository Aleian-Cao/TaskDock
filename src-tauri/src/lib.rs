mod toast;
mod win32_dock;

use chrono::{Duration as ChronoDuration, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use taskdock_core::ai_intake::{check_ai_health, extract_tasks_with_ai, validate_ai_endpoint};
use taskdock_core::config::{
    db_path, load_app_config, load_local_vars, local_api_discovery_path, save_app_config,
    save_local_vars,
};
use taskdock_core::db::Database;
use taskdock_core::dpapi::{
    clear_ai_api_key as dpapi_clear_ai_api_key, has_ai_api_key, load_ai_api_key,
    save_ai_api_key as dpapi_save_ai_api_key,
};
use taskdock_core::local_api::{
    mark_discovery_stopped, offline_local_api_info, rotate_discovery_token_offline,
    start_local_api_server, LocalApiContext, LocalApiHandle,
};
use taskdock_core::mirror::{export_all, import_all_lww};
use taskdock_core::models::{
    decode_ai_profile_code, decode_sync_join_code, encode_ai_profile_code, encode_sync_join_code,
    now_utc_iso, slugify, validate_safe_remote_url, AiConfig, AiHealthReport, AiProfileInfo,
    AppConfig, Cluster, CommitIntakeItem, CommitIntakeResult, DashboardCounts, IntakeInput,
    IntakeResult, JobDef, JobKind, JobNextInfo, LocalApiInfo, LocalVars, Priority, RiskTier,
    RunRecord, RunStatus, RunTrigger, SyncDiagnostics, SyncJoinInfo, TodoItem, TodoStatus,
    UndoEntry, DEFAULT_AI_MODEL,
};
use taskdock_core::presets::{neutral_demo_clusters, neutral_demo_jobs};
use taskdock_core::runner::{resolve_vars, run_zero_llm_job};
use taskdock_core::scheduler::{
    format_dual_time_local, is_host_allowed, missed_slots_between, next_occurrence_after,
    tomorrow_morning_vn_utc, vn_today_str,
};
use taskdock_core::sync::git_sync::{
    clone_private_hub, current_branch, get_origin_url, inspect_sync_diagnostics, set_origin_url,
    GitSyncProvider,
};
use taskdock_core::sync::{SyncProvider, SyncReport, SyncStatusCode};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, Position, RunEvent, Size, State,
    WindowEvent,
};
use tauri_plugin_autostart::ManagerExt as AutostartExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use toast::{notify, UiAlert};
use uuid::Uuid;

const PILL_LABEL: &str = "pill";
const POPOVER_LABEL: &str = "popover";
const MAIN_LABEL: &str = "main";

const PILL_LOGICAL_W: f64 = 360.0;
const PILL_LOGICAL_H: f64 = 44.0;
const POPOVER_LOGICAL_W: f64 = 424.0;
const POPOVER_LOGICAL_H: f64 = 540.0;
const EDGE_MARGIN_LOGICAL: f64 = 12.0;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub counts: DashboardCounts,
    pub clusters: Vec<Cluster>,
    pub todos: Vec<TodoItem>,
    pub jobs: Vec<JobDef>,
    pub job_next: Vec<JobNextInfo>,
    pub runs: Vec<RunRecord>,
    pub missed_runs: Vec<RunRecord>,
    pub active_run_ids: Vec<String>,
    pub config: AppConfig,
    pub remote_url: Option<String>,
    pub last_sync: Option<SyncReport>,
    pub now_vn: String,
    pub now_local: String,
    pub today_vn: String,
    pub shortcut_warning: Option<String>,
    pub data_dir_valid: bool,
    pub sync_diagnostics: SyncDiagnostics,
    pub ai_configured: bool,
    pub ai_has_api_key: bool,
    pub ai_private_only: bool,
    pub ai_profile_name: String,
    pub local_api_port: Option<u16>,
    pub local_api_base_url: Option<String>,
    pub local_api_discovery_path: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct RunLogEvent {
    run_id: String,
    job_id: String,
    stream: String,
    line: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TodoInput {
    pub id: Option<String>,
    pub cluster_id: String,
    pub title: String,
    pub notes: Option<String>,
    pub priority: Option<String>,
    pub due_date: Option<String>,
    pub due_time_vn: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClusterInput {
    pub id: Option<String>,
    pub name: String,
    pub description: Option<String>,
    pub color: Option<String>,
}

pub struct AppState {
    db: Arc<Mutex<Database>>,
    config: Arc<Mutex<AppConfig>>,
    local_api: Arc<Mutex<Option<LocalApiHandle>>>,
    active_runs: Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>,
    running_job_meta: Arc<Mutex<HashMap<String, String>>>,
    sync_dirty_at: Arc<Mutex<Option<Instant>>>,
    last_sync: Arc<Mutex<Option<SyncReport>>>,
    shortcut_warning: Arc<Mutex<Option<String>>>,
    tray_dock_item: Mutex<Option<MenuItem<tauri::Wry>>>,
    popover_dismiss_locked: AtomicBool,
    pill_manual_hidden: AtomicBool,
    pill_hidden_by_fullscreen: AtomicBool,
    quitting: AtomicBool,
}

fn data_dir_opt(cfg: &AppConfig) -> Option<PathBuf> {
    cfg.data_dir
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
}

fn mark_dirty_and_export(state: &AppState) {
    let cfg = state.config.lock().map(|g| g.clone()).unwrap_or_default();
    if let Some(dir) = data_dir_opt(&cfg) {
        if dir.is_dir() {
            if let Ok(db) = state.db.lock() {
                let _ = export_all(&db, &dir);
            }
            if let Ok(mut dirty) = state.sync_dirty_at.lock() {
                *dirty = Some(Instant::now());
            }
        }
    }
}

fn emit_refresh(app: &AppHandle) {
    let _ = app.emit("taskdock-changed", ());
}

fn stop_local_api(state: &AppState) {
    if let Ok(mut guard) = state.local_api.lock() {
        if let Some(handle) = guard.take() {
            handle.stop();
        }
    }
}

fn sync_local_api_lifecycle(app: &AppHandle, enabled: bool, preferred_port: u16) {
    let state = app.state::<AppState>();
    let discovery_path = local_api_discovery_path();

    // Always stop any prior instance cleanly before re-binding or disabling.
    stop_local_api(&state);

    if !enabled {
        mark_discovery_stopped(&discovery_path, false);
        return;
    }

    let app_for_mut = app.clone();
    let on_mutation: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
        let st = app_for_mut.state::<AppState>();
        mark_dirty_and_export(&st);
        emit_refresh(&app_for_mut);
    });

    let app_for_sync = app.clone();
    let on_sync: Arc<dyn Fn(SyncReport) + Send + Sync> = Arc::new(move |report| {
        let st = app_for_sync.state::<AppState>();
        if let Ok(mut ls) = st.last_sync.lock() {
            *ls = Some(report);
        }
        if let Ok(mut dirty) = st.sync_dirty_at.lock() {
            *dirty = None;
        }
        emit_refresh(&app_for_sync);
    });

    let ctx = LocalApiContext {
        db: Arc::clone(&state.db),
        config: Arc::clone(&state.config),
        preferred_port,
        discovery_path: discovery_path.clone(),
        on_mutation,
        on_sync: Some(on_sync),
        api_key_override: None,
    };

    match start_local_api_server(ctx) {
        Ok(handle) => {
            if let Ok(mut guard) = state.local_api.lock() {
                *guard = Some(handle);
            }
        }
        Err(_) => {
            mark_discovery_stopped(&discovery_path, true);
        }
    }
}

fn build_snapshot(state: &AppState) -> Result<Snapshot, String> {
    let cfg = state.config.lock().map(|g| g.clone()).unwrap_or_default();
    let now = Utc::now();
    let (now_vn, now_local) = format_dual_time_local(now);
    let today_vn = vn_today_str(now);
    let data_dir = data_dir_opt(&cfg);
    let local_vars = load_local_vars(
        data_dir.as_deref(),
        &cfg.machine_role,
        &cfg.machine_name,
    );
    let last_sync = state.last_sync.lock().ok().and_then(|g| g.clone());
    let shortcut_warning = state.shortcut_warning.lock().ok().and_then(|g| g.clone());
    let active_run_ids: Vec<String> = state
        .active_runs
        .lock()
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default();

    let (counts, clusters, todos, jobs, runs, missed_runs) = {
        let db = state.db.lock().map_err(|_| "DB lock poisoned".to_string())?;
        (
            db.compute_counts(now)?,
            db.list_clusters(false)?,
            db.list_todos(false)?,
            db.list_jobs(false)?,
            db.list_runs(80)?,
            db.list_missed_runs()?,
        )
    };
    let sync_diagnostics = inspect_sync_diagnostics(data_dir.as_deref(), &local_vars, &jobs);
    let data_dir_valid = sync_diagnostics.data_dir_valid;
    let remote_url = sync_diagnostics.remote_url.clone();
    let missed_by_job: HashMap<String, String> = missed_runs
        .iter()
        .filter_map(|r| r.slot_key.clone().map(|k| (r.job_id.clone(), k)))
        .collect();

    let job_next: Vec<JobNextInfo> = jobs
        .iter()
        .map(|j| {
            let next_dt = next_occurrence_after(j, now);
            let (next_vn, next_loc) = next_dt
                .map(format_dual_time_local)
                .map(|(v, l)| (Some(v), Some(l)))
                .unwrap_or((None, None));
            let missed_slot = missed_by_job.get(&j.id).cloned();
            JobNextInfo {
                job_id: j.id.clone(),
                next_run_utc: next_dt.map(|d| d.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)),
                next_run_vn: next_vn,
                next_run_local: next_loc,
                host_allowed: is_host_allowed(j, &cfg.machine_role, &cfg.machine_name),
                is_missed: missed_slot.is_some(),
                missed_slot_key: missed_slot,
            }
        })
        .collect();

    let ai_has_api_key = has_ai_api_key();
    let ai_configured = ai_has_api_key && cfg.ai.has_endpoint();
    let ai_private_only = cfg.ai.private_ai_only;
    let ai_profile_name = cfg.ai.profile_name.clone();
    let (local_api_port, local_api_base_url) = state
        .local_api
        .lock()
        .ok()
        .and_then(|guard| {
            guard.as_ref().and_then(|h| {
                if h.is_running() {
                    Some((Some(h.port()), Some(h.base_url())))
                } else {
                    None
                }
            })
        })
        .unwrap_or((None, None));
    let local_api_discovery_path = local_api_discovery_path().to_string_lossy().into_owned();

    Ok(Snapshot {
        counts,
        clusters,
        todos,
        jobs,
        job_next,
        runs,
        missed_runs,
        active_run_ids,
        config: cfg,
        remote_url,
        last_sync,
        now_vn,
        now_local,
        today_vn,
        shortcut_warning,
        data_dir_valid,
        sync_diagnostics,
        ai_configured,
        ai_has_api_key,
        ai_private_only,
        ai_profile_name,
        local_api_port,
        local_api_base_url,
        local_api_discovery_path,
    })
}

fn spawn_script_run(
    app: AppHandle,
    job: JobDef,
    trigger: RunTrigger,
    slot_key: Option<String>,
) -> Result<String, String> {
    let state = app.state::<AppState>();
    let cfg = state.config.lock().map(|g| g.clone()).unwrap_or_default();
    let local_vars = load_local_vars(
        data_dir_opt(&cfg).as_deref(),
        &cfg.machine_role,
        &cfg.machine_name,
    );

    let placeholder_id = Uuid::new_v4().to_string();
    let cancel_flag = Arc::new(AtomicBool::new(false));
    let running_rec = RunRecord {
        id: placeholder_id.clone(),
        job_id: job.id.clone(),
        job_name: job.name.clone(),
        slot_key: slot_key.clone(),
        trigger,
        status: RunStatus::Running,
        started_at_utc: now_utc_iso(),
        ended_at_utc: None,
        duration_ms: 0,
        summary_vi: "Đang thực thi script Zero-LLM…".into(),
        summary_en: "Running Zero-LLM script…".into(),
        exit_code: None,
        log_excerpt: String::new(),
        host_name: cfg.machine_name.clone(),
    };

    {
        let db = state.db.lock().map_err(|_| "DB lock poisoned".to_string())?;
        db.insert_run(&running_rec)?;
    }
    if let Ok(mut active) = state.active_runs.lock() {
        active.insert(placeholder_id.clone(), Arc::clone(&cancel_flag));
    }
    if let Ok(mut meta) = state.running_job_meta.lock() {
        meta.insert(placeholder_id.clone(), job.id.clone());
    }
    emit_refresh(&app);

    let db_arc = Arc::clone(&state.db);
    let active_arc = Arc::clone(&state.active_runs);
    let meta_arc = Arc::clone(&state.running_job_meta);
    let cfg_arc = Arc::clone(&state.config);
    let dirty_arc = Arc::clone(&state.sync_dirty_at);
    let app_for_log = app.clone();
    let app_for_done = app.clone();
    let job_id_for_log = job.id.clone();
    let run_id_for_log = placeholder_id.clone();
    let host_name = cfg.machine_name.clone();
    let toast_enabled = cfg.toast_enabled;

    thread::spawn(move || {
        let mut finished = run_zero_llm_job(
            &job,
            &local_vars,
            trigger,
            slot_key.clone(),
            &host_name,
            cancel_flag,
            move |stream, line| {
                let _ = app_for_log.emit(
                    "run-log",
                    &RunLogEvent {
                        run_id: run_id_for_log.clone(),
                        job_id: job_id_for_log.clone(),
                        stream: stream.to_string(),
                        line: line.to_string(),
                    },
                );
            },
        );
        // Keep stable run ID so UI tracking matches cleanly.
        finished.id = placeholder_id.clone();

        if let Ok(db) = db_arc.lock() {
            let _ = db.insert_run(&finished);
            if let Ok(Some(mut j)) = db.get_job(&job.id) {
                j.last_run_at_utc = finished.ended_at_utc.clone();
                j.last_run_status = Some(finished.status.as_str().to_string());
                if let Some(sk) = slot_key.as_deref() {
                    if j.last_triggered_slot.as_deref().map(|old| sk > old).unwrap_or(true) {
                        j.last_triggered_slot = Some(sk.to_string());
                    }
                }
                j.updated_at_utc = now_utc_iso();
                j.updated_by_host = host_name.clone();
                let _ = db.upsert_job(&j);
            }
            if let Ok(c) = cfg_arc.lock() {
                if let Some(dir) = data_dir_opt(&c) {
                    if dir.is_dir() {
                        let _ = export_all(&db, &dir);
                        if let Ok(mut d) = dirty_arc.lock() {
                            *d = Some(Instant::now());
                        }
                    }
                }
            }
        }
        if let Ok(mut active) = active_arc.lock() {
            active.remove(&placeholder_id);
        }
        if let Ok(mut meta) = meta_arc.lock() {
            meta.remove(&placeholder_id);
        }

        let is_vi = cfg_arc.lock().map(|c| c.lang != "en").unwrap_or(true);
        let body = if is_vi {
            finished.summary_vi.clone()
        } else {
            finished.summary_en.clone()
        };
        let kind = if finished.status == RunStatus::Success {
            "run_done"
        } else {
            "run_failed"
        };
        notify(
            &app_for_done,
            toast_enabled,
            UiAlert {
                id: Uuid::new_v4().to_string(),
                kind: kind.into(),
                job_id: Some(job.id.clone()),
                run_id: Some(placeholder_id),
                title: job.name.clone(),
                body,
            },
        );
        emit_refresh(&app_for_done);
    });

    Ok(running_rec.id)
}

fn create_todo_from_job(db: &Database, job: &JobDef, host: &str, due_date: &str) -> Result<(), String> {
    let cluster_id = job
        .cluster_id
        .clone()
        .or_else(|| db.list_clusters(false).ok().and_then(|v| v.first().map(|c| c.id.clone())))
        .unwrap_or_else(|| "default".to_string());
    let title = job
        .todo_title_template
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(&job.name)
        .to_string();
    let now = now_utc_iso();
    let todo = TodoItem {
        id: Uuid::new_v4().to_string(),
        cluster_id,
        title,
        notes: job.description.clone(),
        priority: Priority::High,
        status: TodoStatus::Open,
        due_date: Some(due_date.to_string()),
        due_time_vn: None,
        focus_date: None,
        source_job_id: Some(job.id.clone()),
        sort_order: 0,
        created_at_utc: now.clone(),
        completed_at_utc: None,
        updated_at_utc: now,
        updated_by_host: host.to_string(),
        deleted_at_utc: None,
    };
    db.upsert_todo(&todo)
}

fn trigger_reminder(app: &AppHandle, job: &JobDef, slot_key: Option<String>, cfg: &AppConfig) {
    let state = app.state::<AppState>();
    let today_vn = vn_today_str(Utc::now());
    let run = RunRecord {
        id: Uuid::new_v4().to_string(),
        job_id: job.id.clone(),
        job_name: job.name.clone(),
        slot_key: slot_key.clone(),
        trigger: RunTrigger::Scheduled,
        status: RunStatus::ReminderReady,
        started_at_utc: now_utc_iso(),
        ended_at_utc: None,
        duration_ms: 0,
        summary_vi: "Đã đến lịch nhắc. Bấm để xem prompt mẫu, mở thư mục hoặc hoãn rõ thời gian.".into(),
        summary_en: "Reminder ready. Click to copy prompt, open folder, or snooze clearly.".into(),
        exit_code: None,
        log_excerpt: String::new(),
        host_name: cfg.machine_name.clone(),
    };
    if let Ok(db) = state.db.lock() {
        let _ = db.insert_run(&run);
        if job.create_todo_on_trigger {
            let _ = create_todo_from_job(&db, job, &cfg.machine_name, &today_vn);
        }
        if let Ok(Some(mut j)) = db.get_job(&job.id) {
            if let Some(sk) = slot_key.as_deref() {
                if j.last_triggered_slot.as_deref().map(|old| sk > old).unwrap_or(true) {
                    j.last_triggered_slot = Some(sk.to_string());
                }
            }
            j.last_run_at_utc = Some(run.started_at_utc.clone());
            j.last_run_status = Some("reminder_ready".into());
            j.updated_at_utc = now_utc_iso();
            j.updated_by_host = cfg.machine_name.clone();
            let _ = db.upsert_job(&j);
        }
    }
    mark_dirty_and_export(&state);
    notify(
        app,
        cfg.toast_enabled,
        UiAlert {
            id: Uuid::new_v4().to_string(),
            kind: "reminder".into(),
            job_id: Some(job.id.clone()),
            run_id: Some(run.id),
            title: job.name.clone(),
            body: if cfg.lang == "en" {
                run.summary_en
            } else {
                run.summary_vi
            },
        },
    );
    emit_refresh(app);
}

fn evaluate_scheduler_tick(app: &AppHandle, is_startup_catchup: bool) {
    let state = app.state::<AppState>();
    let cfg = state.config.lock().map(|g| g.clone()).unwrap_or_default();
    let now = Utc::now();

    let (last_eval_utc, jobs) = {
        let Ok(db) = state.db.lock() else { return };
        let last_eval = db
            .get_meta("last_evaluated_utc")
            .ok()
            .flatten()
            .and_then(|s| taskdock_core::models::parse_utc(&s));
        let jobs = db.list_jobs(false).unwrap_or_default();
        let _ = db.set_meta(
            "last_evaluated_utc",
            &now.to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        );
        (last_eval, jobs)
    };

    let Some(from_utc) = last_eval_utc else {
        // First run: establish baseline without retroactively flagging historical missed slots.
        return;
    };

    let gap_secs = (now - from_utc).num_seconds();
    // If startup or resumed from sleep (> 3 minutes gap), flag older slots as MISSED instead of auto-flooding!
    let treat_as_missed = is_startup_catchup || gap_secs > 180;

    let mut changed_any = false;
    for job in jobs {
        if !job.enabled || !is_host_allowed(&job, &cfg.machine_role, &cfg.machine_name) {
            continue;
        }
        let slots = missed_slots_between(&job, from_utc, now, 7);
        if slots.is_empty() {
            continue;
        }
        for (slot_key, scheduled_utc) in slots {
            let age_secs = (now - scheduled_utc).num_seconds();
            let already_seen = state
                .db
                .lock()
                .ok()
                .and_then(|db| db.has_run_for_slot(&job.id, &slot_key).ok())
                .unwrap_or(false);
            if already_seen {
                continue;
            }
            if treat_as_missed && age_secs > 180 {
                // Record MISSED — never auto-flood scripts after sleep/wake!
                let missed = RunRecord {
                    id: Uuid::new_v4().to_string(),
                    job_id: job.id.clone(),
                    job_name: job.name.clone(),
                    slot_key: Some(slot_key.clone()),
                    trigger: RunTrigger::Scheduled,
                    status: RunStatus::Missed,
                    started_at_utc: scheduled_utc.to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
                    ended_at_utc: None,
                    duration_ms: 0,
                    summary_vi: format!(
                        "Bị lỡ khung giờ {} (máy đang tắt hoặc ngủ). Bấm 'Chạy bù' hoặc 'Bỏ qua lần này'.",
                        format_dual_time_local(scheduled_utc).0
                    ),
                    summary_en: format!(
                        "Missed scheduled slot {} (PC was asleep or off). Click 'Run catch-up' or 'Skip'.",
                        format_dual_time_local(scheduled_utc).0
                    ),
                    exit_code: None,
                    log_excerpt: String::new(),
                    host_name: cfg.machine_name.clone(),
                };
                if let Ok(db) = state.db.lock() {
                    let _ = db.insert_run(&missed);
                    if let Ok(Some(mut j)) = db.get_job(&job.id) {
                        j.last_triggered_slot = Some(slot_key);
                        j.updated_at_utc = now_utc_iso();
                        j.updated_by_host = cfg.machine_name.clone();
                        let _ = db.upsert_job(&j);
                    }
                }
                changed_any = true;
                notify(
                    app,
                    cfg.toast_enabled,
                    UiAlert {
                        id: Uuid::new_v4().to_string(),
                        kind: "missed".into(),
                        job_id: Some(job.id.clone()),
                        run_id: Some(missed.id),
                        title: job.name.clone(),
                        body: if cfg.lang == "en" {
                            missed.summary_en
                        } else {
                            missed.summary_vi
                        },
                    },
                );
            } else {
                // Live due slot: obey G1/G2 & Zero-LLM invariant strictly.
                match job.kind {
                    JobKind::ZeroLlmScript => {
                        if job.risk_tier == RiskTier::G1 && job.auto_run {
                            let _ = spawn_script_run(app.clone(), job.clone(), RunTrigger::Scheduled, Some(slot_key));
                        } else {
                            trigger_reminder(app, &job, Some(slot_key), &cfg);
                        }
                    }
                    JobKind::Composite => {
                        if job.create_todo_on_trigger {
                            if let Ok(db) = state.db.lock() {
                                let _ = create_todo_from_job(&db, &job, &cfg.machine_name, &vn_today_str(now));
                            }
                        }
                        if job.risk_tier == RiskTier::G1 && job.auto_run {
                            let _ = spawn_script_run(app.clone(), job.clone(), RunTrigger::Scheduled, Some(slot_key));
                        } else {
                            trigger_reminder(app, &job, Some(slot_key), &cfg);
                        }
                    }
                    JobKind::ReminderOnly => {
                        trigger_reminder(app, &job, Some(slot_key), &cfg);
                    }
                }
                changed_any = true;
            }
        }
    }

    if changed_any {
        mark_dirty_and_export(&state);
        emit_refresh(app);
    }
}

fn position_pill(app: &AppHandle) {
    let Some(pill) = app.get_webview_window(PILL_LABEL) else {
        return;
    };
    let Ok(Some(monitor)) = app.primary_monitor() else {
        return;
    };
    let state = app.state::<AppState>();
    let (dock_mode, offset_x) = state
        .config
        .lock()
        .map(|c| (c.dock_mode.clone(), c.pill_offset_x))
        .unwrap_or_else(|_| ("taskbar_left".to_string(), 0));
    let work = monitor.work_area();
    let scale = monitor.scale_factor();
    let target_w = (PILL_LOGICAL_W * scale).round() as u32;
    let margin = (EDGE_MARGIN_LOGICAL * scale).round() as i32;

    let (x, y, target_h) = if dock_mode == "taskbar_left" {
        if let Some((tb_left, tb_top, tb_right, tb_bottom)) = win32_dock::get_taskbar_rect() {
            let tb_w = tb_right - tb_left;
            let tb_h = tb_bottom - tb_top;
            if tb_w > tb_h && tb_h >= 24 {
                let inset = (4.0 * scale).round() as i32;
                let edge_pad = (6.0 * scale).round() as i32;
                let h = (tb_h - inset).clamp(32, (52.0 * scale).round() as i32);
                let px = tb_left + edge_pad + (offset_x as f64 * scale).round() as i32;
                let py = tb_top + ((tb_h - h) / 2).max(0);
                (px, py, h as u32)
            } else {
                let h = (PILL_LOGICAL_H * scale).round() as u32;
                (
                    work.position.x + margin,
                    work.position.y + work.size.height as i32 - h as i32 - margin,
                    h,
                )
            }
        } else {
            let h = (PILL_LOGICAL_H * scale).round() as u32;
            (
                work.position.x + margin,
                work.position.y + work.size.height as i32 - h as i32 - margin,
                h,
            )
        }
    } else {
        let h = (PILL_LOGICAL_H * scale).round() as u32;
        (
            work.position.x + work.size.width as i32 - target_w as i32 - margin,
            work.position.y + work.size.height as i32 - h as i32 - margin,
            h,
        )
    };

    let _ = pill.set_size(Size::Physical(PhysicalSize::new(target_w, target_h)));
    let _ = pill.set_position(Position::Physical(PhysicalPosition::new(x, y)));
    if let Ok(hwnd) = pill.hwnd() {
        win32_dock::apply_pill_noactivate_styles(hwnd.0 as *mut std::ffi::c_void);
    }
}

fn position_popover(app: &AppHandle) {
    let Some(pop) = app.get_webview_window(POPOVER_LABEL) else {
        return;
    };
    let Ok(Some(monitor)) = app.primary_monitor() else {
        return;
    };
    let state = app.state::<AppState>();
    let (dock_mode, offset_x) = state
        .config
        .lock()
        .map(|c| (c.dock_mode.clone(), c.pill_offset_x))
        .unwrap_or_else(|_| ("taskbar_left".to_string(), 0));
    let work = monitor.work_area();
    let scale = monitor.scale_factor();
    let pop_w = ((POPOVER_LOGICAL_W * scale).round() as i32).min(work.size.width as i32 - 16);
    let pop_h = ((POPOVER_LOGICAL_H * scale).round() as i32).min(work.size.height as i32 - 24);
    let gap = (16.0 * scale).round() as i32;

    let (x, y) = if dock_mode == "taskbar_left" {
        let px = work.position.x + gap + (offset_x as f64 * scale).round() as i32;
        let py = work.position.y + work.size.height as i32 - pop_h - gap;
        (px, py)
    } else {
        let px = work.position.x + work.size.width as i32 - pop_w - gap;
        let py = work.position.y + work.size.height as i32 - pop_h - gap - (PILL_LOGICAL_H * scale).round() as i32;
        (px, py)
    };

    let clamped_x = x.clamp(work.position.x + 4, (work.position.x + work.size.width as i32 - pop_w - 4).max(work.position.x + 4));
    let clamped_y = y.clamp(work.position.y + 4, (work.position.y + work.size.height as i32 - pop_h - 4).max(work.position.y + 4));

    let _ = pop.set_size(Size::Physical(PhysicalSize::new(pop_w.max(300) as u32, pop_h.max(320) as u32)));
    let _ = pop.set_position(Position::Physical(PhysicalPosition::new(clamped_x, clamped_y)));
}

fn show_popover_window(app: &AppHandle) {
    position_popover(app);
    if let Some(pop) = app.get_webview_window(POPOVER_LABEL) {
        let _ = pop.show();
        let _ = pop.set_focus();
    }
}

fn hide_popover_window(app: &AppHandle) {
    if let Some(pop) = app.get_webview_window(POPOVER_LABEL) {
        let _ = pop.hide();
    }
}

fn toggle_popover_window(app: &AppHandle) {
    if let Some(pop) = app.get_webview_window(POPOVER_LABEL) {
        if pop.is_visible().unwrap_or(false) {
            hide_popover_window(app);
        } else {
            show_popover_window(app);
        }
    }
}

fn show_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window(MAIN_LABEL) {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
}

fn apply_dock_mode(app: &AppHandle, dock_mode: &str) {
    let mode = if dock_mode == "bottom_right" {
        "bottom_right"
    } else {
        "taskbar_left"
    };
    let state = app.state::<AppState>();
    if let Ok(mut cfg) = state.config.lock() {
        cfg.dock_mode = mode.to_string();
        let _ = save_app_config(&cfg);
    }
    if let Ok(guard) = state.tray_dock_item.lock() {
        if let Some(item) = guard.as_ref() {
            let label = if mode == "taskbar_left" {
                "Về góc phải nổi"
            } else {
                "Ghim góc trái Taskbar"
            };
            let _ = item.set_text(label);
        }
    }
    position_pill(app);
    if !state.pill_manual_hidden.load(Ordering::SeqCst) {
        if let Some(pill) = app.get_webview_window(PILL_LABEL) {
            if let Ok(hwnd) = pill.hwnd() {
                win32_dock::show_pill_noactivate(hwnd.0 as *mut std::ffi::c_void);
            }
        }
    }
    let _ = app.emit("pill-dock-changed", mode);
    emit_refresh(app);
}

fn start_pill_watchdog(app: AppHandle) {
    thread::spawn(move || {
        let mut last_tb_rect: Option<(i32, i32, i32, i32)> = win32_dock::get_taskbar_rect();
        loop {
            thread::sleep(Duration::from_millis(400));
            let state = app.state::<AppState>();
            if state.quitting.load(Ordering::SeqCst) {
                break;
            }
            let (dock_mode, hide_fs) = state
                .config
                .lock()
                .map(|c| (c.dock_mode.clone(), c.hide_on_fullscreen))
                .unwrap_or_else(|_| ("taskbar_left".into(), true));

            let Some(pill) = app.get_webview_window(PILL_LABEL) else {
                continue;
            };
            if state.pill_manual_hidden.load(Ordering::SeqCst) {
                continue;
            }

            let mut own_hwnds = Vec::new();
            for lbl in [PILL_LABEL, POPOVER_LABEL, MAIN_LABEL] {
                if let Some(w) = app.get_webview_window(lbl) {
                    if let Ok(h) = w.hwnd() {
                        own_hwnds.push(h.0 as isize);
                    }
                }
            }

            let fs_active = hide_fs && win32_dock::is_fullscreen_active(&own_hwnds);
            let was_hidden_fs = state.pill_hidden_by_fullscreen.load(Ordering::SeqCst);

            if fs_active {
                if !was_hidden_fs {
                    state.pill_hidden_by_fullscreen.store(true, Ordering::SeqCst);
                    let _ = pill.hide();
                }
                continue;
            } else if was_hidden_fs {
                state.pill_hidden_by_fullscreen.store(false, Ordering::SeqCst);
                if let Ok(h) = pill.hwnd() {
                    win32_dock::show_pill_noactivate(h.0 as *mut std::ffi::c_void);
                }
            }

            let cur_tb = win32_dock::get_taskbar_rect();
            if dock_mode == "taskbar_left" && cur_tb != last_tb_rect {
                last_tb_rect = cur_tb;
                position_pill(&app);
            }
            if dock_mode == "taskbar_left" && pill.is_visible().unwrap_or(false) {
                if let Ok(h) = pill.hwnd() {
                    win32_dock::keep_pill_topmost(h.0 as *mut std::ffi::c_void);
                }
            }
        }
    });
}

fn start_background_scheduler(app: AppHandle) {
    thread::spawn(move || {
        // Initial non-blocking startup pull & missed-run check.
        thread::sleep(Duration::from_millis(600));
        {
            let state = app.state::<AppState>();
            let cfg = state.config.lock().map(|c| c.clone()).unwrap_or_default();
            if let Some(dir) = data_dir_opt(&cfg) {
                if dir.join(".git").exists() {
                    let rep = {
                        if let Ok(db) = state.db.lock() {
                            Some(GitSyncProvider.pull_and_import(&db, &dir))
                        } else {
                            None
                        }
                    };
                    if let Some(r) = rep {
                        if let Ok(mut ls) = state.last_sync.lock() {
                            *ls = Some(r);
                        }
                    }
                    emit_refresh(&app);
                }
            }
        }
        evaluate_scheduler_tick(&app, true);
        let mut last_pull_at = Instant::now();

        loop {
            thread::sleep(Duration::from_secs(15));
            let state = app.state::<AppState>();
            if state.quitting.load(Ordering::SeqCst) {
                break;
            }
            evaluate_scheduler_tick(&app, false);

            // Debounced automatic fail-closed Git push.
            let should_sync = {
                let debounce_secs = state
                    .config
                    .lock()
                    .map(|c| c.sync_debounce_secs)
                    .unwrap_or(120);
                if let Ok(mut dirty) = state.sync_dirty_at.lock() {
                    if let Some(ts) = *dirty {
                        if ts.elapsed() >= Duration::from_secs(debounce_secs.max(15)) {
                            *dirty = None;
                            true
                        } else {
                            false
                        }
                    } else {
                        false
                    }
                } else {
                    false
                }
            };
            if should_sync {
                let cfg = state.config.lock().map(|c| c.clone()).unwrap_or_default();
                if let Some(dir) = data_dir_opt(&cfg) {
                    if dir.join(".git").exists() {
                        let rep = state
                            .db
                            .lock()
                            .ok()
                            .map(|db| GitSyncProvider.sync_now(&db, &dir, &cfg.machine_name));
                        if let Some(r) = rep {
                            if let Ok(mut ls) = state.last_sync.lock() {
                                *ls = Some(r);
                            }
                            emit_refresh(&app);
                        }
                        last_pull_at = Instant::now();
                    }
                }
            }

            // Periodic 10-minute (600s) background pull when no local dirty push is pending.
            if last_pull_at.elapsed() >= Duration::from_secs(600) {
                let has_pending_dirty = state
                    .sync_dirty_at
                    .lock()
                    .map(|g| g.is_some())
                    .unwrap_or(false);
                if !has_pending_dirty {
                    let cfg = state.config.lock().map(|c| c.clone()).unwrap_or_default();
                    if let Some(dir) = data_dir_opt(&cfg) {
                        if dir.is_dir() && dir.join(".git").exists() && get_origin_url(&dir).is_some()
                        {
                            let rep = state
                                .db
                                .lock()
                                .ok()
                                .map(|db| GitSyncProvider.pull_and_import(&db, &dir));
                            if let Some(r) = rep {
                                if let Ok(mut ls) = state.last_sync.lock() {
                                    *ls = Some(r);
                                }
                                emit_refresh(&app);
                            }
                        }
                    }
                    last_pull_at = Instant::now();
                }
            }
        }
    });
}

fn setup_tray(app: &AppHandle, initial_dock: &str) -> tauri::Result<()> {
    let quick = MenuItem::with_id(app, "toggle_popover", "Mở bảng nhanh (Ctrl+Alt+T)", true, None::<&str>)?;
    let open_main = MenuItem::with_id(app, "show_main", "Mở bảng quản lý đầy đủ", true, None::<&str>)?;
    let dock_label = if initial_dock == "taskbar_left" {
        "Về góc phải nổi"
    } else {
        "Ghim góc trái Taskbar"
    };
    let toggle_dock = MenuItem::with_id(app, "toggle_dock", dock_label, true, None::<&str>)?;
    let toggle_pill = MenuItem::with_id(app, "toggle_pill", "Ẩn/Hiện thanh Pill", true, None::<&str>)?;
    let sync_item = MenuItem::with_id(app, "sync_now", "Đồng bộ ngay (Private Hub)", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Thoát TaskDock", true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[&quick, &open_main, &toggle_dock, &toggle_pill, &sync_item, &sep, &quit],
    )?;

    if let Ok(mut guard) = app.state::<AppState>().tray_dock_item.lock() {
        *guard = Some(toggle_dock.clone());
    }

    let icon = app.default_window_icon().cloned().expect("app icon");
    TrayIconBuilder::with_id("taskdock-tray")
        .icon(icon)
        .tooltip("TaskDock — Todo & Lịch nền Zero-LLM")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_popover_window(tray.app_handle());
            }
        })
        .on_menu_event(|app, event| match event.id().as_ref() {
            "toggle_popover" => toggle_popover_window(app),
            "show_main" => show_main_window(app),
            "toggle_dock" => {
                let next = app
                    .state::<AppState>()
                    .config
                    .lock()
                    .map(|c| {
                        if c.dock_mode == "taskbar_left" {
                            "bottom_right"
                        } else {
                            "taskbar_left"
                        }
                    })
                    .unwrap_or("taskbar_left");
                apply_dock_mode(app, next);
            }
            "toggle_pill" => {
                let state = app.state::<AppState>();
                let currently_hidden = state.pill_manual_hidden.load(Ordering::SeqCst);
                let next_visible = currently_hidden;
                state.pill_manual_hidden.store(!next_visible, Ordering::SeqCst);
                if let Some(pill) = app.get_webview_window(PILL_LABEL) {
                    if next_visible {
                        position_pill(app);
                        if let Ok(h) = pill.hwnd() {
                            win32_dock::show_pill_noactivate(h.0 as *mut std::ffi::c_void);
                        }
                    } else {
                        let _ = pill.hide();
                    }
                }
            }
            "sync_now" => {
                let handle = app.clone();
                thread::spawn(move || {
                    let state = handle.state::<AppState>();
                    let cfg = state.config.lock().map(|c| c.clone()).unwrap_or_default();
                    if let Some(dir) = data_dir_opt(&cfg) {
                        let rep = state
                            .db
                            .lock()
                            .ok()
                            .map(|db| GitSyncProvider.sync_now(&db, &dir, &cfg.machine_name));
                        if let Some(r) = rep {
                            if let Ok(mut ls) = state.last_sync.lock() {
                                *ls = Some(r);
                            }
                            emit_refresh(&handle);
                        }
                    }
                });
            }
            "quit" => {
                let state = app.state::<AppState>();
                state.quitting.store(true, Ordering::SeqCst);
                stop_local_api(&state);
                app.exit(0);
            }
            _ => {}
        })
        .build(app)?;

    Ok(())
}

fn is_dangerous_extension(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|e| e.to_str()).map(|s| s.to_ascii_lowercase()).as_deref(),
        Some("exe" | "bat" | "cmd" | "com" | "ps1" | "psm1" | "vbs" | "js" | "msi" | "scr" | "reg")
    )
}

fn is_drive_local(path: &Path) -> bool {
    #[cfg(windows)]
    {
        let mut comps = path.components();
        matches!(
            comps.next(),
            Some(Component::Prefix(p))
                if matches!(p.kind(), std::path::Prefix::Disk(_) | std::path::Prefix::VerbatimDisk(_))
        )
    }
    #[cfg(not(windows))]
    {
        path.is_absolute()
    }
}

#[tauri::command]
fn get_snapshot(state: State<'_, AppState>) -> Result<Snapshot, String> {
    build_snapshot(&state)
}

#[tauri::command]
fn set_appearance(
    app: AppHandle,
    state: State<'_, AppState>,
    theme: Option<String>,
    lang: Option<String>,
    seasonal_ui: Option<bool>,
    seasonal_preview: Option<String>,
) -> Result<AppConfig, String> {
    let updated = {
        let mut cfg = state.config.lock().map_err(|_| "Config lock".to_string())?;
        if let Some(th) = theme {
            if matches!(th.as_str(), "dark" | "light" | "ins" | "system") {
                cfg.theme = th;
            }
        }
        if let Some(lg) = lang {
            if matches!(lg.as_str(), "vi" | "en") {
                cfg.lang = lg;
            }
        }
        if let Some(su) = seasonal_ui {
            cfg.seasonal_ui = su;
        }
        if let Some(sp) = seasonal_preview {
            let trimmed = sp.trim();
            cfg.seasonal_preview = if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            };
        }
        save_app_config(&cfg)?;
        cfg.clone()
    };
    emit_refresh(&app);
    Ok(updated)
}

#[tauri::command]
fn save_settings(app: AppHandle, state: State<'_, AppState>, config: AppConfig) -> Result<AppConfig, String> {
    let (old_autostart, old_hotkey, old_api_enabled, old_api_port) = state
        .config
        .lock()
        .map(|c| {
            (
                c.autostart,
                c.hotkey.clone(),
                c.local_api_enabled,
                c.local_api_port,
            )
        })
        .unwrap_or_else(|_| (false, String::new(), false, 0));

    if config.autostart != old_autostart {
        if config.autostart {
            let _ = app.autolaunch().enable();
        } else {
            let _ = app.autolaunch().disable();
        }
    }

    if config.hotkey != old_hotkey && !config.hotkey.trim().is_empty() {
        let _ = app.global_shortcut().unregister(old_hotkey.as_str());
        match app.global_shortcut().register(config.hotkey.as_str()) {
            Ok(()) => {
                if let Ok(mut w) = state.shortcut_warning.lock() {
                    *w = None;
                }
            }
            Err(e) => {
                if let Ok(mut w) = state.shortcut_warning.lock() {
                    *w = Some(format!("Hotkey '{}' unavailable: {e}", config.hotkey));
                }
            }
        }
    }

    save_app_config(&config)?;
    {
        let mut guard = state.config.lock().map_err(|_| "Config lock".to_string())?;
        *guard = config.clone();
    }
    if config.local_api_enabled != old_api_enabled || config.local_api_port != old_api_port {
        sync_local_api_lifecycle(&app, config.local_api_enabled, config.local_api_port);
    }
    state.pill_manual_hidden.store(!config.pill_visible, Ordering::SeqCst);
    apply_dock_mode(&app, &config.dock_mode);
    emit_refresh(&app);
    Ok(config)
}

#[tauri::command]
fn create_or_update_cluster(app: AppHandle, state: State<'_, AppState>, input: ClusterInput) -> Result<Cluster, String> {
    let name = input.name.trim();
    if name.is_empty() {
        return Err("Cluster name cannot be empty.".into());
    }
    let host = state.config.lock().map(|c| c.machine_name.clone()).unwrap_or_else(|_| "local".into());
    let now = now_utc_iso();
    let cluster = {
        let db = state.db.lock().map_err(|_| "DB lock".to_string())?;
        let existing = input.id.as_deref().and_then(|id| db.get_cluster(id).ok().flatten());
        let id = existing
            .as_ref()
            .map(|c| c.id.clone())
            .unwrap_or_else(|| slugify(name));
        let slug = existing
            .as_ref()
            .map(|c| c.slug.clone())
            .unwrap_or_else(|| slugify(name));
        let sort_order = existing
            .as_ref()
            .map(|c| c.sort_order)
            .unwrap_or_else(|| db.list_clusters(false).map(|v| v.len() as i32).unwrap_or(0));
        let c = Cluster {
            id,
            slug,
            name: name.to_string(),
            description: input.description.unwrap_or_default(),
            color: input.color.unwrap_or_else(|| "#0ea5e9".into()),
            sort_order,
            updated_at_utc: now,
            updated_by_host: host,
            deleted_at_utc: None,
        };
        db.upsert_cluster(&c)?;
        c
    };
    mark_dirty_and_export(&state);
    emit_refresh(&app);
    Ok(cluster)
}

#[tauri::command]
fn delete_cluster(app: AppHandle, state: State<'_, AppState>, cluster_id: String) -> Result<bool, String> {
    let host = state.config.lock().map(|c| c.machine_name.clone()).unwrap_or_else(|_| "local".into());
    let ok = {
        let db = state.db.lock().map_err(|_| "DB lock".to_string())?;
        let Some(mut c) = db.get_cluster(&cluster_id)? else {
            return Ok(false);
        };
        let now = now_utc_iso();
        c.deleted_at_utc = Some(now.clone());
        c.updated_at_utc = now.clone();
        c.updated_by_host = host.clone();
        db.upsert_cluster(&c)?;
        for mut t in db.list_todos(false)? {
            if t.cluster_id == cluster_id {
                t.deleted_at_utc = Some(now.clone());
                t.updated_at_utc = now.clone();
                t.updated_by_host = host.clone();
                db.upsert_todo(&t)?;
            }
        }
        true
    };
    mark_dirty_and_export(&state);
    emit_refresh(&app);
    Ok(ok)
}

#[tauri::command]
fn create_or_update_todo(app: AppHandle, state: State<'_, AppState>, input: TodoInput) -> Result<TodoItem, String> {
    let title = input.title.trim();
    if title.is_empty() {
        return Err("Todo title cannot be empty.".into());
    }
    let host = state.config.lock().map(|c| c.machine_name.clone()).unwrap_or_else(|_| "local".into());
    let now = now_utc_iso();
    let item = {
        let db = state.db.lock().map_err(|_| "DB lock".to_string())?;
        let existing = input.id.as_deref().and_then(|id| db.get_todo(id).ok().flatten());
        let todo = TodoItem {
            id: existing.as_ref().map(|e| e.id.clone()).unwrap_or_else(|| Uuid::new_v4().to_string()),
            cluster_id: input.cluster_id,
            title: title.to_string(),
            notes: input.notes.unwrap_or_default(),
            priority: Priority::from_str_lossy(input.priority.as_deref().unwrap_or("normal")),
            status: existing.as_ref().map(|e| e.status).unwrap_or(TodoStatus::Open),
            due_date: input.due_date.filter(|s| !s.trim().is_empty()),
            due_time_vn: input.due_time_vn.filter(|s| !s.trim().is_empty()),
            focus_date: existing.as_ref().and_then(|e| e.focus_date.clone()),
            source_job_id: existing.as_ref().and_then(|e| e.source_job_id.clone()),
            sort_order: existing.as_ref().map(|e| e.sort_order).unwrap_or(0),
            created_at_utc: existing
                .as_ref()
                .map(|e| e.created_at_utc.clone())
                .unwrap_or_else(|| now.clone()),
            completed_at_utc: existing.as_ref().and_then(|e| e.completed_at_utc.clone()),
            updated_at_utc: now,
            updated_by_host: host,
            deleted_at_utc: None,
        };
        db.upsert_todo(&todo)?;
        todo
    };
    mark_dirty_and_export(&state);
    emit_refresh(&app);
    Ok(item)
}

#[tauri::command]
fn set_todo_status(app: AppHandle, state: State<'_, AppState>, todo_id: String, status: String) -> Result<UndoEntry, String> {
    let host = state.config.lock().map(|c| c.machine_name.clone()).unwrap_or_else(|_| "local".into());
    let undo = {
        let db = state.db.lock().map_err(|_| "DB lock".to_string())?;
        let (_, undo) = db.set_todo_status_with_undo(&todo_id, TodoStatus::from_str_lossy(&status), &host)?;
        undo
    };
    mark_dirty_and_export(&state);
    emit_refresh(&app);
    Ok(undo)
}

#[tauri::command]
fn set_todo_focus(
    app: AppHandle,
    state: State<'_, AppState>,
    todo_id: String,
    focus_date: Option<String>,
) -> Result<UndoEntry, String> {
    let host = state
        .config
        .lock()
        .map(|c| c.machine_name.clone())
        .unwrap_or_else(|_| "local".into());
    let undo = {
        let db = state.db.lock().map_err(|_| "DB lock".to_string())?;
        let (_, undo) = db.set_todo_focus_with_undo(&todo_id, focus_date.as_deref(), &host)?;
        undo
    };
    mark_dirty_and_export(&state);
    emit_refresh(&app);
    Ok(undo)
}

#[tauri::command]
fn defer_todo(app: AppHandle, state: State<'_, AppState>, todo_id: String, target_date: String) -> Result<UndoEntry, String> {
    let host = state.config.lock().map(|c| c.machine_name.clone()).unwrap_or_else(|_| "local".into());
    let undo = {
        let db = state.db.lock().map_err(|_| "DB lock".to_string())?;
        let Some(mut item) = db.get_todo(&todo_id)? else {
            return Err("Todo not found.".into());
        };
        let prev = serde_json::to_string(&item).map_err(|e| e.to_string())?;
        item.due_date = Some(target_date.clone());
        item.updated_at_utc = now_utc_iso();
        item.updated_by_host = host;
        db.upsert_todo(&item)?;
        db.record_undo(
            "todo",
            &item.id,
            "defer",
            &prev,
            &format!("Đã dời sang {target_date}: {}", item.title),
            &format!("Moved to {target_date}: {}", item.title),
        )?
    };
    mark_dirty_and_export(&state);
    emit_refresh(&app);
    Ok(undo)
}

#[tauri::command]
fn delete_todo(app: AppHandle, state: State<'_, AppState>, todo_id: String) -> Result<bool, String> {
    let host = state.config.lock().map(|c| c.machine_name.clone()).unwrap_or_else(|_| "local".into());
    let ok = {
        let db = state.db.lock().map_err(|_| "DB lock".to_string())?;
        db.delete_todo_permanent(&todo_id, &host)?
    };
    mark_dirty_and_export(&state);
    emit_refresh(&app);
    Ok(ok)
}

#[tauri::command]
fn undo_last(app: AppHandle, state: State<'_, AppState>, undo_id: Option<String>) -> Result<Option<UndoEntry>, String> {
    let host = state.config.lock().map(|c| c.machine_name.clone()).unwrap_or_else(|_| "local".into());
    let res = {
        let db = state.db.lock().map_err(|_| "DB lock".to_string())?;
        db.apply_undo(undo_id.as_deref(), &host)?
    };
    mark_dirty_and_export(&state);
    emit_refresh(&app);
    Ok(res)
}

#[tauri::command]
fn save_job(app: AppHandle, state: State<'_, AppState>, mut job: JobDef) -> Result<JobDef, String> {
    let host = state.config.lock().map(|c| c.machine_name.clone()).unwrap_or_else(|_| "local".into());
    if job.id.trim().is_empty() {
        job.id = format!("job-{}", Uuid::new_v4());
    }
    if job.slug.trim().is_empty() {
        job.slug = slugify(&job.name);
    }
    job.updated_at_utc = now_utc_iso();
    job.updated_by_host = host;
    {
        let db = state.db.lock().map_err(|_| "DB lock".to_string())?;
        db.upsert_job(&job)?;
    }
    mark_dirty_and_export(&state);
    emit_refresh(&app);
    Ok(job)
}

#[tauri::command]
fn toggle_job(app: AppHandle, state: State<'_, AppState>, job_id: String, enabled: bool) -> Result<UndoEntry, String> {
    let host = state.config.lock().map(|c| c.machine_name.clone()).unwrap_or_else(|_| "local".into());
    let undo = {
        let db = state.db.lock().map_err(|_| "DB lock".to_string())?;
        let Some(mut job) = db.get_job(&job_id)? else {
            return Err("Job not found.".into());
        };
        let prev = serde_json::to_string(&job).map_err(|e| e.to_string())?;
        job.enabled = enabled;
        job.updated_at_utc = now_utc_iso();
        job.updated_by_host = host;
        db.upsert_job(&job)?;
        db.record_undo(
            "job",
            &job.id,
            "toggle",
            &prev,
            &format!("{} lịch: {}", if enabled { "Đã bật" } else { "Đã tắt" }, job.name),
            &format!("{} schedule: {}", if enabled { "Enabled" } else { "Disabled" }, job.name),
        )?
    };
    mark_dirty_and_export(&state);
    emit_refresh(&app);
    Ok(undo)
}

#[tauri::command]
fn delete_job(app: AppHandle, state: State<'_, AppState>, job_id: String) -> Result<bool, String> {
    let host = state.config.lock().map(|c| c.machine_name.clone()).unwrap_or_else(|_| "local".into());
    let ok = {
        let db = state.db.lock().map_err(|_| "DB lock".to_string())?;
        db.delete_job_permanent(&job_id, &host)?
    };
    mark_dirty_and_export(&state);
    emit_refresh(&app);
    Ok(ok)
}

#[tauri::command]
fn run_job_now(app: AppHandle, state: State<'_, AppState>, job_id: String) -> Result<String, String> {
    let job = {
        let db = state.db.lock().map_err(|_| "DB lock".to_string())?;
        db.get_job(&job_id)?.ok_or_else(|| "Job not found.".to_string())?
    };
    let cfg = state.config.lock().map(|c| c.clone()).unwrap_or_default();
    if job.kind == JobKind::ReminderOnly {
        trigger_reminder(&app, &job, None, &cfg);
        return Ok("reminder".into());
    }
    spawn_script_run(app, job, RunTrigger::Manual, None)
}

#[tauri::command]
fn stop_run(state: State<'_, AppState>, run_id: String) -> Result<bool, String> {
    let flag = state
        .active_runs
        .lock()
        .ok()
        .and_then(|m| m.get(&run_id).cloned());
    if let Some(f) = flag {
        f.store(true, Ordering::SeqCst);
        Ok(true)
    } else {
        Ok(false)
    }
}

#[tauri::command]
fn catch_up_runs(app: AppHandle, state: State<'_, AppState>, run_ids: Vec<String>) -> Result<usize, String> {
    let mut started = 0usize;
    let cfg = state.config.lock().map(|c| c.clone()).unwrap_or_default();
    let targets: Vec<(String, String, Option<String>)> = {
        let db = state.db.lock().map_err(|_| "DB lock".to_string())?;
        db.list_missed_runs()?
            .into_iter()
            .filter(|r| run_ids.contains(&r.id))
            .map(|r| (r.id, r.job_id, r.slot_key))
            .collect()
    };
    for (run_id, job_id, slot_key) in targets {
        let job_opt = state.db.lock().ok().and_then(|db| db.get_job(&job_id).ok().flatten());
        if let Some(job) = job_opt {
            if let Ok(db) = state.db.lock() {
                let _ = db.dismiss_missed_run(&run_id);
            }
            if job.kind == JobKind::ReminderOnly {
                trigger_reminder(&app, &job, slot_key, &cfg);
            } else {
                let _ = spawn_script_run(app.clone(), job, RunTrigger::CatchUp, slot_key);
            }
            started += 1;
        }
    }
    mark_dirty_and_export(&state);
    emit_refresh(&app);
    Ok(started)
}

#[tauri::command]
fn dismiss_missed(app: AppHandle, state: State<'_, AppState>, run_id: String) -> Result<bool, String> {
    let ok = state.db.lock().map_err(|_| "DB lock".to_string())?.dismiss_missed_run(&run_id)?;
    mark_dirty_and_export(&state);
    emit_refresh(&app);
    Ok(ok)
}

#[tauri::command]
fn ack_reminder(app: AppHandle, state: State<'_, AppState>, run_id: String) -> Result<bool, String> {
    let ok = state.db.lock().map_err(|_| "DB lock".to_string())?.acknowledge_reminder(&run_id)?;
    emit_refresh(&app);
    Ok(ok)
}

#[tauri::command]
fn snooze_job(app: AppHandle, state: State<'_, AppState>, job_id: String, mode: String) -> Result<String, String> {
    let now = Utc::now();
    let until = match mode.as_str() {
        "15m" => now + ChronoDuration::minutes(15),
        "1h" => now + ChronoDuration::hours(1),
        "tomorrow_morning" => tomorrow_morning_vn_utc(now, 9, 0),
        _ => return Err(format!("Unknown snooze mode: {mode}")),
    };
    let until_iso = until.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let host = state.config.lock().map(|c| c.machine_name.clone()).unwrap_or_else(|_| "local".into());
    {
        let db = state.db.lock().map_err(|_| "DB lock".to_string())?;
        let Some(mut job) = db.get_job(&job_id)? else {
            return Err("Job not found.".into());
        };
        job.snoozed_until_utc = Some(until_iso.clone());
        job.updated_at_utc = now_utc_iso();
        job.updated_by_host = host;
        db.upsert_job(&job)?;
    }
    mark_dirty_and_export(&state);
    emit_refresh(&app);
    Ok(until_iso)
}

#[tauri::command]
fn sync_now(app: AppHandle, state: State<'_, AppState>) -> Result<SyncReport, String> {
    let cfg = state.config.lock().map(|c| c.clone()).unwrap_or_default();
    let Some(dir) = data_dir_opt(&cfg) else {
        return Err("Private Hub folder is not configured in Settings.".into());
    };
    let rep = {
        let db = state.db.lock().map_err(|_| "DB lock".to_string())?;
        GitSyncProvider.sync_now(&db, &dir, &cfg.machine_name)
    };
    if let Ok(mut ls) = state.last_sync.lock() {
        *ls = Some(rep.clone());
    }
    if let Ok(mut d) = state.sync_dirty_at.lock() {
        *d = None;
    }
    emit_refresh(&app);
    Ok(rep)
}

#[tauri::command]
fn set_remote_url(app: AppHandle, state: State<'_, AppState>, url: String) -> Result<(), String> {
    let cfg = state.config.lock().map(|c| c.clone()).unwrap_or_default();
    let Some(dir) = data_dir_opt(&cfg) else {
        return Err("Configure Private Hub folder first.".into());
    };
    set_origin_url(&dir, &url)?;
    emit_refresh(&app);
    Ok(())
}

#[tauri::command]
fn get_sync_join_code(state: State<'_, AppState>) -> Result<SyncJoinInfo, String> {
    let cfg = state.config.lock().map(|c| c.clone()).unwrap_or_default();
    let Some(dir) = data_dir_opt(&cfg) else {
        return Err("Configure Private Hub folder first.".into());
    };
    if !dir.is_dir() || !dir.join(".git").exists() {
        return Err("Private Hub folder is not a valid Git repository.".into());
    }
    let Some(remote_url) = get_origin_url(&dir) else {
        return Err("Attach a GitHub Private Repo URL first to generate a Sync Join Code.".into());
    };
    let branch = current_branch(&dir);
    let suggested_role = if cfg.machine_role.eq_ignore_ascii_case("work-pc") {
        "personal-pc".to_string()
    } else {
        "work-pc".to_string()
    };
    let code = encode_sync_join_code(&remote_url, &branch, &suggested_role)?;
    Ok(SyncJoinInfo {
        code,
        remote_url,
        branch,
        suggested_role,
    })
}

#[tauri::command]
fn parse_sync_join_code(code: String) -> Result<SyncJoinInfo, String> {
    decode_sync_join_code(&code)
}

#[tauri::command]
async fn clone_and_connect_hub(
    app: AppHandle,
    state: State<'_, AppState>,
    code_or_url: String,
    target_dir: String,
    machine_role: String,
    machine_name: String,
) -> Result<SyncReport, String> {
    let raw_input = code_or_url.trim().to_string();
    if raw_input.is_empty() {
        return Err("Sync Join Code or Private Hub URL cannot be empty.".into());
    }
    let target_trimmed = target_dir.trim().to_string();
    if target_trimmed.is_empty() {
        return Err("Target folder path cannot be empty.".into());
    }

    let (remote_url, branch, default_role) = if raw_input.starts_with("TD1:") {
        let info = decode_sync_join_code(&raw_input)?;
        (info.remote_url, Some(info.branch), info.suggested_role)
    } else {
        let clean = validate_safe_remote_url(&raw_input)?;
        (clean, None, "personal-pc".to_string())
    };

    let current_cfg = state.config.lock().map(|c| c.clone()).unwrap_or_default();
    let final_role = if machine_role.trim().is_empty() {
        default_role
    } else {
        machine_role.trim().to_string()
    };
    let final_name = if machine_name.trim().is_empty() {
        current_cfg.machine_name.clone()
    } else {
        machine_name.trim().to_string()
    };

    let url_for_clone = remote_url.clone();
    let target_for_clone = PathBuf::from(&target_trimmed);
    let role_for_clone = final_role.clone();
    let name_for_clone = final_name.clone();

    let cloned_dir = tauri::async_runtime::spawn_blocking(move || {
        clone_private_hub(
            &url_for_clone,
            &target_for_clone,
            branch.as_deref(),
            &role_for_clone,
            &name_for_clone,
        )
    })
    .await
    .map_err(|e| format!("Clone task panicked: {e}"))??;

    // Persist updated config now that clone succeeded cleanly.
    {
        let mut cfg = state.config.lock().map_err(|_| "Config lock".to_string())?;
        cfg.data_dir = Some(cloned_dir.clone());
        cfg.machine_role = final_role;
        cfg.machine_name = final_name;
        save_app_config(&cfg)?;
    }

    let imp = {
        let db = state.db.lock().map_err(|_| "DB lock".to_string())?;
        import_all_lww(&db, Path::new(&cloned_dir))?
    };

    let rep = SyncReport {
        provider: "git".to_string(),
        status: SyncStatusCode::Synced,
        message_vi: format!(
            "Đã clone và kết nối Private Hub ({} cụm, {} việc, {} lịch tự động).",
            imp.clusters_updated, imp.todos_updated, imp.jobs_updated
        ),
        message_en: format!(
            "Cloned and connected Private Hub ({} cluster(s), {} todo(s), {} schedule(s)).",
            imp.clusters_updated, imp.todos_updated, imp.jobs_updated
        ),
        detail: format!("Cloned {remote_url} -> {cloned_dir}"),
        files_committed: 0,
        imported_clusters: imp.clusters_updated,
        imported_todos: imp.todos_updated,
        imported_jobs: imp.jobs_updated,
        imported_runs: imp.runs_added,
        timestamp_utc: now_utc_iso(),
    };

    if let Ok(mut ls) = state.last_sync.lock() {
        *ls = Some(rep.clone());
    }
    if let Ok(mut dirty) = state.sync_dirty_at.lock() {
        *dirty = None;
    }
    emit_refresh(&app);
    Ok(rep)
}

#[tauri::command]
fn get_sync_diagnostics(state: State<'_, AppState>) -> Result<SyncDiagnostics, String> {
    let cfg = state.config.lock().map(|c| c.clone()).unwrap_or_default();
    let data_dir = data_dir_opt(&cfg);
    let local_vars = load_local_vars(
        data_dir.as_deref(),
        &cfg.machine_role,
        &cfg.machine_name,
    );
    let jobs = {
        let db = state.db.lock().map_err(|_| "DB lock".to_string())?;
        db.list_jobs(false)?
    };
    Ok(inspect_sync_diagnostics(
        data_dir.as_deref(),
        &local_vars,
        &jobs,
    ))
}

#[tauri::command]
fn get_local_vars(state: State<'_, AppState>) -> Result<LocalVars, String> {
    let cfg = state.config.lock().map(|c| c.clone()).unwrap_or_default();
    Ok(load_local_vars(
        data_dir_opt(&cfg).as_deref(),
        &cfg.machine_role,
        &cfg.machine_name,
    ))
}

#[tauri::command]
fn save_local_vars_cmd(app: AppHandle, state: State<'_, AppState>, vars: LocalVars) -> Result<(), String> {
    let cfg = state.config.lock().map(|c| c.clone()).unwrap_or_default();
    let Some(dir) = data_dir_opt(&cfg) else {
        return Err("Configure Private Hub folder first.".into());
    };
    save_local_vars(&dir, &vars)?;
    emit_refresh(&app);
    Ok(())
}

#[tauri::command]
fn open_local_path(state: State<'_, AppState>, raw_path: String) -> Result<(), String> {
    let cfg = state.config.lock().map(|c| c.clone()).unwrap_or_default();
    let lv = load_local_vars(
        data_dir_opt(&cfg).as_deref(),
        &cfg.machine_role,
        &cfg.machine_name,
    );
    let expanded = resolve_vars(raw_path.trim(), &lv)
        .map_err(|missing| format!("Missing local-vars.json variable(s): {}", missing.join(", ")))?;
    let p = PathBuf::from(&expanded);
    if !p.exists() {
        return Err(format!("Path does not exist: {expanded}"));
    }
    let canon = std::fs::canonicalize(&p).map_err(|e| e.to_string())?;
    if !is_drive_local(&canon) {
        return Err("Only local drive paths are allowed.".into());
    }
    let s = canon.to_string_lossy();
    let clean = PathBuf::from(s.strip_prefix(r"\\?\").unwrap_or(&s));
    if clean.is_dir() {
        Command::new("explorer.exe")
            .arg(&clean)
            .spawn()
            .map_err(|e| e.to_string())?;
        return Ok(());
    }
    if is_dangerous_extension(&clean) {
        Command::new("explorer.exe")
            .arg("/select,")
            .arg(&clean)
            .spawn()
            .map_err(|e| e.to_string())?;
        return Ok(());
    }
    win32_dock::shell_open_path(&clean)
}

#[tauri::command]
fn set_dock_mode(app: AppHandle, mode: String) {
    apply_dock_mode(&app, &mode);
}

#[tauri::command]
fn toggle_popover(app: AppHandle) {
    toggle_popover_window(&app);
}

#[tauri::command]
fn hide_popover(app: AppHandle) {
    hide_popover_window(&app);
}

#[tauri::command]
fn show_main(app: AppHandle) {
    hide_popover_window(&app);
    show_main_window(&app);
}

#[tauri::command]
fn set_popover_dismiss_lock(state: State<'_, AppState>, locked: bool) {
    state.popover_dismiss_locked.store(locked, Ordering::SeqCst);
}

#[tauri::command]
fn set_pill_visible(app: AppHandle, state: State<'_, AppState>, visible: bool) {
    state.pill_manual_hidden.store(!visible, Ordering::SeqCst);
    if let Ok(mut cfg) = state.config.lock() {
        cfg.pill_visible = visible;
        let _ = save_app_config(&cfg);
    }
    if let Some(pill) = app.get_webview_window(PILL_LABEL) {
        if visible {
            position_pill(&app);
            if let Ok(h) = pill.hwnd() {
                win32_dock::show_pill_noactivate(h.0 as *mut std::ffi::c_void);
            }
        } else {
            let _ = pill.hide();
        }
    }
    emit_refresh(&app);
}

#[tauri::command]
fn save_ai_config(
    app: AppHandle,
    state: State<'_, AppState>,
    mut ai_config: AiConfig,
) -> Result<AppConfig, String> {
    ai_config.profile_name = ai_config.profile_name.trim().to_string();
    ai_config.lan_base_url = ai_config
        .lan_base_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.trim_end_matches('/').to_string());
    ai_config.wan_base_url = ai_config
        .wan_base_url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.trim_end_matches('/').to_string());

    if let Some(ref lan) = ai_config.lan_base_url {
        validate_ai_endpoint(lan, ai_config.private_ai_only)?;
    }
    if let Some(ref wan) = ai_config.wan_base_url {
        validate_ai_endpoint(wan, ai_config.private_ai_only)?;
    }

    let model_trimmed = ai_config.model.trim();
    ai_config.model = if model_trimmed.is_empty() {
        DEFAULT_AI_MODEL.to_string()
    } else {
        model_trimmed.to_string()
    };
    ai_config.timeout_secs = ai_config.effective_timeout_secs();

    let updated = {
        let mut cfg = state.config.lock().map_err(|_| "Config lock".to_string())?;
        cfg.ai = ai_config;
        save_app_config(&cfg)?;
        cfg.clone()
    };
    emit_refresh(&app);
    Ok(updated)
}

#[tauri::command]
fn save_ai_api_key(app: AppHandle, api_key: String) -> Result<bool, String> {
    dpapi_save_ai_api_key(&api_key)?;
    emit_refresh(&app);
    Ok(true)
}

#[tauri::command]
fn clear_ai_api_key(app: AppHandle) -> Result<bool, String> {
    dpapi_clear_ai_api_key()?;
    emit_refresh(&app);
    Ok(true)
}

#[tauri::command]
fn export_ai_profile_code(state: State<'_, AppState>) -> Result<AiProfileInfo, String> {
    let ai_cfg = state
        .config
        .lock()
        .map_err(|_| "Config lock".to_string())?
        .ai
        .clone();
    encode_ai_profile_code(&ai_cfg)
}

#[tauri::command]
fn parse_ai_profile_code(code: String) -> Result<AiProfileInfo, String> {
    decode_ai_profile_code(&code)
}

#[tauri::command]
async fn test_ai_connection(state: State<'_, AppState>) -> Result<AiHealthReport, String> {
    let ai_cfg = state
        .config
        .lock()
        .map_err(|_| "Config lock".to_string())?
        .ai
        .clone();
    tauri::async_runtime::spawn_blocking(move || {
        let key = load_ai_api_key();
        check_ai_health(&ai_cfg, key.as_deref())
    })
    .await
    .map_err(|e| format!("AI connection check task panicked: {e}"))
}

#[tauri::command]
async fn run_ai_intake(
    state: State<'_, AppState>,
    input: IntakeInput,
) -> Result<IntakeResult, String> {
    let ai_cfg = state
        .config
        .lock()
        .map_err(|_| "Config lock".to_string())?
        .ai
        .clone();
    let (clusters, open_todos) = {
        let db = state.db.lock().map_err(|_| "DB lock".to_string())?;
        let clusters = db.list_clusters(false)?;
        let open_todos: Vec<TodoItem> = db
            .list_todos(false)?
            .into_iter()
            .filter(|t| t.status == TodoStatus::Open)
            .collect();
        (clusters, open_todos)
    };
    let today_vn = vn_today_str(Utc::now());

    tauri::async_runtime::spawn_blocking(move || {
        let Some(api_key) = load_ai_api_key() else {
            return Err(
                "AI API key is not configured. Save your personal API key in Settings -> Local AI first."
                    .to_string(),
            );
        };
        extract_tasks_with_ai(&ai_cfg, &api_key, &input, &clusters, &open_todos, &today_vn)
    })
    .await
    .map_err(|e| format!("AI intake task panicked: {e}"))?
}

#[tauri::command]
fn commit_intake_tasks(
    app: AppHandle,
    state: State<'_, AppState>,
    items: Vec<CommitIntakeItem>,
) -> Result<CommitIntakeResult, String> {
    if items.is_empty() {
        return Ok(CommitIntakeResult {
            created_count: 0,
            created_clusters: 0,
            last_undo: None,
        });
    }
    let host = state
        .config
        .lock()
        .map(|c| c.machine_name.clone())
        .unwrap_or_else(|_| "local".into());
    let today_vn = vn_today_str(Utc::now());
    let now = now_utc_iso();

    let (created_count, created_clusters, last_undo) = {
        let db = state.db.lock().map_err(|_| "DB lock".to_string())?;
        let mut existing_clusters = db.list_clusters(false)?;
        let mut created_clusters = 0usize;
        let mut created_count = 0usize;
        let mut last_undo: Option<UndoEntry> = None;

        for item in items {
            let title = item.title.trim();
            if title.is_empty() {
                continue;
            }

            let target_cluster_id = if let Some(new_name) = item
                .new_cluster_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                let lower = new_name.to_ascii_lowercase();
                if let Some(found) = existing_clusters.iter().find(|c| {
                    c.name.to_ascii_lowercase() == lower
                        || c.slug.to_ascii_lowercase() == lower
                        || c.id.to_ascii_lowercase() == lower
                }) {
                    found.id.clone()
                } else {
                    let base_slug = slugify(new_name);
                    let mut id = base_slug.clone();
                    let mut suffix = 2usize;
                    while db.get_cluster(&id)?.is_some() {
                        id = format!("{base_slug}-{suffix}");
                        suffix += 1;
                    }
                    let new_cluster = Cluster {
                        id: id.clone(),
                        slug: id.clone(),
                        name: new_name.to_string(),
                        description: String::new(),
                        color: "#2563eb".to_string(),
                        sort_order: existing_clusters.len() as i32,
                        updated_at_utc: now.clone(),
                        updated_by_host: host.clone(),
                        deleted_at_utc: None,
                    };
                    db.upsert_cluster(&new_cluster)?;
                    existing_clusters.push(new_cluster.clone());
                    created_clusters += 1;
                    new_cluster.id
                }
            } else if existing_clusters.iter().any(|c| c.id == item.cluster_id) {
                item.cluster_id.clone()
            } else if let Some(first) = existing_clusters.first() {
                first.id.clone()
            } else {
                let fallback = Cluster {
                    id: "default".to_string(),
                    slug: "default".to_string(),
                    name: "General".to_string(),
                    description: String::new(),
                    color: "#0ea5e9".to_string(),
                    sort_order: 0,
                    updated_at_utc: now.clone(),
                    updated_by_host: host.clone(),
                    deleted_at_utc: None,
                };
                db.upsert_cluster(&fallback)?;
                existing_clusters.push(fallback.clone());
                created_clusters += 1;
                fallback.id
            };

            let due_date = item
                .due_date
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string);
            let focus_date = if item.focus_today {
                Some(today_vn.clone())
            } else {
                None
            };

            let todo = TodoItem {
                id: Uuid::new_v4().to_string(),
                cluster_id: target_cluster_id,
                title: title.to_string(),
                notes: item.notes.trim().to_string(),
                priority: item.priority,
                status: TodoStatus::Open,
                due_date,
                due_time_vn: None,
                focus_date,
                source_job_id: None,
                sort_order: 0,
                created_at_utc: now.clone(),
                completed_at_utc: None,
                updated_at_utc: now.clone(),
                updated_by_host: host.clone(),
                deleted_at_utc: None,
            };
            db.upsert_todo(&todo)?;

            // Store tombstone in prev_json so Undo cleanly removes the created todo.
            let mut undo_prev = todo.clone();
            undo_prev.deleted_at_utc = Some(now.clone());
            let prev_json = serde_json::to_string(&undo_prev).map_err(|e| e.to_string())?;
            let undo = db.record_undo(
                "todo",
                &todo.id,
                "create_intake",
                &prev_json,
                &format!("Đã thêm từ Tách việc AI: {}", todo.title),
                &format!("Added from Smart Intake: {}", todo.title),
            )?;
            last_undo = Some(undo);
            created_count += 1;
        }

        (created_count, created_clusters, last_undo)
    };

    if created_count > 0 || created_clusters > 0 {
        mark_dirty_and_export(&state);
        emit_refresh(&app);
    }

    Ok(CommitIntakeResult {
        created_count,
        created_clusters,
        last_undo,
    })
}

#[tauri::command]
fn get_local_api_info(
    state: State<'_, AppState>,
    include_token: bool,
) -> Result<LocalApiInfo, String> {
    if let Ok(guard) = state.local_api.lock() {
        if let Some(handle) = guard.as_ref() {
            return Ok(handle.info(include_token));
        }
    }
    let enabled = state
        .config
        .lock()
        .map(|c| c.local_api_enabled)
        .unwrap_or(false);
    Ok(offline_local_api_info(
        &local_api_discovery_path(),
        enabled,
        include_token,
    ))
}

#[tauri::command]
fn rotate_local_api_token(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<LocalApiInfo, String> {
    let info = {
        let guard = state
            .local_api
            .lock()
            .map_err(|_| "Local API lock".to_string())?;
        if let Some(handle) = guard.as_ref() {
            handle.rotate_token()?
        } else {
            let enabled = state
                .config
                .lock()
                .map(|c| c.local_api_enabled)
                .unwrap_or(false);
            rotate_discovery_token_offline(&local_api_discovery_path(), enabled)?
        }
    };
    emit_refresh(&app);
    Ok(info)
}

#[tauri::command]
fn open_main_intake(app: AppHandle) {
    hide_popover_window(&app);
    show_main_window(&app);
    let _ = app.emit("open-smart-intake", ());
}

#[tauri::command]
fn quit_app(app: AppHandle, state: State<'_, AppState>) {
    state.quitting.store(true, Ordering::SeqCst);
    stop_local_api(&state);
    app.exit(0);
}

pub fn run() {
    let _instance_guard = match win32_dock::acquire_single_instance(
        r"Local\TaskDock.v1.SingleInstance",
        "TaskDock",
    ) {
        Some(g) => g,
        None => return,
    };

    let cfg = load_app_config();
    let db_file = db_path();
    let db = Database::open(&db_file).expect("Failed to open TaskDock SQLite database");

    // On first run without any data_dir or clusters, seed 2 clean neutral demo presets.
    if data_dir_opt(&cfg).is_none() && db.list_clusters(true).map(|v| v.is_empty()).unwrap_or(true) {
        for c in neutral_demo_clusters(&cfg.machine_name) {
            let _ = db.upsert_cluster(&c);
        }
        for j in neutral_demo_jobs(&cfg.machine_name) {
            let _ = db.upsert_job(&j);
        }
    }

    let initial_dock = cfg.dock_mode.clone();
    let initial_hotkey = cfg.hotkey.clone();
    let initial_pill_hidden = !cfg.pill_visible;
    let initial_local_api_enabled = cfg.local_api_enabled;
    let initial_local_api_port = cfg.local_api_port;

    let app_state = AppState {
        db: Arc::new(Mutex::new(db)),
        config: Arc::new(Mutex::new(cfg)),
        local_api: Arc::new(Mutex::new(None)),
        active_runs: Arc::new(Mutex::new(HashMap::new())),
        running_job_meta: Arc::new(Mutex::new(HashMap::new())),
        sync_dirty_at: Arc::new(Mutex::new(None)),
        last_sync: Arc::new(Mutex::new(None)),
        shortcut_warning: Arc::new(Mutex::new(None)),
        tray_dock_item: Mutex::new(None),
        popover_dismiss_locked: AtomicBool::new(false),
        pill_manual_hidden: AtomicBool::new(initial_pill_hidden),
        pill_hidden_by_fullscreen: AtomicBool::new(false),
        quitting: AtomicBool::new(false),
    };

    let args: Vec<String> = std::env::args().collect();
    let open_main_on_start = args.iter().any(|a| a == "--show-main");

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--resident"]),
        ))
        .plugin(tauri_plugin_notification::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        toggle_popover_window(app);
                    }
                })
                .build(),
        )
        .manage(app_state)
        .on_window_event(|window, event| {
            let app = window.app_handle();
            let state = app.state::<AppState>();
            match event {
                WindowEvent::CloseRequested { api, .. } => {
                    if !state.quitting.load(Ordering::SeqCst) {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                }
                WindowEvent::Focused(false) => {
                    if window.label() == POPOVER_LABEL
                        && !state.popover_dismiss_locked.load(Ordering::SeqCst)
                    {
                        let _ = window.hide();
                    }
                }
                _ => {}
            }
        })
        .setup(move |app| {
            let handle = app.handle().clone();
            position_pill(&handle);
            position_popover(&handle);
            if initial_pill_hidden {
                if let Some(p) = handle.get_webview_window(PILL_LABEL) {
                    let _ = p.hide();
                }
            } else if let Some(p) = handle.get_webview_window(PILL_LABEL) {
                if let Ok(h) = p.hwnd() {
                    win32_dock::show_pill_noactivate(h.0 as *mut std::ffi::c_void);
                }
            }
            if open_main_on_start {
                show_main_window(&handle);
            }
            let _ = setup_tray(&handle, &initial_dock);
            if !initial_hotkey.trim().is_empty() {
                if let Err(e) = handle.global_shortcut().register(initial_hotkey.as_str()) {
                    if let Ok(mut w) = handle.state::<AppState>().shortcut_warning.lock() {
                        *w = Some(format!("Hotkey '{initial_hotkey}' already in use: {e}"));
                    }
                }
            }
            start_pill_watchdog(handle.clone());
            start_background_scheduler(handle.clone());
            sync_local_api_lifecycle(&handle, initial_local_api_enabled, initial_local_api_port);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_snapshot,
            set_appearance,
            save_settings,
            create_or_update_cluster,
            delete_cluster,
            create_or_update_todo,
            set_todo_status,
            set_todo_focus,
            defer_todo,
            delete_todo,
            undo_last,
            save_job,
            toggle_job,
            delete_job,
            run_job_now,
            stop_run,
            catch_up_runs,
            dismiss_missed,
            ack_reminder,
            snooze_job,
            sync_now,
            set_remote_url,
            get_sync_join_code,
            parse_sync_join_code,
            clone_and_connect_hub,
            get_sync_diagnostics,
            get_local_vars,
            save_local_vars_cmd,
            open_local_path,
            set_dock_mode,
            toggle_popover,
            hide_popover,
            show_main,
            set_popover_dismiss_lock,
            set_pill_visible,
            save_ai_config,
            save_ai_api_key,
            clear_ai_api_key,
            export_ai_profile_code,
            parse_ai_profile_code,
            test_ai_connection,
            run_ai_intake,
            commit_intake_tasks,
            get_local_api_info,
            rotate_local_api_token,
            open_main_intake,
            quit_app,
        ])
        .build(tauri::generate_context!())
        .expect("Failed to build TaskDock Tauri shell");

    app.run(|app_handle, event| {
        match event {
            RunEvent::ExitRequested { api, code, .. } => {
                if code.is_none()
                    && !app_handle
                        .state::<AppState>()
                        .quitting
                        .load(Ordering::SeqCst)
                {
                    api.prevent_exit();
                } else {
                    stop_local_api(&app_handle.state::<AppState>());
                }
            }
            RunEvent::Exit => {
                stop_local_api(&app_handle.state::<AppState>());
            }
            _ => {}
        }
    });
}

