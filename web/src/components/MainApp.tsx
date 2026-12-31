import { Database, RefreshCw } from 'lucide-react';
import { useEffect, useState } from 'react';
import { getDict, type Lang } from '../i18n';
import { formatShortTimestamp } from '../lib/format';
import {
  getSnapshot,
  onChanged,
  onOpenSmartIntake,
  onRunLog,
  setAppearance,
  syncNow,
  undoLast,
} from '../lib/host';
import { getSeasonalSpec } from '../lib/seasonal';
import { applyThemeToDom, type ResolvedTheme } from '../lib/theme';
import type { Snapshot, SyncReport, ThemeMode, UndoEntry } from '../types/api';
import { AuditTab } from './tabs/AuditTab';
import { JobsTab } from './tabs/JobsTab';
import { SettingsTab } from './tabs/SettingsTab';
import { TodosTab } from './tabs/TodosTab';
import { AppearanceMenu } from './ui/AppearanceMenu';
import { ErrorCard3Part } from './ui/ErrorCard3Part';
import { SeasonalFooterPill, SeasonalRibbon } from './ui/SeasonalChrome';
import { SmartIntakeModal } from './ui/SmartIntakeModal';
import { SyncStatusToast } from './ui/SyncStatusToast';
import { UndoToast } from './ui/UndoToast';

type TabKey = 'todos' | 'jobs' | 'audit' | 'settings';

