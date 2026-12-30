import { AlertTriangle, Info } from 'lucide-react';

interface LogViewerProps {
  text: string;
}

// UX: high-contrast structured log box (never terminal-black!) with icon + level label.
export function LogViewer({ text }: LogViewerProps) {
  const lines = text.split('\n').filter((l) => l.length > 0);
  if (lines.length === 0) return null;
  return (
    <div className="max-h-52 overflow-y-auto rounded-md border border-slate-200 bg-slate-50 dark:border-slate-700 dark:bg-slate-900/60">
      {lines.map((line, i) => {
        const isErr = line.startsWith('[err]') || /error|fail|blocked/i.test(line);
        return (
          <div
            key={i}
            className={`flex items-start gap-2 border-b border-slate-200/70 px-2.5 py-1 font-mono text-[11px] last:border-b-0 dark:border-slate-800 ${isErr
                ? 'text-red-700 dark:text-red-300'
                : 'text-slate-700 dark:text-slate-300'
              }`}
          >
            {isErr ? (
              <AlertTriangle className="mt-0.5 h-3 w-3 shrink-0" aria-hidden="true" />
            ) : (
              <Info className="mt-0.5 h-3 w-3 shrink-0 opacity-60" aria-hidden="true" />
            )}
            <span className="min-w-0 break-all">{line}</span>
          </div>
        );
      })}
    </div>
  );
}

