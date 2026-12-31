use crate::db::Database;
use crate::models::{
    ClusterFile, JobFile, JobSchedule, Priority, RunRecord, RunStatus, TodoStatus,
};
use crate::scheduler::{format_dual_time_local, next_occurrence_after};
use chrono::Utc;
use chrono_tz::Asia::Ho_Chi_Minh;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct ExportStats {
    pub files_written: usize,
    pub files_unchanged: usize,
    pub clusters_exported: usize,
    pub jobs_exported: usize,
    pub runs_exported: usize,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct ImportStats {
    pub clusters_updated: usize,
    pub todos_updated: usize,
    pub jobs_updated: usize,
    pub runs_added: usize,
}

fn normalize_lf(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\r', "\n")
}

/// Write a file atomically using LF line endings only if content differs from disk.
pub fn write_atomic_lf_if_changed(path: &Path, content: &str) -> Result<bool, String> {
    let lf = normalize_lf(content);
    let bytes = lf.as_bytes();
    if let Ok(existing) = fs::read(path) {
        if existing == bytes {
            return Ok(false);
        }
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Cannot create directory {}: {e}", parent.display()))?;
    }
    let tmp_name = format!(
        "{}.tmp",
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("taskdock")
    );
    let tmp_path = path.with_file_name(tmp_name);
    {
        let mut f = fs::File::create(&tmp_path)
            .map_err(|e| format!("Cannot create temp file {}: {e}", tmp_path.display()))?;
        f.write_all(bytes)
            .map_err(|e| format!("Cannot write temp file {}: {e}", tmp_path.display()))?;
        f.sync_all()
            .map_err(|e| format!("Cannot sync temp file {}: {e}", tmp_path.display()))?;
    }
    fs::rename(&tmp_path, path).map_err(|e| {
        let _ = fs::remove_file(&tmp_path);
        format!(
            "Cannot replace {} with temp file: {e}",
            path.display()
        )
    })?;
    Ok(true)
}

pub fn export_all(db: &Database, data_dir: &Path) -> Result<ExportStats, String> {
    let mut stats = ExportStats::default();
    let clusters_dir = data_dir.join("clusters");
    let jobs_dir = data_dir.join("jobs");
    let history_dir = data_dir.join("history");
    fs::create_dir_all(&clusters_dir).map_err(|e| e.to_string())?;
    fs::create_dir_all(&jobs_dir).map_err(|e| e.to_string())?;
    fs::create_dir_all(&history_dir).map_err(|e| e.to_string())?;

    let all_clusters = db.list_clusters(true)?;
    let all_todos = db.list_todos(true)?;
    let mut todos_by_cluster: BTreeMap<String, Vec<_>> = BTreeMap::new();
    for t in all_todos {
        todos_by_cluster.entry(t.cluster_id.clone()).or_default().push(t);
    }

    let mut active_cluster_files = HashSet::<String>::new();
    for c in &all_clusters {
        let file_name = format!("{}.json", c.slug);
        active_cluster_files.insert(file_name.clone());
        let mut items = todos_by_cluster.remove(&c.id).unwrap_or_default();
        items.sort_by(|a, b| a.sort_order.cmp(&b.sort_order).then_with(|| a.id.cmp(&b.id)));
        let cf = ClusterFile {
            schema_version: 1,
            cluster: c.clone(),
            todos: items,
        };
        let mut json = serde_json::to_string_pretty(&cf).map_err(|e| e.to_string())?;
        json.push('\n');
        if write_atomic_lf_if_changed(&clusters_dir.join(&file_name), &json)? {
            stats.files_written += 1;
        } else {
            stats.files_unchanged += 1;
        }
        stats.clusters_exported += 1;
    }

    let all_jobs = db.list_jobs(true)?;
    for j in &all_jobs {
        let file_name = format!("{}.json", j.slug);
        let jf = JobFile {
            schema_version: 1,
            job: j.clone(),
        };
        let mut json = serde_json::to_string_pretty(&jf).map_err(|e| e.to_string())?;
        json.push('\n');
        if write_atomic_lf_if_changed(&jobs_dir.join(&file_name), &json)? {
            stats.files_written += 1;
        } else {
            stats.files_unchanged += 1;
        }
        stats.jobs_exported += 1;
    }

    // History JSONL grouped by month YYYY-MM (UTC).
    let runs = db.list_runs(2000)?;
    let mut by_month: BTreeMap<String, Vec<RunRecord>> = BTreeMap::new();
    for r in runs {
        let month = if r.started_at_utc.len() >= 7 {
            r.started_at_utc[..7].to_string()
        } else {
            Utc::now().format("%Y-%m").to_string()
        };
        by_month.entry(month).or_default().push(r);
    }
    for (month, mut records) in by_month {
        records.sort_by(|a, b| a.started_at_utc.cmp(&b.started_at_utc).then_with(|| a.id.cmp(&b.id)));
        let path = history_dir.join(format!("{month}.jsonl"));
        // Merge with any existing entries on disk so older records beyond DB limit stay preserved.
        let mut seen = HashSet::<String>::new();
        let mut merged = Vec::<RunRecord>::new();
        if let Ok(existing_text) = fs::read_to_string(&path) {
            for line in existing_text.lines() {
                let t = line.trim();
                if t.is_empty() {
                    continue;
                }
                if let Ok(rec) = serde_json::from_str::<RunRecord>(t) {
                    if seen.insert(rec.id.clone()) {
                        merged.push(rec);
                    }
                }
            }
        }
        for rec in records {
            if let Some(pos) = merged.iter().position(|x| x.id == rec.id) {
                merged[pos] = rec;
            } else {
                seen.insert(rec.id.clone());
                merged.push(rec);
            }
            stats.runs_exported += 1;
        }
        merged.sort_by(|a, b| a.started_at_utc.cmp(&b.started_at_utc).then_with(|| a.id.cmp(&b.id)));
        let mut buf = String::new();
        for rec in &merged {
            let line = serde_json::to_string(rec).map_err(|e| e.to_string())?;
            buf.push_str(&line);
            buf.push('\n');
        }
        if write_atomic_lf_if_changed(&path, &buf)? {
            stats.files_written += 1;
        } else {
            stats.files_unchanged += 1;
        }
    }

    // Regenerate human-readable Markdown mirrors for GitHub Web/Mobile & Obsidian.
    let todo_md = render_todo_markdown(db)?;
    if write_atomic_lf_if_changed(&data_dir.join("TODO_LIVE.md"), &todo_md)? {
        stats.files_written += 1;
    } else {
        stats.files_unchanged += 1;
    }

    let sched_md = render_schedule_markdown(db)?;
    if write_atomic_lf_if_changed(&data_dir.join("SCHEDULE_LIVE.md"), &sched_md)? {
        stats.files_written += 1;
    } else {
        stats.files_unchanged += 1;
    }

    let _ = active_cluster_files;
    Ok(stats)
}

pub fn import_all_lww(db: &Database, data_dir: &Path) -> Result<ImportStats, String> {
    let mut stats = ImportStats::default();

    let clusters_dir = data_dir.join("clusters");
    if clusters_dir.is_dir() {
        for path in read_json_files(&clusters_dir)? {
            let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
            let cf: ClusterFile = serde_json::from_str(&text)
                .map_err(|e| format!("Invalid cluster JSON {}: {e}", path.display()))?;
            if db.upsert_cluster_lww(&cf.cluster)? {
                stats.clusters_updated += 1;
            }
            for todo in &cf.todos {
                if db.upsert_todo_lww(todo)? {
                    stats.todos_updated += 1;
                }
            }
        }
    }

    let jobs_dir = data_dir.join("jobs");
    if jobs_dir.is_dir() {
        for path in read_json_files(&jobs_dir)? {
            let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
            let jf: JobFile = serde_json::from_str(&text)
                .map_err(|e| format!("Invalid job JSON {}: {e}", path.display()))?;
            if db.upsert_job_lww(&jf.job)? {
                stats.jobs_updated += 1;
            }
        }
    }

    let history_dir = data_dir.join("history");
    if history_dir.is_dir() {
        let mut paths = Vec::new();
        for entry in fs::read_dir(&history_dir).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let p = entry.path();
            if p.extension().and_then(|s| s.to_str()) == Some("jsonl") {
                paths.push(p);
            }
        }
        paths.sort();
        for path in paths {
            let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
            for line in text.lines() {
                let t = line.trim();
                if t.is_empty() {
                    continue;
                }
                if let Ok(rec) = serde_json::from_str::<RunRecord>(t) {
                    if db.insert_run_if_absent(&rec)? {
                        stats.runs_added += 1;
                    }
                }
            }
        }
    }

    Ok(stats)
}

