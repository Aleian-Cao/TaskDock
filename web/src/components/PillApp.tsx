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
import { getSeasonalSpec } from '../lib/seasonal';
import { applyThemeToDom, type ResolvedTheme } from '../lib/theme';
import type { Snapshot } from '../types/api';
import { SeasonalRibbon } from './ui/SeasonalChrome';

// UX: Minimal Windows-native taskbar strip supporting Light / Dark / INS Mode + subtle seasonal hairline.
export function PillApp() {
  const [snap, setSnap] = useState<Snapshot | null>(null);
  const [resolvedTheme, setResolvedTheme] = useState<ResolvedTheme>('dark');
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
        setResolvedTheme(applyThemeToDom(s.config.theme));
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
  const isIns = resolvedTheme === 'ins';
  const seasonal = snap
    ? getSeasonalSpec({
        enabled: snap.config.seasonal_ui,
        todayVn: snap.todayVn,
        previewHoliday: snap.config.seasonal_preview,
        theme: resolvedTheme,
        lang,
      })
    : null;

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
    ? isIns
      ? 'bg-sky-300'
      : 'bg-sky-500'
    : missed > 0
      ? isIns
        ? 'bg-amber-300'
        : 'bg-amber-500'
      : overdue > 0
        ? isIns
          ? 'bg-rose-400'
          : 'bg-red-500'
        : today > 0 || reminders > 0
          ? isIns
            ? 'bg-sky-300'
            : 'bg-blue-500'
          : isIns
            ? 'bg-emerald-300'
            : 'bg-emerald-500';

  const syncStatus = snap?.lastSync?.status;
  const syncDotClass =
    syncStatus === 'BLOCKED_SECRET' ||
    syncStatus === 'BLOCKED_CONFLICT' ||
    syncStatus === 'BLOCKED_HOOK' ||
    syncStatus === 'GIT_ERROR'
      ? isIns
        ? 'bg-rose-400'
        : 'bg-red-500'
      : syncStatus === 'SYNCED' || syncStatus === 'NO_CHANGES'
        ? isIns
          ? 'bg-emerald-300'
          : 'bg-emerald-500'
        : isIns
          ? 'bg-blue-200'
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
      <div
        className="td-pill-shell relative flex h-full w-full items-center gap-1 overflow-hidden rounded-md border pl-2 pr-1"
        style={seasonal ? { backgroundImage: seasonal.headerWash } : undefined}
      >
        <button
          type="button"
          onClick={() => void togglePopover()}
          aria-label={t.pill.openPopover}
          title={
            seasonal
              ? `${t.pill.openPopover} (${snap?.config.hotkey ?? 'Ctrl+Alt+T'}) · ${seasonal.shortLabel}`
              : `${t.pill.openPopover} (${snap?.config.hotkey ?? 'Ctrl+Alt+T'})`
          }
          className="flex h-full min-w-0 flex-1 items-center gap-2 rounded px-1 text-left transition-colors hover:bg-[var(--td-chrome-hover)] focus:outline-none focus-visible:ring-1 focus-visible:ring-[var(--td-chrome-focus)]"
        >
          {isRunning ? (
            <Loader2
              className={`h-3.5 w-3.5 shrink-0 animate-spin ${isIns ? 'text-sky-300' : 'text-sky-500'}`}
              aria-hidden="true"
            />
          ) : (
            <span className={`h-2 w-2 shrink-0 rounded-full ${dotClass}`} aria-hidden="true" />
          )}

          <span className="min-w-0 flex-1 truncate text-[12px] font-medium tabular-nums">
            {label}
          </span>

          <span
            className="td-pill-muted shrink-0 font-mono text-[10px] tabular-nums"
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
          className="td-pill-muted inline-flex h-6 w-6 shrink-0 items-center justify-center rounded hover:bg-[var(--td-chrome-hover)] hover:text-[color:var(--td-pill-text)] focus:outline-none focus-visible:ring-1 focus-visible:ring-[var(--td-chrome-focus)]"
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
          className="td-pill-muted inline-flex h-6 w-6 shrink-0 items-center justify-center rounded hover:bg-[var(--td-chrome-hover)] hover:text-[color:var(--td-pill-text)] focus:outline-none focus-visible:ring-1 focus-visible:ring-[var(--td-chrome-focus)]"
        >
          <Maximize2 className="h-3 w-3" aria-hidden="true" />
        </button>

        <SeasonalRibbon spec={seasonal} />
      </div>
    </div>
  );
}
