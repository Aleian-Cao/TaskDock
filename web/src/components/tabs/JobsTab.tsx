import {
  Check,
  Copy,
  FolderOpen,
  Play,
  Plus,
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

// UX: Single operational hairline table (no 4x chunky card walls, no loud repeated blue buttons).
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
    <div className="space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <p className="td-muted text-[12px]">
          {t.jobs.timezoneNote} · {t.jobs.policyHint}
        </p>
        <button
          type="button"
          onClick={openCreate}
          className="td-cta inline-flex shrink-0 items-center gap-1 whitespace-nowrap rounded px-2.5 py-1 text-[12px] font-semibold"
        >
          <Plus className="h-3.5 w-3.5" aria-hidden="true" />
          {t.jobs.newJob}
        </button>
      </div>

      {showForm && (
        <form
          onSubmit={(e) => void handleSave(e)}
          className="td-surface td-border space-y-2.5 rounded-md border p-3.5 text-xs"
        >
          <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
            <div>
              <label className="td-muted mb-1 block text-[11px] font-semibold">{t.jobs.jobName}</label>
              <input
                required
                value={name}
                onChange={(e) => setName(e.target.value)}
                className="td-border w-full rounded border bg-transparent px-2.5 py-1"
              />
            </div>
            <div>
              <label className="td-muted mb-1 block text-[11px] font-semibold">{t.jobs.hostsAllowed}</label>
              <input
                value={allowedHosts}
                onChange={(e) => setAllowedHosts(e.target.value)}
                placeholder="all / work-pc / personal-pc"
                className="td-border w-full rounded border bg-transparent px-2.5 py-1 font-mono"
              />
            </div>
          </div>
          <div>
            <label className="td-muted mb-1 block text-[11px] font-semibold">{t.jobs.jobDesc}</label>
            <input
              value={desc}
              onChange={(e) => setDesc(e.target.value)}
              className="td-border w-full rounded border bg-transparent px-2.5 py-1"
            />
          </div>

          <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
            <div>
              <label className="td-muted mb-1 block text-[11px] font-semibold">{t.jobs.jobType}</label>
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
                className="td-surface td-border w-full rounded border px-2 py-1"
              >
                <option value="zero_llm_script">{t.jobs.kindScript}</option>
                <option value="reminder_only">{t.jobs.kindReminder}</option>
                <option value="composite">{t.jobs.kindComposite}</option>
              </select>
            </div>
            <div>
              <label className="td-muted mb-1 block text-[11px] font-semibold">{t.jobs.scheduleType}</label>
              <select
                value={schedType}
                onChange={(e) => setSchedType(e.target.value as 'daily' | 'weekly' | 'monthly')}
                className="td-surface td-border w-full rounded border px-2 py-1"
              >
                <option value="daily">{t.jobs.daily}</option>
                <option value="weekly">{t.jobs.weekly}</option>
                <option value="monthly">{t.jobs.monthly}</option>
              </select>
            </div>
            {schedType === 'weekly' && (
              <div>
                <label className="td-muted mb-1 block text-[11px] font-semibold">{t.jobs.weekdays}</label>
                <select
                  value={weekday}
                  onChange={(e) => setWeekday(Number(e.target.value))}
                  className="td-surface td-border w-full rounded border px-2 py-1"
                >
                  <option value={1}>{t.jobs.dayMon}</option>
                  <option value={2}>{t.jobs.dayTue}</option>
                  <option value={3}>{t.jobs.dayWed}</option>
                  <option value={4}>{t.jobs.dayThu}</option>
                  <option value={5}>{t.jobs.dayFri}</option>
                  <option value={6}>{t.jobs.daySat}</option>
                  <option value={7}>{t.jobs.daySun}</option>
                </select>
              </div>
            )}
            {schedType === 'monthly' && (
              <div>
                <label className="td-muted mb-1 block text-[11px] font-semibold">{t.jobs.dayOfMonth}</label>
                <input
                  type="number"
                  min={1}
                  max={31}
                  value={dayOfMonth}
                  onChange={(e) => setDayOfMonth(Number(e.target.value))}
                  className="td-border w-full rounded border bg-transparent px-2.5 py-1 font-mono"
                />
              </div>
            )}
            <div>
              <label className="td-muted mb-1 block text-[11px] font-semibold">{t.jobs.timeVn}</label>
              <div className="flex gap-1">
                <input
                  type="number"
                  min={0}
                  max={23}
                  value={hour}
                  onChange={(e) => setHour(Number(e.target.value))}
                  className="td-border w-1/2 rounded border bg-transparent px-2 py-1 font-mono"
                />
                <input
                  type="number"
                  min={0}
                  max={59}
                  value={minute}
                  onChange={(e) => setMinute(Number(e.target.value))}
                  className="td-border w-1/2 rounded border bg-transparent px-2 py-1 font-mono"
                />
              </div>
            </div>
          </div>

          {kind !== 'reminder_only' && (
            <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
              <input
                placeholder={t.jobs.command}
                value={command}
                onChange={(e) => setCommand(e.target.value)}
                className="td-border rounded border bg-transparent px-2.5 py-1 font-mono"
              />
              <input
                placeholder={t.jobs.workDir}
                value={workingDir}
                onChange={(e) => setWorkingDir(e.target.value)}
                className="td-border rounded border bg-transparent px-2.5 py-1 font-mono"
              />
              <textarea
                rows={2}
                placeholder={t.jobs.args}
                value={argsText}
                onChange={(e) => setArgsText(e.target.value)}
                className="td-border rounded border bg-transparent px-2.5 py-1 font-mono sm:col-span-2"
              />
            </div>
          )}

          <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
            <textarea
              rows={2}
              placeholder={t.jobs.promptTemplate}
              value={copyPrompt}
              onChange={(e) => setCopyPrompt(e.target.value)}
              className="td-border rounded border bg-transparent px-2.5 py-1"
            />
            <div className="space-y-1.5">
              <input
                placeholder={t.jobs.openFolderPath}
                value={openPath}
                onChange={(e) => setOpenPath(e.target.value)}
                className="td-border w-full rounded border bg-transparent px-2.5 py-1 font-mono"
              />
              {kind !== 'reminder_only' && (
                <label className="flex items-center gap-2 text-[11px]">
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
              <label className="flex items-center gap-2 text-[11px]">
                <input
                  type="checkbox"
                  checked={createTodo}
                  onChange={(e) => setCreateTodo(e.target.checked)}
                />
                <span>{t.jobs.createTodoLabel}</span>
              </label>
            </div>
          </div>

          {formError && <p className="text-red-600 dark:text-red-400">{formError}</p>}

          <div className="flex justify-end gap-1.5">
            <button
              type="button"
              onClick={() => setShowForm(false)}
              className="td-border rounded border px-3 py-1"
            >
              {t.common.cancel}
            </button>
            <button
              type="submit"
              className="td-cta rounded px-3 py-1 font-semibold"
            >
              {t.jobs.saveJob}
            </button>
          </div>
        </form>
      )}

      {sortedJobs.length === 0 ? (
        <div className="td-border rounded-md border border-dashed p-8 text-center">
          <p className="text-sm font-semibold">{t.jobs.noJobsTitle}</p>
          <p className="td-muted mt-1 text-xs">{t.jobs.noJobsDesc}</p>
        </div>
      ) : (
        <div className="td-surface td-border overflow-x-auto rounded-md border">
          <table className="w-full min-w-[680px] border-collapse text-left text-[12px]">
            <thead>
              <tr className="td-border td-surface-subtle td-muted border-b text-[10px] font-semibold uppercase tracking-wider">
                <th className="px-3 py-2">{t.jobs.jobName}</th>
                <th className="px-3 py-2">{t.jobs.scheduleType}</th>
                <th className="px-3 py-2">{t.jobs.nextRun}</th>
                <th className="px-3 py-2">{t.jobs.colPolicy}</th>
                <th className="px-3 py-2">{t.audit.host}</th>
                <th className="px-3 py-2 text-right">{t.jobs.colAction}</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-[var(--td-border)]">
              {sortedJobs.map((j) => {
                const info = snap.jobNext.find((n) => n.job_id === j.id);
                const activeRun = snap.runs.find(
                  (r) =>
                    r.job_id === j.id && r.status === 'running' && snap.activeRunIds.includes(r.id)
                );
                const liveLines = activeRun ? liveLogs[activeRun.id] ?? [] : [];
                return (
                  <tr
                    key={j.id}
                    className="group hover:bg-black/[0.02] dark:hover:bg-white/[0.025]"
                  >
                    <td className="px-3 py-2 align-top">
                      <div className="flex items-center gap-2">
                        <span
                          className={`h-1.5 w-1.5 shrink-0 rounded-full ${
                            info?.is_missed
                              ? 'bg-amber-500'
                              : j.enabled
                                ? 'bg-emerald-500'
                                : 'bg-slate-400'
                          }`}
                        />
                        <span className="font-medium">{j.name}</span>
                      </div>
                      {j.description && (
                        <div className="td-muted mt-0.5 max-w-md truncate pl-3.5 text-[11px]">
                          {j.description}
                        </div>
                      )}
                      {activeRun && liveLines.length > 0 && (
                        <div className="mt-2 pl-3.5">
                          <LogViewer text={liveLines.join('\n')} />
                        </div>
                      )}
                    </td>
                    <td className="td-muted whitespace-nowrap px-3 py-2 align-top font-mono text-[11px]">
                      {formatScheduleLabel(j.schedule, lang)}
                    </td>
                    <td className="whitespace-nowrap px-3 py-2 align-top font-mono text-[11px] tabular-nums">
                      <div>{info?.next_run_vn ?? '—'}</div>
                      {info?.next_run_local && (
                        <div className="td-muted text-[10px]">{info.next_run_local}</div>
                      )}
                    </td>
                    <td className="whitespace-nowrap px-3 py-2 align-top">
                      <span
                        className={`inline-flex items-center gap-1 font-mono text-[10px] font-semibold ${
                          j.risk_tier === 'G1'
                            ? 'text-emerald-700 dark:text-emerald-400'
                            : 'text-amber-700 dark:text-amber-400'
                        }`}
                      >
                        {j.risk_tier === 'G1' ? t.jobs.badgeG1 : t.jobs.badgeG2}
                      </span>
                    </td>
                    <td className="td-muted whitespace-nowrap px-3 py-2 align-top font-mono text-[11px]">
                      {j.allowed_hosts.join(',')}
                    </td>
                    <td className="whitespace-nowrap px-3 py-2 text-right align-top">
                      <div className="inline-flex items-center gap-1">
                        <button
                          type="button"
                          onClick={() =>
                            void toggleJob(j.id, !j.enabled).then((u) => {
                              onUndoCreated(u);
                              onRefresh();
                            })
                          }
                          className="td-border rounded border px-1.5 py-0.5 text-[10.5px] font-medium hover:bg-black/5 dark:hover:bg-white/5"
                        >
                          {j.enabled ? t.jobs.enabled : t.jobs.disabled}
                        </button>
                        {activeRun ? (
                          <button
                            type="button"
                            onClick={() => void stopRun(activeRun.id)}
                            className="td-cta inline-flex items-center gap-1 rounded px-2 py-0.5 text-[10.5px] font-semibold"
                          >
                            <Square className="h-2.5 w-2.5" aria-hidden="true" />
                            {t.jobs.stopRun}
                          </button>
                        ) : (
                          <button
                            type="button"
                            onClick={() => void runJobNow(j.id).then(onRefresh)}
                            className="td-border inline-flex items-center gap-1 rounded border px-2 py-0.5 text-[10.5px] font-medium hover:bg-black/5 dark:hover:bg-white/5"
                          >
                            <Play className="h-2.5 w-2.5" aria-hidden="true" />
                            {t.jobs.runNow}
                          </button>
                        )}
                        <span className="inline-flex items-center gap-0.5 opacity-55 transition-opacity group-hover:opacity-100 group-focus-within:opacity-100">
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
                              className="td-muted rounded p-1 hover:bg-black/5 hover:text-inherit dark:hover:bg-white/5"
                            >
                              {copiedId === j.id ? (
                                <Check className="h-3 w-3 text-emerald-500" />
                              ) : (
                                <Copy className="h-3 w-3" />
                              )}
                            </button>
                          )}
                          {j.action.open_path && (
                            <button
                              type="button"
                              onClick={() => void openLocalPath(j.action.open_path!)}
                              aria-label={t.popover.openFolder}
                              title={t.popover.openFolder}
                              className="td-muted rounded p-1 hover:bg-black/5 hover:text-inherit dark:hover:bg-white/5"
                            >
                              <FolderOpen className="h-3 w-3" />
                            </button>
                          )}
                          <button
                            type="button"
                            onClick={() => openEdit(j)}
                            title={t.jobs.editJob}
                            className="td-muted rounded px-1.5 py-0.5 text-[10.5px] hover:bg-black/5 hover:text-inherit dark:hover:bg-white/5"
                          >
                            {t.jobs.editJob}
                          </button>
                          <button
                            type="button"
                            onClick={() => setPendingDelete(j)}
                            aria-label={t.jobs.deleteJob}
                            title={t.jobs.deleteJob}
                            className="td-muted rounded p-1 hover:bg-red-500/10 hover:text-red-600 dark:hover:text-red-400"
                          >
                            <Trash2 className="h-3 w-3" aria-hidden="true" />
                          </button>
                        </span>
                      </div>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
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
