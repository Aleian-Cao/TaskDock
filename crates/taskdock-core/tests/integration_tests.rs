use chrono::{TimeZone, Utc};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use taskdock_core::config::load_local_vars;
use taskdock_core::db::Database;
use taskdock_core::local_api::{
    is_valid_token_format, read_discovery_file, start_local_api_server, LocalApiContext,
};
use taskdock_core::mirror::{export_all, import_all_lww, render_todo_markdown};
use taskdock_core::models::{
    decode_ai_profile_code, decode_sync_join_code, encode_ai_profile_code, encode_sync_join_code,
    AiConfig, AppConfig, Cluster, JobAction, JobDef, JobKind, JobSchedule, LocalVars, Priority,
    RiskTier, RunStatus, RunTrigger, TodoItem, TodoStatus,
};
use taskdock_core::runner::{resolve_vars, run_zero_llm_job};
use taskdock_core::scheduler::vn_today_str;
use taskdock_core::sync::git_sync::{
    clone_private_hub, current_branch, inspect_sync_diagnostics, remote_branch_exists,
    GitSyncProvider,
};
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

    let now_utc = Utc::now();
    let today_vn = taskdock_core::scheduler::vn_today_str(now_utc);
    let yesterday_vn = taskdock_core::scheduler::vn_date_plus_days(now_utc, -1);
    let tomorrow_vn = taskdock_core::scheduler::vn_date_plus_days(now_utc, 1);
    let done_today_iso = now_utc.to_rfc3339();

    let mk = |id: &str, due: Option<&str>, status: TodoStatus, completed: Option<&str>| TodoItem {
        id: id.into(),
        cluster_id: "c1".into(),
        title: id.into(),
        notes: String::new(),
        priority: Priority::Normal,
        status,
        due_date: due.map(ToString::to_string),
        due_time_vn: None,
        focus_date: None,
        source_job_id: None,
        sort_order: 0,
        created_at_utc: "2026-12-29T00:00:00Z".into(),
        completed_at_utc: completed.map(ToString::to_string),
        updated_at_utc: "2026-12-29T00:00:00Z".into(),
        updated_by_host: "pc1".into(),
        deleted_at_utc: None,
    };

    db.upsert_todo(&mk("t-overdue", Some(&yesterday_vn), TodoStatus::Open, None)).unwrap();
    db.upsert_todo(&mk("t-today", Some(&today_vn), TodoStatus::Open, None)).unwrap();
    db.upsert_todo(&mk("t-tomorrow", Some(&tomorrow_vn), TodoStatus::Open, None)).unwrap();
    db.upsert_todo(&mk("t-done-today", Some(&today_vn), TodoStatus::Done, Some(&done_today_iso))).unwrap();

    let c1 = db.compute_counts(now_utc).unwrap();
    assert_eq!(c1.overdue, 1);
    assert_eq!(c1.due_today, 1);
    assert_eq!(c1.upcoming, 1);
    assert_eq!(c1.focused_today, 0);
    assert_eq!(c1.due_soon_7d, 1);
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
        focus_date: None,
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
        focus_date: None,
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
        focus_date: None,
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
        focus_date: None,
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

