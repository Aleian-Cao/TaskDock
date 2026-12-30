import {
  Bell,
  CalendarClock,
  Check,
  CheckCircle2,
  Clock,
  Copy,
  FolderOpen,
  Maximize2,
  Play,
  Plus,
  X,
} from 'lucide-react';
import { useEffect, useState } from 'react';
import { getDict } from '../i18n';
import { addDaysToIsoDate, formatShortTimestamp } from '../lib/format';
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
  saveTodo,
  setPopoverDismissLock,
  setTodoStatus,
  showMain,
  snoozeJob,
  undoLast,
} from '../lib/host';
import type { Snapshot, UndoEntry } from '../types/api';
import { ConfirmG2Dialog } from './ui/ConfirmG2Dialog';
import { ErrorCard3Part } from './ui/ErrorCard3Part';
import { UndoToast } from './ui/UndoToast';

// UX: Popover answers "What needs attention today?" ordered: Missed -> Reminders -> Overdue -> Today.
export function PopoverApp() {
  const [snap, setSnap] = useState<Snapshot | null>(null);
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
        const isDark =
          s.config.theme === 'dark' ||
          (s.config.theme === 'system' &&
            window.matchMedia('(prefers-color-scheme: dark)').matches);
        document.documentElement.classList.toggle('dark', isDark);
      })
      .catch((e: unknown) => setError(String(e)));
  };

  useEffect(() => {
    refresh();
    const un = onChanged(refresh);
    return () => un();
  }, []);

  // Anti-accidental-dismiss: lock blur dismissal while G2 dialog is open or user is typing.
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
        void undoLast(undo.id).then(() => setUndo(null));
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [batchOpen, undo]);

  const lang = snap?.config.lang ?? 'vi';
  const t = getDict(lang);

  const missed = snap?.missedRuns ?? [];
  const reminders = (snap?.runs ?? []).filter((r) => r.status === 'reminder_ready');
  const todayVn = snap?.todayVn ?? '9999-12-31';
  const urgentTodos = (snap?.todos ?? [])
    .filter((item) => !item.deleted_at_utc && item.status === 'open' && item.due_date && item.due_date <= todayVn)
    .sort((a, b) => (a.due_date ?? '').localeCompare(b.due_date ?? ''));

  const handleQuickAdd = async (e: React.FormEvent) => {
    e.preventDefault();
    const title = quickTitle.trim();
    if (!title || !snap) return;
    const defaultCluster = snap.clusters[0]?.id ?? 'default';
    await saveTodo({
      clusterId: defaultCluster,
      title,
      dueDate: snap.todayVn,
      priority: 'normal',
    });
    setQuickTitle('');
    refresh();
  };

  const handleComplete = async (todoId: string) => {
    const entry = await setTodoStatus(todoId, 'done');
    setUndo(entry);
    refresh();
  };

  const handleMoveTomorrow = async (todoId: string) => {
    if (!snap) return;
    const nextDay = addDaysToIsoDate(snap.todayVn, 1);
    const entry = await deferTodo(todoId, nextDay);
    setUndo(entry);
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
    if (ids.length > 0) {
      await catchUpRuns(ids);
    }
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

  const allEmpty = missed.length === 0 && reminders.length === 0 && urgentTodos.length === 0;
  const selectedCount = Object.values(selectedMissed).filter(Boolean).length;

  return (
    <div className="flex h-full w-full flex-col overflow-hidden rounded-lg border border-slate-300 bg-white text-slate-900 shadow-xl dark:border-slate-700 dark:bg-slate-900 dark:text-slate-100">
      {/* Header */}
      <div className="flex items-center justify-between border-b border-slate-200 px-3.5 py-2.5 dark:border-slate-800">
        <div className="min-w-0">
          <h1 className="truncate text-sm font-semibold">{t.popover.title}</h1>
          <p className="font-mono text-[11px] text-slate-500 dark:text-slate-400">
            {snap ? `${snap.nowVn} · ${snap.nowLocal}` : t.common.loading}
          </p>
        </div>
        <div className="flex shrink-0 items-center gap-1">
          <button
            type="button"
            onClick={() => void showMain()}
            aria-label={t.popover.expandMain}
            title={t.popover.expandMain}
            className="rounded-md p-1.5 text-slate-500 hover:bg-slate-100 hover:text-slate-900 focus:outline-none focus:ring-2 focus:ring-sky-500 dark:text-slate-400 dark:hover:bg-slate-800 dark:hover:text-slate-100"
          >
            <Maximize2 className="h-4 w-4" aria-hidden="true" />
          </button>
          <button
            type="button"
            onClick={() => void hidePopover()}
            aria-label={t.popover.hidePopover}
            title={t.popover.hidePopover}
            className="rounded-md p-1.5 text-slate-500 hover:bg-slate-100 hover:text-slate-900 focus:outline-none focus:ring-2 focus:ring-sky-500 dark:text-slate-400 dark:hover:bg-slate-800 dark:hover:text-slate-100"
          >
            <X className="h-4 w-4" aria-hidden="true" />
          </button>
        </div>
      </div>

      {/* State-separated counters */}
      {snap && (
        <div className="grid grid-cols-4 gap-1 border-b border-slate-200 bg-slate-50 px-3 py-2 text-center dark:border-slate-800 dark:bg-slate-950/50">
          <div>
            <div className="font-mono text-xs font-bold tabular-nums text-amber-600 dark:text-amber-400">
              {snap.counts.missed_jobs}
            </div>
            <div className="text-[10px] text-slate-500 dark:text-slate-400">{t.counts.missed}</div>
          </div>
          <div>
            <div className="font-mono text-xs font-bold tabular-nums text-red-600 dark:text-red-400">
              {snap.counts.overdue}
            </div>
            <div className="text-[10px] text-slate-500 dark:text-slate-400">{t.counts.overdue}</div>
          </div>
          <div>
            <div className="font-mono text-xs font-bold tabular-nums text-sky-600 dark:text-sky-400">
              {snap.counts.due_today}
            </div>
            <div className="text-[10px] text-slate-500 dark:text-slate-400">{t.counts.today}</div>
          </div>
          <div>
            <div className="font-mono text-xs font-bold tabular-nums text-emerald-600 dark:text-emerald-400">
              {snap.counts.done_today}
            </div>
            <div className="text-[10px] text-slate-500 dark:text-slate-400">{t.counts.doneToday}</div>
          </div>
        </div>
      )}

      {/* Body */}
      <div className="min-h-0 flex-1 space-y-3 overflow-y-auto p-3">
        {!snap && !error && (
          <div className="space-y-2" aria-busy="true">
            {[1, 2, 3].map((i) => (
              <div
                key={i}
                className="h-12 animate-pulse rounded-md bg-slate-200 dark:bg-slate-800"
              />
            ))}
          </div>
        )}

        {error && (
          <ErrorCard3Part
            title={t.common.errorTitle}
            cause={error}
            actionLabel={t.common.retry}
            onAction={refresh}
          />
        )}

        {snap && missed.length > 0 && (
          <section aria-labelledby="sec-missed" className="space-y-1.5">
            <div className="flex items-center justify-between">
              <h2
                id="sec-missed"
                className="flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-wider text-amber-700 dark:text-amber-400"
              >
                <CalendarClock className="h-3.5 w-3.5" aria-hidden="true" />
                {t.popover.missedSection} ({missed.length})
              </h2>
              {missed.length >= 2 && (
                <button
                  type="button"
                  onClick={handleOpenBatch}
                  className="text-[11px] font-semibold text-sky-600 hover:underline dark:text-sky-400"
                >
                  {t.popover.catchUpBatch}
                </button>
              )}
            </div>
            {missed.map((r) => (
              <div
                key={r.id}
                className="rounded-md border border-amber-300 bg-amber-50 p-2.5 text-xs dark:border-amber-800/70 dark:bg-amber-950/40"
              >
                <div className="font-semibold text-amber-950 dark:text-amber-100">{r.job_name}</div>
                <div className="mt-0.5 text-[11px] text-amber-800 dark:text-amber-200/90">
                  {lang === 'vi' ? r.summary_vi : r.summary_en}
                </div>
                <div className="mt-2 flex items-center gap-1.5">
                  <button
                    type="button"
                    onClick={() => void catchUpRuns([r.id]).then(refresh)}
                    className="inline-flex items-center gap-1 rounded-md bg-amber-600 px-2 py-1 text-[11px] font-semibold text-white hover:bg-amber-700"
                  >
                    <Play className="h-3 w-3" aria-hidden="true" />
                    {t.popover.catchUpOne}
                  </button>
                  <button
                    type="button"
                    onClick={() => void dismissMissed(r.id).then(refresh)}
                    className="rounded-md border border-amber-300 bg-white px-2 py-1 text-[11px] font-medium text-amber-900 hover:bg-amber-100 dark:border-amber-700 dark:bg-slate-900 dark:text-amber-200"
                  >
                    {t.popover.skipOnce}
                  </button>
                </div>
              </div>
            ))}
          </section>
        )}

        {snap && reminders.length > 0 && (
          <section aria-labelledby="sec-rem" className="space-y-1.5">
            <h2
              id="sec-rem"
              className="flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-wider text-sky-700 dark:text-sky-400"
            >
              <Bell className="h-3.5 w-3.5" aria-hidden="true" />
              {t.popover.reminderSection} ({reminders.length})
            </h2>
            {reminders.map((r) => {
              const job = snap.jobs.find((j) => j.id === r.job_id);
              return (
                <div
                  key={r.id}
                  className="rounded-md border border-sky-200 bg-sky-50 p-2.5 text-xs dark:border-sky-800/70 dark:bg-sky-950/40"
                >
                  <div className="flex items-start justify-between gap-2">
                    <span className="font-semibold text-sky-950 dark:text-sky-100">{r.job_name}</span>
                    <span className="shrink-0 font-mono text-[10px] text-sky-700 dark:text-sky-300">
                      {formatShortTimestamp(r.started_at_utc, lang)}
                    </span>
                  </div>
                  <div className="mt-2 flex flex-wrap gap-1.5">
                    {job?.action.copy_prompt && (
                      <button
                        type="button"
                        onClick={() => void handleCopyPrompt(job.id, job.action.copy_prompt!)}
                        className="inline-flex items-center gap-1 rounded-md bg-sky-600 px-2 py-1 text-[11px] font-semibold text-white hover:bg-sky-700"
                      >
                        {copiedId === job.id ? <Check className="h-3 w-3" /> : <Copy className="h-3 w-3" />}
                        {copiedId === job.id ? t.popover.copied : t.popover.copyPrompt}
                      </button>
                    )}
                    {job?.action.open_path && (
                      <button
                        type="button"
                        onClick={() => void openLocalPath(job.action.open_path!)}
                        className="inline-flex items-center gap-1 rounded-md border border-sky-300 bg-white px-2 py-1 text-[11px] font-medium text-sky-900 hover:bg-sky-100 dark:border-sky-700 dark:bg-slate-900 dark:text-sky-200"
                      >
                        <FolderOpen className="h-3 w-3" />
                        {t.popover.openFolder}
                      </button>
                    )}
                    <button
                      type="button"
                      onClick={() => void snoozeJob(r.job_id, '15m').then(() => ackReminder(r.id)).then(refresh)}
                      className="inline-flex items-center gap-1 rounded-md border border-slate-300 bg-white px-2 py-1 text-[11px] text-slate-700 hover:bg-slate-100 dark:border-slate-700 dark:bg-slate-900 dark:text-slate-200"
                    >
                      <Clock className="h-3 w-3" />
                      {t.popover.snooze15m}
                    </button>
                    <button
                      type="button"
                      onClick={() =>
                        void snoozeJob(r.job_id, 'tomorrow_morning')
                          .then(() => ackReminder(r.id))
                          .then(refresh)
                      }
                      className="rounded-md border border-slate-300 bg-white px-2 py-1 text-[11px] text-slate-700 hover:bg-slate-100 dark:border-slate-700 dark:bg-slate-900 dark:text-slate-200"
                    >
                      {t.popover.snoozeTomorrow}
                    </button>
                    <button
                      type="button"
                      onClick={() => void ackReminder(r.id).then(refresh)}
                      className="rounded-md px-2 py-1 text-[11px] font-medium text-slate-600 hover:bg-slate-200 dark:text-slate-300 dark:hover:bg-slate-800"
                    >
                      {t.popover.ackReminder}
                    </button>
                  </div>
                </div>
              );
            })}
          </section>
        )}

        {snap && urgentTodos.length > 0 && (
          <section aria-labelledby="sec-urgent" className="space-y-1.5">
            <h2
              id="sec-urgent"
              className="text-[11px] font-semibold uppercase tracking-wider text-slate-500 dark:text-slate-400"
            >
              {t.popover.urgentSection} ({urgentTodos.length})
            </h2>
            {urgentTodos.map((item) => {
              const isOverdue = (item.due_date ?? '') < snap.todayVn;
              const cluster = snap.clusters.find((c) => c.id === item.cluster_id);
              return (
                <div
                  key={item.id}
                  className="flex items-start gap-2 rounded-md border border-slate-200 bg-white p-2 text-xs hover:border-slate-300 dark:border-slate-800 dark:bg-slate-800/50 dark:hover:border-slate-700"
                >
                  <button
                    type="button"
                    onClick={() => void handleComplete(item.id)}
                    aria-label={`${t.todos.markDone}: ${item.title}`}
                    className="mt-0.5 flex h-4 w-4 shrink-0 items-center justify-center rounded border border-slate-400 hover:border-emerald-500 hover:bg-emerald-50 focus:outline-none focus:ring-2 focus:ring-sky-500 dark:border-slate-500 dark:hover:bg-emerald-950"
                  />
                  <div className="min-w-0 flex-1">
                    <div className="font-medium leading-snug text-slate-900 dark:text-slate-100">
                      {item.title}
                    </div>
                    <div className="mt-0.5 flex flex-wrap items-center gap-1.5 text-[10px]">
                      {cluster && (
                        <span className="inline-flex items-center gap-1 text-slate-500 dark:text-slate-400">
                          <span
                            className="h-1.5 w-1.5 rounded-full"
                            style={{ backgroundColor: cluster.color }}
                          />
                          {cluster.name}
                        </span>
                      )}
                      {item.due_date && (
                        <span
                          className={`font-mono ${isOverdue
                              ? 'font-semibold text-red-600 dark:text-red-400'
                              : 'text-sky-700 dark:text-sky-400'
                            }`}
                        >
                          {item.due_date}
                        </span>
                      )}
                    </div>
                  </div>
                  <button
                    type="button"
                    onClick={() => void handleMoveTomorrow(item.id)}
                    className="shrink-0 rounded px-1.5 py-0.5 text-[10px] text-slate-500 hover:bg-slate-100 hover:text-slate-800 dark:text-slate-400 dark:hover:bg-slate-700 dark:hover:text-slate-100"
                  >
                    {t.todos.moveTomorrow}
                  </button>
                </div>
              );
            })}
          </section>
        )}

        {snap && allEmpty && (
          <div className="flex flex-col items-center justify-center rounded-md border border-dashed border-slate-300 px-4 py-8 text-center dark:border-slate-700">
            <CheckCircle2 className="h-7 w-7 text-emerald-500" aria-hidden="true" />
            <p className="mt-2 text-xs text-slate-600 dark:text-slate-300">{t.popover.emptyAllDone}</p>
            <button
              type="button"
              onClick={() => void showMain()}
              className="mt-3 rounded-md bg-sky-600 px-3 py-1.5 text-xs font-semibold text-white hover:bg-sky-700"
            >
              {t.popover.emptyCta}
            </button>
          </div>
        )}
      </div>

      {/* Quick Add */}
      <form
        onSubmit={(e) => void handleQuickAdd(e)}
        className="flex items-center gap-1.5 border-t border-slate-200 bg-slate-50 p-2.5 dark:border-slate-800 dark:bg-slate-950/60"
      >
        <input
          type="text"
          value={quickTitle}
          onChange={(e) => setQuickTitle(e.target.value)}
          onFocus={() => setInputFocused(true)}
          onBlur={() => setInputFocused(false)}
          placeholder={t.popover.quickAddPlaceholder}
          aria-label={t.popover.quickAddPlaceholder}
          className="min-w-0 flex-1 rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs text-slate-900 placeholder:text-slate-400 focus:border-sky-500 focus:outline-none focus:ring-2 focus:ring-sky-500/40 dark:border-slate-700 dark:bg-slate-900 dark:text-slate-100"
        />
        <button
          type="submit"
          disabled={!quickTitle.trim()}
          className="inline-flex shrink-0 items-center gap-1 rounded-md bg-sky-600 px-2.5 py-1.5 text-xs font-semibold text-white hover:bg-sky-700 disabled:opacity-40"
        >
          <Plus className="h-3.5 w-3.5" aria-hidden="true" />
          {t.popover.quickAddBtn}
        </button>
      </form>

      {undo && (
        <UndoToast
          label={lang === 'vi' ? undo.label_vi : undo.label_en}
          undoText={t.common.undo}
          onUndo={() => void undoLast(undo.id).then(() => { setUndo(null); refresh(); })}
          onClose={() => setUndo(null)}
        />
      )}

      {/* UX: G2 Plan-and-Execute batch catch-up selector */}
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
        <div className="max-h-40 space-y-1.5 overflow-y-auto rounded-md border border-slate-200 p-2 dark:border-slate-700">
          {missed.map((r) => (
            <label key={r.id} className="flex cursor-pointer items-center gap-2 text-xs">
              <input
                type="checkbox"
                checked={!!selectedMissed[r.id]}
                onChange={(e) =>
                  setSelectedMissed((prev) => ({ ...prev, [r.id]: e.target.checked }))
                }
                className="rounded border-slate-400"
              />
              <span className="truncate font-medium">{r.job_name}</span>
            </label>
          ))}
        </div>
      </ConfirmG2Dialog>
    </div>
  );
}

