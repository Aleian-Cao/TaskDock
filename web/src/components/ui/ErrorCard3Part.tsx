import { AlertCircle } from 'lucide-react';

interface ErrorCard3PartProps {
  title: string;
  cause: string;
  actionLabel?: string;
  onAction?: () => void;
}

// UX: 3-part error (what happened / why / concrete recovery button) — no raw stack trace.
export function ErrorCard3Part({ title, cause, actionLabel, onAction }: ErrorCard3PartProps) {
  return (
    <div
      role="alert"
      className="flex items-start gap-2.5 rounded-lg border border-red-200 bg-red-50 p-3 text-xs text-red-900 dark:border-red-900/60 dark:bg-red-950/50 dark:text-red-200"
    >
      <AlertCircle className="mt-0.5 h-4 w-4 shrink-0 text-red-600 dark:text-red-400" aria-hidden="true" />
      <div className="min-w-0 flex-1">
        <div className="font-semibold">{title}</div>
        <div className="mt-0.5 text-red-800/90 dark:text-red-200/90">{cause}</div>
        {actionLabel && onAction && (
          <button
            type="button"
            onClick={onAction}
            className="mt-2 rounded-md border border-red-300 bg-white px-2.5 py-1 text-xs font-medium text-red-700 hover:bg-red-100 focus:outline-none focus:ring-2 focus:ring-red-500 dark:border-red-800 dark:bg-red-950 dark:text-red-200 dark:hover:bg-red-900"
          >
            {actionLabel}
          </button>
        )}
      </div>
    </div>
  );
}

