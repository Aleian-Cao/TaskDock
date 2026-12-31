import { ChevronDown, ChevronRight } from 'lucide-react';
import { Fragment, useState } from 'react';
import type { TranslationDict } from '../../i18n/vi';
import { formatDuration, formatShortTimestamp } from '../../lib/format';
import type { RunRecord, RunStatus, Snapshot } from '../../types/api';
import { LogViewer } from '../ui/LogViewer';

interface AuditTabProps {
  snap: Snapshot;
  t: TranslationDict;
}

type AuditFilter = 'all' | 'success' | 'failed' | 'missed' | 'reminder_ready';

// UX: Reverse-chronological hairline table with quick status filter chips; technical logs expand inline.
export function AuditTab({ snap, t }: AuditTabProps) {
  const [expanded, setExpanded] = useState<Record<string, boolean>>({});
  const [filter, setFilter] = useState<AuditFilter>('all');
  const lang = snap.config.lang;

  const counts = {
    all: snap.runs.length,
    success: snap.runs.filter((r) => r.status === 'success').length,
    failed: snap.runs.filter((r) => r.status === 'failed').length,
    missed: snap.runs.filter((r) => r.status === 'missed').length,
    reminder_ready: snap.runs.filter((r) => r.status === 'reminder_ready').length,
  };
  const filteredRuns =
    filter === 'all' ? snap.runs : snap.runs.filter((r) => r.status === filter);

  const statusMeta = (status: RunStatus) => {
    switch (status) {
      case 'success':
        return { label: t.audit.statusSuccess, dot: 'bg-emerald-500', txt: 'text-emerald-700 dark:text-emerald-400' };
      case 'failed':
        return { label: t.audit.statusFailed, dot: 'bg-red-500', txt: 'text-red-700 dark:text-red-400' };
      case 'stopped_by_user':
        return { label: t.audit.statusStopped, dot: 'bg-slate-400', txt: 'td-muted' };
      case 'missed':
        return { label: t.audit.statusMissed, dot: 'bg-amber-500', txt: 'text-amber-700 dark:text-amber-400' };
      case 'reminder_ready':
        return { label: t.audit.statusReminder, dot: 'bg-blue-500', txt: 'text-blue-700 dark:text-blue-400' };
      case 'running':
        return { label: t.audit.statusRunning, dot: 'bg-sky-500', txt: 'text-sky-700 dark:text-sky-400' };
      case 'skipped_host':
        return { label: t.audit.statusSkippedHost, dot: 'bg-slate-400', txt: 'td-muted' };
      default:
        return { label: t.audit.statusDismissed, dot: 'bg-slate-400', txt: 'td-muted' };
    }
  };

  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="td-no-scrollbar flex items-center gap-1 overflow-x-auto">
          {(
            [
              ['all', t.audit.filterAll, counts.all],
              ['success', t.audit.filterSuccess, counts.success],
              ['failed', t.audit.filterFailed, counts.failed],
              ['missed', t.audit.filterMissed, counts.missed],
              ['reminder_ready', t.audit.filterReminder, counts.reminder_ready],
            ] as const
          ).map(([k, lbl, cnt]) => {
            const active = filter === k;
            return (
              <button
                key={k}
                type="button"
                onClick={() => setFilter(k)}
                className={`inline-flex shrink-0 items-center gap-1.5 whitespace-nowrap rounded px-2.5 py-1 text-[12px] transition-colors ${
                  active
                    ? 'bg-black/10 font-semibold text-[color:var(--td-text)] dark:bg-white/10'
                    : 'td-muted hover:bg-black/5 hover:text-[color:var(--td-text)] dark:hover:bg-white/5'
                }`}
              >
                <span>{lbl}</span>
                <span
                  className={`font-mono text-[10px] tabular-nums ${
                    k === 'failed' && cnt > 0
                      ? 'font-semibold text-red-700 dark:text-red-400'
                      : k === 'missed' && cnt > 0
                        ? 'font-semibold text-amber-700 dark:text-amber-400'
                        : ''
                  }`}
                >
                  {cnt}
                </span>
              </button>
            );
          })}
        </div>
        <p className="td-muted text-[11.5px]">{t.audit.subtitle}</p>
      </div>

      {filteredRuns.length === 0 ? (
        <div className="td-border rounded-md border border-dashed p-8 text-center">
          <p className="text-sm font-semibold">{t.audit.emptyTitle}</p>
          <p className="td-muted mt-1 text-xs">{t.audit.emptyDesc}</p>
        </div>
      ) : (
        <div className="td-surface td-border overflow-x-auto rounded-md border">
          <table className="w-full min-w-[640px] border-collapse text-left text-[12px]">
            <thead>
              <tr className="td-border td-surface-subtle td-muted border-b text-[10px] font-semibold uppercase tracking-wider">
                <th className="px-3 py-2">{t.audit.colTime}</th>
                <th className="px-3 py-2">{t.audit.colStatus}</th>
                <th className="px-3 py-2">{t.jobs.jobName}</th>
                <th className="px-3 py-2">{t.audit.colSummary}</th>
                <th className="px-3 py-2 text-right">{t.audit.duration}</th>
                <th className="px-3 py-2">{t.audit.host}</th>
                <th className="px-3 py-2 text-right">{t.audit.colLog}</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-[var(--td-border)]">
              {filteredRuns.map((r: RunRecord) => {
                const meta = statusMeta(r.status);
                const open = !!expanded[r.id];
                const hasLog = r.log_excerpt.trim().length > 0;
                return (
                  <Fragment key={r.id}>
                    <tr className="hover:bg-black/[0.02] dark:hover:bg-white/[0.025]">
                      <td className="td-muted whitespace-nowrap px-3 py-2 font-mono text-[11px] tabular-nums">
                        {formatShortTimestamp(r.started_at_utc, lang)}
                      </td>
                      <td className="whitespace-nowrap px-3 py-2">
                        <span className={`inline-flex items-center gap-1.5 text-[11px] font-medium ${meta.txt}`}>
                          <span className={`h-1.5 w-1.5 rounded-full ${meta.dot}`} />
                          {meta.label}
                        </span>
                      </td>
                      <td className="whitespace-nowrap px-3 py-2 font-medium">{r.job_name}</td>
                      <td className="td-muted max-w-md truncate px-3 py-2">
                        {lang === 'vi' ? r.summary_vi : r.summary_en}
                      </td>
                      <td className="td-muted whitespace-nowrap px-3 py-2 text-right font-mono text-[11px] tabular-nums">
                        {r.duration_ms > 0 ? formatDuration(r.duration_ms, lang) : '—'}
                      </td>
                      <td className="td-muted whitespace-nowrap px-3 py-2 font-mono text-[11px]">
                        {r.host_name}
                      </td>
                      <td className="whitespace-nowrap px-3 py-2 text-right">
                        {hasLog ? (
                          <button
                            type="button"
                            onClick={() =>
                              setExpanded((prev) => ({ ...prev, [r.id]: !prev[r.id] }))
                            }
                            className="inline-flex items-center gap-0.5 text-[11px] font-medium hover:underline"
                          >
                            {open ? (
                              <ChevronDown className="h-3 w-3" aria-hidden="true" />
                            ) : (
                              <ChevronRight className="h-3 w-3" aria-hidden="true" />
                            )}
                            {open ? t.audit.hideDetails : t.audit.showDetails}
                          </button>
                        ) : (
                          <span className="td-muted text-[11px]">—</span>
                        )}
                      </td>
                    </tr>
                    {open && hasLog && (
                      <tr className="td-bg">
                        <td colSpan={7} className="px-3 py-2">
                          <LogViewer text={r.log_excerpt} />
                        </td>
                      </tr>
                    )}
                  </Fragment>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}
