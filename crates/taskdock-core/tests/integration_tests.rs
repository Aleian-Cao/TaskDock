use chrono::{TimeZone, Utc};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;
use taskdock_core::db::Database;
use taskdock_core::mirror::{export_all, import_all_lww};
use taskdock_core::models::{
    Cluster, JobAction, JobDef, JobKind, JobSchedule, LocalVars, Priority, RiskTier, RunStatus,
    RunTrigger, TodoItem, TodoStatus,
};
use taskdock_core::runner::{resolve_vars, run_zero_llm_job};
use taskdock_core::sync::git_sync::GitSyncProvider;
use taskdock_core::sync::{SyncProvider, SyncStatusCode};
use tempfile::TempDir;

fn git(dir: &Path, args: &[&str]) -> (i32, String, String) {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .expect("git command");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn init_git_repo(dir: &Path) {
    assert_eq!(git(dir, &["init", "-b", "main"]).0, 0);
    assert_eq!(git(dir, &["config", "user.email", "test@example.com"]).0, 0);
    assert_eq!(git(dir, &["config", "user.name", "TaskDock Test"]).0, 0);
    fs::write(
        dir.join(".gitattributes"),
        "*.json text eol=lf\n*.jsonl text eol=lf\n*.md text eol=lf\n",
    )
    .unwrap();
}

#[test]
fn state_separated_counts_never_mix_upcoming_with_today_or_overdue() {
    let db = Database::open_in_memory().unwrap();
    let cluster = Cluster {
        id: "c1".into(),
        slug: "c1".into(),
        name: "Cluster 1".into(),
        description: String::new(),
        color: "#0ea5e9".into(),
        sort_order: 0,
        updated_at_utc: "2026-12-29T00:00:00Z".into(),
        updated_by_host: "pc1".into(),
        deleted_at_utc: None,
    };
    db.upsert_cluster(&cluster).unwrap();

    // 2026-12-30 11:00 VN = 2026-12-30 04:00 UTC
    let now_utc = Utc.with_ymd_and_hms(2026, 12, 30, 4, 0, 0).unwrap();

    let mk = |id: &str, due: Option<&str>, status: TodoStatus, completed: Option<&str>| TodoItem {
        id: id.into(),
        cluster_id: "c1".into(),
        title: id.into(),
        notes: String::new(),
        priority: Priority::Normal,
        status,
        due_date: due.map(ToString::to_string),
        due_time_vn: None,
        source_job_id: None,
        sort_order: 0,
        created_at_utc: "2026-12-29T00:00:00Z".into(),
        completed_at_utc: completed.map(ToString::to_string),
        updated_at_utc: "2026-12-29T00:00:00Z".into(),
        updated_by_host: "pc1".into(),
        deleted_at_utc: None,
    };

    db.upsert_todo(&mk("t-overdue", Some("2026-12-29"), TodoStatus::Open, None)).unwrap();
    db.upsert_todo(&mk("t-today", Some("2026-12-30"), TodoStatus::Open, None)).unwrap();
    db.upsert_todo(&mk("t-tomorrow", Some("2026-12-31"), TodoStatus::Open, None)).unwrap();
    db.upsert_todo(&mk("t-done-today", Some("2026-12-30"), TodoStatus::Done, Some("2026-12-30T02:00:00Z"))).unwrap();

    let c1 = db.compute_counts(now_utc).unwrap();
    assert_eq!(c1.overdue, 1);
    assert_eq!(c1.due_today, 1);
    assert_eq!(c1.upcoming, 1);
    assert_eq!(c1.done_today, 1);
    assert_eq!(c1.total_open, 3);

    // Real Undo test: complete t-today then undo restores it cleanly.
    let (_, undo) = db.set_todo_status_with_undo("t-today", TodoStatus::Done, "pc1").unwrap();
    let c2 = db.compute_counts(now_utc).unwrap();
    assert_eq!(c2.due_today, 0);
    assert_eq!(c2.done_today, 2);

    db.apply_undo(Some(&undo.id), "pc1").unwrap();
    let c3 = db.compute_counts(now_utc).unwrap();
    assert_eq!(c3.due_today, 1);
    assert_eq!(c3.done_today, 1);
}

#[test]
fn runner_fails_closed_on_missing_var_and_supports_cancel() {
    let mut vars = BTreeMap::new();
    vars.insert("OK_DIR".into(), "C:\\temp".into());
    let lv = LocalVars {
        machine_role: "test".into(),
        machine_name: "pc".into(),
        vars,
    };
    let err = resolve_vars("${OK_DIR}\\${MISSING_VAR}", &lv).unwrap_err();
    assert_eq!(err, vec!["MISSING_VAR".to_string()]);

    let job = JobDef {
        id: "j-sleep".into(),
        slug: "sleep-test".into(),
        name: "Sleep Interrupt Test".into(),
        description: String::new(),
        cluster_id: None,
        enabled: true,
        timezone: "Asia/Ho_Chi_Minh".into(),
        schedule: JobSchedule::Daily { hour: 8, minute: 0 },
        kind: JobKind::ZeroLlmScript,
        risk_tier: RiskTier::G1,
        auto_run: false,
        allowed_hosts: vec!["all".into()],
        create_todo_on_trigger: false,
        todo_title_template: None,
        action: JobAction {
            command: Some("python".into()),
            args: vec!["-c".into(), "import time; print('start', flush=True); time.sleep(15)".into()],
            timeout_secs: 30,
            ..Default::default()
        },
        last_triggered_slot: None,
        last_run_at_utc: None,
        last_run_status: None,
        snoozed_until_utc: None,
        updated_at_utc: "2026-12-29T00:00:00Z".into(),
        updated_by_host: "pc".into(),
        deleted_at_utc: None,
    };

    let cancel = Arc::new(AtomicBool::new(false));
    let cancel_trigger = Arc::clone(&cancel);
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(800));
        cancel_trigger.store(true, Ordering::SeqCst);
    });

    let rec = run_zero_llm_job(&job, &lv, RunTrigger::Manual, None, "pc", cancel, |_, _| {});
    assert_eq!(rec.status, RunStatus::StoppedByUser);
    assert!(rec.duration_ms < 8000, "cancel should stop well before 15s sleep");
}

