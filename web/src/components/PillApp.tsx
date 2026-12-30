import { Loader2, Maximize2, Pin, PinOff } from 'lucide-react';
import { useEffect, useState } from 'react';
import { getDict } from '../i18n';
import {
  getSnapshot,
  onChanged,
  onDockChanged,
  setDockMode,
  showMain,
  togglePopover,
} from '../lib/host';
import type { Snapshot } from '../types/api';

// UX: Minimal Windows-native taskbar strip. 3-second test: dot + clear status text + tiny sync indicator.
export function PillApp() {
  const [snap, setSnap] = useState<Snapshot | null>(null);
  const [dock, setDock] = useState<'taskbar_left' | 'bottom_right'>('taskbar_left');

  useEffect(() => {
    document.documentElement.classList.add('transparent-mode');
    return () => document.documentElement.classList.remove('transparent-mode');
  }, []);

  const refresh = () => {
    void getSnapshot()
      .then((s) => {
        setSnap(s);
        setDock(s.config.dock_mode);
        const isDark =
          s.config.theme === 'dark' ||
          (s.config.theme === 'system' &&
            window.matchMedia('(prefers-color-scheme: dark)').matches);
        document.documentElement.classList.toggle('dark', isDark);
      })
      .catch(() => {});
  };

  useEffect(() => {
    refresh();
    const u1 = onChanged(refresh);
    const u2 = onDockChanged((m) => setDock(m));
    const timer = window.setInterval(refresh, 30000);
    return () => {
      u1();
      u2();
      window.clearInterval(timer);
    };
  }, []);

  const lang = snap?.config.lang ?? 'vi';
  const t = getDict(lang);
  const counts = snap?.counts;
  const isRunning = (counts?.running_jobs ?? 0) > 0 || (snap?.activeRunIds.length ?? 0) > 0;
  const missed = counts?.missed_jobs ?? 0;
  const overdue = counts?.overdue ?? 0;
  const today = counts?.due_today ?? 0;
  const reminders = counts?.reminder_ready ?? 0;

  const urgentTodo = snap?.todos.find(
    (item) =>
      !item.deleted_at_utc &&
      item.status === 'open' &&
      item.due_date !== null &&
      item.due_date <= (snap?.todayVn ?? '9999-12-31')
  );

  // Build concise human-readable summary instead of cryptic rainbow badges.
  const segments: string[] = [];
  if (missed > 0) segments.push(`${missed} ${t.counts.missed.toLowerCase()}`);
  if (overdue > 0) segments.push(`${overdue} ${t.counts.overdue.toLowerCase()}`);
  if (today > 0) segments.push(`${today} ${t.counts.today.toLowerCase()}`);
  if (reminders > 0 && segments.length < 2) {
    segments.push(`${reminders} ${t.counts.reminders.toLowerCase()}`);
  }

  const label = isRunning
    ? t.pill.runningLabel
    : segments.length > 0
      ? segments.join(' · ')
      : urgentTodo
        ? urgentTodo.title
        : t.pill.allClear;

  const dotClass = isRunning
    ? 'bg-sky-500'
    : missed > 0
      ? 'bg-amber-500'
      : overdue > 0
        ? 'bg-red-500'
        : today > 0 || reminders > 0
          ? 'bg-blue-500'
          : 'bg-emerald-500';

  const syncStatus = snap?.lastSync?.status;
  const syncDotClass =
    syncStatus === 'BLOCKED_SECRET' ||
    syncStatus === 'BLOCKED_CONFLICT' ||
    syncStatus === 'BLOCKED_HOOK' ||
    syncStatus === 'GIT_ERROR'
      ? 'bg-red-500'
      : syncStatus === 'SYNCED' || syncStatus === 'NO_CHANGES'
        ? 'bg-emerald-500'
        : 'bg-slate-400';

  const handleToggleDock = (e: React.MouseEvent) => {
    e.stopPropagation();
    const next = dock === 'taskbar_left' ? 'bottom_right' : 'taskbar_left';
    setDock(next);
    void setDockMode(next);
  };

  const handleOpenMain = (e: React.MouseEvent) => {
    e.stopPropagation();
    void showMain();
  };

  return (
    <div className="flex h-full w-full items-center p-[2px]">
      <div className="flex h-full w-full items-center gap-1 rounded-md border border-[#d6dae1] bg-[#f4f5f7] pl-2 pr-1 text-[#14181f] dark:border-[#30363f] dark:bg-[#1c1f24] dark:text-[#e6e9ef]">
        <button
          type="button"
          onClick={() => void togglePopover()}
          aria-label={t.pill.openPopover}
          title={`${t.pill.openPopover} (${snap?.config.hotkey ?? 'Ctrl+Alt+T'})`}
          className="flex h-full min-w-0 flex-1 items-center gap-2 rounded px-1 text-left transition-colors hover:bg-black/5 focus:outline-none focus-visible:ring-1 focus-visible:ring-slate-400 dark:hover:bg-white/5"
        >
          {isRunning ? (
            <Loader2 className="h-3.5 w-3.5 shrink-0 animate-spin text-sky-500" aria-hidden="true" />
          ) : (
            <span className={`h-2 w-2 shrink-0 rounded-full ${dotClass}`} aria-hidden="true" />
          )}

          <span className="min-w-0 flex-1 truncate text-[12px] font-medium tabular-nums">
            {label}
          </span>

          <span
            className="shrink-0 font-mono text-[10px] tabular-nums text-[#5b6472] dark:text-[#8b94a3]"
            title={`${snap?.nowVn ?? ''} · ${snap?.nowLocal ?? ''}`}
          >
            {snap?.nowVn.split(' ')[1] ?? ''}
          </span>
        </button>

        <span
          className="inline-flex h-6 w-4 shrink-0 items-center justify-center"
          title={snap?.lastSync ? `${t.pill.syncTooltip}: ${snap.lastSync.status}` : t.pill.syncTooltip}
        >
          <span className={`h-1.5 w-1.5 rounded-full ${syncDotClass}`} aria-hidden="true" />
        </span>

        <button
          type="button"
          onClick={handleToggleDock}
          aria-label={dock === 'taskbar_left' ? t.pill.floatRight : t.pill.pinLeft}
          title={dock === 'taskbar_left' ? t.pill.floatRight : t.pill.pinLeft}
          className="inline-flex h-6 w-6 shrink-0 items-center justify-center rounded text-[#5b6472] hover:bg-black/10 hover:text-[#14181f] focus:outline-none focus-visible:ring-1 focus-visible:ring-slate-400 dark:text-[#8b94a3] dark:hover:bg-white/10 dark:hover:text-[#e6e9ef]"
        >
          {dock === 'taskbar_left' ? (
            <PinOff className="h-3 w-3" aria-hidden="true" />
          ) : (
            <Pin className="h-3 w-3" aria-hidden="true" />
          )}
        </button>

        <button
          type="button"
          onClick={handleOpenMain}
          aria-label={t.pill.openMain}
          title={t.pill.openMain}
          className="inline-flex h-6 w-6 shrink-0 items-center justify-center rounded text-[#5b6472] hover:bg-black/10 hover:text-[#14181f] focus:outline-none focus-visible:ring-1 focus-visible:ring-slate-400 dark:text-[#8b94a3] dark:hover:bg-white/10 dark:hover:text-[#e6e9ef]"
        >
          <Maximize2 className="h-3 w-3" aria-hidden="true" />
        </button>
      </div>
    </div>
  );
}
