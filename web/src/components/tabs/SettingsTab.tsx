import {
  AlertTriangle,
  Check,
  Copy,
  GitBranch,
  Plus,
  Power,
  RefreshCw,
  Save,
  ShieldCheck,
  SlidersHorizontal,
  Terminal,
  Trash2,
  Undo2,
  Wifi,
} from 'lucide-react';
import { useEffect, useState } from 'react';
import type { TranslationDict } from '../../i18n/vi';
import {
  clearAiApiKey,
  cloneAndConnectHub,
  copyToClipboard,
  exportAiProfileCode,
  getLocalApiInfo,
  getLocalVars,
  getSyncJoinCode,
  openLocalPath,
  parseAiProfileCode,
  parseSyncJoinCode,
  quitApp,
  rotateLocalApiToken,
  saveAiApiKey,
  saveAiConfig,
  saveLocalVars,
  saveSettings,
  setRemoteUrl,
  syncNow,
  testAiConnection,
} from '../../lib/host';
import { ALL_HOLIDAYS } from '../../lib/seasonal';
import type {
  AiHealthReport,
  AppConfig,
  LocalApiInfo,
  LocalVars,
  Snapshot,
  SyncDiagnostics,
  SyncJoinInfo,
  SyncReport,
} from '../../types/api';
import { ErrorCard3Part } from '../ui/ErrorCard3Part';
import { PathField } from '../ui/PathField';

interface SettingsTabProps {
  snap: Snapshot;
  t: TranslationDict;
  onRefresh: () => void;
  onAppearanceChange?: (patch: {
    theme?: AppConfig['theme'];
    lang?: AppConfig['lang'];
    seasonalUi?: boolean;
  }) => void;
  focusSection?: 'ai' | null;
  onFocusSectionHandled?: () => void;
}

type SettingsSection = 'ai' | 'appearance' | 'sync' | 'api';

