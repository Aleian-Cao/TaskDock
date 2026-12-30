import {
  AlertCircle,
  CheckCircle2,
  Loader2,
  Maximize2,
  Pin,
  PinOff,
  RefreshCw,
} from 'lucide-react';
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

// UX: Compact bottom-left taskbar pill answering "Is anything urgent or running right now?"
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
      .catch(() => { });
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

  const syncStatus = snap?.lastSync?.status;
  const syncTone =
    syncStatus === 'BLOCKED_SECRET' ||
      syncStatus === 'BLOCKED_CONFLICT' ||
      syncStatus === 'BLOCKED_HOOK' ||
      syncStatus === 'GIT_ERROR'
      ? 'text-red-500'
      : syncStatus === 'SYNCED' || syncStatus === 'NO_CHANGES'
        ? 'text-emerald-500'
        : 'text-slate-400';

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
    <div className="flex h-full w-full items-center p-[1px]">
      <div className="flex h-full w-full items-center gap-1.5 rounded-lg border border-slate-300/80 bg-white/95 px-2 text-slate-900 shadow-sm dark:border-slate-700 dark:bg-slate-900/95 dark:text-slate-100">
        <button
          type="button"
          onClick={() => void togglePopover()}
          aria-label={t.pill.openPopover}
          title={`${t.pill.openPopover} (${snap?.config.hotkey ?? 'Ctrl+Alt+T'})`}
          className="flex min-w-0 flex-1 items-center gap-2 rounded-md px-1 py-0.5 text-left hover:bg-slate-100 focus:outline-none focus:ring-2 focus:ring-sky-500 dark:hover:bg-slate-800"
        >
          {isRunning ? (
            <Loader2 className="h-3.5 w-3.5 shrink-0 animate-spin text-sky-500" aria-hidden="true" />
          ) : missed > 0 || overdue > 0 ? (
            <AlertCircle className="h-3.5 w-3.5 shrink-0 text-amber-500" aria-hidden="true" />
          ) : (
            <CheckCircle2 className="h-3.5 w-3.5 shrink-0 text-emerald-500" aria-hidden="true" />
          )}

          <span className="min-w-0 flex-1 truncate text-[12px] font-medium">
            {isRunning
              ? t.pill.runningLabel
              : missed > 0
                ? `${missed} ${t.counts.missed.toLowerCase()}`
                : urgentTodo
                  ? urgentTodo.title
                  : reminders > 0
                    ? `${reminders} ${t.counts.reminders.toLowerCase()}`
                    : t.pill.allClear}
          </span>

          <span className="flex shrink-0 items-center gap-1 font-mono text-[10px] font-semibold tabular-nums">
            {missed > 0 && (
              <span
                className="rounded bg-amber-100 px-1 py-0.5 text-amber-800 dark:bg-amber-900/60 dark:text-amber-200"
                title={t.counts.missed}
              >
                !{missed}
              </span>
            )}
            {overdue > 0 && (
              <span
                className="rounded bg-red-100 px-1 py-0.5 text-red-700 dark:bg-red-900/60 dark:text-red-200"
                title={t.counts.overdue}
              >
                {overdue}
              </span>
            )}
            {today > 0 && (
              <span
                className="rounded bg-sky-100 px-1 py-0.5 text-sky-700 dark:bg-sky-900/60 dark:text-sky-200"
                title={t.counts.today}
              >
                {today}
              </span>
            )}
          </span>
        </button>

        <span
          className={`inline-flex shrink-0 items-center ${syncTone}`}
          title={snap?.lastSync ? `${t.pill.syncTooltip}: ${snap.lastSync.status}` : t.pill.syncTooltip}
        >
          <RefreshCw className="h-3 w-3" aria-hidden="true" />
        </span>

        <button
          type="button"
          onClick={handleToggleDock}
          aria-label={dock === 'taskbar_left' ? t.pill.floatRight : t.pill.pinLeft}
          title={dock === 'taskbar_left' ? t.pill.floatRight : t.pill.pinLeft}
          className="inline-flex h-6 w-6 shrink-0 items-center justify-center rounded-md text-slate-500 hover:bg-slate-200 hover:text-slate-900 focus:outline-none focus:ring-2 focus:ring-sky-500 dark:text-slate-400 dark:hover:bg-slate-800 dark:hover:text-slate-100"
        >
          {dock === 'taskbar_left' ? (
            <PinOff className="h-3.5 w-3.5" aria-hidden="true" />
          ) : (
            <Pin className="h-3.5 w-3.5" aria-hidden="true" />
          )}
        </button>

        <button
          type="button"
          onClick={handleOpenMain}
          aria-label={t.pill.openMain}
          title={t.pill.openMain}
          className="inline-flex h-6 w-6 shrink-0 items-center justify-center rounded-md text-slate-500 hover:bg-slate-200 hover:text-slate-900 focus:outline-none focus:ring-2 focus:ring-sky-500 dark:text-slate-400 dark:hover:bg-slate-800 dark:hover:text-slate-100"
        >
          <Maximize2 className="h-3.5 w-3.5" aria-hidden="true" />
        </button>
      </div>
    </div>
  );
}