// UX: Single-axis hairline shell supporting Light / Dark / INS Mode + offline Vietnamese Seasonal UI (zero polling timers).
export function MainApp() {
  const [snap, setSnap] = useState<Snapshot | null>(null);
  const [resolvedTheme, setResolvedTheme] = useState<ResolvedTheme>('dark');
  const [error, setError] = useState<string | null>(null);
  const [tab, setTab] = useState<TabKey>('todos');
  const [undo, setUndo] = useState<UndoEntry | null>(null);
  const [syncToast, setSyncToast] = useState<SyncReport | null>(null);
  const [liveLogs, setLiveLogs] = useState<Record<string, string[]>>({});
  const [syncing, setSyncing] = useState(false);
  const [intakeOpen, setIntakeOpen] = useState(false);
  const [settingsFocusSection, setSettingsFocusSection] = useState<'ai' | null>(null);

  const refresh = () => {
    void getSnapshot()
      .then((s) => {
        setSnap(s);
        setError(null);
        setResolvedTheme(applyThemeToDom(s.config.theme));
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
    const u3 = onOpenSmartIntake(() => {
      setTab('todos');
      setIntakeOpen(true);
    });
    // Zero-timer day rollover on focus/visibility return (UI_SEASONAL_EFFECTS.md §4.2).
    const onVisible = () => {
      if (document.visibilityState === 'visible') refresh();
    };
    window.addEventListener('focus', refresh);
    document.addEventListener('visibilitychange', onVisible);
    return () => {
      u1();
      u2();
      u3();
      window.removeEventListener('focus', refresh);
      document.removeEventListener('visibilitychange', onVisible);
    };
  }, []);

  useEffect(() => {
    if (snap?.config.theme !== 'system') return;
    const mq = window.matchMedia('(prefers-color-scheme: dark)');
    const onMedia = () => setResolvedTheme(applyThemeToDom('system'));
    mq.addEventListener('change', onMedia);
    return () => mq.removeEventListener('change', onMedia);
  }, [snap?.config.theme]);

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

  const lang: Lang = snap?.config.lang ?? 'vi';
  const t = getDict(lang);
  const seasonal = snap
    ? getSeasonalSpec({
        enabled: snap.config.seasonal_ui,
        todayVn: snap.todayVn,
        previewHoliday: snap.config.seasonal_preview,
        theme: resolvedTheme,
        lang,
      })
    : null;

  const handleAppearancePatch = (patch: {
    theme?: ThemeMode;
    lang?: Lang;
    seasonalUi?: boolean;
  }) => {
    // Live optimistic apply without losing active tab, scroll or form state (INS-02 / INS-07).
    if (patch.theme) setResolvedTheme(applyThemeToDom(patch.theme));
    setSnap((prev) =>
      prev
        ? {
            ...prev,
            config: {
              ...prev.config,
              ...(patch.theme ? { theme: patch.theme } : {}),
              ...(patch.lang ? { lang: patch.lang } : {}),
              ...(patch.seasonalUi !== undefined ? { seasonal_ui: patch.seasonalUi } : {}),
            },
          }
        : prev
    );
    void setAppearance(patch).catch(() => refresh());
  };

  const handleQuickSync = async () => {
    if (!snap?.dataDirValid) {
      setTab('settings');
      setSyncToast({
        provider: 'git',
        status: 'LOCAL_ONLY_NO_REMOTE',
        message_vi: getDict('vi').syncToast.needsSetupMsg,
        message_en: getDict('en').syncToast.needsSetupMsg,
        detail: '',
        files_committed: 0,
        imported_clusters: 0,
        imported_todos: 0,
        imported_jobs: 0,
        imported_runs: 0,
        timestamp_utc: new Date().toISOString(),
      });
      return;
    }
    setSyncing(true);
    try {
      const report = await syncNow();
      if (report) setSyncToast(report);
      refresh();
    } catch (e: unknown) {
      const errText = String(e);
      setSyncToast({
        provider: 'git',
        status: 'GIT_ERROR',
        message_vi: `${getDict('vi').syncToast.failedTitle}: ${errText}`,
        message_en: `${getDict('en').syncToast.failedTitle}: ${errText}`,
        detail: errText,
        files_committed: 0,
        imported_clusters: 0,
        imported_todos: 0,
        imported_jobs: 0,
        imported_runs: 0,
        timestamp_utc: new Date().toISOString(),
      });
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

  const isIns = resolvedTheme === 'ins';

  return (
    <div className="td-bg flex h-full w-full flex-col">
      {/* Compact 42px hairline header (navy chrome in INS Mode, seasonal 2px/3px bottom ribbon) */}
      <header
        className="td-chrome relative flex h-[42px] shrink-0 items-center justify-between gap-2 border-b px-3 sm:px-4"
        style={seasonal ? { backgroundImage: seasonal.headerWash } : undefined}
      >
        <div className="flex h-full min-w-0 items-center gap-3 sm:gap-5">
          <div className="flex shrink-0 items-center gap-1.5">
            <span
              className="h-2.5 w-2.5 rounded-sm"
              style={{ backgroundColor: 'var(--td-chrome-text)' }}
              aria-hidden="true"
            />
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
                  style={
                    active
                      ? {
                          borderBottomColor: 'var(--td-chrome-active-indicator)',
                          color: 'var(--td-chrome-text)',
                        }
                      : undefined
                  }
                  className={`inline-flex h-full shrink-0 items-center gap-1.5 whitespace-nowrap border-b-2 px-1.5 text-[12px] transition-colors focus:outline-none sm:px-2 ${
                    active
                      ? 'font-semibold'
                      : 'td-chrome-muted border-transparent font-medium hover:text-[color:var(--td-chrome-text)]'
                  }`}
                >
                  <span>{item.label}</span>
                  {item.badge !== undefined && item.badge > 0 && (
                    <span
                      className={`font-mono text-[10px] tabular-nums ${
                        item.key === 'audit'
                          ? isIns
                            ? 'font-semibold text-amber-300'
                            : 'font-semibold text-amber-600 dark:text-amber-400'
                          : 'td-chrome-muted'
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

        <div className="flex shrink-0 items-center gap-2">
          {snap && (
            <span className="td-chrome-muted hidden font-mono text-[11px] tabular-nums md:inline">
              {snap.nowVn} · {snap.nowLocal}
            </span>
          )}
          {snap && (
            <AppearanceMenu
              theme={snap.config.theme}
              lang={lang}
              seasonalUi={snap.config.seasonal_ui}
              t={t}
              onChangeTheme={(next) => handleAppearancePatch({ theme: next })}
              onChangeLang={(next) => handleAppearancePatch({ lang: next })}
              onToggleSeasonal={(next) => handleAppearancePatch({ seasonalUi: next })}
            />
          )}
          <button
            type="button"
            onClick={() => void handleQuickSync()}
            title={t.settings.syncNowBtn}
            aria-label={t.settings.syncNowBtn}
            className="td-chrome-btn inline-flex h-[26px] shrink-0 items-center gap-1.5 whitespace-nowrap rounded border px-2 text-[11px] font-medium focus:outline-none"
          >
            <RefreshCw
              className={`h-3 w-3 ${syncing ? 'animate-spin' : ''}`}
              aria-hidden="true"
            />
            <span className="hidden sm:inline">{t.settings.syncNowBtn}</span>
          </button>
        </div>

        <SeasonalRibbon spec={seasonal} />
      </header>

      {/* Main content canvas — Settings uses full-bleed 2-pane split view */}
      <main
        className={
          tab === 'settings' && snap
            ? 'min-h-0 flex-1 overflow-hidden'
            : 'min-h-0 flex-1 overflow-y-auto px-3 py-3 sm:px-5 sm:py-3.5'
        }
      >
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
          <TodosTab
            snap={snap}
            t={t}
            onRefresh={refresh}
            onUndoCreated={setUndo}
            onOpenIntake={() => setIntakeOpen(true)}
          />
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
        {snap && tab === 'settings' && (
          <SettingsTab
            snap={snap}
            t={t}
            onRefresh={refresh}
            onAppearanceChange={handleAppearancePatch}
            focusSection={settingsFocusSection}
            onFocusSectionHandled={() => setSettingsFocusSection(null)}
          />
        )}
      </main>

      {/* Real SQLite + Private Hub live status strip + Seasonal greeting pill */}
      {snap && (
        <footer
          className="td-chrome flex h-[28px] shrink-0 items-center justify-between gap-2 border-t px-3 font-mono text-[10px] tabular-nums sm:px-4"
          style={seasonal ? { backgroundImage: `linear-gradient(90deg, ${seasonal.footerWash}, ${seasonal.footerWash})` } : undefined}
        >
          <div className="td-chrome-muted flex min-w-0 items-center gap-2 truncate">
            <Database className="h-3 w-3 shrink-0" aria-hidden="true" />
            <span className="truncate">
              SQLite WAL · {snap.counts.total_open} {t.footer.openLabel} · {snap.jobs.length}{' '}
              {t.footer.jobsLabel}
            </span>
            <span className="hidden opacity-50 sm:inline">|</span>
            <button
              type="button"
              onClick={() => setTab('settings')}
              className="hidden truncate hover:underline sm:inline"
            >
              {snap.dataDirValid
                ? `${snap.config.data_dir} (${snap.lastSync?.status ?? 'READY'})`
                : t.footer.localOnly}
            </button>
          </div>
          <div className="flex shrink-0 items-center gap-2">
            <SeasonalFooterPill spec={seasonal} />
            {snap.lastSync && (
              <span className="td-chrome-muted hidden md:inline">
                {formatShortTimestamp(snap.lastSync.timestamp_utc, lang)}
              </span>
            )}
            <span className="td-chrome-muted">{snap.config.machine_role}</span>
          </div>
        </footer>
      )}

      {syncToast && (
        <SyncStatusToast
          report={syncToast}
          lang={lang}
          openSettingsLabel={t.syncToast.openSettings}
          closeLabel={t.common.close}
          offsetAboveUndo={!!undo}
          onOpenSettings={() => {
            setTab('settings');
            setSyncToast(null);
          }}
          onClose={() => setSyncToast(null)}
        />
      )}

      {snap && (
        <SmartIntakeModal
          open={intakeOpen}
          snap={snap}
          t={t}
          onClose={() => setIntakeOpen(false)}
          onOpenSettings={() => {
            setIntakeOpen(false);
            setSettingsFocusSection('ai');
            setTab('settings');
          }}
          onRefresh={refresh}
          onUndoCreated={setUndo}
        />
      )}

      {undo && (
        <UndoToast
          label={lang === 'vi' ? undo.label_vi : undo.label_en}
          undoText={t.common.undo}
          closeLabel={t.common.close}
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
