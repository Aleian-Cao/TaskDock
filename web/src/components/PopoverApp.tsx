import {
  Check,
  CheckCircle2,
  Copy,
  FolderOpen,
  ListPlus,
  Maximize2,
  Play,
  Plus,
  X,
} from 'lucide-react';
import { useEffect, useState } from 'react';
import { getDict } from '../i18n';
import {
  addDaysToIsoDate,
  daysUntilDate,
  formatCountdown,
  formatShortDue,
  formatShortTimestamp,
  selectWorkQueue,
} from '../lib/format';
import {
  ackReminder,
  catchUpRuns,
  copyToClipboard,
  deferTodo,
  dismissMissed,
  getSnapshot,
  hidePopover,
  onChanged,
  openLocalPath,
  openMainIntake,
  saveTodo,
  setPopoverDismissLock,
  setTodoFocus,
  setTodoStatus,
  showMain,
  snoozeJob,
  undoLast,
} from '../lib/host';
import { getSeasonalSpec } from '../lib/seasonal';
import { applyThemeToDom, type ResolvedTheme } from '../lib/theme';
import type { Snapshot, UndoEntry } from '../types/api';
import { ConfirmG2Dialog } from './ui/ConfirmG2Dialog';
import { ErrorCard3Part } from './ui/ErrorCard3Part';
import { SeasonalRibbon } from './ui/SeasonalChrome';
import { UndoToast } from './ui/UndoToast';

function formatSlotKey(slotKey: string | null): string {
  if (!slotKey) return '';
  const m = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}:\d{2})-(\w+)$/.exec(slotKey);
  if (!m) return slotKey;
  return `${m[3]}/${m[2]} ${m[4]} ${m[5]}`;
}

