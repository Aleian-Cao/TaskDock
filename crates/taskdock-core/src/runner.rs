use crate::models::{now_utc_iso, JobDef, LocalVars, RunRecord, RunStatus, RunTrigger};
use regex::Regex;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};
use uuid::Uuid;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const MAX_LOG_LINES: usize = 500;
const MAX_EXCERPT_CHARS: usize = 6000;

fn var_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\$\{([A-Za-z0-9_]+)\}").expect("valid regex"))
}

/// Strictly expand `${VAR}` placeholders from `local-vars.json` (plus safe `HOME`/`USERPROFILE`).
/// Fails closed if any placeholder remains unresolved.
pub fn resolve_vars(input: &str, local_vars: &LocalVars) -> Result<String, Vec<String>> {
    let re = var_regex();
    let mut missing = Vec::new();
    let result = re.replace_all(input, |caps: &regex::Captures<'_>| {
        let key = &caps[1];
        if let Some(val) = local_vars.vars.get(key) {
            val.clone()
        } else if key == "USERPROFILE" || key == "HOME" {
            std::env::var(key).unwrap_or_else(|_| {
                missing.push(key.to_string());
                caps[0].to_string()
            })
        } else {
            missing.push(key.to_string());
            caps[0].to_string()
        }
    });
    if missing.is_empty() {
        Ok(result.into_owned())
    } else {
        missing.sort();
        missing.dedup();
        Err(missing)
    }
}

