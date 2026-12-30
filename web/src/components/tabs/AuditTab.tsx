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

// UX: Reverse-chronological hairline table. Human summaries inline; technical logs expand cleanly inside table row.
export function AuditTab({ snap, t }: AuditTabProps) {
  const [expanded, setExpanded] = useState<Record<string, boolean>>({});
  const lang = snap.config.lang;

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
      <p className="td-muted text-[12px]">{t.audit.subtitle}</p>

      {snap.runs.length === 0 ? (
        <div className="td-border rounded-md border border-dashed p-8 text-center">
          <p className="text-sm font-semibold">{t.audit.emptyTitle}</p>
          <p className="td-muted mt-1 text-xs">{t.audit.emptyDesc}</p>
        </div>
      ) : (
        <div className="td-surface td-border overflow-x-auto rounded-md border">
          <table className="w-full min-w-[640px] border-collapse text-left text-[12px]">
            <thead>
              <tr className="td-border td-muted border-b bg-[#f0f2f5]/70 text-[10px] font-semibold uppercase tracking-wider dark:bg-[#1c222b]/70">
                <th className="px-3 py-2">Time</th>
                <th className="px-3 py-2">Status</th>
                <th className="px-3 py-2">{t.jobs.jobName}</th>
                <th className="px-3 py-2">Summary</th>
                <th className="px-3 py-2 text-right">{t.audit.duration}</th>
                <th className="px-3 py-2">{t.audit.host}</th>
                <th className="px-3 py-2 text-right">Log</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-[#e1e4ea] dark:divide-[#262e39]">
              {snap.runs.map((r: RunRecord) => {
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
                      <tr className="bg-[#f6f7f9]/60 dark:bg-[#0f1216]/60">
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
