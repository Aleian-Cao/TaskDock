import type { ThemeMode } from '../types/api';

export type ResolvedTheme = 'light' | 'dark' | 'ins';

const VALID_THEMES = new Set<ThemeMode>(['light', 'dark', 'ins', 'system']);

export function normalizeTheme(raw: unknown): ThemeMode {
  return typeof raw === 'string' && VALID_THEMES.has(raw as ThemeMode)
    ? (raw as ThemeMode)
    : 'dark';
}

export function resolveTheme(theme: ThemeMode): ResolvedTheme {
  if (theme === 'ins') return 'ins';
  if (theme === 'light') return 'light';
  if (theme === 'dark') return 'dark';
  const prefersDark =
    typeof window !== 'undefined' &&
    window.matchMedia('(prefers-color-scheme: dark)').matches;
  return prefersDark ? 'dark' : 'light';
}

export function applyThemeToDom(theme: ThemeMode): ResolvedTheme {
  const resolved = resolveTheme(normalizeTheme(theme));
  if (typeof document !== 'undefined') {
    const root = document.documentElement;
    root.setAttribute('data-theme', resolved);
    root.classList.toggle('dark', resolved === 'dark');
    root.style.colorScheme = resolved === 'dark' ? 'dark' : 'light';
  }
  return resolved;
}