#[test]
fn focus_date_migration_undo_lww_and_strict_count_separation() {
    let tmp = TempDir::new().unwrap();
    let db_file = tmp.path().join("legacy_v010.db");

    // 1. Create an explicit v0.1.0 SQLite database WITHOUT focus_date column.
    {
        let conn = rusqlite::Connection::open(&db_file).unwrap();
        conn.execute_batch(
            "CREATE TABLE clusters (
                id TEXT PRIMARY KEY,
                slug TEXT NOT NULL,
                name TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                color TEXT NOT NULL DEFAULT '#0ea5e9',
                sort_order INTEGER NOT NULL DEFAULT 0,
                updated_at_utc TEXT NOT NULL,
                updated_by_host TEXT NOT NULL DEFAULT 'local',
                deleted_at_utc TEXT
            );
            CREATE TABLE todos (
                id TEXT PRIMARY KEY,
                cluster_id TEXT NOT NULL,
                title TEXT NOT NULL,
                notes TEXT NOT NULL DEFAULT '',
                priority TEXT NOT NULL DEFAULT 'normal',
                status TEXT NOT NULL DEFAULT 'open',
                due_date TEXT,
                due_time_vn TEXT,
                source_job_id TEXT,
                sort_order INTEGER NOT NULL DEFAULT 0,
                created_at_utc TEXT NOT NULL,
                completed_at_utc TEXT,
                updated_at_utc TEXT NOT NULL,
                updated_by_host TEXT NOT NULL DEFAULT 'local',
                deleted_at_utc TEXT
            );
            INSERT INTO clusters(id, slug, name, updated_at_utc) VALUES ('c1', 'c1', 'Cluster 1', '2026-12-29T00:00:00Z');
            INSERT INTO todos(id, cluster_id, title, priority, status, due_date, created_at_utc, updated_at_utc)
            VALUES ('legacy-1', 'c1', 'Due in 6 days', 'high', 'open', '2027-01-05', '2026-12-29T00:00:00Z', '2026-12-29T00:00:00Z');",
        )
        .unwrap();
    }

    // 2. Opening with Database::open migrates idempotently and preserves legacy row.
    {
        let db1 = Database::open(&db_file).unwrap();
        let legacy = db1.get_todo("legacy-1").unwrap().expect("legacy row preserved");
        assert_eq!(legacy.focus_date, None);
        assert_eq!(legacy.due_date.as_deref(), Some("2027-01-05"));
    }
    // Re-open again to verify idempotency of ALTER TABLE migration.
    let db = Database::open(&db_file).unwrap();

    // Add tasks around 7-day boundary relative to 2026-12-30 VN (2026-12-30 04:00 UTC = 11:00 VN).
    let day0 = Utc.with_ymd_and_hms(2026, 12, 30, 4, 0, 0).unwrap();
    let day1 = Utc.with_ymd_and_hms(2026, 12, 31, 4, 0, 0).unwrap();

    let mk = |id: &str, due: Option<&str>, focus: Option<&str>, status: TodoStatus| TodoItem {
        id: id.into(),
        cluster_id: "c1".into(),
        title: id.into(),
        notes: String::new(),
        priority: Priority::Normal,
        status,
        due_date: due.map(ToString::to_string),
        due_time_vn: None,
        focus_date: focus.map(ToString::to_string),
        source_job_id: None,
        sort_order: 0,
        created_at_utc: "2026-12-29T00:00:00Z".into(),
        completed_at_utc: None,
        updated_at_utc: "2026-12-29T00:00:00Z".into(),
        updated_by_host: "pc1".into(),
        deleted_at_utc: None,
    };

    db.upsert_todo(&mk("due-7d", Some("2027-01-06"), None, TodoStatus::Open)).unwrap();
    db.upsert_todo(&mk("due-8d", Some("2027-01-07"), None, TodoStatus::Open)).unwrap();
    db.upsert_todo(&mk("no-due", None, None, TodoStatus::Open)).unwrap();
    db.upsert_todo(&mk("future-focus", Some("2027-01-10"), Some("2027-01-02"), TodoStatus::Open)).unwrap();
    db.upsert_todo(&mk("done-focused", Some("2027-01-05"), Some("2026-12-30"), TodoStatus::Done)).unwrap();

    // Before pinning legacy-1: overdue=0, due_today=0, focused_today=0, due_soon_7d=2 (legacy-1 + due-7d), upcoming=5.
    let c0 = db.compute_counts(day0).unwrap();
    assert_eq!(c0.overdue, 0);
    assert_eq!(c0.due_today, 0);
    assert_eq!(c0.focused_today, 0);
    assert_eq!(c0.due_soon_7d, 2);
    assert_eq!(c0.upcoming, 5);
    assert_eq!(c0.total_open, 5);

    // 3. Pin legacy-1 for today via set_todo_focus_with_undo -> NEVER alters due_date, overdue, or due_today!
    let (pinned, undo_pin) = db
        .set_todo_focus_with_undo("legacy-1", Some("2026-12-30"), "pc1")
        .unwrap();
    assert_eq!(pinned.focus_date.as_deref(), Some("2026-12-30"));
    assert_eq!(pinned.due_date.as_deref(), Some("2027-01-05"));
    assert!(undo_pin.label_vi.contains("Đã ghim làm hôm nay"));

    let c1 = db.compute_counts(day0).unwrap();
    assert_eq!(c1.overdue, 0, "focus_date must NEVER pollute overdue");
    assert_eq!(c1.due_today, 0, "focus_date must NEVER pollute due_today");
    assert_eq!(c1.focused_today, 1);
    assert_eq!(c1.due_soon_7d, 2);

    // Cross midnight to 2026-12-31: focus persists (2026-12-30 <= 2026-12-31), STILL not overdue/due_today, and due-8d (2027-01-07) enters due_soon_7d!
    let c_next = db.compute_counts(day1).unwrap();
    assert_eq!(c_next.overdue, 0);
    assert_eq!(c_next.due_today, 0);
    assert_eq!(c_next.focused_today, 1);
    assert_eq!(c_next.due_soon_7d, 3);

    // Verify TODO_LIVE.md shows `[Focus]` marker while preserving real due_date.
    let md = render_todo_markdown(&db).unwrap();
    assert!(md.contains("Due in 6 days `[Focus]` `[HIGH]` · due `2027-01-05`"));

    // Undo restores focus_date back to None.
    db.apply_undo(Some(&undo_pin.id), "pc1").unwrap();
    let restored = db.get_todo("legacy-1").unwrap().unwrap();
    assert_eq!(restored.focus_date, None);
    assert_eq!(restored.due_date.as_deref(), Some("2027-01-05"));
    assert_eq!(db.compute_counts(day0).unwrap().focused_today, 0);

    // 4. LWW sync of focus_date across JSON mirror (including v0.1.0 JSON without focus_date).
    let mirror_dir = tmp.path().join("mirror");
    db.set_todo_focus_with_undo("legacy-1", Some("2026-12-30"), "pc1")
        .unwrap();
    export_all(&db, &mirror_dir).unwrap();

    let db2 = Database::open_in_memory().unwrap();
    import_all_lww(&db2, &mirror_dir).unwrap();
    let synced = db2.get_todo("legacy-1").unwrap().unwrap();
    assert_eq!(synced.focus_date.as_deref(), Some("2026-12-30"));

    // Older incoming update without focus_date must NOT overwrite newer focused record.
    let mut stale = synced.clone();
    stale.focus_date = None;
    stale.updated_at_utc = "2020-01-01T00:00:00Z".into();
    assert!(!db2.upsert_todo_lww(&stale).unwrap());
    assert_eq!(
        db2.get_todo("legacy-1").unwrap().unwrap().focus_date.as_deref(),
        Some("2026-12-30")
    );
}

