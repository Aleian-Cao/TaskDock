use chrono::{TimeZone, Utc};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;
use taskdock_core::config::load_local_vars;
use taskdock_core::db::Database;
use taskdock_core::mirror::{export_all, import_all_lww, render_todo_markdown};
use taskdock_core::models::{
    decode_sync_join_code, encode_sync_join_code, Cluster, JobAction, JobDef, JobKind,
    JobSchedule, LocalVars, Priority, RiskTier, RunStatus, RunTrigger, TodoItem, TodoStatus,
};
use taskdock_core::runner::{resolve_vars, run_zero_llm_job};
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
        focus_date: None,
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

