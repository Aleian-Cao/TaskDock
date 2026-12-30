use crate::db::Database;
use crate::mirror::{export_all, import_all_lww};
use crate::models::now_utc_iso;
use crate::sync::secret_scan::scan_file;
use crate::sync::{SyncProvider, SyncReport, SyncStatusCode};
use std::path::Path;
use std::process::{Command, Stdio};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const MANAGED_PREFIXES: &[&str] = &[
    "clusters/",
    "jobs/",
    "history/",
    "TODO_LIVE.md",
    "SCHEDULE_LIVE.md",
];

pub struct GitSyncProvider;

fn is_managed_path(rel: &str) -> bool {
    let norm = rel.replace('\\', "/");
    MANAGED_PREFIXES
        .iter()
        .any(|p| norm == *p || norm.starts_with(p))
}

fn run_git(repo: &Path, args: &[&str]) -> Result<(i32, String, String), String> {
    let mut cmd = Command::new("git");
    cmd.args(args)
        .current_dir(repo)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = cmd.output().map_err(|e| format!("git failed to spawn: {e}"))?;
    let code = out.status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    Ok((code, stdout, stderr))
}

fn has_origin_remote(repo: &Path) -> bool {
    matches!(run_git(repo, &["remote", "get-url", "origin"]), Ok((0, out, _)) if !out.trim().is_empty())
}

fn get_staged_paths(repo: &Path) -> Result<Vec<String>, String> {
    let (code, stdout, stderr) = run_git(repo, &["diff", "--cached", "--name-only"])?;
    if code != 0 {
        return Err(stderr.trim().to_string());
    }
    Ok(stdout
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .collect())
}

fn get_changed_managed_paths(repo: &Path) -> Result<Vec<String>, String> {
    let (code, stdout, stderr) =
        run_git(repo, &["status", "--porcelain=v1", "-uall"])?;
    if code != 0 {
        return Err(stderr.trim().to_string());
    }
    let mut out = Vec::new();
    for line in stdout.lines() {
        if line.len() < 4 {
            continue;
        }
        let path = line[3..].trim().trim_matches('"');
        if is_managed_path(path) {
            out.push(path.to_string());
        }
    }
    Ok(out)
}

fn report(
    status: SyncStatusCode,
    vi: impl Into<String>,
    en: impl Into<String>,
    detail: impl Into<String>,
) -> SyncReport {
    SyncReport {
        provider: "git".to_string(),
        status,
        message_vi: vi.into(),
        message_en: en.into(),
        detail: detail.into(),
        files_committed: 0,
        imported_clusters: 0,
        imported_todos: 0,
        imported_jobs: 0,
        imported_runs: 0,
        timestamp_utc: now_utc_iso(),
    }
}

pub fn get_origin_url(data_dir: &Path) -> Option<String> {
    match run_git(data_dir, &["remote", "get-url", "origin"]) {
        Ok((0, out, _)) => {
            let trimmed = out.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        }
        _ => None,
    }
}

pub fn set_origin_url(data_dir: &Path, url: &str) -> Result<(), String> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err("Remote URL cannot be empty.".to_string());
    }
    if !(trimmed.starts_with("https://")
        || trimmed.starts_with("git@")
        || trimmed.starts_with("ssh://")
        || Path::new(trimmed).exists())
    {
        return Err("Remote URL must be https://, git@, ssh://, or a valid local bare repo path.".to_string());
    }
    if has_origin_remote(data_dir) {
        let (code, _, err) = run_git(data_dir, &["remote", "set-url", "origin", trimmed])?;
        if code != 0 {
            return Err(format!("Failed to update origin URL: {}", err.trim()));
        }
    } else {
        let (code, _, err) = run_git(data_dir, &["remote", "add", "origin", trimmed])?;
        if code != 0 {
            return Err(format!("Failed to add origin URL: {}", err.trim()));
        }
    }
    Ok(())
}

