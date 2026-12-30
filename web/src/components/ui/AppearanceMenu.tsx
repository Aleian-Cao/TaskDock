import { Check, Palette } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import type { Lang } from '../../i18n';
import type { TranslationDict } from '../../i18n/vi';
import type { ThemeMode } from '../../types/api';

interface AppearanceMenuProps {
  theme: ThemeMode;
  lang: Lang;
  seasonalUi: boolean;
  t: TranslationDict;
  onChangeTheme: (next: ThemeMode) => void;
  onChangeLang: (next: Lang) => void;
  onToggleSeasonal: (next: boolean) => void;
}

// UX: INS_MODE.md §6 accessible Appearance switcher (menuitemradio, aria-checked, Esc focus return, live apply without state loss).
export function AppearanceMenu({
  theme,
  lang,
  seasonalUi,
  t,
  onChangeTheme,
  onChangeLang,
  onToggleSeasonal,
}: AppearanceMenuProps) {
  const [open, setOpen] = useState(false);
  const wrapRef = useRef<HTMLDivElement>(null);
  const triggerRef = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (!open) return;
    const onDocClick = (e: MouseEvent) => {
      if (wrapRef.current && !wrapRef.current.contains(e.target as Node)) {
        setOpen(false);
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.stopPropagation();
        setOpen(false);
        triggerRef.current?.focus();
      }
    };
    document.addEventListener('mousedown', onDocClick);
    window.addEventListener('keydown', onKey, true);
    return () => {
      document.removeEventListener('mousedown', onDocClick);
      window.removeEventListener('keydown', onKey, true);
    };
  }, [open]);

  const themeOptions: Array<{ value: ThemeMode; label: string }> = [
    { value: 'light', label: t.settings.themeLight },
    { value: 'dark', label: t.settings.themeDarkShort },
    { value: 'ins', label: t.settings.themeInsShort },
    { value: 'system', label: t.settings.themeSystem },
  ];

  return (
    <div ref={wrapRef} className="relative">
      <button
        ref={triggerRef}
        type="button"
        aria-haspopup="menu"
        aria-expanded={open}
        aria-label={t.appearance.menuLabel}
        title={t.appearance.menuLabel}
        onClick={() => setOpen((v) => !v)}
        className="td-chrome-btn inline-flex h-[26px] items-center gap-1 rounded border px-2 text-[11px] font-medium focus:outline-none"
      >
        <Palette className="h-3 w-3" aria-hidden="true" />
        <span className="hidden uppercase sm:inline">{lang}</span>
      </button>

      {open && (
        <div
          role="menu"
          aria-label={t.appearance.menuLabel}
          className="td-surface td-border absolute right-0 top-full z-50 mt-1.5 w-56 rounded-md border py-1.5 text-xs shadow-lg"
        >
          <div className="td-muted px-3 pb-1 pt-0.5 text-[10px] font-semibold uppercase tracking-wider">
            {t.appearance.themeGroup}
          </div>
          {themeOptions.map((opt) => {
            const checked = theme === opt.value;
            return (
              <button
                key={opt.value}
                type="button"
                role="menuitemradio"
                aria-checked={checked}
                onClick={() => onChangeTheme(opt.value)}
                className="flex w-full items-center justify-between px-3 py-1.5 text-left hover:bg-black/5 focus:outline-none dark:hover:bg-white/5"
              >
                <span className={checked ? 'font-semibold' : ''}>{opt.label}</span>
                {checked && <Check className="h-3.5 w-3.5" aria-hidden="true" />}
              </button>
            );
          })}

          <div className="td-border my-1 border-t" />

          <div className="td-muted px-3 pb-1 pt-0.5 text-[10px] font-semibold uppercase tracking-wider">
            {t.appearance.langGroup}
          </div>
          {(
            [
              ['vi', 'Tiếng Việt'],
              ['en', 'English'],
            ] as const
          ).map(([code, lbl]) => {
            const checked = lang === code;
            return (
              <button
                key={code}
                type="button"
                role="menuitemradio"
                aria-checked={checked}
                onClick={() => onChangeLang(code)}
                className="flex w-full items-center justify-between px-3 py-1.5 text-left hover:bg-black/5 focus:outline-none dark:hover:bg-white/5"
              >
                <span className={checked ? 'font-semibold' : ''}>{lbl}</span>
                {checked && <Check className="h-3.5 w-3.5" aria-hidden="true" />}
              </button>
            );
          })}

          <div className="td-border my-1 border-t" />

          <button
            type="button"
            role="menuitemcheckbox"
            aria-checked={seasonalUi}
            onClick={() => onToggleSeasonal(!seasonalUi)}
            className="flex w-full items-center justify-between px-3 py-1.5 text-left hover:bg-black/5 focus:outline-none dark:hover:bg-white/5"
          >
            <span>{t.appearance.seasonalToggle}</span>
            <span className="font-mono text-[10px] uppercase">
              {seasonalUi ? t.common.on : t.common.off}
            </span>
          </button>
        </div>
      )}
    </div>
  );
}

