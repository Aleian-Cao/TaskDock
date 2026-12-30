import type { JobSchedule, TodoItem } from '../types/api';
import type { Lang } from '../i18n';

export function formatDuration(ms: number, lang: Lang): string {
  const sec = ms / 1000;
  if (sec < 60) {
    return lang === 'vi'
      ? `${sec.toFixed(1).replace('.', ',')} giây`
      : `${sec.toFixed(1)}s`;
  }
  const m = Math.floor(sec / 60);
  const s = Math.round(sec % 60);
  return lang === 'vi' ? `${m} phút ${s} giây` : `${m}m ${s}s`;
}

export function addDaysToIsoDate(dateStr: string, days: number): string {
  const parts = dateStr.split('-').map(Number);
  const d = new Date(Date.UTC(parts[0], parts[1] - 1, parts[2] + days));
  const y = d.getUTCFullYear();
  const m = String(d.getUTCMonth() + 1).padStart(2, '0');
  const day = String(d.getUTCDate()).padStart(2, '0');
  return `${y}-${m}-${day}`;
}

export function formatScheduleLabel(s: JobSchedule, lang: Lang): string {
  const hh = String(s.hour).padStart(2, '0');
  const mm = String(s.minute).padStart(2, '0');
  if (s.type === 'daily') {
    return lang === 'vi' ? `Hàng ngày · ${hh}:${mm} VN` : `Daily · ${hh}:${mm} VN`;
  }
  if (s.type === 'monthly') {
    return lang === 'vi'
      ? `Ngày ${s.day_of_month} hàng tháng · ${hh}:${mm} VN`
      : `Day ${s.day_of_month} monthly · ${hh}:${mm} VN`;
  }
  const mapVi = ['', 'T2', 'T3', 'T4', 'T5', 'T6', 'T7', 'CN'];
  const mapEn = ['', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun'];
  const days = s.weekdays.map((d) => (lang === 'vi' ? mapVi[d] : mapEn[d])).join(', ');
  return lang === 'vi' ? `${days} · ${hh}:${mm} VN` : `${days} · ${hh}:${mm} VN`;
}

export function computeStrictCounts(todos: TodoItem[], todayVn: string) {
  let overdue = 0;
  let dueToday = 0;
  let upcoming = 0;
  let open = 0;
  for (const t of todos) {
    if (t.deleted_at_utc || t.status !== 'open') continue;
    open += 1;
    if (!t.due_date || t.due_date > todayVn) upcoming += 1;
    else if (t.due_date < todayVn) overdue += 1;
    else dueToday += 1;
  }
  return { overdue, dueToday, upcoming, open };
}

export function formatShortDue(isoDate: string): string {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(isoDate.trim());
  if (!m) return isoDate;
  return `${m[3]}/${m[2]}`;
}

export function formatShortTimestamp(iso: string, lang: Lang): string {
  try {
    const d = new Date(iso);
    return d.toLocaleString(lang === 'vi' ? 'vi-VN' : 'en-US', {
      day: '2-digit',
      month: '2-digit',
      hour: '2-digit',
      minute: '2-digit',
    });
  } catch {
    return iso;
  }
}

