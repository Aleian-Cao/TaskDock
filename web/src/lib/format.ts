import type { JobSchedule, Priority, TodoItem } from '../types/api';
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

function parseIsoDateUtcMs(isoDate: string): number | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(isoDate.trim());
  if (!m) return null;
  return Date.UTC(Number(m[1]), Number(m[2]) - 1, Number(m[3]));
}

export function daysUntilDate(isoDate: string, todayVn: string): number {
  const targetMs = parseIsoDateUtcMs(isoDate);
  const todayMs = parseIsoDateUtcMs(todayVn);
  if (targetMs === null || todayMs === null) return 0;
  return Math.round((targetMs - todayMs) / 86_400_000);
}

export function formatCountdown(days: number, lang: Lang): string {
  if (days === 0) return lang === 'vi' ? 'Hôm nay' : 'Today';
  if (days > 0) return lang === 'vi' ? `Còn ${days}n` : `${days}d left`;
  const late = Math.abs(days);
  return lang === 'vi' ? `Trễ ${late}n` : `${late}d late`;
}

export function formatCompactCountdown(days: number, lang: Lang): string {
  if (days === 0) return lang === 'vi' ? 'Hôm nay' : 'Today';
  if (days > 0) return lang === 'vi' ? `${days}n` : `${days}d`;
  const late = Math.abs(days);
  return lang === 'vi' ? `-${late}n` : `-${late}d`;
}

function priorityRank(p: Priority): number {
  if (p === 'high') return 0;
  if (p === 'normal') return 1;
  return 2;
}

function compareWorkItems(a: TodoItem, b: TodoItem): number {
  const da = a.due_date ?? '9999-12-31';
  const db = b.due_date ?? '9999-12-31';
  const byDate = da.localeCompare(db);
  if (byDate !== 0) return byDate;
  const byPrio = priorityRank(a.priority) - priorityRank(b.priority);
  if (byPrio !== 0) return byPrio;
  if (a.sort_order !== b.sort_order) return a.sort_order - b.sort_order;
  return a.title.localeCompare(b.title);
}

export interface WorkQueueBuckets {
  urgent: TodoItem[];
  focusedToday: TodoItem[];
  upcomingSoon7d: TodoItem[];
}

export function selectWorkQueue(todos: TodoItem[], todayVn: string): WorkQueueBuckets {
  const urgent: TodoItem[] = [];
  const focusedToday: TodoItem[] = [];
  const upcomingSoon7d: TodoItem[] = [];

  for (const item of todos) {
    if (item.deleted_at_utc || item.status !== 'open') continue;
    if (item.due_date !== null && item.due_date <= todayVn) {
      urgent.push(item);
      continue;
    }
    if (item.focus_date !== null && item.focus_date <= todayVn) {
      focusedToday.push(item);
      continue;
    }
    const dueWithin7d =
      item.due_date !== null && daysUntilDate(item.due_date, todayVn) <= 7;
    if (dueWithin7d || item.priority === 'high') {
      upcomingSoon7d.push(item);
    }
  }

  urgent.sort(compareWorkItems);
  focusedToday.sort(compareWorkItems);
  upcomingSoon7d.sort(compareWorkItems);

  return { urgent, focusedToday, upcomingSoon7d };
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