// UX: High-density quick drawer with Smart Work Queue (Urgent / Focused Today / Upcoming 7d & High).
export function PopoverApp() {
  const [snap, setSnap] = useState<Snapshot | null>(null);
  const [resolvedTheme, setResolvedTheme] = useState<ResolvedTheme>('dark');
  const [error, setError] = useState<string | null>(null);
  const [quickTitle, setQuickTitle] = useState('');
  const [undo, setUndo] = useState<UndoEntry | null>(null);
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const [batchOpen, setBatchOpen] = useState(false);
  const [selectedMissed, setSelectedMissed] = useState<Record<string, boolean>>({});
  const [inputFocused, setInputFocused] = useState(false);

  useEffect(() => {
    document.documentElement.classList.add('transparent-mode');
    return () => document.documentElement.classList.remove('transparent-mode');
  }, []);

  const refresh = () => {
    void getSnapshot()
      .then((s) => {
        setSnap(s);
        setError(null);
        setResolvedTheme(applyThemeToDom(s.config.theme));
      })
      .catch((e: unknown) => setError(String(e)));
  };

  useEffect(() => {
    refresh();
    const un = onChanged(refresh);
    const onVisible = () => {
      if (document.visibilityState === 'visible') refresh();
    };
    window.addEventListener('focus', refresh);
    document.addEventListener('visibilitychange', onVisible);
    return () => {
      un();
      window.removeEventListener('focus', refresh);
      document.removeEventListener('visibilitychange', onVisible);
    };
  }, []);

  useEffect(() => {
    const locked = batchOpen || inputFocused || quickTitle.trim().length > 0;
    void setPopoverDismissLock(locked);
    return () => {
      void setPopoverDismissLock(false);
    };
  }, [batchOpen, inputFocused, quickTitle]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && !batchOpen) {
        void hidePopover();
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'z' && undo) {
        e.preventDefault();
        void undoLast(undo.id).then(() => {
          setUndo(null);
          refresh();
        });
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [batchOpen, undo]);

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

  const missed = snap?.missedRuns ?? [];
  const reminders = (snap?.runs ?? []).filter((r) => r.status === 'reminder_ready');
  const todayVn = snap?.todayVn ?? '9999-12-31';
  const queue = snap
    ? selectWorkQueue(snap.todos, todayVn)
    : { urgent: [], focusedToday: [], upcomingSoon7d: [] };
  const { urgent: urgentTodos, focusedToday, upcomingSoon7d } = queue;

  const handleQuickAdd = async (e: React.FormEvent) => {
    e.preventDefault();
    const title = quickTitle.trim();
    if (!title || !snap) return;
    await saveTodo({
      clusterId: snap.clusters[0]?.id ?? 'default',
      title,
      dueDate: snap.todayVn,
      priority: 'normal',
    });
    setQuickTitle('');
    refresh();
  };

  const handleComplete = async (todoId: string) => {
    const entry = await setTodoStatus(todoId, 'done');
    if (entry) setUndo(entry);
    refresh();
  };

  const handleSkip = async (todoId: string) => {
    const entry = await setTodoStatus(todoId, 'archived');
    if (entry) setUndo(entry);
    refresh();
  };

  const handleMoveTomorrow = async (todoId: string) => {
    if (!snap) return;
    const entry = await deferTodo(todoId, addDaysToIsoDate(snap.todayVn, 1));
    if (entry) setUndo(entry);
    refresh();
  };

  const handleFocusToday = async (todoId: string) => {
    if (!snap) return;
    const entry = await setTodoFocus(todoId, snap.todayVn);
    if (entry) setUndo(entry);
    refresh();
  };

  const handleUnpinFocus = async (todoId: string) => {
    const entry = await setTodoFocus(todoId, null);
    if (entry) setUndo(entry);
    refresh();
  };

  const handleOpenBatch = () => {
    const init: Record<string, boolean> = {};
    for (const r of missed) init[r.id] = true;
    setSelectedMissed(init);
    setBatchOpen(true);
  };

  const handleConfirmBatch = async () => {
    const ids = Object.entries(selectedMissed)
      .filter(([, checked]) => checked)
      .map(([id]) => id);
    if (ids.length > 0) await catchUpRuns(ids);
    setBatchOpen(false);
    refresh();
  };

  const handleCopyPrompt = async (jobId: string, prompt: string) => {
    const ok = await copyToClipboard(prompt);
    if (ok) {
      setCopiedId(jobId);
      window.setTimeout(() => setCopiedId(null), 1600);
    }
  };

  const totalOpen = snap?.counts.total_open ?? 0;
  // Green empty state ONLY when literally zero missed runs, zero reminders, and zero open tasks.
  const allEmpty = missed.length === 0 && reminders.length === 0 && totalOpen === 0;
  const noVisibleSections =
    missed.length === 0 &&
    reminders.length === 0 &&
    urgentTodos.length === 0 &&
    focusedToday.length === 0 &&
    upcomingSoon7d.length === 0;
  const selectedCount = Object.values(selectedMissed).filter(Boolean).length;

  const hasSoonestUrgentWarning = upcomingSoon7d.some(
    (item) => item.due_date !== null && daysUntilDate(item.due_date, todayVn) <= 2
  );

  return (
    <div className="td-surface td-border flex h-full w-full flex-col overflow-hidden rounded-lg border shadow-lg">
      {/* Compact header matching chrome theme (navy in INS Mode) + honest count strip */}
      <div
        className="td-chrome relative flex items-center justify-between gap-2 border-b px-3 py-2"
        style={seasonal ? { backgroundImage: seasonal.headerWash } : undefined}
      >
        <div className="min-w-0">
          <div className="flex items-baseline gap-2">
            <h1 className="truncate text-[13px] font-semibold">{t.popover.title}</h1>
          </div>
          {snap && (
            <div className="td-chrome-muted mt-0.5 space-y-0.5 font-mono text-[10px] tabular-nums">
              <div>
                {snap.nowVn} · {snap.nowLocal}
              </div>
              <div className="flex flex-wrap items-center gap-x-2.5 gap-y-0.5">
                {(() => {
                  const chips: Array<{ key: string; cls: string; text: string }> = [];
                  if (snap.counts.missed_jobs > 0) {
                    chips.push({
                      key: 'missed',
                      cls: isIns
                        ? 'font-semibold text-amber-300'
                        : 'font-semibold text-amber-700 dark:text-amber-400',
                      text: `${snap.counts.missed_jobs} ${t.counts.missed.toLowerCase()}`,
                    });
                  }
                  if (snap.counts.overdue > 0) {
                    chips.push({
                      key: 'overdue',
                      cls: isIns
                        ? 'font-semibold text-rose-300'
                        : 'font-semibold text-red-700 dark:text-red-400',
                      text: `${snap.counts.overdue} ${t.counts.overdue.toLowerCase()}`,
                    });
                  }
                  chips.push({
                    key: 'today',
                    cls: '',
                    text: `${snap.counts.due_today} ${t.counts.today.toLowerCase()}`,
                  });
                  chips.push({
                    key: 'upcoming',
                    cls:
                      snap.counts.upcoming > 0
                        ? isIns
                          ? 'font-semibold text-sky-200'
                          : 'font-semibold text-blue-700 dark:text-sky-300'
                        : '',
                    text: `${snap.counts.upcoming} ${t.counts.upcoming.toLowerCase()}`,
                  });
                  if (snap.counts.done_today > 0) {
                    chips.push({
                      key: 'done',
                      cls: '',
                      text: `${snap.counts.done_today} ${t.counts.doneToday.toLowerCase()}`,
                    });
                  }
                  return chips.map((c) => (
                    <span key={c.key} className={c.cls}>
                      {c.text}
                    </span>
                  ));
                })()}
              </div>
            </div>
          )}
        </div>
        <div className="flex shrink-0 items-center gap-0.5">
          <button
            type="button"
            data-popover-smart-intake="true"
            onClick={() => void openMainIntake()}
            aria-label={t.popover.smartIntakeAria}
            title={t.popover.smartIntakeAria}
            className="td-chrome-btn mr-1 inline-flex items-center gap-1 whitespace-nowrap rounded border px-1.5 py-0.5 text-[10.5px] font-medium"
          >
            <ListPlus className="h-3 w-3" aria-hidden="true" />
            <span>{t.todos.smartIntakeBtn}</span>
          </button>
          <button
            type="button"
            onClick={() => void showMain()}
            aria-label={t.popover.expandMain}
            title={t.popover.expandMain}
            className="td-chrome-muted rounded p-1 hover:bg-[var(--td-chrome-hover)] hover:text-[color:var(--td-chrome-text)]"
          >
            <Maximize2 className="h-3.5 w-3.5" aria-hidden="true" />
          </button>
          <button
            type="button"
            onClick={() => void hidePopover()}
            aria-label={t.popover.hidePopover}
            title={t.popover.hidePopover}
            className="td-chrome-muted rounded p-1 hover:bg-[var(--td-chrome-hover)] hover:text-[color:var(--td-chrome-text)]"
          >
            <X className="h-3.5 w-3.5" aria-hidden="true" />
          </button>
        </div>
        <SeasonalRibbon spec={seasonal} />
      </div>

      {/* Dense hairline body */}
      <div className="min-h-0 flex-1 overflow-y-auto">
        {!snap && !error && (
          <div className="space-y-2 p-3" aria-busy="true">
            {[1, 2, 3, 4].map((i) => (
              <div key={i} className="h-8 animate-pulse rounded bg-slate-200/70 dark:bg-slate-800/70" />
            ))}
          </div>
        )}

        {error && (
          <div className="p-3">
            <ErrorCard3Part
              title={t.common.errorTitle}
              cause={error}
              actionLabel={t.common.retry}
              onAction={refresh}
            />
          </div>
        )}

        {/* Missed runs */}
        {snap && missed.length > 0 && (
          <section aria-labelledby="sec-missed" className="td-border border-b">
            <div className="flex items-center justify-between px-3 pb-1 pt-2">
              <h2
                id="sec-missed"
                className="flex items-center gap-1.5 text-[10px] font-semibold uppercase tracking-wider text-amber-700 dark:text-amber-400"
              >
                <span className="h-1.5 w-1.5 rounded-full bg-amber-500" />
                {t.popover.missedSection} ({missed.length})
              </h2>
              {missed.length >= 2 && (
                <button
                  type="button"
                  onClick={handleOpenBatch}
                  className="text-[11px] font-medium underline-offset-2 hover:underline"
                >
                  {t.popover.catchUpBatch}
                </button>
              )}
            </div>
            <div className="divide-y divide-[var(--td-border)]">
              {missed.map((r) => (
                <div key={r.id} className="border-l-2 border-l-amber-500 px-3 py-2">
                  <div className="flex items-center justify-between gap-2">
                    <span className="min-w-0 flex-1 truncate text-[12px] font-semibold">
                      {r.job_name}
                    </span>
                    <span className="td-muted shrink-0 font-mono text-[10px] tabular-nums">
                      {formatSlotKey(r.slot_key)}
                    </span>
                  </div>
                  <div className="mt-1.5 flex items-center gap-1.5">
                    <button
                      type="button"
                      onClick={() => void catchUpRuns([r.id]).then(refresh)}
                      className="td-cta inline-flex items-center gap-1 rounded px-2 py-1 text-[11px] font-medium"
                    >
                      <Play className="h-2.5 w-2.5" aria-hidden="true" />
                      {t.popover.catchUpOne}
                    </button>
                    <button
                      type="button"
                      onClick={() => void dismissMissed(r.id).then(refresh)}
                      className="td-muted rounded px-2 py-1 text-[11px] hover:bg-black/5 hover:text-inherit dark:hover:bg-white/5"
                    >
                      {t.popover.skipOnce}
                    </button>
                  </div>
                </div>
              ))}
            </div>
          </section>
        )}

        {/* Pending reminders */}
        {snap && reminders.length > 0 && (
          <section aria-labelledby="sec-rem" className="td-border border-b">
            <div className="flex items-center justify-between px-3 pb-1 pt-2">
              <h2
                id="sec-rem"
                className="flex items-center gap-1.5 text-[10px] font-semibold uppercase tracking-wider text-blue-700 dark:text-blue-400"
              >
                <span className="h-1.5 w-1.5 rounded-full bg-blue-500" />
                {t.popover.reminderSection} ({reminders.length})
              </h2>
            </div>
            <div className="divide-y divide-[var(--td-border)]">
              {reminders.map((r) => {
                const job = snap.jobs.find((j) => j.id === r.job_id);
                return (
                  <div key={r.id} className="border-l-2 border-l-blue-500 px-3 py-2">
                    <div className="flex items-center justify-between gap-2">
                      <span className="min-w-0 flex-1 truncate text-[12px] font-semibold">
                        {r.job_name}
                      </span>
                      <span className="td-muted shrink-0 font-mono text-[10px] tabular-nums">
                        {formatShortTimestamp(r.started_at_utc, lang)}
                      </span>
                    </div>
                    <div className="mt-1.5 flex flex-wrap items-center gap-1">
                      {job?.action.copy_prompt && (
                        <button
                          type="button"
                          onClick={() => void handleCopyPrompt(job.id, job.action.copy_prompt!)}
                          className="td-border inline-flex items-center gap-1 rounded border px-2 py-0.5 text-[11px] font-medium hover:bg-black/5 dark:hover:bg-white/5"
                        >
                          {copiedId === job.id ? (
                            <Check className="h-3 w-3 text-emerald-500" />
                          ) : (
                            <Copy className="h-3 w-3" />
                          )}
                          {copiedId === job.id ? t.popover.copied : t.popover.copyPrompt}
                        </button>
                      )}
                      {job?.action.open_path && (
                        <button
                          type="button"
                          onClick={() => void openLocalPath(job.action.open_path!)}
                          title={t.popover.openFolder}
                          aria-label={t.popover.openFolder}
                          className="td-border inline-flex items-center gap-1 rounded border px-1.5 py-0.5 text-[11px] hover:bg-black/5 dark:hover:bg-white/5"
                        >
                          <FolderOpen className="h-3 w-3" />
                        </button>
                      )}
                      <button
                        type="button"
                        onClick={() =>
                          void snoozeJob(r.job_id, '15m').then(() => ackReminder(r.id)).then(refresh)
                        }
                        className="td-muted rounded px-1.5 py-0.5 text-[11px] hover:bg-black/5 hover:text-inherit dark:hover:bg-white/5"
                      >
                        {t.popover.snooze15m}
                      </button>
                      <button
                        type="button"
                        onClick={() =>
                          void snoozeJob(r.job_id, 'tomorrow_morning')
                            .then(() => ackReminder(r.id))
                            .then(refresh)
                        }
                        className="td-muted rounded px-1.5 py-0.5 text-[11px] hover:bg-black/5 hover:text-inherit dark:hover:bg-white/5"
                      >
                        {t.popover.snoozeTomorrow}
                      </button>
                      <button
                        type="button"
                        onClick={() => void ackReminder(r.id).then(refresh)}
                        className="td-muted ml-auto rounded px-1.5 py-0.5 text-[11px] hover:bg-black/5 hover:text-inherit dark:hover:bg-white/5"
                      >
                        {t.popover.ackReminder}
                      </button>
                    </div>
                  </div>
                );
              })}
            </div>
          </section>
        )}

        {/* Dense Urgent Todos list (Overdue & Due Today) */}
        {snap && urgentTodos.length > 0 && (
          <section
            aria-labelledby="sec-urgent"
            className={focusedToday.length > 0 || upcomingSoon7d.length > 0 ? 'td-border border-b' : ''}
          >
            <h2
              id="sec-urgent"
              className="td-muted px-3 pb-1 pt-2 text-[10px] font-semibold uppercase tracking-wider"
            >
              {t.popover.urgentSection} ({urgentTodos.length})
            </h2>
            <div className="divide-y divide-[var(--td-border)]">
              {urgentTodos.map((item) => {
                const isOverdue = (item.due_date ?? '') < snap.todayVn;
                const days = item.due_date ? daysUntilDate(item.due_date, snap.todayVn) : 0;
                const cluster = snap.clusters.find((c) => c.id === item.cluster_id);
                return (
                  <div
                    key={item.id}
                    className="group flex items-start gap-2 px-3 py-2 hover:bg-black/[0.025] dark:hover:bg-white/[0.03]"
                  >
                    <div className="mt-0.5 flex shrink-0 flex-col items-center gap-1">
                      <button
                        type="button"
                        onClick={() => void handleComplete(item.id)}
                        aria-label={`${t.todos.markDone}: ${item.title}`}
                        title={t.todos.markDone}
                        className="flex h-3.5 w-3.5 items-center justify-center rounded-sm border border-[#8b94a3] hover:border-emerald-500 hover:bg-emerald-500/10 focus:outline-none focus-visible:ring-1 focus-visible:ring-slate-400"
                      />
                      <button
                        type="button"
                        data-popover-skip="true"
                        onClick={() => void handleSkip(item.id)}
                        aria-label={`${t.todos.skipTask}: ${item.title}`}
                        title={t.todos.skipTaskTooltip}
                        className="td-muted flex h-3.5 w-3.5 items-center justify-center rounded-sm hover:bg-red-500/15 hover:text-red-600 focus:outline-none focus-visible:ring-1 focus-visible:ring-red-400 dark:hover:text-red-400"
                      >
                        <X className="h-3 w-3" aria-hidden="true" />
                      </button>
                    </div>
                    <div className="min-w-0 flex-1">
                      <div title={item.title} className="line-clamp-2 text-[12px] font-medium leading-snug">
                        {item.title}
                      </div>
                      <div className="td-muted mt-0.5 flex items-center gap-2 text-[10px]">
                        {cluster && (
                          <span className="inline-flex min-w-0 items-center gap-1 truncate">
                            <span
                              className="h-1.5 w-1.5 shrink-0 rounded-full"
                              style={{ backgroundColor: cluster.color }}
                            />
                            <span className="truncate">{cluster.name}</span>
                          </span>
                        )}
                      </div>
                    </div>
                    <div className="flex shrink-0 flex-col items-end gap-0.5">
                      {item.due_date && (
                        <span
                          title={`${item.due_date} · ${formatCountdown(days, lang)}`}
                          className={`font-mono text-[10px] tabular-nums ${
                            isOverdue
                              ? 'font-semibold text-red-700 dark:text-red-400'
                              : 'font-semibold text-blue-700 dark:text-blue-300'
                          }`}
                        >
                          {formatShortDue(item.due_date)}
                        </span>
                      )}
                      <button
                        type="button"
                        onClick={() => void handleMoveTomorrow(item.id)}
                        className="td-muted rounded px-1 text-[10px] hover:bg-black/5 hover:text-inherit dark:hover:bg-white/5"
                      >
                        {t.todos.moveTomorrow}
                      </button>
                    </div>
                  </div>
                );
              })}
            </div>
          </section>
        )}

        {/* Focused Today (pinned via focus_date <= todayVn, preserves real due_date) */}
        {snap && focusedToday.length > 0 && (
          <section
            aria-labelledby="sec-focused"
            data-section="focused-today"
            className={upcomingSoon7d.length > 0 ? 'td-border border-b' : ''}
          >
            <h2
              id="sec-focused"
              className="flex items-center gap-1.5 px-3 pb-1 pt-2 text-[10px] font-semibold uppercase tracking-wider text-blue-700 dark:text-blue-400"
            >
              <span className="h-1.5 w-1.5 rounded-full bg-blue-500" />
              {t.popover.focusedSection} ({focusedToday.length})
            </h2>
            <div className="divide-y divide-[var(--td-border)]">
              {focusedToday.map((item) => {
                const cluster = snap.clusters.find((c) => c.id === item.cluster_id);
                const days = item.due_date ? daysUntilDate(item.due_date, snap.todayVn) : null;
                return (
                  <div
                    key={item.id}
                    className="group flex items-start gap-2 border-l-2 border-l-blue-500 px-3 py-2 hover:bg-black/[0.025] dark:hover:bg-white/[0.03]"
                  >
                    <div className="mt-0.5 flex shrink-0 flex-col items-center gap-1">
                      <button
                        type="button"
                        onClick={() => void handleComplete(item.id)}
                        aria-label={`${t.todos.markDone}: ${item.title}`}
                        title={t.todos.markDone}
                        className="flex h-3.5 w-3.5 items-center justify-center rounded-sm border border-[#8b94a3] hover:border-emerald-500 hover:bg-emerald-500/10 focus:outline-none focus-visible:ring-1 focus-visible:ring-slate-400"
                      />
                      <button
                        type="button"
                        data-popover-skip="true"
                        onClick={() => void handleSkip(item.id)}
                        aria-label={`${t.todos.skipTask}: ${item.title}`}
                        title={t.todos.skipTaskTooltip}
                        className="td-muted flex h-3.5 w-3.5 items-center justify-center rounded-sm hover:bg-red-500/15 hover:text-red-600 focus:outline-none focus-visible:ring-1 focus-visible:ring-red-400 dark:hover:text-red-400"
                      >
                        <X className="h-3 w-3" aria-hidden="true" />
                      </button>
                    </div>
                    <div className="min-w-0 flex-1">
                      <div title={item.title} className="line-clamp-2 text-[12px] font-medium leading-snug">
                        {item.title}
                      </div>
                      <div className="td-muted mt-0.5 flex flex-wrap items-center gap-x-2 gap-y-0.5 text-[10px]">
                        {cluster && (
                          <span className="inline-flex min-w-0 items-center gap-1 truncate">
                            <span
                              className="h-1.5 w-1.5 shrink-0 rounded-full"
                              style={{ backgroundColor: cluster.color }}
                            />
                            <span className="truncate">{cluster.name}</span>
                          </span>
                        )}
                        {item.priority === 'high' && (
                          <span className="font-semibold uppercase text-red-700 dark:text-red-400">
                            {t.todos.priorityHigh}
                          </span>
                        )}
                      </div>
                    </div>
                    <div className="flex shrink-0 flex-col items-end gap-1">
                      {item.due_date && days !== null && (
                        <span
                          title={item.due_date}
                          className={`whitespace-nowrap font-mono text-[10px] tabular-nums ${
                            days <= 2
                              ? 'font-semibold text-amber-700 dark:text-amber-300'
                              : 'td-muted'
                          }`}
                        >
                          {formatShortDue(item.due_date)} · {formatCountdown(days, lang)}
                        </span>
                      )}
                      <button
                        type="button"
                        onClick={() => void handleUnpinFocus(item.id)}
                        className="td-muted whitespace-nowrap rounded px-1.5 py-0.5 text-[10px] font-medium hover:bg-black/5 hover:text-inherit dark:hover:bg-white/5"
                      >
                        {t.todos.unpinToday}
                      </button>
                    </div>
                  </div>
                );
              })}
            </div>
          </section>
        )}

        {/* Upcoming Soon (7 days & High priority) with 1-click Focus Today */}
        {snap && upcomingSoon7d.length > 0 && (
          <section aria-labelledby="sec-upcoming" data-section="upcoming-soon">
            <h2
              id="sec-upcoming"
              className={`flex items-center gap-1.5 px-3 pb-1 pt-2 text-[10px] font-semibold uppercase tracking-wider ${
                hasSoonestUrgentWarning
                  ? 'text-amber-700 dark:text-amber-300'
                  : 'td-muted'
              }`}
            >
              <span
                className={`h-1.5 w-1.5 rounded-full ${
                  hasSoonestUrgentWarning ? 'bg-amber-500' : 'bg-blue-500'
                }`}
              />
              {t.popover.upcomingSoonSection} ({upcomingSoon7d.length})
            </h2>
            <div className="divide-y divide-[var(--td-border)]">
              {upcomingSoon7d.map((item) => {
                const cluster = snap.clusters.find((c) => c.id === item.cluster_id);
                const days = item.due_date ? daysUntilDate(item.due_date, snap.todayVn) : null;
                const isImminent = days !== null && days <= 2;
                return (
                  <div
                    key={item.id}
                    className="group flex items-start gap-2 px-3 py-2 hover:bg-black/[0.025] dark:hover:bg-white/[0.03]"
                  >
                    <div className="mt-0.5 flex shrink-0 flex-col items-center gap-1">
                      <button
                        type="button"
                        onClick={() => void handleComplete(item.id)}
                        aria-label={`${t.todos.markDone}: ${item.title}`}
                        title={t.todos.markDone}
                        className="flex h-3.5 w-3.5 items-center justify-center rounded-sm border border-[#8b94a3] hover:border-emerald-500 hover:bg-emerald-500/10 focus:outline-none focus-visible:ring-1 focus-visible:ring-slate-400"
                      />
                      <button
                        type="button"
                        data-popover-skip="true"
                        onClick={() => void handleSkip(item.id)}
                        aria-label={`${t.todos.skipTask}: ${item.title}`}
                        title={t.todos.skipTaskTooltip}
                        className="td-muted flex h-3.5 w-3.5 items-center justify-center rounded-sm hover:bg-red-500/15 hover:text-red-600 focus:outline-none focus-visible:ring-1 focus-visible:ring-red-400 dark:hover:text-red-400"
                      >
                        <X className="h-3 w-3" aria-hidden="true" />
                      </button>
                    </div>
                    <div className="min-w-0 flex-1">
                      <div title={item.title} className="line-clamp-2 text-[12px] font-medium leading-snug">
                        {item.title}
                      </div>
                      <div className="td-muted mt-0.5 flex flex-wrap items-center gap-x-2 gap-y-0.5 text-[10px]">
                        {cluster && (
                          <span className="inline-flex min-w-0 items-center gap-1 truncate">
                            <span
                              className="h-1.5 w-1.5 shrink-0 rounded-full"
                              style={{ backgroundColor: cluster.color }}
                            />
                            <span className="truncate">{cluster.name}</span>
                          </span>
                        )}
                        {item.priority === 'high' && (
                          <span className="inline-flex items-center gap-1 font-semibold uppercase text-red-700 dark:text-red-400">
                            <span className="h-1.5 w-1.5 rounded-full bg-red-500" />
                            {t.todos.priorityHigh}
                          </span>
                        )}
                      </div>
                    </div>
                    <div className="flex shrink-0 flex-col items-end gap-1">
                      {item.due_date && days !== null && (
                        <span
                          title={item.due_date}
                          className={`whitespace-nowrap font-mono text-[10px] tabular-nums ${
                            isImminent
                              ? 'font-semibold text-amber-700 dark:text-amber-300'
                              : 'td-muted'
                          }`}
                        >
                          {formatCountdown(days, lang)} · {formatShortDue(item.due_date)}
                        </span>
                      )}
                      <button
                        type="button"
                        onClick={() => void handleFocusToday(item.id)}
                        className="td-border whitespace-nowrap rounded border px-1.5 py-0.5 text-[10px] font-medium hover:bg-black/5 dark:hover:bg-white/5"
                      >
                        {t.todos.focusToday}
                      </button>
                    </div>
                  </div>
                );
              })}
            </div>
          </section>
        )}

        {/* Neutral notice when open tasks exist further out (>7d, normal/low priority) */}
        {snap && !allEmpty && noVisibleSections && (
          <div className="flex flex-col items-center justify-center px-6 py-8 text-center">
            <p className="td-muted text-xs">
              {totalOpen} {t.popover.laterOpenSummary}
            </p>
            <button
              type="button"
              onClick={() => void showMain()}
              className="td-cta mt-3 rounded px-3 py-1.5 text-xs font-medium"
            >
              {t.popover.emptyCta}
            </button>
          </div>
        )}

        {/* Green empty state strictly ONLY when missed=0, reminders=0, total_open=0 */}
        {snap && allEmpty && (
          <div className="flex flex-col items-center justify-center px-6 py-10 text-center">
            <CheckCircle2 className="h-6 w-6 text-emerald-500" aria-hidden="true" />
            <p className="td-muted mt-2 text-xs">{t.popover.emptyAllDone}</p>
            <button
              type="button"
              onClick={() => void showMain()}
              className="td-cta mt-3 rounded px-3 py-1.5 text-xs font-medium"
            >
              {t.popover.emptyCta}
            </button>
          </div>
        )}
      </div>

      {/* Quick Add footer */}
      <form
        onSubmit={(e) => void handleQuickAdd(e)}
        className="td-border flex items-center gap-1.5 border-t px-2.5 py-2"
      >
        <input
          type="text"
          value={quickTitle}
          onChange={(e) => setQuickTitle(e.target.value)}
          onFocus={() => setInputFocused(true)}
          onBlur={() => setInputFocused(false)}
          placeholder={t.popover.quickAddPlaceholder}
          aria-label={t.popover.quickAddPlaceholder}
          className="td-border min-w-0 flex-1 rounded border bg-transparent px-2 py-1 text-xs placeholder:text-[#8b94a3] focus:border-[var(--td-focus)] focus:outline-none"
        />
        <button
          type="submit"
          disabled={!quickTitle.trim()}
          className="td-cta inline-flex shrink-0 items-center gap-1 rounded px-2.5 py-1 text-xs font-medium disabled:opacity-40"
        >
          <Plus className="h-3.5 w-3.5" aria-hidden="true" />
          {t.popover.quickAddBtn}
        </button>
      </form>

      {undo && (
        <UndoToast
          label={lang === 'vi' ? undo.label_vi : undo.label_en}
          undoText={t.common.undo}
          closeLabel={t.common.close}
          onUndo={() =>
            void undoLast(undo.id).then(() => {
              setUndo(null);
              refresh();
            })
          }
          onClose={() => setUndo(null)}
        />
      )}

      <ConfirmG2Dialog
        open={batchOpen}
        title={t.common.batchCatchUpTitle}
        consequence={t.common.batchCatchUpDesc}
        confirmLabel={`${t.common.batchCatchUpBtn} (${selectedCount})`}
        cancelLabel={t.common.cancel}
        destructive={false}
        onConfirm={() => void handleConfirmBatch()}
        onCancel={() => setBatchOpen(false)}
      >
        <div className="td-border max-h-40 space-y-1.5 overflow-y-auto rounded border p-2">
          {missed.map((r) => (
            <label key={r.id} className="flex cursor-pointer items-center gap-2 text-xs">
              <input
                type="checkbox"
                checked={!!selectedMissed[r.id]}
                onChange={(e) =>
                  setSelectedMissed((prev) => ({ ...prev, [r.id]: e.target.checked }))
                }
              />
              <span className="truncate font-medium">{r.job_name}</span>
            </label>
          ))}
        </div>
      </ConfirmG2Dialog>
    </div>
  );
}