pub fn kill_process_tree(pid: u32) {
    #[cfg(windows)]
    {
        let mut cmd = Command::new("taskkill");
        cmd.args(["/F", "/T", "/PID", &pid.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW);
        let _ = cmd.status();
    }
    #[cfg(not(windows))]
    {
        let _ = Command::new("kill")
            .args(["-TERM", &pid.to_string()])
            .status();
    }
}

fn format_duration_vi(ms: u64) -> String {
    let secs = (ms as f64) / 1000.0;
    if secs < 60.0 {
        format!("{:.1} giây", secs).replace('.', ",")
    } else {
        let m = (secs / 60.0).floor() as u64;
        let s = (secs % 60.0).round() as u64;
        format!("{m} phút {s} giây")
    }
}

fn format_duration_en(ms: u64) -> String {
    let secs = (ms as f64) / 1000.0;
    if secs < 60.0 {
        format!("{secs:.1}s")
    } else {
        let m = (secs / 60.0).floor() as u64;
        let s = (secs % 60.0).round() as u64;
        format!("{m}m {s}s")
    }
}

fn extract_highlight_line(lines: &[String]) -> Option<String> {
    lines.iter().rev().find_map(|l| {
        let t = l.trim();
        let low = t.to_ascii_lowercase();
        if low.contains("pass")
            || low.contains("fail")
            || low.contains("error")
            || low.contains("ok")
            || low.contains("done")
            || low.contains("synced")
        {
            Some(t.chars().take(160).collect())
        } else {
            None
        }
    })
}

pub fn run_zero_llm_job<F>(
    job: &JobDef,
    local_vars: &LocalVars,
    trigger: RunTrigger,
    slot_key: Option<String>,
    host_name: &str,
    cancel_flag: Arc<AtomicBool>,
    mut on_log: F,
) -> RunRecord
where
    F: FnMut(&str, &str) + Send + 'static,
{
    let run_id = Uuid::new_v4().to_string();
    let started_at_utc = now_utc_iso();
    let t0 = Instant::now();

    let Some(raw_cmd) = job.action.command.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
        return RunRecord {
            id: run_id,
            job_id: job.id.clone(),
            job_name: job.name.clone(),
            slot_key,
            trigger,
            status: RunStatus::Failed,
            started_at_utc,
            ended_at_utc: Some(now_utc_iso()),
            duration_ms: 0,
            summary_vi: "Chưa cấu hình lệnh thực thi. Mở tab Lịch tự động để bổ sung đường dẫn script.".into(),
            summary_en: "No executable command configured. Open the Schedules tab to add a script path.".into(),
            exit_code: None,
            log_excerpt: String::new(),
            host_name: host_name.to_string(),
        };
    };

    let cmd_str = match resolve_vars(raw_cmd, local_vars) {
        Ok(v) => v,
        Err(missing) => {
            let miss = missing.join(", ");
            return RunRecord {
                id: run_id,
                job_id: job.id.clone(),
                job_name: job.name.clone(),
                slot_key,
                trigger,
                status: RunStatus::Failed,
                started_at_utc,
                ended_at_utc: Some(now_utc_iso()),
                duration_ms: 0,
                summary_vi: format!("Thiếu biến đường dẫn cục bộ ({miss}) trong local-vars.json. Khai báo biến rồi chạy lại."),
                summary_en: format!("Missing local variable(s) ({miss}) in local-vars.json. Define them and retry."),
                exit_code: None,
                log_excerpt: format!("Unresolved variables in command: {miss}"),
                host_name: host_name.to_string(),
            };
        }
    };

    let mut resolved_args = Vec::with_capacity(job.action.args.len());
    for arg in &job.action.args {
        match resolve_vars(arg, local_vars) {
            Ok(v) => resolved_args.push(v),
            Err(missing) => {
                let miss = missing.join(", ");
                return RunRecord {
                    id: run_id,
                    job_id: job.id.clone(),
                    job_name: job.name.clone(),
                    slot_key,
                    trigger,
                    status: RunStatus::Failed,
                    started_at_utc,
                    ended_at_utc: Some(now_utc_iso()),
                    duration_ms: 0,
                    summary_vi: format!("Thiếu biến đường dẫn cục bộ ({miss}) cho tham số script. Khai báo trong local-vars.json rồi chạy lại."),
                    summary_en: format!("Missing local variable(s) ({miss}) in script arguments. Define them in local-vars.json and retry."),
                    exit_code: None,
                    log_excerpt: format!("Unresolved variables in arg '{arg}': {miss}"),
                    host_name: host_name.to_string(),
                };
            }
        }
    }

    let resolved_cwd = match job.action.working_dir.as_deref().filter(|s| !s.trim().is_empty()) {
        Some(raw) => match resolve_vars(raw, local_vars) {
            Ok(v) => Some(v),
            Err(missing) => {
                let miss = missing.join(", ");
                return RunRecord {
                    id: run_id,
                    job_id: job.id.clone(),
                    job_name: job.name.clone(),
                    slot_key,
                    trigger,
                    status: RunStatus::Failed,
                    started_at_utc,
                    ended_at_utc: Some(now_utc_iso()),
                    duration_ms: 0,
                    summary_vi: format!("Thiếu biến thư mục làm việc ({miss}) trong local-vars.json."),
                    summary_en: format!("Missing working directory variable(s) ({miss}) in local-vars.json."),
                    exit_code: None,
                    log_excerpt: format!("Unresolved variables in working_dir: {miss}"),
                    host_name: host_name.to_string(),
                };
            }
        },
        None => None,
    };

    let mut command = Command::new(&cmd_str);
    command
        .args(&resolved_args)
        .env("PYTHONUNBUFFERED", "1")
        .env("PYTHONIOENCODING", "utf-8")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    if let Some(cwd) = resolved_cwd.as_deref() {
        let p = Path::new(cwd);
        if !p.is_dir() {
            return RunRecord {
                id: run_id,
                job_id: job.id.clone(),
                job_name: job.name.clone(),
                slot_key,
                trigger,
                status: RunStatus::Failed,
                started_at_utc,
                ended_at_utc: Some(now_utc_iso()),
                duration_ms: 0,
                summary_vi: format!("Không thấy thư mục làm việc {cwd}. Kiểm tra lại cấu hình local-vars.json."),
                summary_en: format!("Working directory not found: {cwd}. Check local-vars.json."),
                exit_code: None,
                log_excerpt: format!("Missing working_dir: {cwd}"),
                host_name: host_name.to_string(),
            };
        }
        command.current_dir(p);
    }

    #[cfg(windows)]
    {
        command.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = match command.spawn() {
        Ok(c) => c,
        Err(err) => {
            return RunRecord {
                id: run_id,
                job_id: job.id.clone(),
                job_name: job.name.clone(),
                slot_key,
                trigger,
                status: RunStatus::Failed,
                started_at_utc,
                ended_at_utc: Some(now_utc_iso()),
                duration_ms: t0.elapsed().as_millis() as u64,
                summary_vi: format!("Không khởi chạy được lệnh {cmd_str}. Kiểm tra đường dẫn tệp thực thi."),
                summary_en: format!("Could not launch command {cmd_str}. Verify the executable path."),
                exit_code: None,
                log_excerpt: err.to_string(),
                host_name: host_name.to_string(),
            };
        }
    };

    let pid = child.id();
    let lines = Arc::new(Mutex::new(Vec::<String>::new()));
    let cb = Arc::new(Mutex::new(move |s: &str, l: &str| on_log(s, l)));

    let stdout_handle = child.stdout.take().map(|pipe| {
        let lines = Arc::clone(&lines);
        let cb = Arc::clone(&cb);
        thread::spawn(move || {
            let reader = BufReader::new(pipe);
            for line in reader.lines().map_while(Result::ok) {
                if let Ok(mut guard) = lines.lock() {
                    if guard.len() >= MAX_LOG_LINES {
                        guard.remove(0);
                    }
                    guard.push(line.clone());
                }
                if let Ok(mut f) = cb.lock() {
                    f("stdout", &line);
                }
            }
        })
    });

    let stderr_handle = child.stderr.take().map(|pipe| {
        let lines = Arc::clone(&lines);
        let cb = Arc::clone(&cb);
        thread::spawn(move || {
            let reader = BufReader::new(pipe);
            for line in reader.lines().map_while(Result::ok) {
                let tagged = format!("[err] {line}");
                if let Ok(mut guard) = lines.lock() {
                    if guard.len() >= MAX_LOG_LINES {
                        guard.remove(0);
                    }
                    guard.push(tagged.clone());
                }
                if let Ok(mut f) = cb.lock() {
                    f("stderr", &line);
                }
            }
        })
    });

    let timeout = Duration::from_secs(job.action.timeout_secs.max(5));
    let mut stopped_by_user = false;
    let mut timed_out = false;
    let mut exit_code = None;

    loop {
        if cancel_flag.load(Ordering::SeqCst) {
            stopped_by_user = true;
            kill_process_tree(pid);
            let _ = child.kill();
            let _ = child.wait();
            break;
        }
        if t0.elapsed() >= timeout {
            timed_out = true;
            kill_process_tree(pid);
            let _ = child.kill();
            let _ = child.wait();
            break;
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                exit_code = status.code();
                break;
            }
            Ok(None) => thread::sleep(Duration::from_millis(80)),
            Err(_) => break,
        }
    }

    if let Some(h) = stdout_handle {
        let _ = h.join();
    }
    if let Some(h) = stderr_handle {
        let _ = h.join();
    }

    let duration_ms = t0.elapsed().as_millis() as u64;
    let collected = lines.lock().map(|g| g.clone()).unwrap_or_default();
    let highlight = extract_highlight_line(&collected);
    let mut excerpt = collected.join("\n");
    if excerpt.len() > MAX_EXCERPT_CHARS {
        let start = excerpt.len() - MAX_EXCERPT_CHARS;
        let safe_idx = excerpt
            .char_indices()
            .map(|(i, _)| i)
            .find(|&i| i >= start)
            .unwrap_or(0);
        excerpt = excerpt[safe_idx..].to_string();
    }

    let (status, summary_vi, summary_en) = if stopped_by_user {
        (
            RunStatus::StoppedByUser,
            format!("Đã dừng theo yêu cầu sau {}. Các bước đã xong trước đó được giữ nguyên.", format_duration_vi(duration_ms)),
            format!("Stopped by user after {}. Earlier completed steps remain intact.", format_duration_en(duration_ms)),
        )
    } else if timed_out {
        (
            RunStatus::Failed,
            format!("Quá giới hạn thời gian ({} giây) nên đã dừng an toàn. Mở Chi tiết để kiểm tra bước treo.", job.action.timeout_secs),
            format!("Timed out after {}s and stopped safely. Open Details to inspect the stalled step.", job.action.timeout_secs),
        )
    } else if exit_code == Some(0) {
        let note = highlight
            .as_deref()
            .map(|h| format!(" · {h}"))
            .unwrap_or_default();
        (
            RunStatus::Success,
            format!("Hoàn tất trong {}{note}", format_duration_vi(duration_ms)),
            format!("Completed in {}{note}", format_duration_en(duration_ms)),
        )
    } else {
        let code_str = exit_code.map(|c| c.to_string()).unwrap_or_else(|| "?".into());
        (
            RunStatus::Failed,
            format!("Tác vụ dừng với lỗi (mã thoát {code_str}) sau {}. Mở Chi tiết kỹ thuật để xem nguyên nhân.", format_duration_vi(duration_ms)),
            format!("Task exited with error (code {code_str}) after {}. Open Technical details to inspect.", format_duration_en(duration_ms)),
        )
    };

    RunRecord {
        id: run_id,
        job_id: job.id.clone(),
        job_name: job.name.clone(),
        slot_key,
        trigger,
        status,
        started_at_utc,
        ended_at_utc: Some(now_utc_iso()),
        duration_ms,
        summary_vi,
        summary_en,
        exit_code,
        log_excerpt: excerpt,
        host_name: host_name.to_string(),
    }
}