#[test]
fn git_sync_blocks_secrets_respects_user_staged_and_aborts_conflicts() {
    let tmp = TempDir::new().unwrap();
    let bare = tmp.path().join("remote.git");
    let pc_a = tmp.path().join("pc-a");
    let pc_b = tmp.path().join("pc-b");
    fs::create_dir_all(&bare).unwrap();
    fs::create_dir_all(&pc_a).unwrap();
    assert_eq!(git(&bare, &["init", "--bare", "-b", "main"]).0, 0);

    init_git_repo(&pc_a);
    let bare_str = bare.to_string_lossy().into_owned();
    assert_eq!(git(&pc_a, &["remote", "add", "origin", &bare_str]).0, 0);

    let db_a = Database::open_in_memory().unwrap();
    let cluster = Cluster {
        id: "work".into(),
        slug: "work".into(),
        name: "Work".into(),
        description: String::new(),
        color: "#0ea5e9".into(),
        sort_order: 0,
        updated_at_utc: "2026-12-30T01:00:00Z".into(),
        updated_by_host: "pc-a".into(),
        deleted_at_utc: None,
    };
    db_a.upsert_cluster(&cluster).unwrap();
    db_a.upsert_todo(&TodoItem {
        id: "t1".into(),
        cluster_id: "work".into(),
        title: "Initial task".into(),
        notes: String::new(),
        priority: Priority::Normal,
        status: TodoStatus::Open,
        due_date: Some("2026-12-30".into()),
        due_time_vn: None,
        source_job_id: None,
        sort_order: 0,
        created_at_utc: "2026-12-30T01:00:00Z".into(),
        completed_at_utc: None,
        updated_at_utc: "2026-12-30T01:00:00Z".into(),
        updated_by_host: "pc-a".into(),
        deleted_at_utc: None,
    }).unwrap();

    // First sync pushes cleanly.
    export_all(&db_a, &pc_a).unwrap();
    assert_eq!(git(&pc_a, &["add", ".gitattributes"]).0, 0);
    assert_eq!(git(&pc_a, &["commit", "-m", "init"]).0, 0);
    assert_eq!(git(&pc_a, &["push", "-u", "origin", "main"]).0, 0);

    let rep1 = GitSyncProvider.sync_now(&db_a, &pc_a, "pc-a");
    assert_eq!(rep1.status, SyncStatusCode::Synced);

    // Clone pc-b explicitly with core.autocrlf=true and verify .gitattributes enforces LF!
    assert_eq!(
        git(
            tmp.path(),
            &["clone", "-c", "core.autocrlf=true", &bare_str, &pc_b.to_string_lossy()]
        )
        .0,
        0
    );
    git(&pc_b, &["config", "user.email", "test@example.com"]);
    git(&pc_b, &["config", "user.name", "TaskDock B"]);
    let raw_bytes = fs::read(pc_b.join("clusters").join("work.json")).unwrap();
    assert!(!raw_bytes.contains(&b'\r'), "JSON mirror must remain LF even under core.autocrlf=true");

    // Negative control 1: secret injection must block commit/push.
    let fake_token = format!("{}_{}", "ghp", "A1b2C3d4E5f6G7h8I9j0K1l2M3n4");
    db_a.upsert_todo(&TodoItem {
        id: "t-secret".into(),
        cluster_id: "work".into(),
        title: format!("bad {fake_token}"),
        notes: String::new(),
        priority: Priority::Normal,
        status: TodoStatus::Open,
        due_date: None,
        due_time_vn: None,
        source_job_id: None,
        sort_order: 1,
        created_at_utc: "2026-12-30T02:00:00Z".into(),
        completed_at_utc: None,
        updated_at_utc: "2026-12-30T02:00:00Z".into(),
        updated_by_host: "pc-a".into(),
        deleted_at_utc: None,
    }).unwrap();
    let rep_sec = GitSyncProvider.sync_now(&db_a, &pc_a, "pc-a");
    assert_eq!(rep_sec.status, SyncStatusCode::BlockedSecret);
    assert!(!rep_sec.detail.contains(&fake_token), "secret value must never be echoed");

    // Clean up secret todo before testing foreign staged + conflict.
    let _ = db_a.delete_todo_permanent("t-secret", "pc-a");
    // Remove secret text cleanly from history/db for subsequent tests:
    let db_clean = Database::open_in_memory().unwrap();
    db_clean.upsert_cluster(&cluster).unwrap();
    db_clean.upsert_todo(&TodoItem {
        id: "t1".into(),
        cluster_id: "work".into(),
        title: "Edited on A".into(),
        notes: String::new(),
        priority: Priority::Normal,
        status: TodoStatus::Open,
        due_date: Some("2026-12-30".into()),
        due_time_vn: None,
        source_job_id: None,
        sort_order: 0,
        created_at_utc: "2026-12-30T01:00:00Z".into(),
        completed_at_utc: None,
        updated_at_utc: "2026-12-30T03:00:00Z".into(),
        updated_by_host: "pc-a".into(),
        deleted_at_utc: None,
    }).unwrap();

    // Negative control 2: foreign manually staged file -> SKIPPED_USER_STAGED.
    fs::write(pc_a.join("manual-note.txt"), "user work").unwrap();
    assert_eq!(git(&pc_a, &["add", "manual-note.txt"]).0, 0);
    let rep_staged = GitSyncProvider.sync_now(&db_clean, &pc_a, "pc-a");
    assert_eq!(rep_staged.status, SyncStatusCode::SkippedUserStaged);
    assert_eq!(git(&pc_a, &["reset", "HEAD", "manual-note.txt"]).0, 0);

    // Negative control 3: concurrent conflicting edit on pc-b and pc-a -> BLOCKED_CONFLICT & rebase aborted cleanly.
    let db_b = Database::open_in_memory().unwrap();
    import_all_lww(&db_b, &pc_b).unwrap();
    db_b.upsert_todo(&TodoItem {
        id: "t1".into(),
        cluster_id: "work".into(),
        title: "Edited on B".into(),
        notes: String::new(),
        priority: Priority::Normal,
        status: TodoStatus::Open,
        due_date: Some("2026-12-30".into()),
        due_time_vn: None,
        source_job_id: None,
        sort_order: 0,
        created_at_utc: "2026-12-30T01:00:00Z".into(),
        completed_at_utc: None,
        updated_at_utc: "2026-12-30T04:00:00Z".into(),
        updated_by_host: "pc-b".into(),
        deleted_at_utc: None,
    }).unwrap();
    assert_eq!(GitSyncProvider.sync_now(&db_b, &pc_b, "pc-b").status, SyncStatusCode::Synced);

    let rep_conflict = GitSyncProvider.sync_now(&db_clean, &pc_a, "pc-a");
    assert_eq!(rep_conflict.status, SyncStatusCode::BlockedConflict);
    // Ensure git repo is NOT stuck mid-rebase!
    assert!(!pc_a.join(".git").join("rebase-merge").exists());
    assert!(!pc_a.join(".git").join("rebase-apply").exists());
}