#[test]
fn first_push_empty_bare_repo_and_clone_private_hub_workflow() {
    let tmp = TempDir::new().unwrap();
    let bare = tmp.path().join("empty-remote.git");
    let pc_a = tmp.path().join("pc-a");
    let pc_b = tmp.path().join("pc-b");
    fs::create_dir_all(&bare).unwrap();
    fs::create_dir_all(&pc_a).unwrap();

    // Brand-new EMPTY bare remote (zero commits, zero branches).
    assert_eq!(git(&bare, &["init", "--bare", "-b", "main"]).0, 0);
    init_git_repo(&pc_a);
    // Add .githooks folder so we can verify clone_private_hub configures core.hooksPath!
    fs::create_dir_all(pc_a.join(".githooks")).unwrap();
    fs::write(pc_a.join(".githooks").join("README.txt"), "hooks placeholder\n").unwrap();
    assert_eq!(git(&pc_a, &["add", ".gitattributes", ".githooks/README.txt"]).0, 0);
    assert_eq!(git(&pc_a, &["commit", "-m", "init local hub"]).0, 0);

    let bare_str = bare.to_string_lossy().into_owned();
    assert_eq!(git(&pc_a, &["remote", "add", "origin", &bare_str]).0, 0);
    assert_eq!(current_branch(&pc_a), "main");
    assert_eq!(remote_branch_exists(&pc_a, "main").unwrap(), false);

    let db_a = Database::open_in_memory().unwrap();
    db_a.upsert_cluster(&Cluster {
        id: "work".into(),
        slug: "work".into(),
        name: "Work".into(),
        description: String::new(),
        color: "#0ea5e9".into(),
        sort_order: 0,
        updated_at_utc: "2026-12-30T01:00:00Z".into(),
        updated_by_host: "pc-a".into(),
        deleted_at_utc: None,
    })
    .unwrap();
    db_a.upsert_todo(&TodoItem {
        id: "t-focus".into(),
        cluster_id: "work".into(),
        title: "Pinned first-push task".into(),
        notes: String::new(),
        priority: Priority::High,
        status: TodoStatus::Open,
        due_date: Some("2027-01-05".into()),
        due_time_vn: None,
        focus_date: Some("2026-12-30".into()),
        source_job_id: None,
        sort_order: 0,
        created_at_utc: "2026-12-30T01:00:00Z".into(),
        completed_at_utc: None,
        updated_at_utc: "2026-12-30T01:00:00Z".into(),
        updated_by_host: "pc-a".into(),
        deleted_at_utc: None,
    })
    .unwrap();
    db_a.upsert_job(&JobDef {
        id: "j-all".into(),
        slug: "all-host-script".into(),
        name: "All Host Script".into(),
        description: String::new(),
        cluster_id: Some("work".into()),
        enabled: true,
        timezone: "Asia/Ho_Chi_Minh".into(),
        schedule: JobSchedule::Daily { hour: 9, minute: 0 },
        kind: JobKind::ZeroLlmScript,
        risk_tier: RiskTier::G1,
        auto_run: false,
        allowed_hosts: vec!["all".into()],
        create_todo_on_trigger: false,
        todo_title_template: None,
        action: JobAction {
            command: Some("${SHARED_PY}".into()),
            working_dir: Some("${SHARED_DIR}".into()),
            ..Default::default()
        },
        last_triggered_slot: None,
        last_run_at_utc: None,
        last_run_status: None,
        snoozed_until_utc: None,
        updated_at_utc: "2026-12-30T01:00:00Z".into(),
        updated_by_host: "pc-a".into(),
        deleted_at_utc: None,
    })
    .unwrap();
    db_a.upsert_job(&JobDef {
        id: "j-work-only".into(),
        slug: "work-only-script".into(),
        name: "Work Only Script".into(),
        description: String::new(),
        cluster_id: Some("work".into()),
        enabled: true,
        timezone: "Asia/Ho_Chi_Minh".into(),
        schedule: JobSchedule::Daily { hour: 9, minute: 0 },
        kind: JobKind::ZeroLlmScript,
        risk_tier: RiskTier::G1,
        auto_run: false,
        allowed_hosts: vec!["work-pc".into()],
        create_todo_on_trigger: false,
        todo_title_template: None,
        action: JobAction {
            command: Some("${WORK_ONLY_BIN}".into()),
            ..Default::default()
        },
        last_triggered_slot: None,
        last_run_at_utc: None,
        last_run_status: None,
        snoozed_until_utc: None,
        updated_at_utc: "2026-12-30T01:00:00Z".into(),
        updated_by_host: "pc-a".into(),
        deleted_at_utc: None,
    })
    .unwrap();

    // pull_and_import on empty remote must NOT fail with conflict/error!
    let pull_empty = GitSyncProvider.pull_and_import(&db_a, &pc_a);
    assert_eq!(pull_empty.status, SyncStatusCode::NoChanges);

    // sync_now on empty remote skips pull --rebase and pushes via `git push -u origin main`!
    let first_push = GitSyncProvider.sync_now(&db_a, &pc_a, "pc-a");
    assert_eq!(first_push.status, SyncStatusCode::Synced);
    assert!(remote_branch_exists(&pc_a, "main").unwrap());

    let diag_a = inspect_sync_diagnostics(
        Some(&pc_a),
        &LocalVars {
            machine_role: "work-pc".into(),
            machine_name: "pc-a".into(),
            vars: BTreeMap::new(),
        },
        &db_a.list_jobs(false).unwrap(),
    );
    assert!(diag_a.data_dir_valid);
    assert!(diag_a.has_git_dir);
    assert!(diag_a.has_remote);
    assert!(diag_a.has_upstream);
    assert!(diag_a.git_available);
    assert_eq!(diag_a.branch, "main");
    assert_eq!(
        diag_a.missing_local_vars,
        vec![
            "SHARED_DIR".to_string(),
            "SHARED_PY".to_string(),
            "WORK_ONLY_BIN".to_string()
        ]
    );

    // Second sync with no changes -> NoChanges cleanly.
    let second_sync = GitSyncProvider.sync_now(&db_a, &pc_a, "pc-a");
    assert_eq!(second_sync.status, SyncStatusCode::NoChanges);

    // Generate TD1: join code from Machine 1 and decode on Machine 2.
    let code = encode_sync_join_code(&bare_str, &diag_a.branch, "personal-pc").unwrap();
    let join_info = decode_sync_join_code(&code).unwrap();
    assert_eq!(join_info.remote_url, bare_str);
    assert_eq!(join_info.branch, "main");
    assert_eq!(join_info.suggested_role, "personal-pc");

    // Negative controls on clone_private_hub: embedded creds & non-empty target folder rejected.
    assert!(
        clone_private_hub(
            "https://user:pass@github.com/example/repo.git",
            &tmp.path().join("bad-cred"),
            Some("main"),
            "personal-pc",
            "pc-b",
        )
        .is_err()
    );
    let non_empty = tmp.path().join("occupied");
    fs::create_dir_all(&non_empty).unwrap();
    fs::write(non_empty.join("existing.txt"), "keep me").unwrap();
    assert!(
        clone_private_hub(&bare_str, &non_empty, Some("main"), "personal-pc", "pc-b").is_err()
    );

    // Positive clone_private_hub into pc_b.
    let cloned_path = clone_private_hub(
        &join_info.remote_url,
        &pc_b,
        Some(&join_info.branch),
        &join_info.suggested_role,
        "pc-b",
    )
    .expect("clone_private_hub succeeds");
    assert_eq!(cloned_path, pc_b.to_string_lossy());

    // Verify core.hooksPath configured automatically because .githooks exists.
    let (hook_code, hook_out, _) = git(&pc_b, &["config", "--get", "core.hooksPath"]);
    assert_eq!(hook_code, 0);
    assert_eq!(hook_out.trim(), ".githooks");

    // Verify local-vars.json skeleton written with Machine 2 role/name.
    assert!(pc_b.join("local-vars.json").is_file());
    let lv_b = load_local_vars(Some(&pc_b), "fallback", "fallback");
    assert_eq!(lv_b.machine_role, "personal-pc");
    assert_eq!(lv_b.machine_name, "pc-b");

    // Import LWW into fresh Machine 2 SQLite DB and verify diagnostics.
    let db_b = Database::open_in_memory().unwrap();
    let imp_b = import_all_lww(&db_b, &pc_b).unwrap();
    assert_eq!(imp_b.clusters_updated, 1);
    assert_eq!(imp_b.todos_updated, 1);
    assert_eq!(imp_b.jobs_updated, 2);
    let t_b = db_b.get_todo("t-focus").unwrap().unwrap();
    assert_eq!(t_b.focus_date.as_deref(), Some("2026-12-30"));
    assert_eq!(t_b.due_date.as_deref(), Some("2027-01-05"));

    let diag_b = inspect_sync_diagnostics(Some(&pc_b), &lv_b, &db_b.list_jobs(false).unwrap());
    assert!(diag_b.data_dir_valid && diag_b.has_remote && diag_b.has_upstream);
    // On personal-pc, WORK_ONLY_BIN (allowed_hosts=["work-pc"]) must NOT be flagged as missing!
    assert_eq!(
        diag_b.missing_local_vars,
        vec!["SHARED_DIR".to_string(), "SHARED_PY".to_string()]
    );
}

