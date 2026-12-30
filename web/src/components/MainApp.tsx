import { Database, RefreshCw } from 'lucide-react';
import { useEffect, useState } from 'react';
import { getDict } from '../i18n';
import { formatShortTimestamp } from '../lib/format';
import { getSnapshot, onChanged, onRunLog, syncNow, undoLast } from '../lib/host';
import type { Snapshot, UndoEntry } from '../types/api';
import { AuditTab } from './tabs/AuditTab';
import { JobsTab } from './tabs/JobsTab';
import { SettingsTab } from './tabs/SettingsTab';
import { TodosTab } from './tabs/TodosTab';
import { ErrorCard3Part } from './ui/ErrorCard3Part';
import { UndoToast } from './ui/UndoToast';

type TabKey = 'todos' | 'jobs' | 'audit' | 'settings';

// UX: Single-axis hairline shell (underline tabs, zero filled blue pill clutter) + real SQLite/Git status footer.
export function MainApp() {
  const [snap, setSnap] = useState<Snapshot | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [tab, setTab] = useState<TabKey>('todos');
  const [undo, setUndo] = useState<UndoEntry | null>(null);
  const [liveLogs, setLiveLogs] = useState<Record<string, string[]>>({});
  const [syncing, setSyncing] = useState(false);

  const refresh = () => {
    void getSnapshot()
      .then((s) => {
        setSnap(s);
        setError(null);
        const isDark =
          s.config.theme === 'dark' ||
          (s.config.theme === 'system' &&
            window.matchMedia('(prefers-color-scheme: dark)').matches);
        document.documentElement.classList.toggle('dark', isDark);
      })
      .catch((e: unknown) => setError(String(e)));
  };

  useEffect(() => {
    refresh();
    const u1 = onChanged(refresh);
    const u2 = onRunLog((ev) => {
      setLiveLogs((prev) => {
        const cur = prev[ev.runId] ?? [];
        const line = ev.stream === 'stderr' ? `[err] ${ev.line}` : ev.line;
        return { ...prev, [ev.runId]: [...cur.slice(-199), line] };
      });
    });
    return () => {
      u1();
      u2();
    };
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'F5' || ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'r')) {
        e.preventDefault();
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'z' && undo) {
        const tag = (document.activeElement?.tagName ?? '').toLowerCase();
        if (tag !== 'input' && tag !== 'textarea') {
          e.preventDefault();
          void undoLast(undo.id).then(() => {
            setUndo(null);
            refresh();
          });
        }
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [undo]);

  const lang = snap?.config.lang ?? 'vi';
  const t = getDict(lang);

  const handleQuickSync = async () => {
    if (!snap?.dataDirValid) {
      setTab('settings');
      return;
    }
    setSyncing(true);
    try {
      await syncNow();
      refresh();
    } finally {
      setSyncing(false);
    }
  };

  const tabItems: Array<{ key: TabKey; label: string; badge?: number }> = [
    { key: 'todos', label: t.tabs.todos, badge: snap?.counts.total_open },
    { key: 'jobs', label: t.tabs.jobs, badge: snap?.jobs.length },
    { key: 'audit', label: t.tabs.audit, badge: snap?.counts.missed_jobs || undefined },
    { key: 'settings', label: t.tabs.settings },
  ];

  return (
    <div className="flex h-full w-full flex-col bg-[#f6f7f9] text-[#14181f] dark:bg-[#0f1216] dark:text-[#e6e9ef]">
      {/* Compact 42px hairline header with underline tabs (responsive down to 375px) */}
      <header className="td-surface td-border flex h-[42px] shrink-0 items-center justify-between gap-2 border-b px-3 sm:px-4">
        <div className="flex h-full min-w-0 items-center gap-3 sm:gap-5">
          <div className="flex shrink-0 items-center gap-1.5">
            <span className="h-2.5 w-2.5 rounded-sm bg-[#14181f] dark:bg-[#e6e9ef]" aria-hidden="true" />
            <span className="text-[13px] font-bold tracking-tight">{t.appName}</span>
          </div>

          <nav
            className="td-no-scrollbar flex h-full min-w-0 items-center gap-1 overflow-x-auto sm:gap-2"
            role="tablist"
          >
            {tabItems.map((item) => {
              const active = tab === item.key;
              return (
                <button
                  key={item.key}
                  type="button"
                  role="tab"
                  aria-selected={active}
                  onClick={() => setTab(item.key)}
                  className={`inline-flex h-full shrink-0 items-center gap-1.5 whitespace-nowrap border-b-2 px-1.5 text-[12px] transition-colors focus:outline-none sm:px-2 ${
                    active
                      ? 'border-[#14181f] font-semibold text-[#14181f] dark:border-[#e6e9ef] dark:text-[#e6e9ef]'
                      : 'td-muted border-transparent font-medium hover:text-[#14181f] dark:hover:text-[#e6e9ef]'
                  }`}
                >
                  <span>{item.label}</span>
                  {item.badge !== undefined && item.badge > 0 && (
                    <span
                      className={`font-mono text-[10px] tabular-nums ${
                        item.key === 'audit'
                          ? 'font-semibold text-amber-600 dark:text-amber-400'
                          : 'td-muted'
                      }`}
                    >
                      {item.badge}
                    </span>
                  )}
                </button>
              );
            })}
          </nav>
        </div>

        <div className="flex shrink-0 items-center gap-3">
          {snap && (
            <span className="td-muted hidden font-mono text-[11px] tabular-nums md:inline">
              {snap.nowVn} · {snap.nowLocal}
            </span>
          )}
          <button
            type="button"
            onClick={() => void handleQuickSync()}
            title={t.settings.syncNowBtn}
            aria-label={t.settings.syncNowBtn}
            className="td-border inline-flex shrink-0 items-center gap-1.5 whitespace-nowrap rounded border px-2 py-1 text-[11px] font-medium hover:bg-black/5 focus:outline-none focus-visible:ring-1 focus-visible:ring-slate-400 dark:hover:bg-white/5"
          >
            <RefreshCw
              className={`h-3 w-3 ${syncing ? 'animate-spin' : ''}`}
              aria-hidden="true"
            />
            <span className="hidden sm:inline">{t.settings.syncNowBtn}</span>
          </button>
        </div>
      </header>

      {/* Main content canvas */}
      <main className="min-h-0 flex-1 overflow-y-auto px-3 py-3 sm:px-5 sm:py-3.5">
        {!snap && !error && (
          <div className="space-y-2" aria-busy="true">
            <div className="h-7 w-56 animate-pulse rounded bg-slate-200 dark:bg-slate-800" />
            <div className="h-64 animate-pulse rounded bg-slate-200/70 dark:bg-slate-800/70" />
          </div>
        )}
        {error && (
          <ErrorCard3Part
            title={t.common.errorTitle}
            cause={error}
            actionLabel={t.common.retry}
            onAction={refresh}
          />
        )}
        {snap && tab === 'todos' && (
          <TodosTab snap={snap} t={t} onRefresh={refresh} onUndoCreated={setUndo} />
        )}
        {snap && tab === 'jobs' && (
          <JobsTab
            snap={snap}
            t={t}
            liveLogs={liveLogs}
            onRefresh={refresh}
            onUndoCreated={setUndo}
          />
        )}
        {snap && tab === 'audit' && <AuditTab snap={snap} t={t} />}
        {snap && tab === 'settings' && <SettingsTab snap={snap} t={t} onRefresh={refresh} />}
      </main>

      {/* Real SQLite + Private Hub live status strip (not decorative KPIs) */}
      {snap && (
        <footer className="td-surface td-border td-muted flex h-[26px] shrink-0 items-center justify-between gap-3 border-t px-3 font-mono text-[10px] tabular-nums sm:px-4">
          <div className="flex min-w-0 items-center gap-2 truncate">
            <Database className="h-3 w-3 shrink-0" aria-hidden="true" />
            <span className="truncate">
              SQLite WAL · {snap.counts.total_open} open · {snap.jobs.length} jobs
            </span>
            <span className="hidden text-slate-400 sm:inline">|</span>
            <button
              type="button"
              onClick={() => setTab('settings')}
              className="hidden truncate hover:underline sm:inline"
            >
              {snap.dataDirValid
                ? `${snap.config.data_dir} (${snap.lastSync?.status ?? 'READY'})`
                : 'Private Hub: local only'}
            </button>
          </div>
          <div className="flex shrink-0 items-center gap-2">
            {snap.lastSync && (
              <span className="hidden sm:inline">
                {formatShortTimestamp(snap.lastSync.timestamp_utc, lang)}
              </span>
            )}
            <span>{snap.config.machine_role}</span>
          </div>
        </footer>
      )}

      {undo && (
        <UndoToast
          label={lang === 'vi' ? undo.label_vi : undo.label_en}
          undoText={t.common.undo}
          onUndo={() =>
            void undoLast(undo.id).then(() => {
              setUndo(null);
              refresh();
            })
          }
          onClose={() => setUndo(null)}
        />
      )}
    </div>
  );
}
