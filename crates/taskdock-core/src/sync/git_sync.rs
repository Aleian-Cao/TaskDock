use crate::config::save_local_vars;
use crate::db::Database;
use crate::mirror::{export_all, import_all_lww};
use crate::models::{
    now_utc_iso, validate_branch_name, validate_safe_remote_url, AppConfig, JobDef, LocalVars,
    SyncDiagnostics,
};
use crate::runner::resolve_vars;
use crate::scheduler::is_host_allowed;
use crate::sync::secret_scan::scan_file;
use crate::sync::{SyncProvider, SyncReport, SyncStatusCode};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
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

/// Returns the current checked-out Git branch name (works even before the first commit).
pub fn current_branch(repo: &Path) -> String {
    if let Ok((0, out, _)) = run_git(repo, &["symbolic-ref", "--short", "HEAD"]) {
        let trimmed = out.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    if let Ok((0, out, _)) = run_git(repo, &["rev-parse", "--abbrev-ref", "HEAD"]) {
        let trimmed = out.trim();
        if !trimmed.is_empty() && trimmed != "HEAD" {
            return trimmed.to_string();
        }
    }
    "main".to_string()
}

/// Checks whether `refs/heads/<branch>` already exists on remote `origin`.
pub fn remote_branch_exists(repo: &Path, branch: &str) -> Result<bool, String> {
    let clean_branch = validate_branch_name(branch)?;
    let expected_ref = format!("refs/heads/{clean_branch}");
    let (code, stdout, stderr) = run_git(repo, &["ls-remote", "--heads", "origin", &expected_ref])?;
    if code != 0 {
        return Err(format!(
            "Could not query remote branch '{}': {}",
            clean_branch,
            stderr.trim()
        ));
    }
    let exists = stdout
        .lines()
        .any(|line| line.split_whitespace().nth(1) == Some(expected_ref.as_str()));
    Ok(exists)
}

fn has_upstream_tracking(repo: &Path) -> bool {
    matches!(
        run_git(repo, &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"]),
        Ok((0, out, _)) if !out.trim().is_empty()
    )
}

fn has_local_head_commit(repo: &Path) -> bool {
    matches!(run_git(repo, &["rev-parse", "--verify", "HEAD"]), Ok((0, _, _)))
}

fn is_cli_available(program: &str) -> bool {
    let Some(path_var) = std::env::var_os("PATH") else {
        return false;
    };
    #[cfg(windows)]
    let exts: Vec<String> = std::env::var("PATHEXT")
        .unwrap_or_else(|_| ".EXE;.CMD;.BAT;.COM".to_string())
        .split(';')
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect();

    for dir in std::env::split_paths(&path_var) {
        if dir.join(program).is_file() {
            return true;
        }
        #[cfg(windows)]
        {
            for ext in &exts {
                if dir.join(format!("{program}{ext}")).is_file() {
                    return true;
                }
            }
        }
    }
    false
}

/// Inspects local Git/GitHub readiness and any `${VAR}` placeholders missing from `local-vars.json`.
pub fn inspect_sync_diagnostics(
    data_dir: Option<&Path>,
    local_vars: &LocalVars,
    jobs: &[JobDef],
) -> SyncDiagnostics {
    let git_available = is_cli_available("git");
    let gh_available = is_cli_available("gh");
    let has_git_dir = data_dir
        .map(|p| p.is_dir() && p.join(".git").exists())
        .unwrap_or(false);
    let remote_url = if has_git_dir {
        data_dir.and_then(get_origin_url)
    } else {
        None
    };
    let has_remote = remote_url.is_some();
    let branch = if has_git_dir {
        data_dir.map(current_branch).unwrap_or_else(|| "main".to_string())
    } else {
        "main".to_string()
    };
    let has_upstream = if has_git_dir && has_remote {
        data_dir.map(has_upstream_tracking).unwrap_or(false)
    } else {
        false
    };

    let mut missing = BTreeSet::new();
    for job in jobs {
        if !job.enabled || job.deleted_at_utc.is_some() {
            continue;
        }
        if !is_host_allowed(job, &local_vars.machine_role, &local_vars.machine_name) {
            continue;
        }
        if let Some(cmd) = job.action.command.as_deref() {
            if let Err(vars) = resolve_vars(cmd, local_vars) {
                missing.extend(vars);
            }
        }
        for arg in &job.action.args {
            if let Err(vars) = resolve_vars(arg, local_vars) {
                missing.extend(vars);
            }
        }
        if let Some(wd) = job.action.working_dir.as_deref() {
            if let Err(vars) = resolve_vars(wd, local_vars) {
                missing.extend(vars);
            }
        }
        if let Some(op) = job.action.open_path.as_deref() {
            if let Err(vars) = resolve_vars(op, local_vars) {
                missing.extend(vars);
            }
        }
    }

    SyncDiagnostics {
        data_dir_valid: has_git_dir,
        has_git_dir,
        has_remote,
        has_upstream,
        branch,
        remote_url,
        git_available,
        gh_available,
        missing_local_vars: missing.into_iter().collect(),
    }
}

/// Clones an existing Private Hub repository into a new or empty `target_dir`.
/// Allows interactive Windows Git Credential Manager login (`GCM_INTERACTIVE=auto`)
/// ONLY during this explicit user-initiated clone.
pub fn clone_private_hub(
    remote_url: &str,
    target_dir: &Path,
    branch: Option<&str>,
    machine_role: &str,
    machine_name: &str,
) -> Result<String, String> {
    let clean_url = validate_safe_remote_url(remote_url)?;
    if target_dir.as_os_str().is_empty() {
        return Err("Target folder path cannot be empty.".to_string());
    }
    if target_dir.exists() {
        if !target_dir.is_dir() {
            return Err(format!(
                "Target path '{}' exists and is not a folder.",
                target_dir.display()
            ));
        }
        let mut entries = fs::read_dir(target_dir)
            .map_err(|e| format!("Cannot inspect target folder '{}': {e}", target_dir.display()))?;
        if entries.next().is_some() {
            return Err(format!(
                "Target folder '{}' already exists and is not empty. Choose an empty or new folder.",
                target_dir.display()
            ));
        }
    } else if let Some(parent) = target_dir.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| {
                format!("Cannot create parent folder '{}': {e}", parent.display())
            })?;
        }
    }

    let clean_branch = match branch.map(str::trim).filter(|s| !s.is_empty()) {
        Some(b) => Some(validate_branch_name(b)?),
        None => None,
    };

    let target_str = target_dir.to_string_lossy().into_owned();
    let mut cmd = Command::new("git");
    cmd.arg("clone");
    if let Some(ref b) = clean_branch {
        cmd.args(["--branch", b.as_str()]);
    }
    cmd.args(["--", &clean_url, &target_str])
        .env("GCM_INTERACTIVE", "auto")
        .env_remove("GIT_TERMINAL_PROMPT")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let out = cmd
        .output()
        .map_err(|e| format!("Failed to start git clone (is Git installed?): {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let lower = stderr.to_ascii_lowercase();
        let auth_hint = lower.contains("authentication")
            || lower.contains("could not read username")
            || lower.contains("permission denied")
            || lower.contains("repository not found")
            || lower.contains("logon failed")
            || lower.contains("403")
            || lower.contains("401");
        if auth_hint {
            return Err(format!(
                "Git authentication failed while cloning Private Hub. Sign in to GitHub via Windows Git Credential Manager or run 'gh auth login' in Terminal, then retry.\nDetails: {stderr}"
            ));
        }
        return Err(format!("git clone failed: {stderr}"));
    }

    if target_dir.join(".githooks").is_dir() {
        let _ = run_git(target_dir, &["config", "core.hooksPath", ".githooks"]);
    }

    // Create machine-local skeleton local-vars.json ONLY if absent (never overwrite existing).
    let local_vars_path = target_dir.join("local-vars.json");
    if !local_vars_path.exists() {
        let role = if machine_role.trim().is_empty() {
            "personal-pc".to_string()
        } else {
            machine_role.trim().to_string()
        };
        let name = if machine_name.trim().is_empty() {
            AppConfig::default().machine_name
        } else {
            machine_name.trim().to_string()
        };
        let skeleton = LocalVars {
            machine_role: role,
            machine_name: name,
            vars: BTreeMap::new(),
        };
        save_local_vars(target_dir, &skeleton)?;
    }

    Ok(target_str)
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
    let trimmed = validate_safe_remote_url(url)?;
    if has_origin_remote(data_dir) {
        let (code, _, err) = run_git(data_dir, &["remote", "set-url", "origin", &trimmed])?;
        if code != 0 {
            return Err(format!("Failed to update origin URL: {}", err.trim()));
        }
    } else {
        let (code, _, err) = run_git(data_dir, &["remote", "add", "origin", &trimmed])?;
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

        let branch = current_branch(data_dir);
        match remote_branch_exists(data_dir, &branch) {
            Ok(false) => {
                let mut r = report(
                    SyncStatusCode::NoChanges,
                    format!("Kho từ xa chưa có nhánh '{branch}' (kho mới). Bấm 'Đồng bộ ngay' để đẩy lần đầu."),
                    format!("Remote branch '{branch}' does not exist yet (empty repo). Click 'Sync now' for initial push."),
                    format!("No remote refs/heads/{branch} yet."),
                );
                r.imported_clusters = local_imp.clusters_updated;
                r.imported_todos = local_imp.todos_updated;
                r.imported_jobs = local_imp.jobs_updated;
                r.imported_runs = local_imp.runs_added;
                return r;
            }
            Err(e) => {
                let mut r = report(
                    SyncStatusCode::GitError,
                    "Không thể kết nối GitHub Private để kiểm tra nhánh từ xa. Kiểm tra mạng hoặc quyền đăng nhập Git.",
                    "Could not reach Private Hub remote to inspect branches. Check network or Git credentials.",
                    e,
                );
                r.imported_clusters = local_imp.clusters_updated;
                r.imported_todos = local_imp.todos_updated;
                r.imported_jobs = local_imp.jobs_updated;
                r.imported_runs = local_imp.runs_added;
                return r;
            }
            Ok(true) => {}
        }

        match run_git(data_dir, &["pull", "--rebase", "origin", &branch]) {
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

        if !has_local_head_commit(data_dir) {
            return report(
                SyncStatusCode::NoChanges,
                "Private Hub chưa có bản ghi nào để đồng bộ.",
                "Private Hub has no local commits to push yet.",
                "No HEAD commit.",
            );
        }

        let branch = current_branch(data_dir);
        let remote_exists = match remote_branch_exists(data_dir, &branch) {
            Ok(exists) => exists,
            Err(e) => {
                let mut r = report(
                    SyncStatusCode::GitError,
                    "Không kết nối được tới GitHub Private (đã giữ commit cục bộ). Kiểm tra mạng hoặc quyền đăng nhập Git.",
                    "Could not reach Private Hub remote (local commit kept). Check network or Git credentials.",
                    e,
                );
                r.files_committed = files_committed;
                return r;
            }
        };

        // First-push path: brand-new empty remote repo has no `origin/<branch>` yet.
        // Skip `pull --rebase` and establish upstream tracking with `git push -u origin <branch>`.
        if !remote_exists {
            return match run_git(data_dir, &["push", "-u", "origin", &branch]) {
                Ok((0, stdout, stderr)) => {
                    let mut r = report(
                        SyncStatusCode::Synced,
                        format!("Đã đẩy lần đầu nhánh '{branch}' lên Private Hub và thiết lập upstream."),
                        format!("Pushed initial branch '{branch}' to Private Hub and configured upstream."),
                        format!("{} {}", stdout.trim(), stderr.trim()),
                    );
                    r.files_committed = files_committed;
                    r
                }
                Ok((_, stdout, stderr)) => {
                    let mut r = report(
                        SyncStatusCode::GitError,
                        "Không đẩy được bản ghi lần đầu lên GitHub Private (đã giữ commit cục bộ). Kiểm tra mạng hoặc quyền đăng nhập Git.",
                        "Could not push initial commit to Private Hub (local commit kept). Check network or Git credentials.",
                        format!("{}\n{}", stdout.trim(), stderr.trim()),
                    );
                    r.files_committed = files_committed;
                    r
                }
                Err(e) => {
                    let mut r = report(
                        SyncStatusCode::GitError,
                        "Lỗi gọi lệnh git push -u.",
                        "Failed running git push -u.",
                        e,
                    );
                    r.files_committed = files_committed;
                    r
                }
            };
        }

        // 4. Pull --rebase safely; abort immediately on any conflict.
        match run_git(data_dir, &["pull", "--rebase", "origin", &branch]) {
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

        // 6. Push WITHOUT --force and ensure upstream tracking is configured!
        match run_git(data_dir, &["push", "-u", "origin", &branch]) {
            Ok((0, stdout, stderr)) => {
                let pushed_commits =
                    !stderr.contains("Everything up-to-date") && !stdout.contains("Everything up-to-date");
                let status = if files_committed > 0
                    || imp.clusters_updated > 0
                    || imp.todos_updated > 0
                    || imp.jobs_updated > 0
                    || imp.runs_added > 0
                    || pushed_commits
                {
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

