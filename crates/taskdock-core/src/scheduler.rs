use crate::models::{parse_utc, JobDef, JobKind, JobSchedule, RiskTier};
use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, NaiveTime, TimeZone, Utc};
use chrono_tz::Asia::Ho_Chi_Minh;
use chrono_tz::Tz;

pub fn parse_tz(name: &str) -> Tz {
    name.parse::<Tz>().unwrap_or(Ho_Chi_Minh)
}

pub fn validate_job(job: &JobDef) -> Result<(), String> {
    if job.name.trim().is_empty() {
        return Err("Job name cannot be empty.".to_string());
    }
    if job.risk_tier == RiskTier::G2 && job.auto_run {
        return Err(
            "Safety rule: G2 jobs cannot have auto_run=true. Set risk_tier=G1 for trusted Zero-LLM scripts or disable auto_run."
                .to_string(),
        );
    }
    if job.kind == JobKind::ReminderOnly && job.auto_run {
        return Ok(()); // Reminder auto-trigger only notifies & creates a todo card (never runs a command).
    }
    match &job.schedule {
        JobSchedule::Daily { hour, minute } => {
            if *hour > 23 || *minute > 59 {
                return Err(format!("Invalid daily time {hour:02}:{minute:02}"));
            }
        }
        JobSchedule::Weekly {
            weekdays,
            hour,
            minute,
        } => {
            if weekdays.is_empty() || weekdays.iter().any(|d| *d < 1 || *d > 7) {
                return Err("Weekly weekdays must be non-empty values in 1..=7 (Mon..Sun).".to_string());
            }
            if *hour > 23 || *minute > 59 {
                return Err(format!("Invalid weekly time {hour:02}:{minute:02}"));
            }
        }
        JobSchedule::Monthly {
            day_of_month,
            hour,
            minute,
        } => {
            if *day_of_month < 1 || *day_of_month > 31 {
                return Err("Monthly day_of_month must be in 1..=31.".to_string());
            }
            if *hour > 23 || *minute > 59 {
                return Err(format!("Invalid monthly time {hour:02}:{minute:02}"));
            }
        }
    }
    Ok(())
}

pub fn is_host_allowed(job: &JobDef, machine_role: &str, machine_name: &str) -> bool {
    if job.allowed_hosts.is_empty() {
        return true;
    }
    let role_l = machine_role.trim().to_ascii_lowercase();
    let name_l = machine_name.trim().to_ascii_lowercase();
    job.allowed_hosts.iter().any(|entry| {
        let e = entry.trim().to_ascii_lowercase();
        e == "all" || e == "*" || e == role_l || e == name_l
    })
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let (ny, nm) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    let next_first = NaiveDate::from_ymd_opt(ny, nm, 1).expect("valid next month");
    next_first
        .pred_opt()
        .expect("valid last day")
        .day()
}

fn matches_schedule_date(schedule: &JobSchedule, date: NaiveDate) -> Option<(u8, u8)> {
    match schedule {
        JobSchedule::Daily { hour, minute } => Some((*hour, *minute)),
        JobSchedule::Weekly {
            weekdays,
            hour,
            minute,
        } => {
            let wd = date.weekday().number_from_monday() as u8;
            if weekdays.contains(&wd) {
                Some((*hour, *minute))
            } else {
                None
            }
        }
        JobSchedule::Monthly {
            day_of_month,
            hour,
            minute,
        } => {
            let target = (*day_of_month as u32).min(days_in_month(date.year(), date.month()));
            if date.day() == target {
                Some((*hour, *minute))
            } else {
                None
            }
        }
    }
}

pub fn slot_key_for(tz: Tz, date: NaiveDate, hour: u8, minute: u8) -> String {
    let tz_short = if tz == Ho_Chi_Minh { "VN" } else { "TZ" };
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}-{}",
        date.year(),
        date.month(),
        date.day(),
        hour,
        minute,
        tz_short
    )
}

fn local_to_utc(tz: Tz, date: NaiveDate, hour: u8, minute: u8) -> Option<DateTime<Utc>> {
    let time = NaiveTime::from_hms_opt(hour as u32, minute as u32, 0)?;
    let naive = date.and_time(time);
    match tz.from_local_datetime(&naive) {
        chrono::LocalResult::Single(dt) => Some(dt.with_timezone(&Utc)),
        chrono::LocalResult::Ambiguous(first, _) => Some(first.with_timezone(&Utc)),
        chrono::LocalResult::None => Some(tz.from_utc_datetime(&naive).with_timezone(&Utc)),
    }
}

