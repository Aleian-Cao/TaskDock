import { AlertCircle, AlertTriangle, CheckCircle2, Settings, X } from 'lucide-react';
import { useEffect } from 'react';
import type { Lang } from '../../i18n';
import type { SyncReport, SyncStatusCode } from '../../types/api';

const SETTINGS_ACTION_STATUSES = new Set<SyncStatusCode>([
  'LOCAL_ONLY_NO_REMOTE',
  'GIT_ERROR',
  'BLOCKED_CONFLICT',
  'BLOCKED_SECRET',
  'BLOCKED_HOOK',
]);

interface SyncStatusToastProps {
  report: SyncReport;
  lang: Lang;
  openSettingsLabel: string;
  closeLabel: string;
  onOpenSettings: () => void;
  onClose: () => void;
  offsetAboveUndo?: boolean;
}

// UX: Crisp 6s auto-dismiss sync feedback toast with semantic tone + 1-click recovery to Settings.
export function SyncStatusToast({
  report,
  lang,
  openSettingsLabel,
  closeLabel,
  onOpenSettings,
  onClose,
  offsetAboveUndo = false,
}: SyncStatusToastProps) {
  useEffect(() => {
    const timer = window.setTimeout(onClose, 6000);
    return () => window.clearTimeout(timer);
  }, [report, onClose]);

  const isSuccess = report.status === 'SYNCED' || report.status === 'NO_CHANGES';
  const isWarning =
    report.status === 'LOCAL_ONLY_NO_REMOTE' || report.status === 'SKIPPED_USER_STAGED';
  const needsSettings = SETTINGS_ACTION_STATUSES.has(report.status);
  const message = lang === 'vi' ? report.message_vi : report.message_en;

  const toneClass = isSuccess
    ? 'border-emerald-500/50 bg-emerald-50 text-emerald-900 dark:border-emerald-500/50 dark:bg-emerald-950 dark:text-emerald-100'
    : isWarning
      ? 'border-amber-500/60 bg-amber-50 text-amber-950 dark:border-amber-500/60 dark:bg-amber-950 dark:text-amber-100'
      : 'border-red-500/60 bg-red-50 text-red-950 dark:border-red-500/60 dark:bg-red-950 dark:text-red-100';

  const iconClass = isSuccess
    ? 'text-emerald-700 dark:text-emerald-300'
    : isWarning
      ? 'text-amber-700 dark:text-amber-300'
      : 'text-red-700 dark:text-red-300';

  const btnClass = isWarning
    ? 'border-amber-600/40 bg-white text-amber-950 hover:bg-amber-100 dark:border-amber-400/40 dark:bg-amber-900/60 dark:text-amber-100 dark:hover:bg-amber-900'
    : 'border-red-600/40 bg-white text-red-950 hover:bg-red-100 dark:border-red-400/40 dark:bg-red-900/60 dark:text-red-100 dark:hover:bg-red-900';

  return (
    <div
      role={isSuccess || isWarning ? 'status' : 'alert'}
      aria-live={isSuccess || isWarning ? 'polite' : 'assertive'}
      data-sync-toast={report.status}
      className={`fixed right-4 z-40 flex max-w-md items-start gap-2.5 rounded-lg border px-3.5 py-2.5 text-xs shadow-lg ${
        offsetAboveUndo ? 'bottom-24' : 'bottom-9'
      } ${toneClass}`}
    >
      {isSuccess ? (
        <CheckCircle2 className={`mt-0.5 h-4 w-4 shrink-0 ${iconClass}`} aria-hidden="true" />
      ) : isWarning ? (
        <AlertTriangle className={`mt-0.5 h-4 w-4 shrink-0 ${iconClass}`} aria-hidden="true" />
      ) : (
        <AlertCircle className={`mt-0.5 h-4 w-4 shrink-0 ${iconClass}`} aria-hidden="true" />
      )}

      <div className="min-w-0 flex-1">
        <div className="font-mono text-[10px] font-semibold uppercase tracking-wide">
          {report.status}
        </div>
        <div className="mt-0.5 leading-snug">{message}</div>
        {needsSettings && (
          <button
            type="button"
            onClick={onOpenSettings}
            className={`mt-2 inline-flex items-center gap-1 rounded border px-2 py-0.5 text-[11px] font-semibold focus:outline-none focus-visible:ring-2 focus-visible:ring-[var(--td-focus)] ${btnClass}`}
          >
            <Settings className="h-3 w-3" aria-hidden="true" />
            {openSettingsLabel}
          </button>
        )}
      </div>

      <button
        type="button"
        onClick={onClose}
        aria-label={closeLabel}
        className="shrink-0 rounded p-0.5 opacity-80 hover:bg-black/10 hover:opacity-100 dark:hover:bg-white/10"
      >
        <X className="h-3.5 w-3.5" aria-hidden="true" />
      </button>
    </div>
  );
}
