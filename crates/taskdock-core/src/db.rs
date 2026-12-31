use crate::models::{
    now_utc_iso, parse_utc, Cluster, DashboardCounts, JobDef, Priority, RunRecord, RunStatus,
    RunTrigger, TodoItem, TodoStatus, UndoEntry,
};
use chrono::{DateTime, Duration, Utc};
use chrono_tz::Asia::Ho_Chi_Minh;
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;
use uuid::Uuid;

pub struct Database {
    conn: Connection,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Cannot create database folder {}: {e}", parent.display()))?;
        }
        let conn = Connection::open(path)
            .map_err(|e| format!("Cannot open SQLite DB {}: {e}", path.display()))?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )
        .map_err(|e| format!("Cannot configure SQLite pragmas: {e}"))?;
        let db = Self { conn };
        db.migrate()?;
        Ok(db)
    }

    pub fn open_in_memory() -> Result<Self, String> {
        let conn = Connection::open_in_memory()
            .map_err(|e| format!("Cannot open in-memory SQLite DB: {e}"))?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")
            .map_err(|e| format!("Cannot configure in-memory SQLite: {e}"))?;
        let db = Self { conn };
        db.migrate()?;
        Ok(db)
    }

    fn migrate(&self) -> Result<(), String> {
        self.conn
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS clusters (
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

                CREATE TABLE IF NOT EXISTS todos (
                    id TEXT PRIMARY KEY,
                    cluster_id TEXT NOT NULL,
                    title TEXT NOT NULL,
                    notes TEXT NOT NULL DEFAULT '',
                    priority TEXT NOT NULL DEFAULT 'normal',
                    status TEXT NOT NULL DEFAULT 'open',
                    due_date TEXT,
                    due_time_vn TEXT,
                    focus_date TEXT,
                    source_job_id TEXT,
                    sort_order INTEGER NOT NULL DEFAULT 0,
                    created_at_utc TEXT NOT NULL,
                    completed_at_utc TEXT,
                    updated_at_utc TEXT NOT NULL,
                    updated_by_host TEXT NOT NULL DEFAULT 'local',
                    deleted_at_utc TEXT
                );

                CREATE TABLE IF NOT EXISTS jobs (
                    id TEXT PRIMARY KEY,
                    slug TEXT NOT NULL,
                    name TEXT NOT NULL,
                    json_payload TEXT NOT NULL,
                    updated_at_utc TEXT NOT NULL,
                    updated_by_host TEXT NOT NULL DEFAULT 'local',
                    deleted_at_utc TEXT
                );

                CREATE TABLE IF NOT EXISTS runs (
                    id TEXT PRIMARY KEY,
                    job_id TEXT NOT NULL,
                    job_name TEXT NOT NULL,
                    slot_key TEXT,
                    trigger_type TEXT NOT NULL,
                    status TEXT NOT NULL,
                    started_at_utc TEXT NOT NULL,
                    ended_at_utc TEXT,
                    duration_ms INTEGER NOT NULL DEFAULT 0,
                    summary_vi TEXT NOT NULL DEFAULT '',
                    summary_en TEXT NOT NULL DEFAULT '',
                    exit_code INTEGER,
                    log_excerpt TEXT NOT NULL DEFAULT '',
                    host_name TEXT NOT NULL DEFAULT 'local'
                );

                CREATE TABLE IF NOT EXISTS undo_log (
                    id TEXT PRIMARY KEY,
                    entity_type TEXT NOT NULL,
                    entity_id TEXT NOT NULL,
                    action TEXT NOT NULL,
                    prev_json TEXT NOT NULL,
                    label_vi TEXT NOT NULL,
                    label_en TEXT NOT NULL,
                    created_at_utc TEXT NOT NULL
                );

                CREATE TABLE IF NOT EXISTS meta (
                    key TEXT PRIMARY KEY,
                    value TEXT NOT NULL
                );

                CREATE INDEX IF NOT EXISTS idx_todos_cluster ON todos(cluster_id);
                CREATE INDEX IF NOT EXISTS idx_todos_status ON todos(status);
                CREATE INDEX IF NOT EXISTS idx_runs_started ON runs(started_at_utc DESC);
                CREATE INDEX IF NOT EXISTS idx_runs_job_slot ON runs(job_id, slot_key);",
            )
            .map_err(|e| format!("SQLite migration failed: {e}"))?;

        // Idempotent v0.2.0 migration: add focus_date column to existing v0.1.0 databases.
        let has_focus_date = {
            let mut stmt = self
                .conn
                .prepare("PRAGMA table_info(todos)")
                .map_err(|e| format!("SQLite table_info(todos) failed: {e}"))?;
            let cols = stmt
                .query_map([], |r| r.get::<_, String>(1))
                .map_err(|e| format!("SQLite table_info query failed: {e}"))?;
            let mut found = false;
            for col in cols {
                if col.map_err(|e| e.to_string())? == "focus_date" {
                    found = true;
                    break;
                }
            }
            found
        };
        if !has_focus_date {
            self.conn
                .execute("ALTER TABLE todos ADD COLUMN focus_date TEXT", [])
                .map_err(|e| format!("SQLite migration add focus_date failed: {e}"))?;
        }
        Ok(())
    }

    pub fn get_meta(&self, key: &str) -> Result<Option<String>, String> {
        self.conn
            .query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0))
            .optional()
            .map_err(|e| format!("DB get_meta error: {e}"))
    }

    pub fn set_meta(&self, key: &str, value: &str) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO meta(key, value) VALUES(?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )
            .map_err(|e| format!("DB set_meta error: {e}"))?;
        Ok(())
    }

    pub fn list_clusters(&self, include_deleted: bool) -> Result<Vec<Cluster>, String> {
        let sql = if include_deleted {
            "SELECT id, slug, name, description, color, sort_order, updated_at_utc, updated_by_host, deleted_at_utc
             FROM clusters ORDER BY sort_order ASC, name ASC"
        } else {
            "SELECT id, slug, name, description, color, sort_order, updated_at_utc, updated_by_host, deleted_at_utc
             FROM clusters WHERE deleted_at_utc IS NULL ORDER BY sort_order ASC, name ASC"
        };
        let mut stmt = self.conn.prepare(sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                Ok(Cluster {
                    id: r.get(0)?,
                    slug: r.get(1)?,
                    name: r.get(2)?,
                    description: r.get(3)?,
                    color: r.get(4)?,
                    sort_order: r.get(5)?,
                    updated_at_utc: r.get(6)?,
                    updated_by_host: r.get(7)?,
                    deleted_at_utc: r.get(8)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn get_cluster(&self, id: &str) -> Result<Option<Cluster>, String> {
        self.conn
            .query_row(
                "SELECT id, slug, name, description, color, sort_order, updated_at_utc, updated_by_host, deleted_at_utc
                 FROM clusters WHERE id = ?1",
                [id],
                |r| {
                    Ok(Cluster {
                        id: r.get(0)?,
                        slug: r.get(1)?,
                        name: r.get(2)?,
                        description: r.get(3)?,
                        color: r.get(4)?,
                        sort_order: r.get(5)?,
                        updated_at_utc: r.get(6)?,
                        updated_by_host: r.get(7)?,
                        deleted_at_utc: r.get(8)?,
                    })
                },
            )
            .optional()
            .map_err(|e| e.to_string())
    }

    pub fn upsert_cluster(&self, c: &Cluster) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO clusters(id, slug, name, description, color, sort_order, updated_at_utc, updated_by_host, deleted_at_utc)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT(id) DO UPDATE SET
                   slug = excluded.slug,
                   name = excluded.name,
                   description = excluded.description,
                   color = excluded.color,
                   sort_order = excluded.sort_order,
                   updated_at_utc = excluded.updated_at_utc,
                   updated_by_host = excluded.updated_by_host,
                   deleted_at_utc = excluded.deleted_at_utc",
                params![
                    c.id,
                    c.slug,
                    c.name,
                    c.description,
                    c.color,
                    c.sort_order,
                    c.updated_at_utc,
                    c.updated_by_host,
                    c.deleted_at_utc
                ],
            )
            .map_err(|e| format!("DB upsert_cluster error: {e}"))?;
        Ok(())
    }

    pub fn upsert_cluster_lww(&self, incoming: &Cluster) -> Result<bool, String> {
        if let Some(existing) = self.get_cluster(&incoming.id)? {
            if !is_newer_lww(
                &incoming.updated_at_utc,
                &incoming.updated_by_host,
                &existing.updated_at_utc,
                &existing.updated_by_host,
            ) {
                return Ok(false);
            }
        }
        self.upsert_cluster(incoming)?;
        Ok(true)
    }

    pub fn list_todos(&self, include_deleted: bool) -> Result<Vec<TodoItem>, String> {
        let sql = if include_deleted {
            "SELECT id, cluster_id, title, notes, priority, status, due_date, due_time_vn, focus_date, source_job_id,
                    sort_order, created_at_utc, completed_at_utc, updated_at_utc, updated_by_host, deleted_at_utc
             FROM todos ORDER BY sort_order ASC, created_at_utc ASC"
        } else {
            "SELECT id, cluster_id, title, notes, priority, status, due_date, due_time_vn, focus_date, source_job_id,
                    sort_order, created_at_utc, completed_at_utc, updated_at_utc, updated_by_host, deleted_at_utc
             FROM todos WHERE deleted_at_utc IS NULL ORDER BY sort_order ASC, created_at_utc ASC"
        };
        let mut stmt = self.conn.prepare(sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], map_todo_row)
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn get_todo(&self, id: &str) -> Result<Option<TodoItem>, String> {
        self.conn
            .query_row(
                "SELECT id, cluster_id, title, notes, priority, status, due_date, due_time_vn, focus_date, source_job_id,
                        sort_order, created_at_utc, completed_at_utc, updated_at_utc, updated_by_host, deleted_at_utc
                 FROM todos WHERE id = ?1",
                [id],
                map_todo_row,
            )
            .optional()
            .map_err(|e| e.to_string())
    }

    pub fn upsert_todo(&self, t: &TodoItem) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO todos(id, cluster_id, title, notes, priority, status, due_date, due_time_vn, focus_date, source_job_id,
                                   sort_order, created_at_utc, completed_at_utc, updated_at_utc, updated_by_host, deleted_at_utc)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)
                 ON CONFLICT(id) DO UPDATE SET
                   cluster_id = excluded.cluster_id,
                   title = excluded.title,
                   notes = excluded.notes,
                   priority = excluded.priority,
                   status = excluded.status,
                   due_date = excluded.due_date,
                   due_time_vn = excluded.due_time_vn,
                   focus_date = excluded.focus_date,
                   source_job_id = excluded.source_job_id,
                   sort_order = excluded.sort_order,
                   created_at_utc = excluded.created_at_utc,
                   completed_at_utc = excluded.completed_at_utc,
                   updated_at_utc = excluded.updated_at_utc,
                   updated_by_host = excluded.updated_by_host,
                   deleted_at_utc = excluded.deleted_at_utc",
                params![
                    t.id,
                    t.cluster_id,
                    t.title,
                    t.notes,
                    t.priority.as_str(),
                    t.status.as_str(),
                    t.due_date,
                    t.due_time_vn,
                    t.focus_date,
                    t.source_job_id,
                    t.sort_order,
                    t.created_at_utc,
                    t.completed_at_utc,
                    t.updated_at_utc,
                    t.updated_by_host,
                    t.deleted_at_utc
                ],
            )
            .map_err(|e| format!("DB upsert_todo error: {e}"))?;
        Ok(())
    }

    pub fn upsert_todo_lww(&self, incoming: &TodoItem) -> Result<bool, String> {
        if let Some(existing) = self.get_todo(&incoming.id)? {
            if !is_newer_lww(
                &incoming.updated_at_utc,
                &incoming.updated_by_host,
                &existing.updated_at_utc,
                &existing.updated_by_host,
            ) {
                return Ok(false);
            }
        }
        self.upsert_todo(incoming)?;
        Ok(true)
    }

    pub fn record_undo(
        &self,
        entity_type: &str,
        entity_id: &str,
        action: &str,
        prev_json: &str,
        label_vi: &str,
        label_en: &str,
    ) -> Result<UndoEntry, String> {
        let entry = UndoEntry {
            id: Uuid::new_v4().to_string(),
            entity_type: entity_type.to_string(),
            entity_id: entity_id.to_string(),
            action: action.to_string(),
            prev_json: prev_json.to_string(),
            label_vi: label_vi.to_string(),
            label_en: label_en.to_string(),
            created_at_utc: now_utc_iso(),
        };
        self.conn
            .execute(
                "INSERT INTO undo_log(id, entity_type, entity_id, action, prev_json, label_vi, label_en, created_at_utc)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    entry.id,
                    entry.entity_type,
                    entry.entity_id,
                    entry.action,
                    entry.prev_json,
                    entry.label_vi,
                    entry.label_en,
                    entry.created_at_utc
                ],
            )
            .map_err(|e| format!("DB record_undo error: {e}"))?;
        // Keep last 50 undo snapshots.
        let _ = self.conn.execute(
            "DELETE FROM undo_log WHERE id NOT IN (
                SELECT id FROM undo_log ORDER BY created_at_utc DESC, rowid DESC LIMIT 50
            )",
            [],
        );
        Ok(entry)
    }

    pub fn apply_undo(&self, undo_id: Option<&str>, host: &str) -> Result<Option<UndoEntry>, String> {
        let entry_opt = if let Some(id) = undo_id {
            self.conn
                .query_row(
                    "SELECT id, entity_type, entity_id, action, prev_json, label_vi, label_en, created_at_utc
                     FROM undo_log WHERE id = ?1",
                    [id],
                    map_undo_row,
                )
                .optional()
                .map_err(|e| e.to_string())?
        } else {
            self.conn
                .query_row(
                    "SELECT id, entity_type, entity_id, action, prev_json, label_vi, label_en, created_at_utc
                     FROM undo_log ORDER BY created_at_utc DESC, rowid DESC LIMIT 1",
                    [],
                    map_undo_row,
                )
                .optional()
                .map_err(|e| e.to_string())?
        };
        let Some(entry) = entry_opt else {
            return Ok(None);
        };
        let ts = now_utc_iso();
        match entry.entity_type.as_str() {
            "todo" => {
                let mut prev: TodoItem = serde_json::from_str(&entry.prev_json)
                    .map_err(|e| format!("Corrupt undo todo snapshot: {e}"))?;
                prev.updated_at_utc = ts;
                prev.updated_by_host = host.to_string();
                self.upsert_todo(&prev)?;
            }
            "cluster" => {
                let mut prev: Cluster = serde_json::from_str(&entry.prev_json)
                    .map_err(|e| format!("Corrupt undo cluster snapshot: {e}"))?;
                prev.updated_at_utc = ts;
                prev.updated_by_host = host.to_string();
                self.upsert_cluster(&prev)?;
            }
            "job" => {
                let mut prev: JobDef = serde_json::from_str(&entry.prev_json)
                    .map_err(|e| format!("Corrupt undo job snapshot: {e}"))?;
                prev.updated_at_utc = ts;
                prev.updated_by_host = host.to_string();
                self.upsert_job(&prev)?;
            }
            other => return Err(format!("Unsupported undo entity type: {other}")),
        }
        self.conn
            .execute("DELETE FROM undo_log WHERE id = ?1", [&entry.id])
            .map_err(|e| e.to_string())?;
        Ok(Some(entry))
    }

    pub fn set_todo_status_with_undo(
        &self,
        todo_id: &str,
        new_status: TodoStatus,
        host: &str,
    ) -> Result<(TodoItem, UndoEntry), String> {
        let Some(mut item) = self.get_todo(todo_id)? else {
            return Err(format!("Todo not found: {todo_id}"));
        };
        let prev_json = serde_json::to_string(&item).map_err(|e| e.to_string())?;
        let now = now_utc_iso();
        item.status = new_status;
        item.completed_at_utc = if new_status == TodoStatus::Done {
            Some(now.clone())
        } else {
            None
        };
        if new_status == TodoStatus::Archived {
            item.focus_date = None;
        }
        item.updated_at_utc = now;
        item.updated_by_host = host.to_string();
        self.upsert_todo(&item)?;

        let (label_vi, label_en) = match new_status {
            TodoStatus::Done => (
                format!("Đã hoàn thành: {}", item.title),
                format!("Completed: {}", item.title),
            ),
            TodoStatus::Open => (
                format!("Đã mở lại: {}", item.title),
                format!("Reopened: {}", item.title),
            ),
            TodoStatus::Archived => (
                format!("Đã bỏ qua (không làm): {}", item.title),
                format!("Skipped (won't do): {}", item.title),
            ),
        };
        let undo = self.record_undo("todo", &item.id, "status", &prev_json, &label_vi, &label_en)?;
        Ok((item, undo))
    }

    pub fn set_todo_focus_with_undo(
        &self,
        todo_id: &str,
        focus_date: Option<&str>,
        host: &str,
    ) -> Result<(TodoItem, UndoEntry), String> {
        let Some(mut item) = self.get_todo(todo_id)? else {
            return Err(format!("Todo not found: {todo_id}"));
        };
        let prev_json = serde_json::to_string(&item).map_err(|e| e.to_string())?;
        let normalized = focus_date
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
        item.focus_date = normalized.clone();
        item.updated_at_utc = now_utc_iso();
        item.updated_by_host = host.to_string();
        self.upsert_todo(&item)?;

        let (label_vi, label_en) = if normalized.is_some() {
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
        let undo = self.record_undo("todo", &item.id, "focus", &prev_json, &label_vi, &label_en)?;
        Ok((item, undo))
    }

    pub fn delete_todo_permanent(&self, todo_id: &str, host: &str) -> Result<bool, String> {
        // Use tombstone so deletions propagate safely across machines via Git LWW.
        let Some(mut item) = self.get_todo(todo_id)? else {
            return Ok(false);
        };
        let now = now_utc_iso();
        item.deleted_at_utc = Some(now.clone());
        item.updated_at_utc = now;
        item.updated_by_host = host.to_string();
        self.upsert_todo(&item)?;
        Ok(true)
    }

    pub fn list_jobs(&self, include_deleted: bool) -> Result<Vec<JobDef>, String> {
        let sql = if include_deleted {
            "SELECT json_payload FROM jobs ORDER BY name ASC"
        } else {
            "SELECT json_payload FROM jobs WHERE deleted_at_utc IS NULL ORDER BY name ASC"
        };
        let mut stmt = self.conn.prepare(sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?;
        let mut jobs = Vec::new();
        for row in rows {
            let payload = row.map_err(|e| e.to_string())?;
            let job: JobDef = serde_json::from_str(&payload)
                .map_err(|e| format!("Corrupt job payload in DB: {e}"))?;
            jobs.push(job);
        }
        Ok(jobs)
    }

    pub fn get_job(&self, id: &str) -> Result<Option<JobDef>, String> {
        let payload: Option<String> = self
            .conn
            .query_row(
                "SELECT json_payload FROM jobs WHERE id = ?1",
                [id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        match payload {
            Some(p) => Ok(Some(serde_json::from_str(&p).map_err(|e| e.to_string())?)),
            None => Ok(None),
        }
    }

    pub fn upsert_job(&self, job: &JobDef) -> Result<(), String> {
        crate::scheduler::validate_job(job)?;
        let payload = serde_json::to_string(job).map_err(|e| e.to_string())?;
        self.conn
            .execute(
                "INSERT INTO jobs(id, slug, name, json_payload, updated_at_utc, updated_by_host, deleted_at_utc)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(id) DO UPDATE SET
                   slug = excluded.slug,
                   name = excluded.name,
                   json_payload = excluded.json_payload,
                   updated_at_utc = excluded.updated_at_utc,
                   updated_by_host = excluded.updated_by_host,
                   deleted_at_utc = excluded.deleted_at_utc",
                params![
                    job.id,
                    job.slug,
                    job.name,
                    payload,
                    job.updated_at_utc,
                    job.updated_by_host,
                    job.deleted_at_utc
                ],
            )
            .map_err(|e| format!("DB upsert_job error: {e}"))?;
        Ok(())
    }

    pub fn upsert_job_lww(&self, incoming: &JobDef) -> Result<bool, String> {
        crate::scheduler::validate_job(incoming)?;
        if let Some(existing) = self.get_job(&incoming.id)? {
            if !is_newer_lww(
                &incoming.updated_at_utc,
                &incoming.updated_by_host,
                &existing.updated_at_utc,
                &existing.updated_by_host,
            ) {
                return Ok(false);
            }
        }
        self.upsert_job(incoming)?;
        Ok(true)
    }

    pub fn delete_job_permanent(&self, job_id: &str, host: &str) -> Result<bool, String> {
        let Some(mut job) = self.get_job(job_id)? else {
            return Ok(false);
        };
        let now = now_utc_iso();
        job.enabled = false;
        job.deleted_at_utc = Some(now.clone());
        job.updated_at_utc = now;
        job.updated_by_host = host.to_string();
        self.upsert_job(&job)?;
        Ok(true)
    }

    pub fn insert_run(&self, run: &RunRecord) -> Result<(), String> {
        let trigger_str = serde_json::to_string(&run.trigger)
            .map_err(|e| e.to_string())?
            .trim_matches('"')
            .to_string();
        self.conn
            .execute(
                "INSERT INTO runs(id, job_id, job_name, slot_key, trigger_type, status, started_at_utc, ended_at_utc,
                                  duration_ms, summary_vi, summary_en, exit_code, log_excerpt, host_name)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
                 ON CONFLICT(id) DO UPDATE SET
                   status = excluded.status,
                   ended_at_utc = excluded.ended_at_utc,
                   duration_ms = excluded.duration_ms,
                   summary_vi = excluded.summary_vi,
                   summary_en = excluded.summary_en,
                   exit_code = excluded.exit_code,
                   log_excerpt = excluded.log_excerpt",
                params![
                    run.id,
                    run.job_id,
                    run.job_name,
                    run.slot_key,
                    trigger_str,
                    run.status.as_str(),
                    run.started_at_utc,
                    run.ended_at_utc,
                    run.duration_ms as i64,
                    run.summary_vi,
                    run.summary_en,
                    run.exit_code,
                    run.log_excerpt,
                    run.host_name
                ],
            )
            .map_err(|e| format!("DB insert_run error: {e}"))?;
        Ok(())
    }

    pub fn insert_run_if_absent(&self, run: &RunRecord) -> Result<bool, String> {
        let exists: Option<String> = self
            .conn
            .query_row("SELECT id FROM runs WHERE id = ?1", [&run.id], |r| r.get(0))
            .optional()
            .map_err(|e| e.to_string())?;
        if exists.is_some() {
            return Ok(false);
        }
        self.insert_run(run)?;
        Ok(true)
    }

    pub fn list_runs(&self, limit: usize) -> Result<Vec<RunRecord>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, job_id, job_name, slot_key, trigger_type, status, started_at_utc, ended_at_utc,
                        duration_ms, summary_vi, summary_en, exit_code, log_excerpt, host_name
                 FROM runs ORDER BY started_at_utc DESC LIMIT ?1",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([limit as i64], map_run_row)
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn has_run_for_slot(&self, job_id: &str, slot_key: &str) -> Result<bool, String> {
        let found: Option<String> = self
            .conn
            .query_row(
                "SELECT id FROM runs WHERE job_id = ?1 AND slot_key = ?2 LIMIT 1",
                params![job_id, slot_key],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        Ok(found.is_some())
    }

    pub fn list_missed_runs(&self) -> Result<Vec<RunRecord>, String> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT id, job_id, job_name, slot_key, trigger_type, status, started_at_utc, ended_at_utc,
                        duration_ms, summary_vi, summary_en, exit_code, log_excerpt, host_name
                 FROM runs WHERE status = 'missed' ORDER BY started_at_utc DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], map_run_row)
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }

    pub fn dismiss_missed_run(&self, run_id: &str) -> Result<bool, String> {
        let changed = self
            .conn
            .execute(
                "UPDATE runs SET status = 'dismissed', ended_at_utc = ?2 WHERE id = ?1 AND status = 'missed'",
                params![run_id, now_utc_iso()],
            )
            .map_err(|e| e.to_string())?;
        Ok(changed > 0)
    }

    pub fn compute_counts(&self, now_utc: DateTime<Utc>) -> Result<DashboardCounts, String> {
        let now_vn = now_utc.with_timezone(&Ho_Chi_Minh);
        let today_vn = now_vn.format("%Y-%m-%d").to_string();
        let plus_7d_vn = (now_vn + Duration::days(7)).format("%Y-%m-%d").to_string();
        let todos = self.list_todos(false)?;
        let mut overdue = 0usize;
        let mut due_today = 0usize;
        let mut upcoming = 0usize;
        let mut focused_today = 0usize;
        let mut due_soon_7d = 0usize;
        let mut done_today = 0usize;
        let mut total_open = 0usize;

        for t in todos {
            match t.status {
                TodoStatus::Open => {
                    total_open += 1;
                    if let Some(due) = t.due_date.as_deref() {
                        if due < today_vn.as_str() {
                            overdue += 1;
                        } else if due == today_vn.as_str() {
                            due_today += 1;
                        } else {
                            upcoming += 1;
                            if due <= plus_7d_vn.as_str() {
                                due_soon_7d += 1;
                            }
                        }
                    } else {
                        upcoming += 1;
                    }
                    if let Some(focus) = t.focus_date.as_deref() {
                        if !focus.is_empty() && focus <= today_vn.as_str() {
                            focused_today += 1;
                        }
                    }
                }
                TodoStatus::Done => {
                    if let Some(done_iso) = t.completed_at_utc.as_deref() {
                        if let Some(dt) = parse_utc(done_iso) {
                            let d_vn = dt.with_timezone(&Ho_Chi_Minh).format("%Y-%m-%d").to_string();
                            if d_vn == today_vn {
                                done_today += 1;
                            }
                        }
                    }
                }
                TodoStatus::Archived => {}
            }
        }

        let missed_jobs: usize = self
            .conn
            .query_row("SELECT COUNT(*) FROM runs WHERE status = 'missed'", [], |r| {
                r.get::<_, i64>(0)
            })
            .map(|n| n.max(0) as usize)
            .unwrap_or(0);
        let running_jobs: usize = self
            .conn
            .query_row("SELECT COUNT(*) FROM runs WHERE status = 'running'", [], |r| {
                r.get::<_, i64>(0)
            })
            .map(|n| n.max(0) as usize)
            .unwrap_or(0);
        let reminder_ready: usize = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM runs WHERE status = 'reminder_ready'",
                [],
                |r| r.get::<_, i64>(0),
            )
            .map(|n| n.max(0) as usize)
            .unwrap_or(0);

        Ok(DashboardCounts {
            overdue,
            due_today,
            upcoming,
            focused_today,
            due_soon_7d,
            done_today,
            total_open,
            missed_jobs,
            running_jobs,
            reminder_ready,
        })
    }

    pub fn acknowledge_reminder(&self, run_id: &str) -> Result<bool, String> {
        let changed = self
            .conn
            .execute(
                "UPDATE runs SET status = 'dismissed', ended_at_utc = ?2 WHERE id = ?1 AND status = 'reminder_ready'",
                params![run_id, now_utc_iso()],
            )
            .map_err(|e| e.to_string())?;
        Ok(changed > 0)
    }
}

