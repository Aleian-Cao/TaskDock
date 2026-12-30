import { CalendarClock, CheckSquare, History, RefreshCw, Settings } from 'lucide-react';
import { useEffect, useState } from 'react';
import { getDict } from '../i18n';
import { getSnapshot, onChanged, onRunLog, syncNow, undoLast } from '../lib/host';
import type { Snapshot, UndoEntry } from '../types/api';
import { AuditTab } from './tabs/AuditTab';
import { JobsTab } from './tabs/JobsTab';
import { SettingsTab } from './tabs/SettingsTab';
import { TodosTab } from './tabs/TodosTab';
import { ErrorCard3Part } from './ui/ErrorCard3Part';
import { UndoToast } from './ui/UndoToast';

type TabKey = 'todos' | 'jobs' | 'audit' | 'settings';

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
      // Block Ctrl+R / F5 refresh in desktop release so live run state isn't lost.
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

  return (
    <div className="flex h-full w-full flex-col bg-slate-50 text-slate-900 dark:bg-slate-950 dark:text-slate-100">
      {/* Top Navigation */}
      <header className="flex items-center justify-between border-b border-slate-200 bg-white px-5 py-3 dark:border-slate-800 dark:bg-slate-900">
        <div className="flex items-center gap-6">
          <div className="flex items-center gap-2">
            <div className="flex h-7 w-7 items-center justify-center rounded-md bg-slate-900 text-sky-400 dark:bg-sky-600 dark:text-white">
              <CheckSquare className="h-4 w-4" aria-hidden="true" />
            </div>
            <div>
              <h1 className="text-sm font-bold leading-none">{t.appName}</h1>
              {snap && (
                <p className="mt-0.5 font-mono text-[10px] text-slate-500 dark:text-slate-400">
                  {snap.nowVn} · {snap.nowLocal}
                </p>
              )}
            </div>
          </div>
          <nav className="flex items-center gap-1" role="tablist">
            {(
              [
                ['todos', t.tabs.todos, CheckSquare],
                ['jobs', t.tabs.jobs, CalendarClock],
                ['audit', t.tabs.audit, History],
                ['settings', t.tabs.settings, Settings],
              ] as const
            ).map(([k, lbl, Icon]) => (
              <button
                key={k}
                type="button"
                role="tab"
                aria-selected={tab === k}
                onClick={() => setTab(k)}
                className={`inline-flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-medium transition ${tab === k
                    ? 'bg-slate-900 text-white dark:bg-sky-600'
                    : 'text-slate-600 hover:bg-slate-100 dark:text-slate-300 dark:hover:bg-slate-800'
                  }`}
              >
                <Icon className="h-3.5 w-3.5" aria-hidden="true" />
                {lbl}
              </button>
            ))}
          </nav>
        </div>
        <button
          type="button"
          onClick={() => void handleQuickSync()}
          className="inline-flex items-center gap-1.5 rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700"
        >
          <RefreshCw className={`h-3.5 w-3.5 ${syncing ? 'animate-spin' : ''}`} aria-hidden="true" />
          {t.settings.syncNowBtn}
        </button>
      </header>

      {/* Main Content */}
      <main className="min-h-0 flex-1 overflow-y-auto px-5 py-4">
        {!snap && !error && (
          <div className="space-y-3" aria-busy="true">
            <div className="h-8 w-64 animate-pulse rounded bg-slate-200 dark:bg-slate-800" />
            <div className="h-32 animate-pulse rounded-lg bg-slate-200 dark:bg-slate-800" />
            <div className="h-32 animate-pulse rounded-lg bg-slate-200 dark:bg-slate-800" />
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

