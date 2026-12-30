import {
  Check,
  Copy,
  FolderOpen,
  Monitor,
  Play,
  Plus,
  ShieldAlert,
  Square,
  Trash2,
} from 'lucide-react';
import { useState } from 'react';
import type { TranslationDict } from '../../i18n/vi';
import { formatScheduleLabel } from '../../lib/format';
import {
  copyToClipboard,
  deleteJob,
  openLocalPath,
  runJobNow,
  saveJob,
  stopRun,
  toggleJob,
} from '../../lib/host';
import type { JobDef, JobKind, JobSchedule, RiskTier, Snapshot, UndoEntry } from '../../types/api';
import { ConfirmG2Dialog } from '../ui/ConfirmG2Dialog';
import { LogViewer } from '../ui/LogViewer';

interface JobsTabProps {
  snap: Snapshot;
  t: TranslationDict;
  liveLogs: Record<string, string[]>;
  onRefresh: () => void;
  onUndoCreated: (entry: UndoEntry) => void;
}

export function JobsTab({ snap, t, liveLogs, onRefresh, onUndoCreated }: JobsTabProps) {
  const lang = snap.config.lang;
  const [editing, setEditing] = useState<JobDef | null>(null);
  const [showForm, setShowForm] = useState(false);
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const [pendingDelete, setPendingDelete] = useState<JobDef | null>(null);
  const [formError, setFormError] = useState<string | null>(null);

  const [name, setName] = useState('');
  const [desc, setDesc] = useState('');
  const [kind, setKind] = useState<JobKind>('zero_llm_script');
  const [riskTier, setRiskTier] = useState<RiskTier>('G1');
  const [autoRun, setAutoRun] = useState(true);
  const [createTodo, setCreateTodo] = useState(false);
  const [schedType, setSchedType] = useState<'daily' | 'weekly' | 'monthly'>('weekly');
  const [hour, setHour] = useState(8);
  const [minute, setMinute] = useState(30);
  const [weekday, setWeekday] = useState(1);
  const [dayOfMonth, setDayOfMonth] = useState(1);
  const [allowedHosts, setAllowedHosts] = useState('all');
  const [command, setCommand] = useState('${PYTHON_EXE}');
  const [argsText, setArgsText] = useState('');
  const [workingDir, setWorkingDir] = useState('');
  const [copyPrompt, setCopyPrompt] = useState('');
  const [openPath, setOpenPath] = useState('');

  const openCreate = () => {
    setEditing(null);
    setName('');
    setDesc('');
    setKind('zero_llm_script');
    setRiskTier('G1');
    setAutoRun(true);
    setCreateTodo(false);
    setSchedType('weekly');
    setHour(8);
    setMinute(30);
    setWeekday(1);
    setDayOfMonth(1);
    setAllowedHosts(snap.config.machine_role || 'all');
    setCommand('${PYTHON_EXE}');
    setArgsText('');
    setWorkingDir('');
    setCopyPrompt('');
    setOpenPath('');
    setFormError(null);
    setShowForm(true);
  };

  const openEdit = (j: JobDef) => {
    setEditing(j);
    setName(j.name);
    setDesc(j.description);
    setKind(j.kind);
    setRiskTier(j.risk_tier);
    setAutoRun(j.auto_run);
    setCreateTodo(j.create_todo_on_trigger);
    setSchedType(j.schedule.type);
    setHour(j.schedule.hour);
    setMinute(j.schedule.minute);
    if (j.schedule.type === 'weekly') setWeekday(j.schedule.weekdays[0] ?? 1);
    if (j.schedule.type === 'monthly') setDayOfMonth(j.schedule.day_of_month);
    setAllowedHosts(j.allowed_hosts.join(','));
    setCommand(j.action.command ?? '');
    setArgsText(j.action.args.join('\n'));
    setWorkingDir(j.action.working_dir ?? '');
    setCopyPrompt(j.action.copy_prompt ?? '');
    setOpenPath(j.action.open_path ?? '');
    setFormError(null);
    setShowForm(true);
  };

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    setFormError(null);
    const effectiveAuto = riskTier === 'G2' ? false : autoRun;
    const schedule: JobSchedule =
      schedType === 'daily'
        ? { type: 'daily', hour, minute }
        : schedType === 'monthly'
          ? { type: 'monthly', day_of_month: dayOfMonth, hour, minute }
          : { type: 'weekly', weekdays: [weekday], hour, minute };

    const job: JobDef = {
      id: editing?.id ?? '',
      slug: editing?.slug ?? '',
      name: name.trim(),
      description: desc.trim(),
      cluster_id: editing?.cluster_id ?? snap.clusters[0]?.id ?? null,
      enabled: editing?.enabled ?? true,
      timezone: 'Asia/Ho_Chi_Minh',
      schedule,
      kind,
      risk_tier: riskTier,
      auto_run: effectiveAuto,
      allowed_hosts: allowedHosts
        .split(',')
        .map((s) => s.trim())
        .filter(Boolean),
      create_todo_on_trigger: createTodo,
      todo_title_template: editing?.todo_title_template ?? name.trim(),
      action: {
        command: kind === 'reminder_only' ? null : command.trim() || null,
        args:
          kind === 'reminder_only'
            ? []
            : argsText
              .split('\n')
              .map((s) => s.trim())
              .filter(Boolean),
        working_dir: kind === 'reminder_only' ? null : workingDir.trim() || null,
        timeout_secs: editing?.action.timeout_secs ?? 300,
        copy_prompt: copyPrompt.trim() || null,
        open_path: openPath.trim() || null,
      },
      last_triggered_slot: editing?.last_triggered_slot ?? null,
      last_run_at_utc: editing?.last_run_at_utc ?? null,
      last_run_status: editing?.last_run_status ?? null,
      snoozed_until_utc: editing?.snoozed_until_utc ?? null,
      updated_at_utc: '',
      updated_by_host: snap.config.machine_name,
      deleted_at_utc: null,
    };

    try {
      await saveJob(job);
      setShowForm(false);
      onRefresh();
    } catch (err: unknown) {
      setFormError(String(err));
    }
  };

  const sortedJobs = [...snap.jobs].sort((a, b) => {
    const na = snap.jobNext.find((n) => n.job_id === a.id)?.next_run_utc ?? '9999';
    const nb = snap.jobNext.find((n) => n.job_id === b.id)?.next_run_utc ?? '9999';
    return na.localeCompare(nb);
  });

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h2 className="text-sm font-semibold">{t.jobs.heading}</h2>
          <p className="text-xs text-slate-500 dark:text-slate-400">{t.jobs.timezoneNote}</p>
        </div>
        <button
          type="button"
          onClick={openCreate}
          className="inline-flex items-center gap-1 rounded-md bg-sky-600 px-3 py-1.5 text-xs font-semibold text-white hover:bg-sky-700"
        >
          <Plus className="h-3.5 w-3.5" aria-hidden="true" />
          {t.jobs.newJob}
        </button>
      </div>

      {/* Zero-LLM cost guardrail */}
      <div className="flex items-start gap-2 rounded-md border border-sky-200 bg-sky-50 px-3 py-2 text-xs text-sky-900 dark:border-sky-900/60 dark:bg-sky-950/40 dark:text-sky-200">
        <ShieldAlert className="mt-0.5 h-4 w-4 shrink-0 text-sky-600 dark:text-sky-400" aria-hidden="true" />
        <span>{t.jobs.zeroLlmGuard}</span>
      </div>

      {showForm && (
        <form
          onSubmit={(e) => void handleSave(e)}
          className="space-y-3 rounded-lg border border-slate-300 bg-white p-4 text-xs dark:border-slate-700 dark:bg-slate-900"
        >
          <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
            <div>
              <label className="mb-1 block font-semibold">{t.jobs.jobName}</label>
              <input
                required
                value={name}
                onChange={(e) => setName(e.target.value)}
                className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 dark:border-slate-600 dark:bg-slate-800"
              />
            </div>
            <div>
              <label className="mb-1 block font-semibold">{t.jobs.hostsAllowed}</label>
              <input
                value={allowedHosts}
                onChange={(e) => setAllowedHosts(e.target.value)}
                placeholder="all / work-pc / personal-pc"
                className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 font-mono dark:border-slate-600 dark:bg-slate-800"
              />
            </div>
          </div>
          <div>
            <label className="mb-1 block font-semibold">{t.jobs.jobDesc}</label>
            <input
              value={desc}
              onChange={(e) => setDesc(e.target.value)}
              className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 dark:border-slate-600 dark:bg-slate-800"
            />
          </div>

          <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-4">
            <div>
              <label className="mb-1 block font-semibold">{t.jobs.jobType}</label>
              <select
                value={kind}
                onChange={(e) => {
                  const k = e.target.value as JobKind;
                  setKind(k);
                  if (k === 'reminder_only') {
                    setRiskTier('G2');
                    setAutoRun(false);
                  }
                }}
                className="w-full rounded-md border border-slate-300 bg-white px-2 py-1.5 dark:border-slate-600 dark:bg-slate-800"
              >
                <option value="zero_llm_script">{t.jobs.kindScript}</option>
                <option value="reminder_only">{t.jobs.kindReminder}</option>
                <option value="composite">{t.jobs.kindComposite}</option>
              </select>
            </div>
            <div>
              <label className="mb-1 block font-semibold">{t.jobs.scheduleType}</label>
              <select
                value={schedType}
                onChange={(e) => setSchedType(e.target.value as 'daily' | 'weekly' | 'monthly')}
                className="w-full rounded-md border border-slate-300 bg-white px-2 py-1.5 dark:border-slate-600 dark:bg-slate-800"
              >
                <option value="daily">{t.jobs.daily}</option>
                <option value="weekly">{t.jobs.weekly}</option>
                <option value="monthly">{t.jobs.monthly}</option>
              </select>
            </div>
            {schedType === 'weekly' && (
              <div>
                <label className="mb-1 block font-semibold">{t.jobs.weekdays}</label>
                <select
                  value={weekday}
                  onChange={(e) => setWeekday(Number(e.target.value))}
                  className="w-full rounded-md border border-slate-300 bg-white px-2 py-1.5 dark:border-slate-600 dark:bg-slate-800"
                >
                  <option value={1}>Mon / T2</option>
                  <option value={2}>Tue / T3</option>
                  <option value={3}>Wed / T4</option>
                  <option value={4}>Thu / T5</option>
                  <option value={5}>Fri / T6</option>
                  <option value={6}>Sat / T7</option>
                  <option value={7}>Sun / CN</option>
                </select>
              </div>
            )}
            {schedType === 'monthly' && (
              <div>
                <label className="mb-1 block font-semibold">{t.jobs.dayOfMonth}</label>
                <input
                  type="number"
                  min={1}
                  max={31}
                  value={dayOfMonth}
                  onChange={(e) => setDayOfMonth(Number(e.target.value))}
                  className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 font-mono dark:border-slate-600 dark:bg-slate-800"
                />
              </div>
            )}
            <div>
              <label className="mb-1 block font-semibold">{t.jobs.timeVn}</label>
              <div className="flex gap-1">
                <input
                  type="number"
                  min={0}
                  max={23}
                  value={hour}
                  onChange={(e) => setHour(Number(e.target.value))}
                  className="w-1/2 rounded-md border border-slate-300 bg-white px-2 py-1.5 font-mono dark:border-slate-600 dark:bg-slate-800"
                />
                <input
                  type="number"
                  min={0}
                  max={59}
                  value={minute}
                  onChange={(e) => setMinute(Number(e.target.value))}
                  className="w-1/2 rounded-md border border-slate-300 bg-white px-2 py-1.5 font-mono dark:border-slate-600 dark:bg-slate-800"
                />
              </div>
            </div>
          </div>

          {kind !== 'reminder_only' && (
            <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
              <div>
                <label className="mb-1 block font-semibold">{t.jobs.command}</label>
                <input
                  value={command}
                  onChange={(e) => setCommand(e.target.value)}
                  className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 font-mono dark:border-slate-600 dark:bg-slate-800"
                />
              </div>
              <div>
                <label className="mb-1 block font-semibold">{t.jobs.workDir}</label>
                <input
                  value={workingDir}
                  onChange={(e) => setWorkingDir(e.target.value)}
                  className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 font-mono dark:border-slate-600 dark:bg-slate-800"
                />
              </div>
              <div className="sm:col-span-2">
                <label className="mb-1 block font-semibold">{t.jobs.args}</label>
                <textarea
                  rows={2}
                  value={argsText}
                  onChange={(e) => setArgsText(e.target.value)}
                  className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 font-mono dark:border-slate-600 dark:bg-slate-800"
                />
              </div>
            </div>
          )}

          <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
            <div>
              <label className="mb-1 block font-semibold">{t.jobs.promptTemplate}</label>
              <textarea
                rows={2}
                value={copyPrompt}
                onChange={(e) => setCopyPrompt(e.target.value)}
                className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 dark:border-slate-600 dark:bg-slate-800"
              />
            </div>
            <div>
              <label className="mb-1 block font-semibold">{t.jobs.openFolderPath}</label>
              <input
                value={openPath}
                onChange={(e) => setOpenPath(e.target.value)}
                className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 font-mono dark:border-slate-600 dark:bg-slate-800"
              />
              <div className="mt-2 space-y-1">
                {kind !== 'reminder_only' && (
                  <label className="flex items-center gap-2">
                    <input
                      type="checkbox"
                      checked={riskTier === 'G1' && autoRun}
                      onChange={(e) => {
                        setRiskTier(e.target.checked ? 'G1' : 'G2');
                        setAutoRun(e.target.checked);
                      }}
                    />
                    <span>{t.jobs.autoRunLabel}</span>
                  </label>
                )}
                <label className="flex items-center gap-2">
                  <input
                    type="checkbox"
                    checked={createTodo}
                    onChange={(e) => setCreateTodo(e.target.checked)}
                  />
                  <span>{t.jobs.createTodoLabel}</span>
                </label>
              </div>
            </div>
          </div>

          {formError && <p className="text-red-600 dark:text-red-400">{formError}</p>}

          <div className="flex justify-end gap-2">
            <button
              type="button"
              onClick={() => setShowForm(false)}
              className="rounded-md border border-slate-300 px-3 py-1.5 font-medium dark:border-slate-600"
            >
              {t.common.cancel}
            </button>
            <button
              type="submit"
              className="rounded-md bg-sky-600 px-3 py-1.5 font-semibold text-white hover:bg-sky-700"
            >
              {t.jobs.saveJob}
            </button>
          </div>
        </form>
      )}

      {sortedJobs.length === 0 ? (
        <div className="rounded-lg border border-dashed border-slate-300 p-8 text-center dark:border-slate-700">
          <p className="text-sm font-semibold">{t.jobs.noJobsTitle}</p>
          <p className="mt-1 text-xs text-slate-500 dark:text-slate-400">{t.jobs.noJobsDesc}</p>
        </div>
      ) : (
        <div className="space-y-2.5">
          {sortedJobs.map((j) => {
            const info = snap.jobNext.find((n) => n.job_id === j.id);
            const activeRun = snap.runs.find(
              (r) => r.job_id === j.id && r.status === 'running' && snap.activeRunIds.includes(r.id)
            );
            const liveLines = activeRun ? liveLogs[activeRun.id] ?? [] : [];
            return (
              <div
                key={j.id}
                className="rounded-lg border border-slate-200 bg-white p-3.5 text-xs dark:border-slate-800 dark:bg-slate-900"
              >
                <div className="flex flex-wrap items-start justify-between gap-2">
                  <div className="min-w-0 flex-1">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="text-sm font-semibold">{j.name}</span>
                      <span
                        className={`rounded px-1.5 py-0.5 text-[10px] font-semibold ${j.risk_tier === 'G1'
                            ? 'bg-emerald-100 text-emerald-800 dark:bg-emerald-950/60 dark:text-emerald-300'
                            : 'bg-amber-100 text-amber-800 dark:bg-amber-950/60 dark:text-amber-300'
                          }`}
                      >
                        {j.risk_tier === 'G1' ? t.jobs.riskG1 : t.jobs.riskG2}
                      </span>
                      {info && !info.host_allowed && (
                        <span className="inline-flex items-center gap-1 rounded bg-slate-100 px-1.5 py-0.5 text-[10px] text-slate-600 dark:bg-slate-800 dark:text-slate-300">
                          <Monitor className="h-3 w-3" aria-hidden="true" />
                          {t.jobs.hostMismatch}: {j.allowed_hosts.join(', ')}
                        </span>
                      )}
                    </div>
                    {j.description && (
                      <p className="mt-1 text-slate-600 dark:text-slate-400">{j.description}</p>
                    )}
                    <div className="mt-1.5 flex flex-wrap gap-3 font-mono text-[11px] text-slate-500 dark:text-slate-400">
                      <span>{formatScheduleLabel(j.schedule, lang)}</span>
                      {info?.next_run_vn && (
                        <span>
                          {t.jobs.nextRun}: {info.next_run_vn} · {info.next_run_local}
                        </span>
                      )}
                    </div>
                  </div>
                  <div className="flex shrink-0 items-center gap-1.5">
                    <button
                      type="button"
                      onClick={() =>
                        void toggleJob(j.id, !j.enabled).then((u) => {
                          onUndoCreated(u);
                          onRefresh();
                        })
                      }
                      className={`rounded-md border px-2 py-1 text-[11px] font-medium ${j.enabled
                          ? 'border-emerald-300 bg-emerald-50 text-emerald-800 dark:border-emerald-800 dark:bg-emerald-950/50 dark:text-emerald-300'
                          : 'border-slate-300 bg-slate-100 text-slate-600 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-400'
                        }`}
                    >
                      {j.enabled ? t.jobs.enabled : t.jobs.disabled}
                    </button>

                    {activeRun ? (
                      <button
                        type="button"
                        onClick={() => void stopRun(activeRun.id)}
                        className="inline-flex items-center gap-1 rounded-md border border-slate-400 bg-white px-2.5 py-1 text-[11px] font-semibold text-slate-800 hover:bg-slate-100 dark:border-slate-600 dark:bg-slate-800 dark:text-slate-100"
                      >
                        <Square className="h-3 w-3" aria-hidden="true" />
                        {t.jobs.stopRun}
                      </button>
                    ) : (
                      <button
                        type="button"
                        onClick={() => void runJobNow(j.id).then(onRefresh)}
                        className="inline-flex items-center gap-1 rounded-md bg-sky-600 px-2.5 py-1 text-[11px] font-semibold text-white hover:bg-sky-700"
                      >
                        <Play className="h-3 w-3" aria-hidden="true" />
                        {t.jobs.runNow}
                      </button>
                    )}

                    {j.action.copy_prompt && (
                      <button
                        type="button"
                        onClick={() => {
                          void copyToClipboard(j.action.copy_prompt!).then((ok) => {
                            if (ok) {
                              setCopiedId(j.id);
                              window.setTimeout(() => setCopiedId(null), 1500);
                            }
                          });
                        }}
                        aria-label={t.popover.copyPrompt}
                        title={t.popover.copyPrompt}
                        className="rounded-md border border-slate-300 p-1 text-slate-600 hover:bg-slate-100 dark:border-slate-700 dark:text-slate-300 dark:hover:bg-slate-800"
                      >
                        {copiedId === j.id ? <Check className="h-3.5 w-3.5 text-emerald-500" /> : <Copy className="h-3.5 w-3.5" />}
                      </button>
                    )}
                    {j.action.open_path && (
                      <button
                        type="button"
                        onClick={() => void openLocalPath(j.action.open_path!)}
                        aria-label={t.popover.openFolder}
                        title={t.popover.openFolder}
                        className="rounded-md border border-slate-300 p-1 text-slate-600 hover:bg-slate-100 dark:border-slate-700 dark:text-slate-300 dark:hover:bg-slate-800"
                      >
                        <FolderOpen className="h-3.5 w-3.5" />
                      </button>
                    )}
                    <button
                      type="button"
                      onClick={() => openEdit(j)}
                      className="rounded-md border border-slate-300 px-2 py-1 text-[11px] hover:bg-slate-100 dark:border-slate-700 dark:hover:bg-slate-800"
                    >
                      {t.jobs.editJob}
                    </button>
                    <button
                      type="button"
                      onClick={() => setPendingDelete(j)}
                      aria-label={t.jobs.deleteJob}
                      className="rounded-md p-1 text-slate-400 hover:bg-red-50 hover:text-red-600 dark:hover:bg-red-950/60 dark:hover:text-red-400"
                    >
                      <Trash2 className="h-3.5 w-3.5" aria-hidden="true" />
                    </button>
                  </div>
                </div>

                {activeRun && (
                  <div className="mt-2.5 space-y-1.5 border-t border-slate-200 pt-2 dark:border-slate-800">
                    <div className="flex items-center justify-between text-[11px] text-sky-700 dark:text-sky-300">
                      <span>{t.pill.runningLabel}</span>
                      <span className="text-slate-500">{t.jobs.stoppingNote}</span>
                    </div>
                    {liveLines.length > 0 && <LogViewer text={liveLines.join('\n')} />}
                  </div>
                )}
              </div>
            );
          })}
        </div>
      )}

      <ConfirmG2Dialog
        open={!!pendingDelete}
        title={t.jobs.deleteJobTitle}
        consequence={`${pendingDelete?.name ?? ''} — ${t.jobs.deleteJobConsequence}`}
        confirmLabel={t.jobs.deleteJobConfirm}
        cancelLabel={t.common.cancel}
        onConfirm={() => {
          if (pendingDelete) {
            void deleteJob(pendingDelete.id).then(() => {
              setPendingDelete(null);
              onRefresh();
            });
          }
        }}
        onCancel={() => setPendingDelete(null)}
      />
    </div>
  );
}

