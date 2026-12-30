import { FolderOpen } from 'lucide-react';

interface PathFieldProps {
  label: string;
  value: string;
  onChange?: (val: string) => void;
  readOnly?: boolean;
  openAriaLabel: string;
  onOpen?: () => void;
  placeholder?: string;
}

// UX: desktop first-class path field — font-mono, truncate + full title, OS folder-open button.
export function PathField({
  label,
  value,
  onChange,
  readOnly = false,
  openAriaLabel,
  onOpen,
  placeholder,
}: PathFieldProps) {
  return (
    <div>
      <label className="mb-1 block text-xs font-semibold text-slate-600 dark:text-slate-300">
        {label}
      </label>
      <div className="flex gap-2">
        <input
          type="text"
          value={value}
          readOnly={readOnly}
          onChange={(e) => onChange?.(e.target.value)}
          placeholder={placeholder}
          title={value}
          className="w-full min-w-0 truncate rounded-md border border-slate-300 bg-white px-2.5 py-1.5 font-mono text-xs text-slate-900 placeholder:text-slate-400 focus:border-sky-500 focus:outline-none focus:ring-2 focus:ring-sky-500/40 dark:border-slate-600 dark:bg-slate-800 dark:text-slate-100"
        />
        {onOpen && value.trim() && (
          <button
            type="button"
            onClick={onOpen}
            aria-label={openAriaLabel}
            title={openAriaLabel}
            className="inline-flex shrink-0 items-center justify-center rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-slate-700 hover:bg-slate-50 focus:outline-none focus:ring-2 focus:ring-sky-500 dark:border-slate-600 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700"
          >
            <FolderOpen className="h-3.5 w-3.5" aria-hidden="true" />
          </button>
        )}
      </div>
    </div>
  );
}