// UX: Full-canvas 2-pane desktop Settings (Linear/VS Code style):
// Left navigation rail with live status indicators + spacious right key-value rows (zero card-ception, zero clipping).
export function SettingsTab({
  snap,
  t,
  onRefresh,
  onAppearanceChange,
  focusSection,
  onFocusSectionHandled,
}: SettingsTabProps) {
  const [activeSection, setActiveSection] = useState<SettingsSection>('ai');
  const [draft, setDraft] = useState<AppConfig>(snap.config);
  const [remoteDraft, setRemoteDraft] = useState(snap.remoteUrl ?? '');
  const [varsState, setVarsState] = useState<LocalVars>({
    machine_role: snap.config.machine_role,
    machine_name: snap.config.machine_name,
    vars: {},
  });
  const [newVarKey, setNewVarKey] = useState('');
  const [newVarVal, setNewVarVal] = useState('');
  const [syncing, setSyncing] = useState(false);
  const [syncResult, setSyncResult] = useState<SyncReport | null>(snap.lastSync);
  const [savedNotice, setSavedNotice] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  // TD1:... Sync Join Code state
  const [joinInfo, setJoinInfo] = useState<SyncJoinInfo | null>(null);
  const [joinLoading, setJoinLoading] = useState(false);
  const [joinError, setJoinError] = useState<string | null>(null);
  const [copiedCode, setCopiedCode] = useState(false);
  const [copiedCmd, setCopiedCmd] = useState(false);

  // Clone 1-click panel state
  const [cloneCodeOrUrl, setCloneCodeOrUrl] = useState('');
  const [cloneTargetDir, setCloneTargetDir] = useState('');
  const [cloneRole, setCloneRole] = useState('personal-pc');
  const [cloneRoleTouched, setCloneRoleTouched] = useState(false);
  const [cloneMachineName, setCloneMachineName] = useState(snap.config.machine_name || 'MY-PC');
  const [parsedJoin, setParsedJoin] = useState<SyncJoinInfo | null>(null);
  const [parseError, setParseError] = useState<string | null>(null);
  const [cloning, setCloning] = useState(false);
  const [cloneError, setCloneError] = useState<string | null>(null);
  const [cloneSuccess, setCloneSuccess] = useState(false);

  // Local AI (NDA-safe) state
  const [aiCodeInput, setAiCodeInput] = useState('');
  const [aiKeyInput, setAiKeyInput] = useState('');
  const [aiBusy, setAiBusy] = useState(false);
  const [aiKeyBusy, setAiKeyBusy] = useState(false);
  const [aiTesting, setAiTesting] = useState(false);
  const [aiCopiedCode, setAiCopiedCode] = useState(false);
  const [aiNotice, setAiNotice] = useState<string | null>(null);
  const [aiError, setAiError] = useState<string | null>(null);
  const [aiHealth, setAiHealth] = useState<AiHealthReport | null>(null);

  // Local Agent API (127.0.0.1) state
  const [localApiInfo, setLocalApiInfo] = useState<LocalApiInfo | null>(null);
  const [apiCopiedUrl, setApiCopiedUrl] = useState(false);
  const [apiCopiedToken, setApiCopiedToken] = useState(false);
  const [apiCopiedExample, setApiCopiedExample] = useState(false);
  const [apiCopiedMcp, setApiCopiedMcp] = useState(false);
  const [apiRotating, setApiRotating] = useState(false);
  const [apiNotice, setApiNotice] = useState<string | null>(null);
  const [apiError, setApiError] = useState<string | null>(null);

  const diag: SyncDiagnostics = snap.syncDiagnostics ?? {
    data_dir_valid: snap.dataDirValid,
    has_git_dir: snap.dataDirValid,
    has_remote: !!snap.remoteUrl,
    has_upstream:
      snap.lastSync?.status === 'SYNCED' || snap.lastSync?.status === 'NO_CHANGES',
    branch: 'main',
    remote_url: snap.remoteUrl,
    git_available: true,
    gh_available: false,
    missing_local_vars: [],
  };

  useEffect(() => {
    setDraft(snap.config);
    setRemoteDraft(snap.remoteUrl ?? '');
    setSyncResult(snap.lastSync);
  }, [snap.config, snap.remoteUrl, snap.lastSync]);

  useEffect(() => {
    void getLocalVars().then(setVarsState).catch(() => {});
  }, [snap.config.data_dir]);

  useEffect(() => {
    let cancelled = false;
    void getLocalApiInfo(false)
      .then((info) => {
        if (!cancelled) setLocalApiInfo(info);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [snap.config.local_api_enabled, snap.config.local_api_port, snap.localApiPort]);

  useEffect(() => {
    if (focusSection === 'ai') {
      setActiveSection('ai');
      onFocusSectionHandled?.();
    }
  }, [focusSection, onFocusSectionHandled]);

  useEffect(() => {
    if (!diag.has_remote) {
      setJoinInfo(null);
      setJoinError(null);
      return;
    }
    let cancelled = false;
    setJoinLoading(true);
    setJoinError(null);
    void getSyncJoinCode()
      .then((info) => {
        if (!cancelled) setJoinInfo(info);
      })
      .catch((e: unknown) => {
        if (!cancelled) setJoinError(String(e));
      })
      .finally(() => {
        if (!cancelled) setJoinLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [diag.has_remote, snap.remoteUrl, snap.config.data_dir]);

  useEffect(() => {
    const raw = cloneCodeOrUrl.trim();
    if (!raw || !raw.startsWith('TD1:')) {
      setParsedJoin(null);
      setParseError(null);
      return;
    }
    let cancelled = false;
    void parseSyncJoinCode(raw)
      .then((info) => {
        if (!cancelled) {
          setParsedJoin(info);
          setParseError(null);
          if (!cloneRoleTouched && info.suggestedRole) {
            setCloneRole(info.suggestedRole);
          }
        }
      })
      .catch((e: unknown) => {
        if (!cancelled) {
          setParsedJoin(null);
          setParseError(String(e));
        }
      });
    return () => {
      cancelled = true;
    };
  }, [cloneCodeOrUrl, cloneRoleTouched]);

  const isDirty = JSON.stringify(draft) !== JSON.stringify(snap.config);
  const isAiDirty = JSON.stringify(draft.ai) !== JSON.stringify(snap.config.ai);

  const setAiField = (patch: Partial<AppConfig['ai']>) => {
    setDraft((prev) => ({
      ...prev,
      ai: { ...prev.ai, ...patch },
    }));
  };

  const hasNgrokHeader = Object.keys(draft.ai.custom_headers ?? {}).some(
    (k) => k.toLowerCase() === 'ngrok-skip-browser-warning'
  );

  const handleToggleNgrokHeader = (checked: boolean) => {
    const next: Record<string, string> = {};
    for (const [k, v] of Object.entries(draft.ai.custom_headers ?? {})) {
      if (k.toLowerCase() !== 'ngrok-skip-browser-warning') next[k] = v;
    }
    if (checked) next['ngrok-skip-browser-warning'] = '1';
    setAiField({ custom_headers: next });
  };

  const hasAiEndpoint = Boolean(
    draft.ai.lan_base_url?.trim() || draft.ai.wan_base_url?.trim()
  );

  const handleSaveAiConfig = async () => {
    setAiBusy(true);
    setAiError(null);
    setAiNotice(null);
    try {
      const cleaned = {
        ...draft.ai,
        lan_base_url: draft.ai.lan_base_url?.trim() || null,
        wan_base_url: draft.ai.wan_base_url?.trim() || null,
        model: draft.ai.model.trim(),
        profile_name: draft.ai.profile_name.trim(),
      };
      await saveAiConfig(cleaned);
      setAiNotice(t.settings.aiSavedConfigOk);
      onRefresh();
    } catch (e: unknown) {
      setAiError(String(e));
    } finally {
      setAiBusy(false);
    }
  };

  const handleApplyAiProfileCode = async () => {
    const raw = aiCodeInput.trim();
    if (!raw) return;
    setAiBusy(true);
    setAiError(null);
    setAiNotice(null);
    try {
      const parsed = await parseAiProfileCode(raw);
      const nextAi = {
        ...draft.ai,
        profile_name: parsed.profileName || draft.ai.profile_name,
        lan_base_url: parsed.lanBaseUrl,
        wan_base_url: parsed.wanBaseUrl,
        model: parsed.model,
        custom_headers: parsed.customHeaders ?? {},
        private_ai_only: parsed.privateAiOnly,
        from_sidecar: false,
      };
      setDraft((prev) => ({ ...prev, ai: nextAi }));
      await saveAiConfig(nextAi);
      setAiCodeInput('');
      setAiNotice(t.settings.aiAppliedCodeOk);
      onRefresh();
    } catch (e: unknown) {
      setAiError(String(e));
    } finally {
      setAiBusy(false);
    }
  };

  const handleExportAiProfileCode = async () => {
    setAiError(null);
    try {
      const info = await exportAiProfileCode();
      const ok = await copyToClipboard(info.code);
      if (ok) {
        setAiCopiedCode(true);
        window.setTimeout(() => setAiCopiedCode(false), 2000);
      }
    } catch (e: unknown) {
      setAiError(String(e));
    }
  };

  const handleSaveAiKey = async () => {
    const trimmed = aiKeyInput.trim();
    if (!trimmed) return;
    setAiKeyBusy(true);
    setAiError(null);
    setAiNotice(null);
    try {
      await saveAiApiKey(trimmed);
      setAiKeyInput('');
      setAiNotice(t.settings.aiKeySavedNotice);
      onRefresh();
    } catch (e: unknown) {
      setAiError(String(e));
    } finally {
      setAiKeyBusy(false);
    }
  };

  const handleClearAiKey = async () => {
    setAiKeyBusy(true);
    setAiError(null);
    setAiNotice(null);
    try {
      await clearAiApiKey();
      setAiNotice(t.settings.aiKeyClearedNotice);
      onRefresh();
    } catch (e: unknown) {
      setAiError(String(e));
    } finally {
      setAiKeyBusy(false);
    }
  };

  const handleTestAiConnection = async () => {
    setAiTesting(true);
    setAiError(null);
    try {
      if (isAiDirty) {
        await saveAiConfig({
          ...draft.ai,
          lan_base_url: draft.ai.lan_base_url?.trim() || null,
          wan_base_url: draft.ai.wan_base_url?.trim() || null,
          model: draft.ai.model.trim(),
          profile_name: draft.ai.profile_name.trim(),
        });
        onRefresh();
      }
      const rep = await testAiConnection();
      setAiHealth(rep);
    } catch (e: unknown) {
      setAiError(String(e));
    } finally {
      setAiTesting(false);
    }
  };

  const activeApiBaseUrl = localApiInfo?.baseUrl ?? snap.localApiBaseUrl;
  const activeApiDiscoveryPath =
    localApiInfo?.discoveryPath ?? snap.localApiDiscoveryPath;
  const localApiExampleSnippet = [
    '$f = "$env:LOCALAPPDATA\\TaskDock\\local-api.json"',
    '$api = Get-Content $f | ConvertFrom-Json',
    '$hdr = @{ Authorization = "Bearer $($api.token)" }',
    'Invoke-RestMethod "$($api.base_url)/summary" -Headers $hdr',
    '',
    `curl -H "Authorization: Bearer <TOKEN>" \\`,
    `  "${activeApiBaseUrl ?? 'http://127.0.0.1:47821/v1'}/summary"`,
  ].join('\n');

  const mcpConfigSnippet = JSON.stringify(
    {
      mcpServers: {
        taskdock: {
          command: '%LOCALAPPDATA%\\Programs\\TaskDock\\taskdock-cli.exe',
          args: ['mcp'],
        },
      },
    },
    null,
    2
  );

  const handleCopyMcpConfig = async () => {
    const ok = await copyToClipboard(mcpConfigSnippet);
    if (ok) {
      setApiCopiedMcp(true);
      window.setTimeout(() => setApiCopiedMcp(false), 2000);
    }
  };

  const handleCopyApiUrl = async () => {
    if (!activeApiBaseUrl) return;
    const ok = await copyToClipboard(activeApiBaseUrl);
    if (ok) {
      setApiCopiedUrl(true);
      window.setTimeout(() => setApiCopiedUrl(false), 2000);
    }
  };

  const handleCopyApiToken = async () => {
    setApiError(null);
    try {
      const info = await getLocalApiInfo(true);
      setLocalApiInfo({ ...info, token: null });
      if (info.token) {
        const ok = await copyToClipboard(info.token);
        if (ok) {
          setApiCopiedToken(true);
          window.setTimeout(() => setApiCopiedToken(false), 2000);
        }
      }
    } catch (e: unknown) {
      setApiError(String(e));
    }
  };

  const handleRotateApiToken = async () => {
    setApiRotating(true);
    setApiError(null);
    setApiNotice(null);
    try {
      const info = await rotateLocalApiToken();
      setLocalApiInfo({ ...info, token: null });
      setApiNotice(t.settings.localApiTokenRotated);
      onRefresh();
    } catch (e: unknown) {
      setApiError(String(e));
    } finally {
      setApiRotating(false);
    }
  };

  const handleCopyApiExample = async () => {
    const ok = await copyToClipboard(localApiExampleSnippet);
    if (ok) {
      setApiCopiedExample(true);
      window.setTimeout(() => setApiCopiedExample(false), 2000);
    }
  };

  const handleSaveSettings = async () => {
    setErrorMsg(null);
    try {
      await saveSettings(draft);
      setSavedNotice(true);
      window.setTimeout(() => setSavedNotice(false), 2500);
      onRefresh();
    } catch (e: unknown) {
      setErrorMsg(String(e));
    }
  };

  const handleSaveRemote = async () => {
    setErrorMsg(null);
    try {
      await setRemoteUrl(remoteDraft.trim());
      onRefresh();
    } catch (e: unknown) {
      setErrorMsg(String(e));
    }
  };

  const handleSyncNow = async () => {
    setSyncing(true);
    setErrorMsg(null);
    try {
      const rep = await syncNow();
      setSyncResult(rep);
      onRefresh();
    } catch (e: unknown) {
      setErrorMsg(String(e));
    } finally {
      setSyncing(false);
    }
  };

  const handleAddVar = () => {
    const k = newVarKey.trim();
    if (!k) return;
    setVarsState((prev) => ({ ...prev, vars: { ...prev.vars, [k]: newVarVal.trim() } }));
    setNewVarKey('');
    setNewVarVal('');
  };

  const handleSaveVars = async () => {
    setErrorMsg(null);
    try {
      await saveLocalVars(varsState);
      setSavedNotice(true);
      window.setTimeout(() => setSavedNotice(false), 2000);
      onRefresh();
    } catch (e: unknown) {
      setErrorMsg(String(e));
    }
  };

  const handleCopyJoinCode = async () => {
    if (!joinInfo) return;
    const ok = await copyToClipboard(joinInfo.code);
    if (ok) {
      setCopiedCode(true);
      window.setTimeout(() => setCopiedCode(false), 2000);
    }
  };

  const fallbackPowerShellCmd = joinInfo
    ? `git clone -b ${joinInfo.branch} "${joinInfo.remoteUrl}" "C:\\Users\\you\\TaskDock-Data"`
    : '';

  const handleCopyFallbackCmd = async () => {
    if (!fallbackPowerShellCmd) return;
    const ok = await copyToClipboard(fallbackPowerShellCmd);
    if (ok) {
      setCopiedCmd(true);
      window.setTimeout(() => setCopiedCmd(false), 2000);
    }
  };

  const handleCloneSubmit = async (e?: React.FormEvent) => {
    e?.preventDefault();
    if (!cloneCodeOrUrl.trim() || !cloneTargetDir.trim()) return;
    setCloning(true);
    setCloneError(null);
    setCloneSuccess(false);
    try {
      const rep = await cloneAndConnectHub({
        codeOrUrl: cloneCodeOrUrl.trim(),
        targetDir: cloneTargetDir.trim(),
        machineRole: cloneRole,
        machineName: cloneMachineName.trim() || snap.config.machine_name || 'MY-PC',
      });
      setSyncResult(rep);
      setCloneSuccess(true);
      onRefresh();
    } catch (err: unknown) {
      setCloneError(String(err));
    } finally {
      setCloning(false);
    }
  };

  const step1Ok = diag.data_dir_valid && diag.has_git_dir;
  const step2Ok = diag.has_remote;
  const step3Ok =
    diag.git_available &&
    step1Ok &&
    step2Ok &&
    (diag.has_upstream ||
      snap.lastSync?.status === 'SYNCED' ||
      snap.lastSync?.status === 'NO_CHANGES');

  const apiRunning = localApiInfo?.running ?? Boolean(snap.localApiPort);
  const activePort = localApiInfo?.port ?? snap.localApiPort ?? draft.local_api_port;

  const themeBadge =
    draft.theme === 'ins'
      ? 'INS'
      : draft.theme === 'dark'
        ? 'Dark'
        : draft.theme === 'light'
          ? 'Light'
          : 'Auto';

  const navItems: Array<{
    key: SettingsSection;
    label: string;
    icon: typeof ShieldCheck;
    badge: string;
    badgeTone: 'ok' | 'warn' | 'muted';
  }> = [
    {
      key: 'ai',
      label: t.settings.navAi,
      icon: ShieldCheck,
      badge: snap.aiHasApiKey ? 'DPAPI ✓' : t.settings.navStatusMissingKey,
      badgeTone: snap.aiHasApiKey ? 'ok' : 'warn',
    },
    {
      key: 'appearance',
      label: t.settings.navAppearance,
      icon: SlidersHorizontal,
      badge: themeBadge,
      badgeTone: 'muted',
    },
    {
      key: 'sync',
      label: t.settings.navSync,
      icon: GitBranch,
      badge: step3Ok ? '✓' : t.settings.navStatusLocal,
      badgeTone: step3Ok ? 'ok' : 'muted',
    },
    {
      key: 'api',
      label: t.settings.navLocalApi,
      icon: Terminal,
      badge: apiRunning ? `:${activePort}` : t.common.off,
      badgeTone: apiRunning ? 'ok' : 'muted',
    },
  ];

  const badgeToneClass = (tone: 'ok' | 'warn' | 'muted') =>
    tone === 'ok'
      ? 'text-emerald-700 dark:text-emerald-400'
      : tone === 'warn'
        ? 'text-amber-700 dark:text-amber-300'
        : 'td-muted';

  return (
    <div className="flex h-full min-h-0 flex-col md:flex-row">
      {/* Left Navigation Rail (full-height desktop sidebar, compact horizontal strip on mobile) */}
      <aside className="td-border td-surface-subtle flex shrink-0 flex-col justify-between border-b md:w-60 md:border-b-0 md:border-r">
        <div className="p-2 md:p-3">
          <div className="td-muted hidden px-2.5 pb-2 pt-1 text-[10px] font-semibold uppercase tracking-wider md:block">
            {t.tabs.settings}
          </div>
          <nav
            aria-label={t.tabs.settings}
            className="td-no-scrollbar flex gap-1 overflow-x-auto md:flex-col md:overflow-visible"
          >
            {navItems.map((item) => {
              const Icon = item.icon;
              const active = activeSection === item.key;
              return (
                <button
                  key={item.key}
                  type="button"
                  data-settings-nav={item.key}
                  aria-current={active ? 'page' : undefined}
                  onClick={() => setActiveSection(item.key)}
                  className={`flex shrink-0 items-center justify-between gap-2 rounded-md px-2.5 py-2 text-left text-[12.5px] transition-colors md:w-full ${
                    active
                      ? 'bg-black/[0.08] font-semibold text-[color:var(--td-text)] dark:bg-white/[0.1]'
                      : 'td-muted hover:bg-black/[0.04] hover:text-[color:var(--td-text)] dark:hover:bg-white/[0.05]'
                  }`}
                >
                  <span className="flex min-w-0 items-center gap-2">
                    <Icon className="h-3.5 w-3.5 shrink-0" aria-hidden="true" />
                    <span className="truncate">{item.label}</span>
                  </span>
                  <span
                    className={`hidden shrink-0 font-mono text-[10px] font-medium md:inline ${badgeToneClass(item.badgeTone)}`}
                  >
                    {item.badge}
                  </span>
                </button>
              );
            })}
          </nav>
        </div>

        <div className="td-border hidden border-t p-3 md:block">
          <button
            type="button"
            onClick={() => void quitApp()}
            className="flex w-full items-center justify-center gap-1.5 rounded-md border border-red-500/30 px-2.5 py-1.5 text-[11.5px] font-medium text-red-700 transition-colors hover:bg-red-500/10 dark:text-red-300"
          >
            <Power className="h-3.5 w-3.5" aria-hidden="true" />
            <span>{t.settings.quitApp}</span>
          </button>
        </div>
      </aside>

      {/* Right Spacious Detail Canvas */}
      <div className="relative min-h-0 min-w-0 flex-1 overflow-y-auto px-5 py-5 sm:px-8 sm:py-6 lg:px-10">
        <div className="max-w-4xl pb-20 text-xs">
          {errorMsg && (
            <div className="mb-4">
              <ErrorCard3Part
                title={t.common.errorTitle}
                cause={errorMsg}
                actionLabel={t.common.close}
                onAction={() => setErrorMsg(null)}
              />
            </div>
          )}

          {savedNotice && (
            <div
              role="status"
              className="td-border mb-4 border-l-2 border-l-emerald-600 px-3 py-1.5 text-[12px] font-medium text-emerald-700 dark:text-emerald-300"
            >
              {t.settings.savedOk}
            </div>
          )}

          {/* PANE 1: AI NỘI BỘ (NDA-SAFE TASK INTAKE) */}
          {activeSection === 'ai' && (
            <section id="settings-ai" data-settings-ai="true">
              <div className="td-border flex items-start justify-between gap-4 border-b pb-4">
                <div className="min-w-0">
                  <h2 className="text-[15px] font-semibold tracking-tight">
                    {t.settings.aiSection}
                  </h2>
                  <p className="td-muted mt-1 text-[12px]">{t.settings.aiNote}</p>
                </div>
                <button
                  type="button"
                  data-ai-test-btn="true"
                  disabled={aiTesting || !hasAiEndpoint}
                  onClick={() => void handleTestAiConnection()}
                  className="td-surface td-border inline-flex shrink-0 items-center gap-1.5 rounded-md border px-3 py-1.5 text-[12px] font-medium hover:bg-black/5 disabled:opacity-40 dark:hover:bg-white/5"
                >
                  <Wifi className={`h-3.5 w-3.5 ${aiTesting ? 'animate-pulse' : ''}`} aria-hidden="true" />
                  <span>{aiTesting ? t.settings.aiTestingBtn : t.settings.aiTestBtn}</span>
                </button>
              </div>

              <div className="divide-y divide-[var(--td-border)]">
                {/* Row 1: Active Profile & Health Readout */}
                <div className="grid grid-cols-1 gap-2 py-4 sm:grid-cols-[200px_minmax(0,1fr)] sm:items-start sm:gap-6">
                  <div className="text-[12.5px] font-medium">{t.settings.rowAiStatus}</div>
                  <div className="min-w-0 space-y-1.5">
                    <div className="flex items-center gap-2 text-[12.5px] font-medium">
                      <span
                        className={`h-2 w-2 shrink-0 rounded-full ${
                          draft.ai.private_ai_only
                            ? 'bg-emerald-600 dark:bg-emerald-400'
                            : 'bg-amber-500'
                        }`}
                      />
                      <span className="min-w-0 truncate">
                        {draft.ai.profile_name || t.settings.aiProfileNamePlaceholder}
                      </span>
                    </div>
                    <div className="td-muted flex flex-wrap items-center gap-x-2 gap-y-0.5 font-mono text-[11px]">
                      <span>{draft.ai.model || t.settings.aiModelPlaceholder}</span>
                      <span>·</span>
                      <span
                        className={
                          draft.ai.private_ai_only
                            ? 'text-emerald-700 dark:text-emerald-400'
                            : 'text-amber-700 dark:text-amber-300'
                        }
                      >
                        {draft.ai.private_ai_only
                          ? t.settings.aiBadgePrivateOnly
                          : t.settings.aiBadgeCustomCloud}
                      </span>
                      {draft.ai.from_sidecar && (
                        <>
                          <span>·</span>
                          <span>{t.settings.aiBadgeSidecar}</span>
                        </>
                      )}
                    </div>
                    {aiHealth && (
                      <div
                        role="status"
                        data-ai-health-result="true"
                        className={`mt-2 flex flex-wrap items-center gap-x-2 gap-y-0.5 border-l-2 pl-2.5 font-mono text-[11px] ${
                          aiHealth.ok
                            ? 'border-l-emerald-500 text-emerald-700 dark:text-emerald-400'
                            : 'border-l-red-500 text-red-700 dark:text-red-400'
                        }`}
                      >
                        <span className="font-semibold uppercase">
                          {aiHealth.endpointKind !== 'none' ? aiHealth.endpointKind : 'ERR'}
                        </span>
                        <span>{aiHealth.latencyMs} ms</span>
                        <span>· {aiHealth.modelFound ? t.settings.aiModelReady : t.settings.aiModelNotFound}</span>
                        <span className="font-sans">
                          — {snap.config.lang === 'vi' ? aiHealth.messageVi : aiHealth.messageEn}
                        </span>
                        {aiHealth.requestId && <span className="td-muted">({aiHealth.requestId})</span>}
                      </div>
                    )}
                    {aiNotice && (
                      <p role="status" className="text-[11.5px] font-medium text-emerald-700 dark:text-emerald-400">
                        {aiNotice}
                      </p>
                    )}
                    {aiError && (
                      <ErrorCard3Part
                        title={t.settings.aiTestErrorTitle}
                        cause={aiError}
                        actionLabel={t.common.close}
                        onAction={() => setAiError(null)}
                      />
                    )}
                  </div>
                </div>

                {/* Row 2: Personal API Key (DPAPI) */}
                <div className="grid grid-cols-1 gap-2 py-4 sm:grid-cols-[200px_minmax(0,1fr)] sm:items-start sm:gap-6">
                  <div>
                    <div className="text-[12.5px] font-medium">
                      {t.settings.aiKeyLabel.split('(')[0].trim()}
                    </div>
                    <div
                      className={`mt-0.5 font-mono text-[10.5px] font-medium ${
                        snap.aiHasApiKey
                          ? 'text-emerald-700 dark:text-emerald-400'
                          : 'text-amber-700 dark:text-amber-300'
                      }`}
                    >
                      {snap.aiHasApiKey ? t.settings.aiBadgeKeySaved : t.settings.aiBadgeKeyMissing}
                    </div>
                  </div>
                  <div className="min-w-0 space-y-1.5">
                    <div className="flex items-center gap-2">
                      <input
                        type="password"
                        autoComplete="off"
                        data-ai-key-input="true"
                        value={aiKeyInput}
                        onChange={(e) => setAiKeyInput(e.target.value)}
                        placeholder={
                          snap.aiHasApiKey
                            ? t.settings.aiKeyReplacePlaceholder
                            : t.settings.aiKeyPlaceholder
                        }
                        aria-label={t.settings.aiKeyLabel}
                        className="td-surface td-border min-w-0 flex-1 rounded-md border px-2.5 py-1.5 font-mono text-[11.5px] placeholder:text-[#8b94a3] focus:border-[var(--td-focus)] focus:outline-none"
                      />
                      <button
                        type="button"
                        disabled={aiKeyBusy || !aiKeyInput.trim()}
                        onClick={() => void handleSaveAiKey()}
                        className="td-surface td-border shrink-0 rounded-md border px-3 py-1.5 text-[11.5px] font-medium hover:bg-black/5 disabled:opacity-40 dark:hover:bg-white/5"
                      >
                        {t.settings.aiSaveKeyBtn}
                      </button>
                      {snap.aiHasApiKey && (
                        <button
                          type="button"
                          disabled={aiKeyBusy}
                          onClick={() => void handleClearAiKey()}
                          className="td-muted shrink-0 rounded-md px-2.5 py-1.5 text-[11.5px] hover:bg-red-500/10 hover:text-red-700 dark:hover:text-red-300"
                        >
                          {t.settings.aiClearKeyBtn}
                        </button>
                      )}
                    </div>
                    <p className="td-muted text-[11px] leading-relaxed">{t.settings.aiKeyHint}</p>
                  </div>
                </div>

                {/* Row 3: Team Profile Code (TDAI1:...) */}
                <div className="grid grid-cols-1 gap-2 py-4 sm:grid-cols-[200px_minmax(0,1fr)] sm:items-start sm:gap-6">
                  <div>
                    <div className="text-[12.5px] font-medium">
                      {t.settings.aiProfileCodeLabel.split('(')[0].trim()}
                    </div>
                    <div className="td-muted mt-0.5 font-mono text-[10.5px]">TDAI1:...</div>
                  </div>
                  <div className="flex flex-wrap items-center gap-2">
                    <input
                      value={aiCodeInput}
                      onChange={(e) => setAiCodeInput(e.target.value)}
                      placeholder={t.settings.aiProfileCodePlaceholder}
                      aria-label={t.settings.aiProfileCodeLabel}
                      className="td-surface td-border min-w-0 flex-1 rounded-md border px-2.5 py-1.5 font-mono text-[11.5px] placeholder:text-[#8b94a3] focus:border-[var(--td-focus)] focus:outline-none"
                    />
                    <button
                      type="button"
                      disabled={aiBusy || !aiCodeInput.trim()}
                      onClick={() => void handleApplyAiProfileCode()}
                      className="td-surface td-border shrink-0 rounded-md border px-3 py-1.5 text-[11.5px] font-medium hover:bg-black/5 disabled:opacity-40 dark:hover:bg-white/5"
                    >
                      {t.settings.aiApplyCodeBtn}
                    </button>
                    <button
                      type="button"
                      disabled={aiBusy || !hasAiEndpoint}
                      onClick={() => void handleExportAiProfileCode()}
                      className="td-surface td-border inline-flex shrink-0 items-center gap-1.5 rounded-md border px-2.5 py-1.5 text-[11.5px] font-medium hover:bg-black/5 disabled:opacity-40 dark:hover:bg-white/5"
                    >
                      {aiCopiedCode ? (
                        <Check className="h-3.5 w-3.5 text-emerald-600" />
                      ) : (
                        <Copy className="h-3.5 w-3.5" />
                      )}
                      <span>{aiCopiedCode ? t.settings.aiExportedCode : t.settings.aiExportCodeBtn}</span>
                    </button>
                  </div>
                </div>

                {/* Row 4: Server Endpoints & Cloud Guard */}
                <div className="grid grid-cols-1 gap-2 py-4 sm:grid-cols-[200px_minmax(0,1fr)] sm:items-start sm:gap-6">
                  <div>
                    <div className="text-[12.5px] font-medium">{t.settings.rowAiServer}</div>
                    <p className="td-muted mt-0.5 text-[11px]">LAN → WAN · /v1</p>
                  </div>
                  <div className="min-w-0 space-y-3">
                    <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                      <div>
                        <label className="td-muted mb-1 block text-[11px]">
                          {t.settings.aiProfileNameLabel}
                        </label>
                        <input
                          value={draft.ai.profile_name}
                          onChange={(e) => setAiField({ profile_name: e.target.value })}
                          placeholder={t.settings.aiProfileNamePlaceholder}
                          className="td-surface td-border w-full rounded-md border px-2.5 py-1.5 text-[12px] focus:border-[var(--td-focus)] focus:outline-none"
                        />
                      </div>
                      <div>
                        <label className="td-muted mb-1 block text-[11px]">
                          {t.settings.aiModelLabel}
                        </label>
                        <input
                          value={draft.ai.model}
                          onChange={(e) => setAiField({ model: e.target.value })}
                          placeholder={t.settings.aiModelPlaceholder}
                          className="td-surface td-border w-full rounded-md border px-2.5 py-1.5 font-mono text-[11.5px] focus:border-[var(--td-focus)] focus:outline-none"
                        />
                      </div>
                    </div>
                    <div className="space-y-2.5">
                      <div>
                        <label className="td-muted mb-1 block text-[11px]">
                          {t.settings.aiLanUrlLabel}
                        </label>
                        <input
                          value={draft.ai.lan_base_url ?? ''}
                          onChange={(e) => setAiField({ lan_base_url: e.target.value || null })}
                          placeholder={t.settings.aiLanUrlPlaceholder}
                          className="td-surface td-border w-full rounded-md border px-2.5 py-1.5 font-mono text-[11.5px] focus:border-[var(--td-focus)] focus:outline-none"
                        />
                      </div>
                      <div>
                        <label className="td-muted mb-1 block text-[11px]">
                          {t.settings.aiWanUrlLabel}
                        </label>
                        <input
                          value={draft.ai.wan_base_url ?? ''}
                          onChange={(e) => setAiField({ wan_base_url: e.target.value || null })}
                          placeholder={t.settings.aiWanUrlPlaceholder}
                          className="td-surface td-border w-full rounded-md border px-2.5 py-1.5 font-mono text-[11.5px] focus:border-[var(--td-focus)] focus:outline-none"
                        />
                      </div>
                    </div>
                    <div className="space-y-2 pt-0.5 text-[12px]">
                      <label className="flex cursor-pointer items-center gap-2">
                        <input
                          type="checkbox"
                          checked={hasNgrokHeader}
                          onChange={(e) => handleToggleNgrokHeader(e.target.checked)}
                        />
                        <span>{t.settings.aiNgrokHeaderLabel}</span>
                      </label>
                      <label className="flex cursor-pointer items-center gap-2">
                        <input
                          type="checkbox"
                          checked={draft.ai.private_ai_only}
                          onChange={(e) => setAiField({ private_ai_only: e.target.checked })}
                        />
                        <span>{t.settings.aiPrivateOnlyLabel}</span>
                      </label>
                    </div>
                    {isAiDirty && (
                      <div className="flex justify-end pt-1">
                        <button
                          type="button"
                          disabled={aiBusy}
                          onClick={() => void handleSaveAiConfig()}
                          className="td-surface td-border inline-flex items-center gap-1.5 rounded-md border px-3 py-1.5 text-[11.5px] font-medium hover:bg-black/5 disabled:opacity-40 dark:hover:bg-white/5"
                        >
                          <Save className="h-3.5 w-3.5" aria-hidden="true" />
                          <span>{t.settings.aiSaveConfigBtn}</span>
                        </button>
                      </div>
                    )}
                  </div>
                </div>
              </div>
            </section>
          )}

          {/* PANE 2: GIAO DIỆN, INS MODE & TASKBAR */}
          {activeSection === 'appearance' && (
            <section data-settings-appearance="true">
              <div className="td-border border-b pb-4">
                <h2 className="text-[15px] font-semibold tracking-tight">
                  {t.settings.appearanceSection}
                </h2>
              </div>

              <div className="divide-y divide-[var(--td-border)]">
                {/* Row 1: Theme & Language */}
                <div className="grid grid-cols-1 gap-2 py-4 sm:grid-cols-[200px_minmax(0,1fr)] sm:items-start sm:gap-6">
                  <div className="text-[12.5px] font-medium">{t.settings.rowAppearanceTheme}</div>
                  <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                    <div>
                      <label className="td-muted mb-1 block text-[11px]">
                        {t.settings.themeLabel}
                      </label>
                      <select
                        value={draft.theme}
                        onChange={(e) => {
                          const next = e.target.value as AppConfig['theme'];
                          setDraft({ ...draft, theme: next });
                          onAppearanceChange?.({ theme: next });
                        }}
                        className="td-surface td-border w-full rounded-md border px-2.5 py-1.5 text-[12px]"
                      >
                        <option value="dark">{t.settings.themeDark}</option>
                        <option value="light">{t.settings.themeLight}</option>
                        <option value="ins">{t.settings.themeIns}</option>
                        <option value="system">{t.settings.themeSystem}</option>
                      </select>
                    </div>
                    <div>
                      <label className="td-muted mb-1 block text-[11px]">
                        {t.settings.langLabel}
                      </label>
                      <select
                        value={draft.lang}
                        onChange={(e) => {
                          const next = e.target.value as AppConfig['lang'];
                          setDraft({ ...draft, lang: next });
                          onAppearanceChange?.({ lang: next });
                        }}
                        className="td-surface td-border w-full rounded-md border px-2.5 py-1.5 text-[12px]"
                      >
                        <option value="vi">Tiếng Việt</option>
                        <option value="en">English</option>
                      </select>
                    </div>
                  </div>
                </div>

                {/* Row 2: Pill Placement & Global Shortcut */}
                <div className="grid grid-cols-1 gap-2 py-4 sm:grid-cols-[200px_minmax(0,1fr)] sm:items-start sm:gap-6">
                  <div className="text-[12.5px] font-medium">{t.settings.rowAppearancePill}</div>
                  <div className="space-y-2">
                    <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                      <div>
                        <label className="td-muted mb-1 block text-[11px]">
                          {t.settings.dockLabel}
                        </label>
                        <select
                          value={draft.dock_mode}
                          onChange={(e) =>
                            setDraft({
                              ...draft,
                              dock_mode: e.target.value as AppConfig['dock_mode'],
                            })
                          }
                          className="td-surface td-border w-full rounded-md border px-2.5 py-1.5 text-[12px]"
                        >
                          <option value="taskbar_left">{t.settings.dockLeft}</option>
                          <option value="bottom_right">{t.settings.dockRight}</option>
                        </select>
                      </div>
                      <div>
                        <label className="td-muted mb-1 block text-[11px]">
                          {t.settings.hotkeyLabel}
                        </label>
                        <input
                          value={draft.hotkey}
                          onChange={(e) => setDraft({ ...draft, hotkey: e.target.value })}
                          className="td-surface td-border w-full rounded-md border px-2.5 py-1.5 font-mono text-[11.5px] focus:border-[var(--td-focus)] focus:outline-none"
                        />
                      </div>
                    </div>
                    {snap.shortcutWarning && (
                      <p className="text-[11.5px] text-amber-700 dark:text-amber-400">
                        {snap.shortcutWarning}
                      </p>
                    )}
                  </div>
                </div>

                {/* Row 3: Vietnamese Seasonal UI */}
                <div className="grid grid-cols-1 gap-2 py-4 sm:grid-cols-[200px_minmax(0,1fr)] sm:items-start sm:gap-6">
                  <div className="text-[12.5px] font-medium">{t.settings.rowAppearanceSeasonal}</div>
                  <div className="space-y-3">
                    <label className="flex cursor-pointer items-center gap-2 text-[12px]">
                      <input
                        type="checkbox"
                        checked={draft.seasonal_ui}
                        onChange={(e) => {
                          const next = e.target.checked;
                          setDraft({ ...draft, seasonal_ui: next });
                          onAppearanceChange?.({ seasonalUi: next });
                        }}
                      />
                      <span>{t.settings.seasonalLabel}</span>
                    </label>
                    <div className="max-w-sm">
                      <label className="td-muted mb-1 block text-[11px]">
                        {t.settings.seasonalPreviewLabel}
                      </label>
                      <select
                        value={draft.seasonal_preview ?? ''}
                        disabled={!draft.seasonal_ui}
                        onChange={(e) =>
                          setDraft({
                            ...draft,
                            seasonal_preview: e.target.value ? e.target.value : null,
                          })
                        }
                        className="td-surface td-border w-full rounded-md border px-2.5 py-1.5 text-[12px] disabled:opacity-45"
                      >
                        <option value="">{t.settings.seasonalAuto}</option>
                        {ALL_HOLIDAYS.map((h) => (
                          <option key={h} value={h}>
                            {t.holidays[h]}
                          </option>
                        ))}
                      </select>
                    </div>
                  </div>
                </div>

                {/* Row 4: Windows Desktop Behavior */}
                <div className="grid grid-cols-1 gap-2 py-4 sm:grid-cols-[200px_minmax(0,1fr)] sm:items-start sm:gap-6">
                  <div className="text-[12.5px] font-medium">{t.settings.rowAppearanceBehavior}</div>
                  <div className="space-y-2.5 text-[12px]">
                    <label className="flex cursor-pointer items-center gap-2">
                      <input
                        type="checkbox"
                        checked={draft.hide_on_fullscreen}
                        onChange={(e) =>
                          setDraft({ ...draft, hide_on_fullscreen: e.target.checked })
                        }
                      />
                      <span>{t.settings.fullscreenLabel}</span>
                    </label>
                    <label className="flex cursor-pointer items-center gap-2">
                      <input
                        type="checkbox"
                        checked={draft.toast_enabled}
                        onChange={(e) => setDraft({ ...draft, toast_enabled: e.target.checked })}
                      />
                      <span>{t.settings.toastLabel}</span>
                    </label>
                    <label className="flex cursor-pointer items-center gap-2">
                      <input
                        type="checkbox"
                        checked={draft.autostart}
                        onChange={(e) => setDraft({ ...draft, autostart: e.target.checked })}
                      />
                      <span>{t.settings.autostartLabel}</span>
                    </label>
                  </div>
                </div>
              </div>
            </section>
          )}

          {/* PANE 3: PRIVATE HUB & GITHUB SYNC */}
          {activeSection === 'sync' && (
            <section data-settings-sync="true">
              <div className="td-border flex items-start justify-between gap-4 border-b pb-4">
                <div className="min-w-0">
                  <h2 className="text-[15px] font-semibold tracking-tight">
                    {t.settings.hubSection}
                  </h2>
                  <p className="td-muted mt-1 text-[12px]">{t.settings.hubNote}</p>
                </div>
                <button
                  type="button"
                  disabled={syncing || !snap.dataDirValid}
                  onClick={() => void handleSyncNow()}
                  className="td-surface td-border inline-flex shrink-0 items-center gap-1.5 rounded-md border px-3 py-1.5 text-[12px] font-medium hover:bg-black/5 disabled:opacity-40 dark:hover:bg-white/5"
                >
                  <RefreshCw className={`h-3.5 w-3.5 ${syncing ? 'animate-spin' : ''}`} aria-hidden="true" />
                  <span>{syncing ? t.settings.syncing : t.settings.syncNowBtn}</span>
                </button>
              </div>

              <div className="divide-y divide-[var(--td-border)]">
                {/* Row 1: Readiness Status */}
                <div className="grid grid-cols-1 gap-2 py-4 sm:grid-cols-[200px_minmax(0,1fr)] sm:items-start sm:gap-6">
                  <div className="text-[12.5px] font-medium">{t.settings.rowSyncReadiness}</div>
                  <div className="min-w-0 space-y-2" data-sync-readiness="true">
                    <div className="flex flex-wrap items-center gap-x-3 gap-y-1 font-mono text-[11.5px]">
                      <span className={step1Ok ? 'font-medium text-emerald-700 dark:text-emerald-400' : 'td-muted'}>
                        {t.settings.readinessStep1Title} {step1Ok ? '✓' : '·'}
                      </span>
                      <span className="td-muted">→</span>
                      <span className={step2Ok ? 'font-medium text-emerald-700 dark:text-emerald-400' : 'td-muted'}>
                        {t.settings.readinessStep2Title} {step2Ok ? '✓' : '·'}
                      </span>
                      <span className="td-muted">→</span>
                      <span className={step3Ok ? 'font-medium text-emerald-700 dark:text-emerald-400' : 'td-muted'}>
                        {t.settings.readinessStep3Title} {step3Ok ? '✓' : '·'}
                      </span>
                    </div>
                    {syncResult && (
                      <div className="td-muted flex flex-wrap items-center justify-between gap-2 text-[11.5px]">
                        <span>
                          <span className="font-mono font-semibold text-[color:var(--td-text)]">
                            {syncResult.status}
                          </span>{' '}
                          — {snap.config.lang === 'vi' ? syncResult.message_vi : syncResult.message_en}
                        </span>
                        <span className="font-mono text-[10.5px] tabular-nums">
                          {syncResult.timestamp_utc}
                        </span>
                      </div>
                    )}
                    {diag.missing_local_vars.length > 0 && (
                      <p role="alert" className="text-[11.5px] text-amber-700 dark:text-amber-300">
                        {t.settings.missingVarsWarning}{' '}
                        <span className="font-mono font-semibold">
                          {diag.missing_local_vars.join(', ')}
                        </span>
                      </p>
                    )}
                  </div>
                </div>

                {/* Row 2: Private Hub Folder & Machine Role */}
                <div className="grid grid-cols-1 gap-2 py-4 sm:grid-cols-[200px_minmax(0,1fr)] sm:items-start sm:gap-6">
                  <div className="text-[12.5px] font-medium">{t.settings.dataDirLabel}</div>
                  <div className="min-w-0 space-y-3">
                    <PathField
                      label=""
                      value={draft.data_dir ?? ''}
                      onChange={(v) => setDraft({ ...draft, data_dir: v.trim() || null })}
                      placeholder={'C:\\Users\\you\\TaskDock-Data'}
                      openAriaLabel={t.settings.openHubFolder}
                      onOpen={draft.data_dir ? () => void openLocalPath(draft.data_dir!) : undefined}
                    />
                    <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                      <div>
                        <label className="td-muted mb-1 block text-[11px]">
                          {t.settings.machineRoleLabel}
                        </label>
                        <input
                          value={draft.machine_role}
                          onChange={(e) => setDraft({ ...draft, machine_role: e.target.value })}
                          className="td-surface td-border w-full rounded-md border px-2.5 py-1.5 font-mono text-[11.5px]"
                        />
                      </div>
                      <div>
                        <label className="td-muted mb-1 block text-[11px]">
                          {t.settings.machineNameLabel}
                        </label>
                        <input
                          value={draft.machine_name}
                          onChange={(e) => setDraft({ ...draft, machine_name: e.target.value })}
                          className="td-surface td-border w-full rounded-md border px-2.5 py-1.5 font-mono text-[11.5px]"
                        />
                      </div>
                    </div>
                  </div>
                </div>

                {/* Row 3: GitHub Private Repo URL (full width, zero clipping) */}
                <div className="grid grid-cols-1 gap-2 py-4 sm:grid-cols-[200px_minmax(0,1fr)] sm:items-start sm:gap-6">
                  <div className="text-[12.5px] font-medium">{t.settings.remoteUrlLabel}</div>
                  <div className="flex items-center gap-2">
                    <input
                      value={remoteDraft}
                      onChange={(e) => setRemoteDraft(e.target.value)}
                      placeholder="https://github.com/<user>/TaskDock-Data.git"
                      className="td-surface td-border min-w-0 flex-1 rounded-md border px-2.5 py-1.5 font-mono text-[11.5px] focus:border-[var(--td-focus)] focus:outline-none"
                    />
                    <button
                      type="button"
                      disabled={!snap.dataDirValid || !remoteDraft.trim()}
                      onClick={() => void handleSaveRemote()}
                      className="td-surface td-border shrink-0 rounded-md border px-3 py-1.5 text-[11.5px] font-medium hover:bg-black/5 disabled:opacity-40 dark:hover:bg-white/5"
                    >
                      {t.settings.saveRemoteBtn}
                    </button>
                  </div>
                </div>

                {/* Row 4: Multi-PC Pairing (TD1:... + Clone 1-click) */}
                <div className="grid grid-cols-1 gap-2 py-4 sm:grid-cols-[200px_minmax(0,1fr)] sm:items-start sm:gap-6">
                  <div>
                    <div className="text-[12.5px] font-medium">{t.settings.rowSyncPairing}</div>
                    <div className="td-muted mt-0.5 font-mono text-[10.5px]">TD1:... · Clone</div>
                  </div>
                  <div className="min-w-0 space-y-4">
                    {/* TD1:... Join Code */}
                    <div data-join-code-card="true" className="space-y-1.5">
                      <div className="text-[12px] font-medium">{t.settings.joinCodeSection}</div>
                      {!diag.has_remote ? (
                        <p className="td-muted text-[11.5px]">{t.settings.joinCodeNoRemote}</p>
                      ) : joinLoading ? (
                        <p className="td-muted text-[11.5px]">{t.settings.joinCodeLoading}</p>
                      ) : joinError ? (
                        <ErrorCard3Part title={t.common.errorTitle} cause={joinError} />
                      ) : joinInfo ? (
                        <>
                          <div className="flex flex-wrap items-center gap-2">
                            <code
                              data-join-code-value="true"
                              className="td-surface-subtle td-border min-w-0 flex-1 select-all truncate rounded-md border px-2.5 py-1.5 font-mono text-[11px]"
                              title={joinInfo.code}
                            >
                              {joinInfo.code}
                            </code>
                            <button
                              type="button"
                              onClick={() => void handleCopyJoinCode()}
                              className="td-surface td-border inline-flex shrink-0 items-center gap-1.5 rounded-md border px-2.5 py-1.5 text-[11.5px] font-medium hover:bg-black/5 dark:hover:bg-white/5"
                            >
                              {copiedCode ? (
                                <Check className="h-3.5 w-3.5 text-emerald-600" />
                              ) : (
                                <Copy className="h-3.5 w-3.5" />
                              )}
                              <span>{copiedCode ? t.settings.joinCodeCopied : t.settings.joinCodeCopyBtn}</span>
                            </button>
                            <button
                              type="button"
                              onClick={() => void handleCopyFallbackCmd()}
                              className="td-muted shrink-0 rounded-md px-2 py-1.5 text-[11px] hover:bg-black/5 hover:text-inherit dark:hover:bg-white/5"
                            >
                              {copiedCmd ? t.settings.joinCodeCopiedCmd : 'git clone'}
                            </button>
                          </div>
                          <p className="td-muted text-[11px]">{t.settings.joinCodeSafetyNote}</p>
                        </>
                      ) : null}
                    </div>

                    {/* Clone 1-click */}
                    <form
                      data-clone-panel="true"
                      onSubmit={(e) => void handleCloneSubmit(e)}
                      className="space-y-2.5 pt-1"
                    >
                      <div className="text-[12px] font-medium">{t.settings.cloneSection}</div>
                      <input
                        value={cloneCodeOrUrl}
                        onChange={(e) => setCloneCodeOrUrl(e.target.value)}
                        placeholder={t.settings.cloneCodeOrUrlPlaceholder}
                        className="td-surface td-border w-full rounded-md border px-2.5 py-1.5 font-mono text-[11.5px]"
                      />
                      <div className="flex flex-wrap items-center gap-2">
                        <input
                          value={cloneTargetDir}
                          onChange={(e) => setCloneTargetDir(e.target.value)}
                          placeholder={'C:\\Users\\you\\TaskDock-Data'}
                          className="td-surface td-border min-w-0 flex-1 rounded-md border px-2.5 py-1.5 font-mono text-[11.5px]"
                        />
                        <select
                          value={cloneRole}
                          onChange={(e) => {
                            setCloneRole(e.target.value);
                            setCloneRoleTouched(true);
                          }}
                          className="td-surface td-border rounded-md border px-2.5 py-1.5 text-[11.5px]"
                        >
                          <option value="personal-pc">personal-pc</option>
                          <option value="work-pc">work-pc</option>
                        </select>
                        <button
                          type="submit"
                          disabled={cloning || !cloneCodeOrUrl.trim() || !cloneTargetDir.trim()}
                          className="td-surface td-border shrink-0 rounded-md border px-3 py-1.5 text-[11.5px] font-medium hover:bg-black/5 disabled:opacity-40 dark:hover:bg-white/5"
                        >
                          {cloning ? t.settings.cloning : t.settings.cloneBtn}
                        </button>
                      </div>
                      {parsedJoin && (
                        <p className="font-mono text-[11px] text-emerald-700 dark:text-emerald-400">
                          {t.settings.cloneParsedOk}: {parsedJoin.remoteUrl} ({parsedJoin.branch})
                        </p>
                      )}
                      {parseError && (
                        <p className="text-[11.5px] text-red-700 dark:text-red-400">{parseError}</p>
                      )}
                      {cloneSuccess && (
                        <p className="text-[11.5px] text-emerald-700 dark:text-emerald-400">
                          {t.settings.cloneSuccess}
                        </p>
                      )}
                      {cloneError && (
                        <ErrorCard3Part
                          title={t.settings.cloneErrorTitle}
                          cause={`${cloneError} — ${t.settings.cloneErrorGuidance}`}
                          actionLabel={t.common.retry}
                          onAction={() => void handleCloneSubmit()}
                        />
                      )}
                      <input
                        value={cloneMachineName}
                        onChange={(e) => setCloneMachineName(e.target.value)}
                        placeholder={t.settings.machineNameLabel}
                        aria-label={t.settings.machineNameLabel}
                        className="hidden"
                      />
                    </form>
                  </div>
                </div>

                {/* Row 5: Local Path Variables */}
                {snap.dataDirValid && (
                  <div className="grid grid-cols-1 gap-2 py-4 sm:grid-cols-[200px_minmax(0,1fr)] sm:items-start sm:gap-6">
                    <div>
                      <div className="text-[12.5px] font-medium">
                        {t.settings.localVarsSection.split('(')[0].trim()}
                      </div>
                      <div className="td-muted mt-0.5 font-mono text-[10.5px]">local-vars.json</div>
                    </div>
                    <div className="min-w-0 space-y-2">
                      {Object.entries(varsState.vars).map(([k, v]) => (
                        <div key={k} className="flex items-center gap-2">
                          <span className="w-36 shrink-0 truncate font-mono text-[11px] font-semibold">
                            {k}
                          </span>
                          <input
                            value={v}
                            onChange={(e) =>
                              setVarsState((prev) => ({
                                ...prev,
                                vars: { ...prev.vars, [k]: e.target.value },
                              }))
                            }
                            className="td-surface td-border min-w-0 flex-1 rounded-md border px-2 py-1 font-mono text-[11px]"
                          />
                          <button
                            type="button"
                            onClick={() =>
                              setVarsState((prev) => {
                                const next = { ...prev.vars };
                                delete next[k];
                                return { ...prev, vars: next };
                              })
                            }
                            aria-label={`${t.settings.removeVarAria} ${k}`}
                            className="td-muted rounded p-1 hover:text-red-500"
                          >
                            <Trash2 className="h-3.5 w-3.5" aria-hidden="true" />
                          </button>
                        </div>
                      ))}
                      <div className="flex flex-wrap items-center gap-2 pt-1">
                        <input
                          placeholder={t.settings.varNamePlaceholder}
                          value={newVarKey}
                          onChange={(e) => setNewVarKey(e.target.value)}
                          className="td-surface td-border w-36 rounded-md border px-2 py-1 font-mono text-[11px]"
                        />
                        <input
                          placeholder={t.settings.varPathPlaceholder}
                          value={newVarVal}
                          onChange={(e) => setNewVarVal(e.target.value)}
                          className="td-surface td-border min-w-0 flex-1 rounded-md border px-2 py-1 font-mono text-[11px]"
                        />
                        <button
                          type="button"
                          onClick={handleAddVar}
                          className="td-surface td-border inline-flex shrink-0 items-center gap-1 rounded-md border px-2.5 py-1 text-[11px] font-medium hover:bg-black/5 dark:hover:bg-white/5"
                        >
                          <Plus className="h-3 w-3" aria-hidden="true" />
                          <span>{t.settings.addVarBtn}</span>
                        </button>
                        <button
                          type="button"
                          onClick={() => void handleSaveVars()}
                          className="td-surface td-border shrink-0 rounded-md border px-2.5 py-1 text-[11px] font-medium hover:bg-black/5 dark:hover:bg-white/5"
                        >
                          {t.settings.saveVarsBtn}
                        </button>
                      </div>
                    </div>
                  </div>
                )}
              </div>
            </section>
          )}

          {/* PANE 4: LOCAL AGENT API (127.0.0.1) */}
          {activeSection === 'api' && (
            <section data-settings-local-api="true">
              <div className="td-border flex items-start justify-between gap-4 border-b pb-4">
                <div className="min-w-0">
                  <h2 className="text-[15px] font-semibold tracking-tight">
                    {t.settings.localApiSection}
                  </h2>
                  <p className="td-muted mt-1 text-[12px]">{t.settings.localApiNote}</p>
                </div>
                <div className="flex shrink-0 items-center gap-2">
                  <button
                    type="button"
                    disabled={!activeApiBaseUrl}
                    onClick={() => void handleCopyApiUrl()}
                    className="td-surface td-border inline-flex items-center gap-1.5 rounded-md border px-2.5 py-1.5 text-[11.5px] font-medium hover:bg-black/5 disabled:opacity-40 dark:hover:bg-white/5"
                  >
                    {apiCopiedUrl ? (
                      <Check className="h-3.5 w-3.5 text-emerald-600" />
                    ) : (
                      <Copy className="h-3.5 w-3.5" />
                    )}
                    <span>{apiCopiedUrl ? t.settings.localApiCopiedUrl : t.settings.localApiCopyUrlBtn}</span>
                  </button>
                  <button
                    type="button"
                    disabled={!apiRunning}
                    onClick={() => void handleCopyApiToken()}
                    className="td-surface td-border inline-flex items-center gap-1.5 rounded-md border px-2.5 py-1.5 text-[11.5px] font-medium hover:bg-black/5 disabled:opacity-40 dark:hover:bg-white/5"
                  >
                    {apiCopiedToken ? (
                      <Check className="h-3.5 w-3.5 text-emerald-600" />
                    ) : (
                      <Copy className="h-3.5 w-3.5" />
                    )}
                    <span>
                      {apiCopiedToken ? t.settings.localApiCopiedToken : t.settings.localApiCopyTokenBtn}
                    </span>
                  </button>
                </div>
              </div>

              <div className="divide-y divide-[var(--td-border)]">
                {/* Row 1: Service Toggle & Live Endpoint */}
                <div className="grid grid-cols-1 gap-2 py-4 sm:grid-cols-[200px_minmax(0,1fr)] sm:items-start sm:gap-6">
                  <div className="text-[12.5px] font-medium">{t.settings.rowApiStatus}</div>
                  <div className="min-w-0 space-y-2">
                    <label className="flex cursor-pointer items-center gap-2 text-[12px]">
                      <input
                        type="checkbox"
                        checked={draft.local_api_enabled}
                        onChange={(e) =>
                          setDraft({ ...draft, local_api_enabled: e.target.checked })
                        }
                      />
                      <span>{t.settings.localApiEnableLabel}</span>
                    </label>
                    <div className="flex flex-wrap items-center gap-x-2.5 gap-y-1 font-mono text-[11.5px]">
                      <span className="inline-flex items-center gap-1.5">
                        <span
                          className={`h-2 w-2 rounded-full ${
                            apiRunning ? 'bg-emerald-600 dark:bg-emerald-400' : 'bg-slate-400'
                          }`}
                        />
                        <span>{activeApiBaseUrl ?? t.settings.localApiStatusStopped}</span>
                      </span>
                      <span className="td-muted">· {t.settings.localApiSecurityBadge}</span>
                    </div>
                    {apiNotice && (
                      <p role="status" className="text-[11.5px] text-emerald-700 dark:text-emerald-400">
                        {apiNotice}
                      </p>
                    )}
                    {apiError && (
                      <ErrorCard3Part
                        title={t.common.errorTitle}
                        cause={apiError}
                        actionLabel={t.common.close}
                        onAction={() => setApiError(null)}
                      />
                    )}
                  </div>
                </div>

                {/* Row 2: Port & Discovery File */}
                <div className="grid grid-cols-1 gap-2 py-4 sm:grid-cols-[200px_minmax(0,1fr)] sm:items-start sm:gap-6">
                  <div className="text-[12.5px] font-medium">{t.settings.rowApiEndpoint}</div>
                  <div className="grid grid-cols-1 gap-3 sm:grid-cols-[110px_minmax(0,1fr)]">
                    <div>
                      <label className="td-muted mb-1 block text-[11px]">
                        {t.settings.localApiPortLabel.split('(')[0].trim()}
                      </label>
                      <input
                        type="number"
                        min={1024}
                        max={65535}
                        value={draft.local_api_port}
                        onChange={(e) =>
                          setDraft({
                            ...draft,
                            local_api_port: Math.min(
                              65535,
                              Math.max(1024, Number(e.target.value) || 47821)
                            ),
                          })
                        }
                        className="td-surface td-border w-full rounded-md border px-2.5 py-1.5 font-mono text-[11.5px]"
                      />
                    </div>
                    <div className="min-w-0">
                      <label className="td-muted mb-1 block text-[11px]">
                        {t.settings.localApiDiscoveryLabel}
                      </label>
                      <input
                        readOnly
                        value={activeApiDiscoveryPath}
                        className="td-surface-subtle td-border w-full rounded-md border px-2.5 py-1.5 font-mono text-[11px]"
                      />
                    </div>
                  </div>
                </div>

                {/* Row 3: Bearer Token & Rotation */}
                <div className="grid grid-cols-1 gap-2 py-4 sm:grid-cols-[200px_minmax(0,1fr)] sm:items-start sm:gap-6">
                  <div className="text-[12.5px] font-medium">
                    {t.settings.localApiTokenLabel.split('(')[0].trim()}
                  </div>
                  <div className="flex items-center gap-2">
                    <input
                      readOnly
                      value={localApiInfo?.tokenPreview || '—'}
                      className="td-surface-subtle td-border min-w-0 flex-1 rounded-md border px-2.5 py-1.5 font-mono text-[11.5px]"
                    />
                    <button
                      type="button"
                      disabled={apiRotating || !apiRunning}
                      onClick={() => void handleRotateApiToken()}
                      className="td-surface td-border shrink-0 rounded-md border px-3 py-1.5 text-[11.5px] font-medium hover:bg-black/5 disabled:opacity-40 dark:hover:bg-white/5"
                    >
                      {apiRotating
                        ? t.settings.localApiRotatingToken
                        : t.settings.localApiRotateTokenBtn}
                    </button>
                  </div>
                </div>

                {/* Row 4: PowerShell & curl examples */}
                <div className="grid grid-cols-1 gap-2 py-4 sm:grid-cols-[200px_minmax(0,1fr)] sm:items-start sm:gap-6">
                  <div className="text-[12.5px] font-medium">{t.settings.localApiExamplesToggle}</div>
                  <div className="td-surface-subtle td-border min-w-0 overflow-hidden rounded-md border">
                    <div className="td-border flex items-center justify-between border-b px-3 py-1.5">
                      <span className="td-muted font-mono text-[10.5px]">PowerShell · curl</span>
                      <button
                        type="button"
                        onClick={() => void handleCopyApiExample()}
                        className="td-surface td-border inline-flex items-center gap-1 rounded border px-2 py-0.5 text-[10.5px] font-medium hover:bg-black/5 dark:hover:bg-white/5"
                      >
                        {apiCopiedExample ? (
                          <Check className="h-3 w-3 text-emerald-600" />
                        ) : (
                          <Copy className="h-3 w-3" />
                        )}
                        <span>
                          {apiCopiedExample
                            ? t.settings.localApiCopiedExample
                            : t.settings.localApiCopyExampleBtn}
                        </span>
                      </button>
                    </div>
                    <pre className="overflow-x-auto p-3 font-mono text-[10.5px] leading-relaxed">
                      {localApiExampleSnippet}
                    </pre>
                  </div>
                </div>

                {/* Row 5: Native Rust MCP Stdio Server (v0.4.0+) */}
                <div className="grid grid-cols-1 gap-2 py-4 sm:grid-cols-[200px_minmax(0,1fr)] sm:items-start sm:gap-6">
                  <div>
                    <div className="text-[12.5px] font-medium">{t.settings.rowApiMcp}</div>
                    <div className="td-muted mt-0.5 font-mono text-[10.5px]">taskdock-cli mcp</div>
                  </div>
                  <div className="min-w-0 space-y-2">
                    <div className="td-surface-subtle td-border overflow-hidden rounded-md border">
                      <div className="td-border flex items-center justify-between border-b px-3 py-1.5">
                        <span className="td-muted font-mono text-[10.5px]">JSON-RPC 2.0 · stdio · 6 tools</span>
                        <button
                          type="button"
                          onClick={() => void handleCopyMcpConfig()}
                          className="td-surface td-border inline-flex items-center gap-1 rounded border px-2 py-0.5 text-[10.5px] font-medium hover:bg-black/5 dark:hover:bg-white/5"
                        >
                          {apiCopiedMcp ? (
                            <Check className="h-3 w-3 text-emerald-600" />
                          ) : (
                            <Copy className="h-3 w-3" />
                          )}
                          <span>
                            {apiCopiedMcp ? t.settings.localApiMcpCopied : t.settings.localApiMcpCopyBtn}
                          </span>
                        </button>
                      </div>
                      <pre className="overflow-x-auto p-3 font-mono text-[10.5px] leading-relaxed">
                        {mcpConfigSnippet}
                      </pre>
                    </div>
                    <p className="td-muted text-[11px]">{t.settings.localApiMcpHint}</p>
                  </div>
                </div>
              </div>
            </section>
          )}

          {/* Mobile Quit button (hidden on desktop where it lives in left rail) */}
          <div className="mt-6 flex justify-end md:hidden">
            <button
              type="button"
              onClick={() => void quitApp()}
              className="inline-flex items-center gap-1.5 rounded-md border border-red-500/35 px-3 py-1.5 text-[11.5px] font-medium text-red-700 hover:bg-red-500/10 dark:text-red-300"
            >
              <Power className="h-3.5 w-3.5" aria-hidden="true" />
              <span>{t.settings.quitApp}</span>
            </button>
          </div>

          {/* Single Primary CTA on Settings: Sticky Save Bar when dirty */}
          {isDirty && (
            <div className="td-surface td-border sticky bottom-2 z-30 mt-4 flex items-center justify-between gap-3 rounded-md border border-l-4 border-l-amber-500 px-3.5 py-2.5 shadow-md">
              <div className="flex items-center gap-2">
                <AlertTriangle
                  className="h-4 w-4 shrink-0 text-amber-600 dark:text-amber-400"
                  aria-hidden="true"
                />
                <span className="font-semibold">{t.settings.dirtyBanner}</span>
              </div>
              <div className="flex shrink-0 items-center gap-2">
                <button
                  type="button"
                  onClick={() => setDraft(snap.config)}
                  className="td-border inline-flex items-center gap-1 rounded-md border px-2.5 py-1 font-medium hover:bg-black/5 dark:hover:bg-white/5"
                >
                  <Undo2 className="h-3 w-3" aria-hidden="true" />
                  <span>{t.settings.discardChangesBtn}</span>
                </button>
                <button
                  type="button"
                  onClick={() => void handleSaveSettings()}
                  className="td-cta inline-flex items-center gap-1 rounded-md px-3 py-1 font-semibold"
                >
                  <Save className="h-3 w-3" aria-hidden="true" />
                  <span>{t.settings.saveChangesBtn}</span>
                </button>
              </div>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