impl SyncProvider for GitSyncProvider {
    fn provider_name(&self) -> &'static str {
        "git"
    }

    fn pull_and_import(&self, db: &Database, data_dir: &Path) -> SyncReport {
        if !data_dir.join(".git").exists() {
            return report(
                SyncStatusCode::GitError,
                "Thư mục Private Hub chưa là Git repo. Kiểm tra đường dẫn trong Cài đặt.",
                "Private Hub folder is not a Git repository. Check path in Settings.",
                format!("Missing .git in {}", data_dir.display()),
            );
        }

        // First import whatever exists locally on disk (useful after manual pull or fresh setup).
        let local_imp = match import_all_lww(db, data_dir) {
            Ok(s) => s,
            Err(e) => {
                return report(
                    SyncStatusCode::GitError,
                    "Không đọc được dữ liệu từ Private Hub.",
                    "Could not import data from Private Hub.",
                    e,
                )
            }
        };

        if !has_origin_remote(data_dir) {
            let mut r = report(
                SyncStatusCode::LocalOnlyNoRemote,
                "Đang chạy chế độ cục bộ (chưa gắn remote GitHub Private).",
                "Running in local-only mode (no private GitHub remote configured).",
                "No origin remote.",
            );
            r.imported_clusters = local_imp.clusters_updated;
            r.imported_todos = local_imp.todos_updated;
            r.imported_jobs = local_imp.jobs_updated;
            r.imported_runs = local_imp.runs_added;
            return r;
        }

        match run_git(data_dir, &["pull", "--rebase"]) {
            Ok((0, out, _)) => {
                let imp = match import_all_lww(db, data_dir) {
                    Ok(s) => s,
                    Err(e) => {
                        return report(
                            SyncStatusCode::GitError,
                            "Kéo thành công nhưng không nhập được JSON vào bộ đệm cục bộ.",
                            "Pulled successfully, but failed to merge JSON into local SQLite.",
                            e,
                        )
                    }
                };
                let mut r = report(
                    SyncStatusCode::Synced,
                    "Đã kéo và hợp nhất dữ liệu mới nhất từ Private Hub.",
                    "Pulled and merged latest data from Private Hub.",
                    out.trim().to_string(),
                );
                r.imported_clusters = local_imp.clusters_updated + imp.clusters_updated;
                r.imported_todos = local_imp.todos_updated + imp.todos_updated;
                r.imported_jobs = local_imp.jobs_updated + imp.jobs_updated;
                r.imported_runs = local_imp.runs_added + imp.runs_added;
                r
            }
            Ok((_, stdout, stderr)) => {
                // Fail-closed: immediately abort any partial rebase so repo never gets stuck!
                let _ = run_git(data_dir, &["rebase", "--abort"]);
                report(
                    SyncStatusCode::BlockedConflict,
                    "Xung đột đồng bộ với máy khác. Đã dừng an toàn để tránh mất dữ liệu; mở thư mục Private Hub để kiểm tra.",
                    "Sync conflict detected. Rebase aborted safely to prevent data loss; open Private Hub folder to inspect.",
                    format!("{}\n{}", stdout.trim(), stderr.trim()),
                )
            }
            Err(e) => report(
                SyncStatusCode::GitError,
                "Không thể kết nối Git để kéo dữ liệu.",
                "Could not run git pull.",
                e,
            ),
        }
    }

    fn sync_now(&self, db: &Database, data_dir: &Path, host_name: &str) -> SyncReport {
        if !data_dir.join(".git").exists() {
            return report(
                SyncStatusCode::GitError,
                "Thư mục Private Hub chưa là Git repo. Kiểm tra lại cấu hình.",
                "Private Hub folder is not a Git repository. Check Settings.",
                format!("Missing .git in {}", data_dir.display()),
            );
        }

        // 1. Export current SQLite state to LF-locked mirrors first.
        if let Err(e) = export_all(db, data_dir) {
            return report(
                SyncStatusCode::GitError,
                "Không xuất được file mirror JSON/Markdown ra Private Hub.",
                "Failed to export JSON/Markdown mirrors to Private Hub.",
                e,
            );
        }

        // 2. Fail-closed: never hijack manually staged user changes.
        match get_staged_paths(data_dir) {
            Ok(staged) if !staged.is_empty() => {
                let foreign: Vec<_> = staged.iter().filter(|p| !is_managed_path(p)).collect();
                if !foreign.is_empty() {
                    return report(
                        SyncStatusCode::SkippedUserStaged,
                        "Phát hiện tệp bạn đang stage thủ công trong Private Hub. Đã tạm dừng đồng bộ để không ghi đè.",
                        "Detected manually staged files in Private Hub. Auto-sync paused to avoid hijacking your index.",
                        format!("Foreign staged paths: {:?}", foreign),
                    );
                }
            }
            Err(e) => {
                return report(
                    SyncStatusCode::GitError,
                    "Không kiểm tra được trạng thái Git index.",
                    "Could not inspect git index.",
                    e,
                );
            }
            _ => {}
        }

        // 3. Gather changed managed files and run secret scan BEFORE staging/committing.
        let changed = match get_changed_managed_paths(data_dir) {
            Ok(c) => c,
            Err(e) => {
                return report(
                    SyncStatusCode::GitError,
                    "Không đọc được danh sách thay đổi Git.",
                    "Could not inspect git status.",
                    e,
                );
            }
        };

        let mut findings = Vec::new();
        for rel in &changed {
            findings.extend(scan_file(data_dir, rel));
        }
        if !findings.is_empty() {
            let summary = findings
                .iter()
                .map(|f| format!("{} ({})", f.path, f.rule))
                .collect::<Vec<_>>()
                .join(", ");
            return report(
                SyncStatusCode::BlockedSecret,
                "Đã chặn đồng bộ vì phát hiện chuỗi nghi là bí mật hoặc tệp bị cấm. Xóa dữ liệu nhạy cảm trước khi thử lại.",
                "Sync blocked: detected potential secret or forbidden file. Remove sensitive data before retrying.",
                summary,
            );
        }

        let has_remote = has_origin_remote(data_dir);
        let mut files_committed = 0usize;

        if !changed.is_empty() {
            let mut add_args = vec!["add", "--"];
            for c in &changed {
                add_args.push(c.as_str());
            }
            match run_git(data_dir, &add_args) {
                Ok((0, _, _)) => {}
                Ok((_, _, err)) => {
                    return report(
                        SyncStatusCode::GitError,
                        "Không thể đưa tệp thay đổi vào Git index.",
                        "Failed to stage managed files.",
                        err.trim().to_string(),
                    );
                }
                Err(e) => {
                    return report(
                        SyncStatusCode::GitError,
                        "Lỗi gọi lệnh git add.",
                        "Failed running git add.",
                        e,
                    );
                }
            }

            let commit_msg = format!("sync({host_name}): update {} file(s)", changed.len());
            // Never pass --no-verify!
            match run_git(data_dir, &["commit", "-m", &commit_msg]) {
                Ok((0, _, _)) => {
                    files_committed = changed.len();
                }
                Ok((_, stdout, stderr)) => {
                    // Fail-closed: unstage managed files so index stays clean after hook rejection.
                    let _ = run_git(data_dir, &["reset", "HEAD", "--", "clusters", "jobs", "history", "TODO_LIVE.md", "SCHEDULE_LIVE.md"]);
                    return report(
                        SyncStatusCode::BlockedHook,
                        "Pre-commit hook đã chặn bản ghi đồng bộ. Đã khôi phục index an toàn; xem Chi tiết để biết lý do.",
                        "Pre-commit hook rejected the sync commit. Index safely restored; inspect Details.",
                        format!("{}\n{}", stdout.trim(), stderr.trim()),
                    );
                }
                Err(e) => {
                    return report(
                        SyncStatusCode::GitError,
                        "Lỗi gọi lệnh git commit.",
                        "Failed running git commit.",
                        e,
                    );
                }
            }
        }

        if !has_remote {
            let (status, msg_vi, msg_en) = if files_committed > 0 {
                (
                    SyncStatusCode::LocalOnlyNoRemote,
                    format!("Đã lưu cục bộ {files_committed} tệp vào Private Hub (chưa gắn remote GitHub để push)."),
                    format!("Committed {files_committed} file(s) locally to Private Hub (no GitHub remote configured yet)."),
                )
            } else {
                (
                    SyncStatusCode::LocalOnlyNoRemote,
                    "Chưa gắn remote GitHub Private — dữ liệu cục bộ đã được cập nhật mới nhất.".to_string(),
                    "No private GitHub remote configured — local mirrors are up to date.".to_string(),
                )
            };
            let mut r = report(status, msg_vi, msg_en, "No origin remote.");
            r.files_committed = files_committed;
            return r;
        }

        // 4. Pull --rebase safely; abort immediately on any conflict.
        match run_git(data_dir, &["pull", "--rebase"]) {
            Ok((0, _, _)) => {}
            Ok((_, stdout, stderr)) => {
                let _ = run_git(data_dir, &["rebase", "--abort"]);
                let mut r = report(
                    SyncStatusCode::BlockedConflict,
                    "Xung đột khi hợp nhất dữ liệu từ máy khác. Đã tự động hủy rebase để bảo toàn dữ liệu; mở Private Hub để xử lý.",
                    "Conflict while rebasing remote changes. Rebase aborted safely; open Private Hub to resolve.",
                    format!("{}\n{}", stdout.trim(), stderr.trim()),
                );
                r.files_committed = files_committed;
                return r;
            }
            Err(e) => {
                return report(
                    SyncStatusCode::GitError,
                    "Lỗi gọi lệnh git pull --rebase.",
                    "Failed running git pull --rebase.",
                    e,
                );
            }
        }

        // 5. Merge any pulled changes into SQLite LWW and refresh Markdown if needed.
        let imp = import_all_lww(db, data_dir).unwrap_or_default();
        if imp.clusters_updated > 0 || imp.todos_updated > 0 || imp.jobs_updated > 0 {
            let _ = export_all(db, data_dir);
            if let Ok(extra) = get_changed_managed_paths(data_dir) {
                if !extra.is_empty() {
                    let mut add_args = vec!["add", "--"];
                    for c in &extra {
                        add_args.push(c.as_str());
                    }
                    if matches!(run_git(data_dir, &add_args), Ok((0, _, _))) {
                        let _ = run_git(
                            data_dir,
                            &["commit", "-m", &format!("sync({host_name}): refresh markdown mirror")],
                        );
                    }
                }
            }
        }

        // 6. Push WITHOUT --force!
        match run_git(data_dir, &["push"]) {
            Ok((0, stdout, stderr)) => {
                let status = if files_committed > 0 || imp.todos_updated > 0 || imp.jobs_updated > 0 {
                    SyncStatusCode::Synced
                } else {
                    SyncStatusCode::NoChanges
                };
                let (msg_vi, msg_en) = if status == SyncStatusCode::Synced {
                    (
                        format!("Đã đồng bộ Private Hub ({files_committed} tệp đẩy lên, {} việc nhận về).", imp.todos_updated),
                        format!("Private Hub synced ({files_committed} file(s) pushed, {} todo(s) merged).", imp.todos_updated),
                    )
                } else {
                    (
                        "Private Hub đã đồng bộ mới nhất (không có thay đổi).".to_string(),
                        "Private Hub is already up to date (no changes).".to_string(),
                    )
                };
                let mut r = report(status, msg_vi, msg_en, format!("{} {}", stdout.trim(), stderr.trim()));
                r.files_committed = files_committed;
                r.imported_clusters = imp.clusters_updated;
                r.imported_todos = imp.todos_updated;
                r.imported_jobs = imp.jobs_updated;
                r.imported_runs = imp.runs_added;
                r
            }
            Ok((_, stdout, stderr)) => {
                let mut r = report(
                    SyncStatusCode::GitError,
                    "Không đẩy được thay đổi lên GitHub Private (đã giữ commit cục bộ). Kiểm tra mạng hoặc quyền đăng nhập Git.",
                    "Could not push to Private Hub (local commit kept). Check network or Git credentials.",
                    format!("{}\n{}", stdout.trim(), stderr.trim()),
                );
                r.files_committed = files_committed;
                r
            }
            Err(e) => report(
                SyncStatusCode::GitError,
                "Lỗi gọi lệnh git push.",
                "Failed running git push.",
                e,
            ),
        }
    }
}