fn map_todo_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<TodoItem> {
    Ok(TodoItem {
        id: r.get(0)?,
        cluster_id: r.get(1)?,
        title: r.get(2)?,
        notes: r.get(3)?,
        priority: Priority::from_str_lossy(&r.get::<_, String>(4)?),
        status: TodoStatus::from_str_lossy(&r.get::<_, String>(5)?),
        due_date: r.get(6)?,
        due_time_vn: r.get(7)?,
        focus_date: r.get(8)?,
        source_job_id: r.get(9)?,
        sort_order: r.get(10)?,
        created_at_utc: r.get(11)?,
        completed_at_utc: r.get(12)?,
        updated_at_utc: r.get(13)?,
        updated_by_host: r.get(14)?,
        deleted_at_utc: r.get(15)?,
    })
}

fn map_undo_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<UndoEntry> {
    Ok(UndoEntry {
        id: r.get(0)?,
        entity_type: r.get(1)?,
        entity_id: r.get(2)?,
        action: r.get(3)?,
        prev_json: r.get(4)?,
        label_vi: r.get(5)?,
        label_en: r.get(6)?,
        created_at_utc: r.get(7)?,
    })
}

fn map_run_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<RunRecord> {
    let trig_raw: String = r.get(4)?;
    let trigger: RunTrigger =
        serde_json::from_str(&format!("\"{trig_raw}\"")).unwrap_or(RunTrigger::Manual);
    Ok(RunRecord {
        id: r.get(0)?,
        job_id: r.get(1)?,
        job_name: r.get(2)?,
        slot_key: r.get(3)?,
        trigger,
        status: RunStatus::from_str_lossy(&r.get::<_, String>(5)?),
        started_at_utc: r.get(6)?,
        ended_at_utc: r.get(7)?,
        duration_ms: r.get::<_, i64>(8)?.max(0) as u64,
        summary_vi: r.get(9)?,
        summary_en: r.get(10)?,
        exit_code: r.get(11)?,
        log_excerpt: r.get(12)?,
        host_name: r.get(13)?,
    })
}

pub fn is_newer_lww(
    incoming_ts: &str,
    incoming_host: &str,
    existing_ts: &str,
    existing_host: &str,
) -> bool {
    match (parse_utc(incoming_ts), parse_utc(existing_ts)) {
        (Some(inc), Some(ext)) => {
            if inc != ext {
                inc > ext
            } else {
                incoming_host > existing_host
            }
        }
        _ => {
            if incoming_ts != existing_ts {
                incoming_ts > existing_ts
            } else {
                incoming_host > existing_host
            }
        }
    }
}

