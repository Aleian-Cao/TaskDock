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
      <label className="td-muted mb-1 block text-[11px] font-semibold">{label}</label>
      <div className="flex gap-2">
        <input
          type="text"
          value={value}
          readOnly={readOnly}
          onChange={(e) => onChange?.(e.target.value)}
          placeholder={placeholder}
          title={value}
          className="td-surface td-border w-full min-w-0 truncate rounded border px-2.5 py-1 font-mono text-xs placeholder:text-[#8b94a3] focus:border-[var(--td-focus)] focus:outline-none"
        />
        {onOpen && value.trim() && (
          <button
            type="button"
            onClick={onOpen}
            aria-label={openAriaLabel}
            title={openAriaLabel}
            className="td-surface td-border inline-flex shrink-0 items-center justify-center rounded border px-2.5 py-1 hover:bg-black/5 focus:outline-none focus-visible:ring-2 focus-visible:ring-[var(--td-focus)] dark:hover:bg-white/5"
          >
            <FolderOpen className="h-3.5 w-3.5" aria-hidden="true" />
          </button>
        )}
      </div>
    </div>
  );
}