fn read_json_files(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let p = entry.path();
        if p.extension().and_then(|s| s.to_str()) == Some("json") {
            out.push(p);
        }
    }
    out.sort();
    Ok(out)
}

pub fn render_todo_markdown(db: &Database) -> Result<String, String> {
    let now = Utc::now();
    let counts = db.compute_counts(now)?;
    let today_vn = now.with_timezone(&Ho_Chi_Minh).format("%Y-%m-%d %H:%M VN").to_string();
    let clusters = db.list_clusters(false)?;
    let todos = db.list_todos(false)?;

    let mut md = String::new();
    md.push_str("# TaskDock — TODO LIVE\n\n");
    md.push_str(&format!("> Auto-generated mirror (read-only) · Last updated: `{today_vn}`\n\n"));
    md.push_str(&format!(
        "**Summary:** Overdue `{}` · Today `{}` · Focus `{}` · Due 7d `{}` · Upcoming `{}` · Done today `{}` · Missed jobs `{}`\n\n",
        counts.overdue,
        counts.due_today,
        counts.focused_today,
        counts.due_soon_7d,
        counts.upcoming,
        counts.done_today,
        counts.missed_jobs
    ));

    for c in &clusters {
        let mut items: Vec<_> = todos
            .iter()
            .filter(|t| t.cluster_id == c.id && t.status != TodoStatus::Archived)
            .collect();
        if items.is_empty() && c.description.is_empty() {
            continue;
        }
        items.sort_by(|a, b| {
            let sa = if a.status == TodoStatus::Done { 1 } else { 0 };
            let sb = if b.status == TodoStatus::Done { 1 } else { 0 };
            sa.cmp(&sb)
                .then_with(|| a.due_date.cmp(&b.due_date))
                .then_with(|| a.priority.rank().cmp(&b.priority.rank()))
        });
        md.push_str(&format!("## {}\n", c.name));
        if !c.description.is_empty() {
            md.push_str(&format!("_{}_\n\n", c.description));
        } else {
            md.push('\n');
        }
        for t in items {
            let check = if t.status == TodoStatus::Done { "x" } else { " " };
            let focus = if t
                .focus_date
                .as_deref()
                .map(|d| !d.trim().is_empty())
                .unwrap_or(false)
            {
                " `[Focus]`"
            } else {
                ""
            };
            let pri = if t.priority == Priority::High {
                " `[HIGH]`"
            } else {
                ""
            };
            let due = t
                .due_date
                .as_deref()
                .map(|d| format!(" · due `{d}`"))
                .unwrap_or_default();
            md.push_str(&format!("- [{check}] {}{focus}{pri}{due}\n", t.title));
            if !t.notes.trim().is_empty() {
                md.push_str(&format!("  - {}\n", t.notes.trim().replace('\n', " ")));
            }
        }
        md.push('\n');
    }

    let mut skipped: Vec<_> = todos
        .iter()
        .filter(|t| t.status == TodoStatus::Archived)
        .collect();
    if !skipped.is_empty() {
        skipped.sort_by(|a, b| b.updated_at_utc.cmp(&a.updated_at_utc));
        md.push_str("## Skipped / Won't Do (Owner)\n\n");
        for t in skipped {
            let cname = clusters
                .iter()
                .find(|c| c.id == t.cluster_id)
                .map(|c| c.slug.as_str())
                .unwrap_or(t.cluster_id.as_str());
            md.push_str(&format!("- [-] `[{}]` {}\n", cname, t.title));
        }
        md.push('\n');
    }

    Ok(md)
}

