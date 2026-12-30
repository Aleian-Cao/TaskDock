import {
  AlertCircle,
  Bell,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  Clock,
  Loader2,
  Square,
} from 'lucide-react';
import { useState } from 'react';
import type { TranslationDict } from '../../i18n/vi';
import { formatDuration, formatShortTimestamp } from '../../lib/format';
import type { RunRecord, RunStatus, Snapshot } from '../../types/api';
import { LogViewer } from '../ui/LogViewer';

interface AuditTabProps {
  snap: Snapshot;
  t: TranslationDict;
}

// UX: Human-language audit trail first (newest first); technical logs behind progressive disclosure.
export function AuditTab({ snap, t }: AuditTabProps) {
  const [expanded, setExpanded] = useState<Record<string, boolean>>({});
  const lang = snap.config.lang;

  const statusMeta = (status: RunStatus) => {
    switch (status) {
      case 'success':
        return {
          label: t.audit.statusSuccess,
          icon: <CheckCircle2 className="h-3.5 w-3.5 text-emerald-600 dark:text-emerald-400" />,
          cls: 'bg-emerald-100 text-emerald-800 dark:bg-emerald-950/60 dark:text-emerald-300',
        };
      case 'failed':
        return {
          label: t.audit.statusFailed,
          icon: <AlertCircle className="h-3.5 w-3.5 text-red-600 dark:text-red-400" />,
          cls: 'bg-red-100 text-red-800 dark:bg-red-950/60 dark:text-red-300',
        };
      case 'stopped_by_user':
        return {
          label: t.audit.statusStopped,
          icon: <Square className="h-3.5 w-3.5 text-slate-600 dark:text-slate-300" />,
          cls: 'bg-slate-200 text-slate-800 dark:bg-slate-800 dark:text-slate-200',
        };
      case 'missed':
        return {
          label: t.audit.statusMissed,
          icon: <Clock className="h-3.5 w-3.5 text-amber-600 dark:text-amber-400" />,
          cls: 'bg-amber-100 text-amber-800 dark:bg-amber-950/60 dark:text-amber-300',
        };
      case 'reminder_ready':
        return {
          label: t.audit.statusReminder,
          icon: <Bell className="h-3.5 w-3.5 text-sky-600 dark:text-sky-400" />,
          cls: 'bg-sky-100 text-sky-800 dark:bg-sky-950/60 dark:text-sky-300',
        };
      case 'running':
        return {
          label: t.audit.statusRunning,
          icon: <Loader2 className="h-3.5 w-3.5 animate-spin text-sky-600 dark:text-sky-400" />,
          cls: 'bg-sky-100 text-sky-800 dark:bg-sky-950/60 dark:text-sky-300',
        };
      case 'skipped_host':
        return {
          label: t.audit.statusSkippedHost,
          icon: <Clock className="h-3.5 w-3.5 text-slate-500" />,
          cls: 'bg-slate-100 text-slate-700 dark:bg-slate-800 dark:text-slate-300',
        };
      default:
        return {
          label: t.audit.statusDismissed,
          icon: <Clock className="h-3.5 w-3.5 text-slate-400" />,
          cls: 'bg-slate-100 text-slate-600 dark:bg-slate-800 dark:text-slate-400',
        };
    }
  };

  return (
    <div className="space-y-4">
      <div>
        <h2 className="text-sm font-semibold">{t.audit.heading}</h2>
        <p className="text-xs text-slate-500 dark:text-slate-400">{t.audit.subtitle}</p>
      </div>

      {snap.runs.length === 0 ? (
        <div className="rounded-lg border border-dashed border-slate-300 p-8 text-center dark:border-slate-700">
          <p className="text-sm font-semibold">{t.audit.emptyTitle}</p>
          <p className="mt-1 text-xs text-slate-500 dark:text-slate-400">{t.audit.emptyDesc}</p>
        </div>
      ) : (
        <div className="space-y-2">
          {snap.runs.map((r: RunRecord) => {
            const meta = statusMeta(r.status);
            const open = !!expanded[r.id];
            return (
              <div
                key={r.id}
                className="rounded-lg border border-slate-200 bg-white p-3 text-xs dark:border-slate-800 dark:bg-slate-900"
              >
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex min-w-0 items-center gap-2">
                    {meta.icon}
                    <span className="truncate font-semibold">{r.job_name}</span>
                    <span className={`rounded px-1.5 py-0.5 text-[10px] font-semibold ${meta.cls}`}>
                      {meta.label}
                    </span>
                  </div>
                  <div className="flex items-center gap-3 font-mono text-[10px] text-slate-500 dark:text-slate-400">
                    {r.duration_ms > 0 && <span>{formatDuration(r.duration_ms, lang)}</span>}
                    <span>{r.host_name}</span>
                    <span>{formatShortTimestamp(r.started_at_utc, lang)}</span>
                  </div>
                </div>
                <p className="mt-1.5 text-xs text-slate-700 dark:text-slate-300">
                  {lang === 'vi' ? r.summary_vi : r.summary_en}
                </p>
                {r.log_excerpt.trim().length > 0 && (
                  <div className="mt-2">
                    <button
                      type="button"
                      onClick={() => setExpanded((prev) => ({ ...prev, [r.id]: !prev[r.id] }))}
                      className="inline-flex items-center gap-1 text-[11px] font-medium text-sky-600 hover:underline dark:text-sky-400"
                    >
                      {open ? (
                        <ChevronDown className="h-3.5 w-3.5" aria-hidden="true" />
                      ) : (
                        <ChevronRight className="h-3.5 w-3.5" aria-hidden="true" />
                      )}
                      {open ? t.audit.hideDetails : t.audit.showDetails}
                    </button>
                    {open && (
                      <div className="mt-2">
                        <LogViewer text={r.log_excerpt} />
                      </div>
                    )}
                  </div>
                )}
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}

