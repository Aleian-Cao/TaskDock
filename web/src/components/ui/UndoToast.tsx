import { Undo2, X } from 'lucide-react';
import { useEffect } from 'react';

interface UndoToastProps {
  label: string;
  undoText: string;
  closeLabel?: string;
  onUndo: () => void;
  onClose: () => void;
}

// UX: G0 Undo toast kept >= 8 seconds so users can reverse actions effortlessly (H3 / Meriç rollback).
export function UndoToast({ label, undoText, closeLabel = 'Close', onUndo, onClose }: UndoToastProps) {
  useEffect(() => {
    const timer = window.setTimeout(onClose, 9000);
    return () => window.clearTimeout(timer);
  }, [label, onClose]);

  return (
    <div
      role="status"
      aria-live="polite"
      className="td-surface td-border fixed bottom-9 right-4 z-40 flex max-w-sm items-center gap-3 rounded-lg border px-3.5 py-2.5 text-xs shadow-lg"
    >
      <span className="min-w-0 flex-1 truncate">{label}</span>
      <button
        type="button"
        onClick={onUndo}
        className="td-cta inline-flex shrink-0 items-center gap-1 rounded-md px-2.5 py-1 text-xs font-semibold focus:outline-none focus-visible:ring-2 focus-visible:ring-[var(--td-focus)]"
      >
        <Undo2 className="h-3.5 w-3.5" aria-hidden="true" />
        {undoText}
      </button>
      <button
        type="button"
        onClick={onClose}
        aria-label={closeLabel}
        className="td-muted rounded p-0.5 hover:bg-black/5 hover:text-inherit dark:hover:bg-white/5"
      >
        <X className="h-3.5 w-3.5" aria-hidden="true" />
      </button>
    </div>
  );
}