fn schedule_summary_label(s: &JobSchedule) -> String {
    match s {
        JobSchedule::Daily { hour, minute } => format!("Daily {hour:02}:{minute:02} VN"),
        JobSchedule::Weekly {
            weekdays,
            hour,
            minute,
        } => {
            let days: Vec<&str> = weekdays
                .iter()
                .map(|d| match d {
                    1 => "Mon",
                    2 => "Tue",
                    3 => "Wed",
                    4 => "Thu",
                    5 => "Fri",
                    6 => "Sat",
                    7 => "Sun",
                    _ => "?",
                })
                .collect();
            format!("Weekly {} {hour:02}:{minute:02} VN", days.join(","))
        }
        JobSchedule::Monthly {
            day_of_month,
            hour,
            minute,
        } => format!("Monthly day {day_of_month} {hour:02}:{minute:02} VN"),
    }
}

pub fn render_schedule_markdown(db: &Database) -> Result<String, String> {
    let now = Utc::now();
    let jobs = db.list_jobs(false)?;
    let runs = db.list_runs(15)?;

    let mut md = String::new();
    md.push_str("# TaskDock — SCHEDULE LIVE\n\n");
    md.push_str("> Auto-generated mirror (read-only) · Timezone fixed: `Asia/Ho_Chi_Minh (UTC+7)`\n\n");
    md.push_str("| Job | Enabled | Schedule | Risk | Hosts | Next (VN / Local) | Last Status |\n");
    md.push_str("|---|---|---|---|---|---|---|\n");
    for j in &jobs {
        let next = next_occurrence_after(j, now)
            .map(|dt| {
                let (vn, loc) = format_dual_time_local(dt);
                format!("{vn} / {loc}")
            })
            .unwrap_or_else(|| "—".into());
        let last = j.last_run_status.as_deref().unwrap_or("—");
        let risk = match j.risk_tier {
            crate::models::RiskTier::G1 => if j.auto_run { "G1 auto" } else { "G1 manual" },
            crate::models::RiskTier::G2 => "G2 remind",
        };
        md.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} |\n",
            j.name,
            if j.enabled { "yes" } else { "no" },
            schedule_summary_label(&j.schedule),
            risk,
            j.allowed_hosts.join(","),
            next,
            last
        ));
    }

    md.push_str("\n## Recent Activity\n\n");
    if runs.is_empty() {
        md.push_str("_No runs recorded yet._\n");
    } else {
        for r in runs {
            let status_txt = match r.status {
                RunStatus::Success => "SUCCESS",
                RunStatus::Failed => "FAILED",
                RunStatus::StoppedByUser => "STOPPED",
                RunStatus::Missed => "MISSED",
                RunStatus::ReminderReady => "REMINDER",
                RunStatus::Running => "RUNNING",
                RunStatus::SkippedHost => "SKIPPED_HOST",
                RunStatus::Dismissed => "DISMISSED",
            };
            md.push_str(&format!(
                "- `{}` **{}** — `{}` ({}) — {}\n",
                r.started_at_utc,
                r.job_name,
                status_txt,
                r.host_name,
                r.summary_en.replace('\n', " ")
            ));
        }
    }
    Ok(md)
}

