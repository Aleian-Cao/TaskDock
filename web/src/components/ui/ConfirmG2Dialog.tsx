import { AlertTriangle } from 'lucide-react';
import { useEffect } from 'react';

interface ConfirmG2DialogProps {
  open: boolean;
  title: string;
  consequence: string;
  confirmLabel: string;
  cancelLabel: string;
  destructive?: boolean;
  onConfirm: () => void;
  onCancel: () => void;
  children?: React.ReactNode;
}

// UX: G2 risk gate — explicit object/count/consequence + verb-named action button (never OK/Cancel).
export function ConfirmG2Dialog({
  open,
  title,
  consequence,
  confirmLabel,
  cancelLabel,
  destructive = true,
  onConfirm,
  onCancel,
  children,
}: ConfirmG2DialogProps) {
  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.stopPropagation();
        onCancel();
      }
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  }, [open, onCancel]);

  if (!open) return null;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/60 p-4"
      role="dialog"
      aria-modal="true"
      aria-labelledby="g2-dialog-title"
    >
      <div className="w-full max-w-md rounded-lg border border-slate-300 bg-white p-5 shadow-lg dark:border-slate-700 dark:bg-slate-900">
        <div className="flex items-start gap-3">
          <AlertTriangle
            className={`mt-0.5 h-5 w-5 shrink-0 ${destructive ? 'text-red-600 dark:text-red-400' : 'text-amber-600 dark:text-amber-400'
              }`}
            aria-hidden="true"
          />
          <div className="min-w-0 flex-1">
            <h2
              id="g2-dialog-title"
              className="text-sm font-semibold text-slate-900 dark:text-slate-100"
            >
              {title}
            </h2>
            <p className="mt-1.5 text-xs leading-relaxed text-slate-600 dark:text-slate-300">
              {consequence}
            </p>
            {children && <div className="mt-3">{children}</div>}
          </div>
        </div>
        <div className="mt-5 flex items-center justify-end gap-2">
          <button
            type="button"
            onClick={onCancel}
            className="rounded-md border border-slate-300 bg-white px-3 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50 focus:outline-none focus:ring-2 focus:ring-sky-500 dark:border-slate-600 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700"
          >
            {cancelLabel}
          </button>
          <button
            type="button"
            onClick={onConfirm}
            className={`rounded-md px-3 py-1.5 text-xs font-semibold text-white focus:outline-none focus:ring-2 focus:ring-offset-1 ${destructive
                ? 'bg-red-600 hover:bg-red-700 focus:ring-red-500'
                : 'bg-sky-600 hover:bg-sky-700 focus:ring-sky-500'
              }`}
          >
            {confirmLabel}
          </button>
        </div>
      </div>
    </div>
  );
}