pub fn next_occurrence_after(job: &JobDef, after_utc: DateTime<Utc>) -> Option<DateTime<Utc>> {
    if !job.enabled || job.deleted_at_utc.is_some() {
        return None;
    }
    let tz = parse_tz(&job.timezone);
    let start_date = after_utc.with_timezone(&tz).date_naive();
    // Search up to 370 days ahead (covers monthly Feb-29/31 edge cases cleanly).
    for offset in 0..=370 {
        let d = start_date + Duration::days(offset);
        if let Some((h, m)) = matches_schedule_date(&job.schedule, d) {
            if let Some(candidate) = local_to_utc(tz, d, h, m) {
                if candidate > after_utc {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

/// Returns all missed `(slot_key, scheduled_utc)` occurrences strictly in `(from_utc, now_utc]`,
/// capped to `max_lookback_days` so returning from a long vacation never floods the UI.
pub fn missed_slots_between(
    job: &JobDef,
    from_utc: DateTime<Utc>,
    now_utc: DateTime<Utc>,
    max_lookback_days: i64,
) -> Vec<(String, DateTime<Utc>)> {
    if !job.enabled || job.deleted_at_utc.is_some() {
        return Vec::new();
    }
    if now_utc <= from_utc {
        return Vec::new();
    }
    if let Some(snooze_raw) = job.snoozed_until_utc.as_deref() {
        if let Some(snooze_dt) = parse_utc(snooze_raw) {
            if now_utc < snooze_dt {
                return Vec::new();
            }
        }
    }
    let clamp_start = now_utc - Duration::days(max_lookback_days.max(1));
    let effective_from = from_utc.max(clamp_start);
    let tz = parse_tz(&job.timezone);
    let start_date = effective_from.with_timezone(&tz).date_naive() - Duration::days(1);
    let end_date = now_utc.with_timezone(&tz).date_naive() + Duration::days(1);

    let mut out = Vec::new();
    let mut d = start_date;
    while d <= end_date {
        if let Some((h, m)) = matches_schedule_date(&job.schedule, d) {
            if let Some(cand) = local_to_utc(tz, d, h, m) {
                if cand > effective_from && cand <= now_utc {
                    let key = slot_key_for(tz, d, h, m);
                    let already_triggered = job
                        .last_triggered_slot
                        .as_deref()
                        .map(|last| last >= key.as_str())
                        .unwrap_or(false);
                    if !already_triggered {
                        out.push((key, cand));
                    }
                }
            }
        }
        d += Duration::days(1);
    }
    out
}

/// Format an instant in Vietnam time (`UTC+7`) and another explicit timezone (e.g. `America/Chicago`).
pub fn format_dual_time_with_tz(dt_utc: DateTime<Utc>, local_tz: Tz) -> (String, String) {
    let vn = dt_utc.with_timezone(&Ho_Chi_Minh);
    let loc = dt_utc.with_timezone(&local_tz);
    let vn_str = format!("{} VN", vn.format("%d/%m %H:%M"));
    let loc_abbr = loc.format("%Z").to_string();
    let loc_str = format!("{} {}", loc.format("%d/%m %H:%M"), loc_abbr);
    (vn_str, loc_str)
}

/// Format an instant in Vietnam time (`UTC+7`) and the OS local timezone.
pub fn format_dual_time_local(dt_utc: DateTime<Utc>) -> (String, String) {
    let vn = dt_utc.with_timezone(&Ho_Chi_Minh);
    let loc = dt_utc.with_timezone(&Local);
    let vn_str = format!("{} VN", vn.format("%d/%m %H:%M"));
    let offset_secs = loc.offset().local_minus_utc();
    let label = match offset_secs {
        -21600 => "CST".to_string(),
        -18000 => "CDT".to_string(),
        25200 => "VN".to_string(),
        s => {
            let h = s / 3600;
            if h >= 0 {
                format!("UTC+{h}")
            } else {
                format!("UTC{h}")
            }
        }
    };
    let loc_str = format!("{} {}", loc.format("%d/%m %H:%M"), label);
    (vn_str, loc_str)
}

pub fn vn_today_str(now_utc: DateTime<Utc>) -> String {
    now_utc.with_timezone(&Ho_Chi_Minh).format("%Y-%m-%d").to_string()
}

pub fn vn_date_plus_days(now_utc: DateTime<Utc>, days: i64) -> String {
    (now_utc.with_timezone(&Ho_Chi_Minh) + Duration::days(days))
        .format("%Y-%m-%d")
        .to_string()
}

pub fn tomorrow_morning_vn_utc(now_utc: DateTime<Utc>, hour_vn: u8, minute_vn: u8) -> DateTime<Utc> {
    let tomorrow_vn = now_utc.with_timezone(&Ho_Chi_Minh).date_naive() + Duration::days(1);
    local_to_utc(Ho_Chi_Minh, tomorrow_vn, hour_vn, minute_vn).unwrap_or(now_utc + Duration::hours(12))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{JobAction, JobKind, RiskTier};
    use chrono_tz::America::Chicago;

    fn sample_job(schedule: JobSchedule) -> JobDef {
        JobDef {
            id: "j1".into(),
            slug: "test-job".into(),
            name: "Test Job".into(),
            description: String::new(),
            cluster_id: None,
            enabled: true,
            timezone: "Asia/Ho_Chi_Minh".into(),
            schedule,
            kind: JobKind::ZeroLlmScript,
            risk_tier: RiskTier::G1,
            auto_run: true,
            allowed_hosts: vec!["all".into()],
            create_todo_on_trigger: false,
            todo_title_template: None,
            action: JobAction::default(),
            last_triggered_slot: None,
            last_run_at_utc: None,
            last_run_status: None,
            snoozed_until_utc: None,
            updated_at_utc: "2026-12-01T00:00:00Z".into(),
            updated_by_host: "test".into(),
            deleted_at_utc: None,
        }
    }

    #[test]
    fn vn_to_chicago_winter_and_summer_dst() {
        // Winter: 2026-12-28 Monday 08:30 VN (UTC+7) = 01:30 UTC = 2026-12-27 Sunday 19:30 CST (UTC-6) => +13h diff
        let winter_utc = Utc.with_ymd_and_hms(2026, 12, 28, 1, 30, 0).unwrap();
        let (vn_w, chi_w) = format_dual_time_with_tz(winter_utc, Chicago);
        assert_eq!(vn_w, "28/12 08:30 VN");
        assert_eq!(chi_w, "27/12 19:30 CST");

        // Summer: 2026-07-06 Monday 08:30 VN (UTC+7) = 01:30 UTC = 2026-07-05 Sunday 20:30 CDT (UTC-5) => +12h diff
        let summer_utc = Utc.with_ymd_and_hms(2026, 7, 6, 1, 30, 0).unwrap();
        let (vn_s, chi_s) = format_dual_time_with_tz(summer_utc, Chicago);
        assert_eq!(vn_s, "06/07 08:30 VN");
        assert_eq!(chi_s, "05/07 20:30 CDT");

        // Spring-forward boundary: 2026-03-08 08:30 VN (before Chicago DST jump) = 19:30 CST
        let pre_dst = Utc.with_ymd_and_hms(2026, 3, 8, 1, 30, 0).unwrap();
        assert_eq!(format_dual_time_with_tz(pre_dst, Chicago).1, "07/03 19:30 CST");

        // Next day after Chicago spring-forward: 2026-03-09 08:30 VN = 20:30 CDT
        let post_dst = Utc.with_ymd_and_hms(2026, 3, 9, 1, 30, 0).unwrap();
        assert_eq!(format_dual_time_with_tz(post_dst, Chicago).1, "08/03 20:30 CDT");
    }

    #[test]
    fn missed_slots_detects_sleep_over_multiple_jobs_without_auto_flood() {
        let mon_job = sample_job(JobSchedule::Weekly {
            weekdays: vec![1],
            hour: 8,
            minute: 30,
        });
        let wed_job = sample_job(JobSchedule::Weekly {
            weekdays: vec![3],
            hour: 9,
            minute: 30,
        });
        // Asleep from Sun 2026-12-27 12:00 UTC to Thu 2026-12-31 05:00 UTC
        let from = Utc.with_ymd_and_hms(2026, 12, 27, 12, 0, 0).unwrap();
        let now = Utc.with_ymd_and_hms(2026, 12, 31, 5, 0, 0).unwrap();
        let m1 = missed_slots_between(&mon_job, from, now, 7);
        let m2 = missed_slots_between(&wed_job, from, now, 7);
        assert_eq!(m1.len(), 1);
        assert_eq!(m1[0].0, "2026-12-28T08:30-VN");
        assert_eq!(m2.len(), 1);
        assert_eq!(m2[0].0, "2026-12-30T09:30-VN");
    }

    #[test]
    fn g2_job_cannot_auto_run() {
        let mut job = sample_job(JobSchedule::Daily { hour: 9, minute: 0 });
        job.risk_tier = RiskTier::G2;
        job.auto_run = true;
        assert!(validate_job(&job).is_err());
    }

    #[test]
    fn monthly_day_31_clamps_to_feb_end() {
        let job = sample_job(JobSchedule::Monthly {
            day_of_month: 31,
            hour: 8,
            minute: 30,
        });
        let after = Utc.with_ymd_and_hms(2027, 2, 1, 0, 0, 0).unwrap();
        let next = next_occurrence_after(&job, after).unwrap();
        let vn = next.with_timezone(&Ho_Chi_Minh);
        assert_eq!(vn.format("%Y-%m-%d %H:%M").to_string(), "2027-02-28 08:30");
    }
}

