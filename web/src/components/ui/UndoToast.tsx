import { Undo2, X } from 'lucide-react';
import { useEffect } from 'react';

interface UndoToastProps {
  label: string;
  undoText: string;
  onUndo: () => void;
  onClose: () => void;
}

// UX: G0 Undo toast kept >= 8 seconds so users can reverse actions effortlessly (H3 / Meriç rollback).
export function UndoToast({ label, undoText, onUndo, onClose }: UndoToastProps) {
  useEffect(() => {
    const timer = window.setTimeout(onClose, 9000);
    return () => window.clearTimeout(timer);
  }, [label, onClose]);

  return (
    <div
      role="status"
      aria-live="polite"
      className="fixed bottom-4 right-4 z-40 flex max-w-sm items-center gap-3 rounded-lg border border-slate-300 bg-white px-3.5 py-2.5 text-xs text-slate-800 shadow-lg dark:border-slate-700 dark:bg-slate-800 dark:text-slate-100"
    >
      <span className="min-w-0 flex-1 truncate">{label}</span>
      <button
        type="button"
        onClick={onUndo}
        className="inline-flex shrink-0 items-center gap-1 rounded-md bg-sky-600 px-2.5 py-1 text-xs font-semibold text-white hover:bg-sky-700 focus:outline-none focus:ring-2 focus:ring-sky-500"
      >
        <Undo2 className="h-3.5 w-3.5" aria-hidden="true" />
        {undoText}
      </button>
      <button
        type="button"
        onClick={onClose}
        aria-label="Close"
        className="rounded p-0.5 text-slate-500 hover:bg-slate-100 hover:text-slate-700 dark:text-slate-400 dark:hover:bg-slate-700"
      >
        <X className="h-3.5 w-3.5" aria-hidden="true" />
      </button>
    </div>
  );
}