#[test]
fn local_api_security_crud_focus_defer_undo_and_token_rotation() {
    let tmp = TempDir::new().unwrap();
    let db_file = tmp.path().join("api-test.db");
    let discovery_path = tmp.path().join("local-api.json");

    let db = Arc::new(Mutex::new(Database::open(&db_file).unwrap()));
    let cfg = Arc::new(Mutex::new(AppConfig::default()));
    let mutations = Arc::new(AtomicUsize::new(0));
    let mutations_cb = Arc::clone(&mutations);

    let handle = start_local_api_server(LocalApiContext {
        db: Arc::clone(&db),
        config: Arc::clone(&cfg),
        preferred_port: 0,
        discovery_path: discovery_path.clone(),
        on_mutation: Arc::new(move || {
            mutations_cb.fetch_add(1, Ordering::SeqCst);
        }),
        on_sync: None,
        api_key_override: None,
    })
    .expect("local api starts on ephemeral loopback port");

    let base = handle.base_url();
    assert!(base.starts_with("http://127.0.0.1:"));
    assert!(base.ends_with("/v1"));

    // Verify discovery file format & contents.
    let disc = read_discovery_file(&discovery_path).expect("discovery file readable");
    assert!(disc.enabled);
    assert!(disc.running);
    assert_eq!(disc.port, handle.port());
    assert_eq!(disc.base_url, base);
    assert_eq!(disc.pid, std::process::id());
    assert_eq!(disc.version, env!("CARGO_PKG_VERSION"));
    assert!(is_valid_token_format(&disc.token));
    let initial_token = disc.token.clone();

    let client = reqwest::blocking::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(10))
        .build()
        .expect("reqwest client");

    // 1. GET /v1/health succeeds without token and emits ZERO CORS headers.
    let health_resp = client.get(format!("{base}/health")).send().unwrap();
    assert_eq!(health_resp.status().as_u16(), 200);
    assert!(
        health_resp.headers().get("access-control-allow-origin").is_none(),
        "Local API must NEVER emit Access-Control-Allow-Origin"
    );
    let health_json: serde_json::Value = health_resp.json().unwrap();
    assert_eq!(health_json["ok"], true);
    assert_eq!(health_json["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(health_json["app"], "TaskDock");

    // 2. GET /v1/summary without token & wrong token -> 401 Unauthorized.
    let unauth = client.get(format!("{base}/summary")).send().unwrap();
    assert_eq!(unauth.status().as_u16(), 401);
    assert!(unauth.headers().get("access-control-allow-origin").is_none());

    let wrong = client
        .get(format!("{base}/summary"))
        .header("Authorization", "Bearer tdk_0000000000000000000000000000000000000000000000000000000000000000")
        .send()
        .unwrap();
    assert_eq!(wrong.status().as_u16(), 401);

    let auth_header = format!("Bearer {initial_token}");

    // 3. DELETE hard-blocked (405) and /run hard-blocked (403).
    let del_resp = client
        .delete(format!("{base}/todos/any"))
        .header("Authorization", &auth_header)
        .send()
        .unwrap();
    assert_eq!(del_resp.status().as_u16(), 405);

    let run_resp = client
        .post(format!("{base}/jobs/any/run"))
        .header("Authorization", &auth_header)
        .send()
        .unwrap();
    assert_eq!(run_resp.status().as_u16(), 403);

    // 4. POST /v1/todos creates task with [via owl-master], fires on_mutation, records Undo.
    let create_resp = client
        .post(format!("{base}/todos"))
        .header("Authorization", &auth_header)
        .json(&serde_json::json!({
            "title": "Verify Local API contract",
            "cluster": "engineering",
            "priority": "high",
            "due_date": "2027-01-10",
            "notes": "Initial API check",
            "source_agent": "owl-master"
        }))
        .send()
        .unwrap();
    assert_eq!(create_resp.status().as_u16(), 201);
    assert_eq!(mutations.load(Ordering::SeqCst), 1);

    let created_json: serde_json::Value = create_resp.json().unwrap();
    let todo_id = created_json["todo"]["id"].as_str().unwrap().to_string();
    assert_eq!(created_json["todo"]["title"], "Verify Local API contract");
    let created_notes = created_json["todo"]["notes"].as_str().unwrap();
    assert!(created_notes.contains("Initial API check"));
    assert!(created_notes.contains("[via owl-master]"));
    assert!(created_json["undo"]["id"].as_str().is_some());

    // Verify GET /v1/todos and GET /v1/clusters return created item & cluster.
    let list_json: serde_json::Value = client
        .get(format!("{base}/todos?status=open&cluster=engineering"))
        .header("Authorization", &auth_header)
        .send()
        .unwrap()
        .json()
        .unwrap();
    assert_eq!(list_json["count"], 1);
    assert_eq!(list_json["todos"][0]["id"], todo_id);

    let clusters_json: serde_json::Value = client
        .get(format!("{base}/clusters"))
        .header("Authorization", &auth_header)
        .send()
        .unwrap()
        .json()
        .unwrap();
    assert_eq!(clusters_json["clusters"].as_array().unwrap().len(), 1);

    // 5. POST /v1/todos/:id/focus (omitted -> VN today, null -> unpin, explicit -> re-pin).
    let today_vn = vn_today_str(Utc::now());
    let focus_default: serde_json::Value = client
        .post(format!("{base}/todos/{todo_id}/focus"))
        .header("Authorization", &auth_header)
        .send()
        .unwrap()
        .json()
        .unwrap();
    assert_eq!(focus_default["todo"]["focus_date"], today_vn);

    let focus_unpin: serde_json::Value = client
        .post(format!("{base}/todos/{todo_id}/focus"))
        .header("Authorization", &auth_header)
        .json(&serde_json::json!({ "date": null }))
        .send()
        .unwrap()
        .json()
        .unwrap();
    assert!(focus_unpin["todo"]["focus_date"].is_null());

    let focus_repin: serde_json::Value = client
        .post(format!("{base}/todos/{todo_id}/focus"))
        .header("Authorization", &auth_header)
        .json(&serde_json::json!({ "date": today_vn }))
        .send()
        .unwrap()
        .json()
        .unwrap();
    assert_eq!(focus_repin["todo"]["focus_date"], today_vn);

    // 6. POST /v1/todos/:id/defer updates due_date cleanly.
    let defer_resp: serde_json::Value = client
        .post(format!("{base}/todos/{todo_id}/defer"))
        .header("Authorization", &auth_header)
        .json(&serde_json::json!({ "due_date": "2027-02-15" }))
        .send()
        .unwrap()
        .json()
        .unwrap();
    assert_eq!(defer_resp["todo"]["due_date"], "2027-02-15");

    // 7. PATCH /v1/todos/:id updates fields & appends attribution.
    let patch_resp: serde_json::Value = client
        .patch(format!("{base}/todos/{todo_id}"))
        .header("Authorization", &auth_header)
        .json(&serde_json::json!({
            "title": "Verify Local API contract v2",
            "priority": "normal",
            "source_agent": "qa-bot"
        }))
        .send()
        .unwrap()
        .json()
        .unwrap();
    assert_eq!(patch_resp["todo"]["title"], "Verify Local API contract v2");
    assert_eq!(patch_resp["todo"]["priority"], "normal");
    assert!(patch_resp["todo"]["notes"].as_str().unwrap().contains("[via qa-bot]"));

    // 8. GET /v1/summary reflects counts, clusters, and focused_today bucket accurately.
    let summary_before_done: serde_json::Value = client
        .get(format!("{base}/summary"))
        .header("Authorization", &auth_header)
        .send()
        .unwrap()
        .json()
        .unwrap();
    assert_eq!(summary_before_done["counts"]["total_open"], 1);
    assert_eq!(summary_before_done["counts"]["focused_today"], 1);
    assert_eq!(summary_before_done["today_vn"], today_vn);
    assert_eq!(
        summary_before_done["buckets"]["focused_today"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    // 9. POST /v1/todos/:id/done completes todo and updates summary counts.
    let done_resp: serde_json::Value = client
        .post(format!("{base}/todos/{todo_id}/done"))
        .header("Authorization", &auth_header)
        .send()
        .unwrap()
        .json()
        .unwrap();
    assert_eq!(done_resp["todo"]["status"], "done");

    let summary_after_done: serde_json::Value = client
        .get(format!("{base}/summary"))
        .header("Authorization", &auth_header)
        .send()
        .unwrap()
        .json()
        .unwrap();
    assert_eq!(summary_after_done["counts"]["total_open"], 0);
    assert_eq!(summary_after_done["counts"]["done_today"], 1);

    // 10. Create + real Undo removes the newly created todo cleanly.
    let temp_create: serde_json::Value = client
        .post(format!("{base}/todos"))
        .header("Authorization", &auth_header)
        .json(&serde_json::json!({ "title": "Temporary undoable task" }))
        .send()
        .unwrap()
        .json()
        .unwrap();
    let temp_id = temp_create["todo"]["id"].as_str().unwrap().to_string();
    let temp_undo_id = temp_create["undo"]["id"].as_str().unwrap().to_string();
    {
        let db_g = db.lock().unwrap();
        let applied = db_g.apply_undo(Some(&temp_undo_id), "test").unwrap();
        assert!(applied.is_some());
        let open_after = db_g.list_todos(false).unwrap();
        assert!(
            !open_after.iter().any(|t| t.id == temp_id),
            "Undo of POST /v1/todos must soft-delete created todo"
        );
    }

    // 11. Token rotation invalidates old token immediately and activates new token.
    let rotated_info = handle.rotate_token().expect("rotate_token succeeds");
    assert!(rotated_info.token.is_none(), "rotate_token must mask token by default");
    let new_token = handle.info(true).token.expect("new token available");
    assert_ne!(new_token, initial_token);
    assert!(is_valid_token_format(&new_token));

    let old_status = client
        .get(format!("{base}/summary"))
        .header("Authorization", &auth_header)
        .send()
        .unwrap()
        .status()
        .as_u16();
    assert_eq!(old_status, 401, "old token must be rejected immediately after rotation");

    let new_status = client
        .get(format!("{base}/summary"))
        .header("Authorization", format!("Bearer {new_token}"))
        .send()
        .unwrap()
        .status()
        .as_u16();
    assert_eq!(new_status, 200, "new token must succeed immediately after rotation");

    // 12. Oversized body (> 1 MB on non-intake route) rejected with 413 Payload Too Large.
    let big_body = "x".repeat(1_050_000);
    let oversized_status = client
        .post(format!("{base}/todos"))
        .header("Authorization", format!("Bearer {new_token}"))
        .header("Content-Type", "application/json")
        .body(big_body)
        .send()
        .unwrap()
        .status()
        .as_u16();
    assert_eq!(oversized_status, 413);

    // 13. Graceful stop marks running=false, and restart reuses the rotated token!
    handle.stop();
    let stopped_disc = read_discovery_file(&discovery_path).unwrap();
    assert!(!stopped_disc.running);
    assert_eq!(stopped_disc.pid, 0);
    assert_eq!(stopped_disc.token, new_token);

    let handle2 = start_local_api_server(LocalApiContext {
        db: Arc::clone(&db),
        config: Arc::clone(&cfg),
        preferred_port: 0,
        discovery_path: discovery_path.clone(),
        on_mutation: Arc::new(|| {}),
        on_sync: None,
        api_key_override: None,
    })
    .expect("restarted local api binds cleanly");
    assert_eq!(
        handle2.info(true).token.as_deref(),
        Some(new_token.as_str()),
        "valid tdk_* token must be reused across restarts"
    );
    handle2.stop();
}

#[test]
fn local_api_ai_intake_returns_draft_proposals_without_auto_committing() {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    // Spin up a tiny mock OpenAI-compatible server on 127.0.0.1:0.
    let mock = TcpListener::bind("127.0.0.1:0").unwrap();
    let mock_port = mock.local_addr().unwrap().port();
    let mock_thread = thread::spawn(move || {
        if let Ok((mut stream, _)) = mock.accept() {
            let mut buf = [0u8; 4096];
            let _ = stream.read(&mut buf);
            let content = serde_json::json!({
                "tasks": [{
                    "title": "Draft task from mock local AI",
                    "cluster_id": "work",
                    "suggested_new_cluster": null,
                    "priority": "high",
                    "due_date": "2027-01-12",
                    "focus_today": true,
                    "notes": "Draft only",
                    "duplicate_of_todo_id": null,
                    "duplicate_reason": null,
                    "confidence": "high"
                }]
            })
            .to_string();
            let resp_body = serde_json::json!({
                "id": "chatcmpl-mock",
                "choices": [{
                    "message": { "role": "assistant", "content": content }
                }]
            })
            .to_string();
            let http = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nX-Request-ID: req-mock-api-1\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                resp_body.len(),
                resp_body
            );
            let _ = stream.write_all(http.as_bytes());
        }
    });

    let tmp = TempDir::new().unwrap();
    let db = Arc::new(Mutex::new(Database::open_in_memory().unwrap()));
    db.lock()
        .unwrap()
        .upsert_cluster(&Cluster {
            id: "work".into(),
            slug: "work".into(),
            name: "Work".into(),
            description: String::new(),
            color: "#0ea5e9".into(),
            sort_order: 0,
            updated_at_utc: "2026-12-30T00:00:00Z".into(),
            updated_by_host: "test".into(),
            deleted_at_utc: None,
        })
        .unwrap();

    let mut app_cfg = AppConfig::default();
    app_cfg.ai = AiConfig {
        profile_name: "Mock Local AI".into(),
        lan_base_url: Some(format!("http://127.0.0.1:{mock_port}/v1")),
        wan_base_url: None,
        model: "local-vision-4b".into(),
        custom_headers: BTreeMap::new(),
        private_ai_only: true,
        from_sidecar: false,
        timeout_secs: 15,
    };
    let mutations = Arc::new(AtomicUsize::new(0));
    let mutations_cb = Arc::clone(&mutations);

    let handle = start_local_api_server(LocalApiContext {
        db: Arc::clone(&db),
        config: Arc::new(Mutex::new(app_cfg)),
        preferred_port: 0,
        discovery_path: tmp.path().join("local-api.json"),
        on_mutation: Arc::new(move || {
            mutations_cb.fetch_add(1, Ordering::SeqCst);
        }),
        on_sync: None,
        api_key_override: Some("mock-local-key".into()),
    })
    .unwrap();

    let token = handle.info(true).token.unwrap();
    let client = reqwest::blocking::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(10))
        .build()
        .unwrap();

    let resp = client
        .post(format!("{}/ai/intake", handle.base_url()))
        .header("Authorization", format!("Bearer {token}"))
        .json(&serde_json::json!({
            "text": "Please prepare draft task by 2027-01-12",
            "hint": "work",
            "images": []
        }))
        .send()
        .unwrap();
    assert_eq!(resp.status().as_u16(), 200);
    let body: serde_json::Value = resp.json().unwrap();
    assert_eq!(body["tasks"].as_array().unwrap().len(), 1);
    assert_eq!(body["tasks"][0]["title"], "Draft task from mock local AI");
    assert_eq!(body["endpointKind"], "lan");
    assert_eq!(body["requestId"], "req-mock-api-1");

    // Draft-only invariant: DB must still have 0 todos and on_mutation must NOT have fired!
    assert_eq!(mutations.load(Ordering::SeqCst), 0);
    assert!(db.lock().unwrap().list_todos(false).unwrap().is_empty());

    handle.stop();
    let _ = mock_thread.join();
}

#[test]
fn tdai1_ai_profile_code_generic_roundtrip_and_secret_rejection() {
    let mut headers = BTreeMap::new();
    headers.insert("x-gateway-routing".to_string(), "team-default".to_string());

    let cfg = AiConfig {
        profile_name: "Team Local Gateway".to_string(),
        lan_base_url: Some("http://192.168.1.10:8443/v1".to_string()),
        wan_base_url: Some("https://ai-gateway.example.com/v1".to_string()),
        model: "local-vision-4b".to_string(),
        custom_headers: headers.clone(),
        private_ai_only: true,
        from_sidecar: false,
        timeout_secs: 45,
    };

    let encoded = encode_ai_profile_code(&cfg).expect("TDAI1 encode succeeds");
    assert!(encoded.code.starts_with("TDAI1:"));

    let decoded = decode_ai_profile_code(&encoded.code).expect("TDAI1 decode succeeds");
    assert_eq!(decoded.profile_name, "Team Local Gateway");
    assert_eq!(
        decoded.lan_base_url.as_deref(),
        Some("http://192.168.1.10:8443/v1")
    );
    assert_eq!(
        decoded.wan_base_url.as_deref(),
        Some("https://ai-gateway.example.com/v1")
    );
    assert_eq!(decoded.model, "local-vision-4b");
    assert_eq!(decoded.custom_headers, headers);
    assert!(decoded.private_ai_only);

    // Cloud host rejected when private_ai_only = true.
    let mut cloud_cfg = cfg.clone();
    cloud_cfg.wan_base_url = Some("https://api.openai.com/v1".to_string());
    assert!(encode_ai_profile_code(&cloud_cfg).is_err());
}

