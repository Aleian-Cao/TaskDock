import {
  AlertTriangle,
  Check,
  Copy,
  Plus,
  Power,
  RefreshCw,
  Save,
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
  focusSection?: 'ai' | null;
  onFocusSectionHandled?: () => void;
}

// UX: Single flat hairline sheet (zero card-ception, zero pastel badge walls, progressive disclosure for advanced dev fields).
export function SettingsTab({
  snap,
  t,
  onRefresh,
  focusSection,
  onFocusSectionHandled,
}: SettingsTabProps) {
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
      window.setTimeout(() => {
        document.getElementById('settings-ai')?.scrollIntoView({ behavior: 'smooth', block: 'start' });
        onFocusSectionHandled?.();
      }, 30);
    }
  }, [focusSection, onFocusSectionHandled]);

  useEffect(() => {
    if (!diag.has_remote) {
      setJoinInfo(null);
      setJoinError(null);
      setJoinLoading(false);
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
        if (!cancelled) {
          setJoinInfo(null);
          setJoinError(String(e));
        }
      })
      .finally(() => {
        if (!cancelled) setJoinLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [diag.has_remote, diag.remote_url, snap.remoteUrl, snap.config.data_dir, snap.config.machine_role]);

  useEffect(() => {
    const trimmed = cloneCodeOrUrl.trim();
    if (!trimmed.startsWith('TD1:')) {
      setParsedJoin(null);
      setParseError(null);
      return;
    }
    let cancelled = false;
    const timer = window.setTimeout(() => {
      void parseSyncJoinCode(trimmed)
        .then((info) => {
          if (cancelled) return;
          setParsedJoin(info);
          setParseError(null);
          if (!cloneRoleTouched && (info.suggestedRole === 'personal-pc' || info.suggestedRole === 'work-pc')) {
            setCloneRole(info.suggestedRole);
          }
        })
        .catch((e: unknown) => {
          if (cancelled) return;
          setParsedJoin(null);
          setParseError(String(e));
        });
    }, 150);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [cloneCodeOrUrl, cloneRoleTouched]);

  const isDirty = JSON.stringify(draft) !== JSON.stringify(snap.config);
  const isAiDirty = JSON.stringify(draft.ai) !== JSON.stringify(snap.config.ai);

  const hasAiEndpoint = Boolean(
    draft.ai.lan_base_url?.trim() || draft.ai.wan_base_url?.trim()
  );
  const hasNgrokHeader = draft.ai.custom_headers['ngrok-skip-browser-warning'] === '1';

  const setAiField = (patch: Partial<AppConfig['ai']>) => {
    setDraft((prev) => ({ ...prev, ai: { ...prev.ai, ...patch } }));
  };

  const handleToggleNgrokHeader = (checked: boolean) => {
    setDraft((prev) => {
      const nextHeaders = { ...prev.ai.custom_headers };
      if (checked) nextHeaders['ngrok-skip-browser-warning'] = '1';
      else delete nextHeaders['ngrok-skip-browser-warning'];
      return { ...prev, ai: { ...prev.ai, custom_headers: nextHeaders } };
    });
  };

  const handleSaveAiConfig = async () => {
    setAiBusy(true);
    setAiError(null);
    setAiNotice(null);
    try {
      await saveAiConfig({
        ...draft.ai,
        lan_base_url: draft.ai.lan_base_url?.trim() || null,
        wan_base_url: draft.ai.wan_base_url?.trim() || null,
        model: draft.ai.model.trim(),
        profile_name: draft.ai.profile_name.trim(),
      });
      setAiNotice(t.settings.aiSavedConfigOk);
      onRefresh();
    } catch (e: unknown) {
      setAiError(String(e));
    } finally {
      setAiBusy(false);
    }
  };

  const handleApplyAiProfileCode = async () => {
    const trimmed = aiCodeInput.trim();
    if (!trimmed) return;
    setAiBusy(true);
    setAiError(null);
    setAiNotice(null);
    try {
      const info = await parseAiProfileCode(trimmed);
      const nextAi: AppConfig['ai'] = {
        ...draft.ai,
        profile_name: info.profileName,
        lan_base_url: info.lanBaseUrl,
        wan_base_url: info.wanBaseUrl,
        model: info.model,
        custom_headers: { ...info.customHeaders },
        private_ai_only: info.privateAiOnly,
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
      if (isAiDirty) {
        await saveAiConfig({
          ...draft.ai,
          lan_base_url: draft.ai.lan_base_url?.trim() || null,
          wan_base_url: draft.ai.wan_base_url?.trim() || null,
        });
        onRefresh();
      }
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
    '$api = Get-Content "$env:LOCALAPPDATA\\TaskDock\\local-api.json" | ConvertFrom-Json',
    '$hdr = @{ Authorization = "Bearer $($api.token)" }',
    'Invoke-RestMethod "$($api.base_url)/summary" -Headers $hdr',
    '',
    `curl -H "Authorization: Bearer <TOKEN>" "${activeApiBaseUrl ?? 'http://127.0.0.1:47821/v1'}/summary"`,
  ].join('\n');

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

  return (
    <div className="mx-auto max-w-5xl space-y-3 pb-16 text-xs">
      {errorMsg && (
        <ErrorCard3Part
          title={t.common.errorTitle}
          cause={errorMsg}
          actionLabel={t.common.close}
          onAction={() => setErrorMsg(null)}
        />
      )}

      {savedNotice && (
        <div
          role="status"
          className="td-border border-l-2 border-l-emerald-600 px-3 py-1.5 text-[11.5px] font-medium text-emerald-700 dark:text-emerald-300"
        >
          {t.settings.savedOk}
        </div>
      )}

      {/* Single flat hairline settings sheet — 4 compact divisions, zero nested cards, zero competing CTAs */}
      <div className="td-surface td-border divide-y divide-[var(--td-border)] overflow-hidden rounded-md border">
        {/* 1. AI NỘI BỘ (NDA-SAFE TASK INTAKE) — 10-second onboarding upfront, advanced fields collapsed */}
        <section id="settings-ai" data-settings-ai="true" className="p-3.5">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex min-w-0 flex-wrap items-center gap-2">
              <h3 className="text-[11px] font-semibold uppercase tracking-wide">
                {t.settings.aiSection}
              </h3>
              <span
                className={`inline-flex items-center gap-1 text-[11px] font-medium ${
                  draft.ai.private_ai_only
                    ? 'text-emerald-700 dark:text-emerald-400'
                    : 'text-amber-700 dark:text-amber-300'
                }`}
              >
                <span
                  className={`h-1.5 w-1.5 rounded-full ${
                    draft.ai.private_ai_only ? 'bg-emerald-600 dark:bg-emerald-400' : 'bg-amber-500'
                  }`}
                />
                {draft.ai.profile_name || t.settings.aiProfileNamePlaceholder}
                {draft.ai.model ? ` · ${draft.ai.model}` : ''}
                {draft.ai.private_ai_only ? ` · ${t.settings.aiBadgePrivateOnly}` : ` · ${t.settings.aiBadgeCustomCloud}`}
              </span>
              {draft.ai.from_sidecar && (
                <span className="td-muted font-mono text-[10px]">({t.settings.aiBadgeSidecar})</span>
              )}
            </div>

            <button
              type="button"
              data-ai-test-btn="true"
              disabled={aiTesting || !hasAiEndpoint}
              onClick={() => void handleTestAiConnection()}
              className="td-border inline-flex shrink-0 items-center gap-1 rounded border px-2 py-0.5 text-[11px] font-medium hover:bg-black/5 disabled:opacity-40 dark:hover:bg-white/5"
            >
              <Wifi className={`h-3 w-3 ${aiTesting ? 'animate-pulse' : ''}`} aria-hidden="true" />
              {aiTesting ? t.settings.aiTestingBtn : t.settings.aiTestBtn}
            </button>
          </div>

          {/* Primary daily control: Personal API Key (DPAPI) in 1 crisp row */}
          <div className="mt-2.5 flex flex-col gap-1.5 sm:flex-row sm:items-center">
            <div className="flex items-center gap-1.5 sm:w-44 sm:shrink-0" title={t.settings.aiKeyHint}>
              <span className="td-muted text-[11px] font-medium">{t.settings.aiKeyLabel.split('(')[0].trim()}</span>
              <span
                className={`font-mono text-[10px] font-semibold ${
                  snap.aiHasApiKey
                    ? 'text-emerald-700 dark:text-emerald-400'
                    : 'text-amber-700 dark:text-amber-300'
                }`}
              >
                {snap.aiHasApiKey ? 'DPAPI ✓' : '—'}
              </span>
            </div>
            <div className="flex min-w-0 flex-1 items-center gap-1.5">
              <input
                type="password"
                autoComplete="off"
                data-ai-key-input="true"
                value={aiKeyInput}
                onChange={(e) => setAiKeyInput(e.target.value)}
                placeholder={
                  snap.aiHasApiKey ? t.settings.aiKeyReplacePlaceholder : t.settings.aiKeyPlaceholder
                }
                aria-label={t.settings.aiKeyLabel}
                className="td-border min-w-0 flex-1 rounded border bg-transparent px-2 py-1 font-mono text-[11px] placeholder:text-[#8b94a3] focus:border-[var(--td-focus)] focus:outline-none"
              />
              <button
                type="button"
                disabled={aiKeyBusy || !aiKeyInput.trim()}
                onClick={() => void handleSaveAiKey()}
                className="td-border shrink-0 rounded border px-2 py-1 text-[11px] font-medium hover:bg-black/5 disabled:opacity-40 dark:hover:bg-white/5"
              >
                {t.settings.aiSaveKeyBtn}
              </button>
              {snap.aiHasApiKey && (
                <button
                  type="button"
                  disabled={aiKeyBusy}
                  onClick={() => void handleClearAiKey()}
                  className="td-muted shrink-0 rounded px-2 py-1 text-[11px] hover:bg-red-500/10 hover:text-red-700 dark:hover:text-red-300"
                >
                  {t.settings.aiClearKeyBtn}
                </button>
              )}
            </div>
          </div>

          {/* Inline 1-line notices / health readout (zero giant pastel blocks) */}
          {aiNotice && (
            <p role="status" className="mt-1.5 text-[11px] font-medium text-emerald-700 dark:text-emerald-400">
              {aiNotice}
            </p>
          )}
          {aiError && (
            <div className="mt-2">
              <ErrorCard3Part
                title={t.settings.aiTestErrorTitle}
                cause={aiError}
                actionLabel={t.common.close}
                onAction={() => setAiError(null)}
              />
            </div>
          )}
          {aiHealth && (
            <div
              role="status"
              data-ai-health-result="true"
              className={`mt-1.5 flex flex-wrap items-center gap-x-2 gap-y-0.5 font-mono text-[11px] ${
                aiHealth.ok
                  ? 'text-emerald-700 dark:text-emerald-400'
                  : 'text-red-700 dark:text-red-400'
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

          {/* Advanced AI Profile / LAN-WAN / TDAI1:... collapsed by default */}
          <details className="mt-2.5" open={!hasAiEndpoint}>
            <summary className="td-muted cursor-pointer select-none text-[11px] font-medium hover:text-[color:var(--td-text)]">
              {t.settings.aiAdvancedToggle}
            </summary>
            <div className="mt-2.5 space-y-2.5 border-l border-[var(--td-border)] pl-3">
              <div className="flex flex-wrap gap-1.5">
                <input
                  value={aiCodeInput}
                  onChange={(e) => setAiCodeInput(e.target.value)}
                  placeholder={t.settings.aiProfileCodePlaceholder}
                  aria-label={t.settings.aiProfileCodeLabel}
                  className="td-border min-w-0 flex-1 rounded border bg-transparent px-2 py-1 font-mono text-[11px] placeholder:text-[#8b94a3] focus:border-[var(--td-focus)] focus:outline-none"
                />
                <button
                  type="button"
                  disabled={aiBusy || !aiCodeInput.trim()}
                  onClick={() => void handleApplyAiProfileCode()}
                  className="td-border shrink-0 rounded border px-2 py-1 text-[11px] font-medium hover:bg-black/5 disabled:opacity-40 dark:hover:bg-white/5"
                >
                  {t.settings.aiApplyCodeBtn}
                </button>
                <button
                  type="button"
                  disabled={aiBusy || !hasAiEndpoint}
                  onClick={() => void handleExportAiProfileCode()}
                  className="td-border inline-flex shrink-0 items-center gap-1 rounded border px-2 py-1 text-[11px] font-medium hover:bg-black/5 disabled:opacity-40 dark:hover:bg-white/5"
                >
                  {aiCopiedCode ? <Check className="h-3 w-3 text-emerald-600" /> : <Copy className="h-3 w-3" />}
                  {aiCopiedCode ? t.settings.aiExportedCode : t.settings.aiExportCodeBtn}
                </button>
              </div>

              <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                <div>
                  <label className="td-muted mb-0.5 block text-[10.5px]">{t.settings.aiProfileNameLabel}</label>
                  <input
                    value={draft.ai.profile_name}
                    onChange={(e) => setAiField({ profile_name: e.target.value })}
                    placeholder={t.settings.aiProfileNamePlaceholder}
                    className="td-border w-full rounded border bg-transparent px-2 py-1 text-[11px]"
                  />
                </div>
                <div>
                  <label className="td-muted mb-0.5 block text-[10.5px]">{t.settings.aiModelLabel}</label>
                  <input
                    value={draft.ai.model}
                    onChange={(e) => setAiField({ model: e.target.value })}
                    placeholder={t.settings.aiModelPlaceholder}
                    className="td-border w-full rounded border bg-transparent px-2 py-1 font-mono text-[11px]"
                  />
                </div>
                <div>
                  <label className="td-muted mb-0.5 block text-[10.5px]">{t.settings.aiLanUrlLabel}</label>
                  <input
                    value={draft.ai.lan_base_url ?? ''}
                    onChange={(e) => setAiField({ lan_base_url: e.target.value || null })}
                    placeholder={t.settings.aiLanUrlPlaceholder}
                    className="td-border w-full rounded border bg-transparent px-2 py-1 font-mono text-[11px]"
                  />
                </div>
                <div>
                  <label className="td-muted mb-0.5 block text-[10.5px]">{t.settings.aiWanUrlLabel}</label>
                  <input
                    value={draft.ai.wan_base_url ?? ''}
                    onChange={(e) => setAiField({ wan_base_url: e.target.value || null })}
                    placeholder={t.settings.aiWanUrlPlaceholder}
                    className="td-border w-full rounded border bg-transparent px-2 py-1 font-mono text-[11px]"
                  />
                </div>
              </div>

              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-[11px]">
                  <label className="flex items-center gap-1.5">
                    <input
                      type="checkbox"
                      checked={hasNgrokHeader}
                      onChange={(e) => handleToggleNgrokHeader(e.target.checked)}
                    />
                    <span>ngrok-skip-browser-warning: 1</span>
                  </label>
                  <label className="flex items-center gap-1.5">
                    <input
                      type="checkbox"
                      checked={draft.ai.private_ai_only}
                      onChange={(e) => setAiField({ private_ai_only: e.target.checked })}
                    />
                    <span>{t.settings.aiPrivateOnlyLabel}</span>
                  </label>
                </div>
                <button
                  type="button"
                  disabled={aiBusy || !isAiDirty}
                  onClick={() => void handleSaveAiConfig()}
                  className="td-border inline-flex items-center gap-1 rounded border px-2 py-0.5 text-[11px] font-medium hover:bg-black/5 disabled:opacity-40 dark:hover:bg-white/5"
                >
                  <Save className="h-3 w-3" aria-hidden="true" />
                  {t.settings.aiSaveConfigBtn}
                </button>
              </div>
            </div>
          </details>
        </section>

        {/* 2. GIAO DIỆN, NGÔN NGỮ & THANH TASKBAR */}
        <section className="p-3.5">
          <h3 className="text-[11px] font-semibold uppercase tracking-wide">
            {t.settings.appearanceSection}
          </h3>

          <div className="mt-2 grid grid-cols-2 items-end gap-2 sm:grid-cols-5">
            <div className="min-w-0">
              <label className="td-muted mb-0.5 block truncate text-[10.5px]">{t.settings.themeLabel}</label>
              <select
                value={draft.theme}
                onChange={(e) => setDraft({ ...draft, theme: e.target.value as AppConfig['theme'] })}
                className="td-surface td-border w-full rounded border px-2 py-1 text-[11.5px]"
              >
                <option value="dark">{t.settings.themeDarkShort}</option>
                <option value="light">{t.settings.themeLight}</option>
                <option value="ins">{t.settings.themeInsShort}</option>
                <option value="system">{t.settings.themeSystem}</option>
              </select>
            </div>
            <div className="min-w-0">
              <label className="td-muted mb-0.5 block truncate text-[10.5px]">{t.settings.langLabel}</label>
              <select
                value={draft.lang}
                onChange={(e) => setDraft({ ...draft, lang: e.target.value as AppConfig['lang'] })}
                className="td-surface td-border w-full rounded border px-2 py-1 text-[11.5px]"
              >
                <option value="vi">Tiếng Việt</option>
                <option value="en">English</option>
              </select>
            </div>
            <div className="min-w-0">
              <label className="td-muted mb-0.5 block truncate text-[10.5px]">{t.settings.dockLabel}</label>
              <select
                value={draft.dock_mode}
                onChange={(e) =>
                  setDraft({ ...draft, dock_mode: e.target.value as AppConfig['dock_mode'] })
                }
                className="td-surface td-border w-full rounded border px-2 py-1 text-[11.5px]"
              >
                <option value="taskbar_left">{t.settings.dockLeft}</option>
                <option value="bottom_right">{t.settings.dockRight}</option>
              </select>
            </div>
            <div className="min-w-0">
              <label className="td-muted mb-0.5 block truncate text-[10.5px]" title={t.settings.hotkeyLabel}>
                {t.settings.hotkeyLabel}
              </label>
              <input
                value={draft.hotkey}
                onChange={(e) => setDraft({ ...draft, hotkey: e.target.value })}
                className="td-border w-full rounded border bg-transparent px-2 py-1 font-mono text-[11px]"
              />
            </div>
            <div className="min-w-0">
              <label className="td-muted mb-0.5 block truncate text-[10.5px]" title={t.settings.seasonalPreviewLabel}>
                {t.settings.seasonalPreviewLabel}
              </label>
              <select
                value={draft.seasonal_preview ?? ''}
                disabled={!draft.seasonal_ui}
                onChange={(e) =>
                  setDraft({ ...draft, seasonal_preview: e.target.value ? e.target.value : null })
                }
                className="td-surface td-border w-full rounded border px-1.5 py-1 text-[11px] disabled:opacity-45"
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

          <div className="mt-2.5 flex flex-wrap items-center gap-x-4 gap-y-1 text-[11px]">
            <label className="flex items-center gap-1.5">
              <input
                type="checkbox"
                checked={draft.seasonal_ui}
                onChange={(e) => setDraft({ ...draft, seasonal_ui: e.target.checked })}
              />
              <span>{t.appearance.seasonalToggle}</span>
            </label>
            <label className="flex items-center gap-1.5">
              <input
                type="checkbox"
                checked={draft.hide_on_fullscreen}
                onChange={(e) => setDraft({ ...draft, hide_on_fullscreen: e.target.checked })}
              />
              <span>{t.settings.fullscreenLabel}</span>
            </label>
            <label className="flex items-center gap-1.5">
              <input
                type="checkbox"
                checked={draft.toast_enabled}
                onChange={(e) => setDraft({ ...draft, toast_enabled: e.target.checked })}
              />
              <span>{t.settings.toastLabel}</span>
            </label>
            <label className="flex items-center gap-1.5">
              <input
                type="checkbox"
                checked={draft.autostart}
                onChange={(e) => setDraft({ ...draft, autostart: e.target.checked })}
              />
              <span>{t.settings.autostartLabel}</span>
            </label>
          </div>
          {snap.shortcutWarning && (
            <p className="mt-1 text-[11px] text-amber-700 dark:text-amber-400">
              {snap.shortcutWarning}
            </p>
          )}
        </section>

        {/* 3. ĐỒNG BỘ GITHUB (2-HUB) — Inline 3-step dots + collapsible TD1/Clone/LocalVars */}
        <section className="p-3.5">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex min-w-0 flex-wrap items-center gap-2" data-sync-readiness="true">
              <h3 className="text-[11px] font-semibold uppercase tracking-wide">
                {t.settings.hubSection}
              </h3>
              <span className="td-muted font-mono text-[10.5px]">
                <span className={step1Ok ? 'text-emerald-700 dark:text-emerald-400' : ''}>
                  {t.settings.readinessStep1Title} {step1Ok ? '✓' : '·'}
                </span>
                {' · '}
                <span className={step2Ok ? 'text-emerald-700 dark:text-emerald-400' : ''}>
                  {t.settings.readinessStep2Title} {step2Ok ? '✓' : '·'}
                </span>
                {' · '}
                <span className={step3Ok ? 'text-emerald-700 dark:text-emerald-400' : ''}>
                  {t.settings.readinessStep3Title} {step3Ok ? '✓' : '·'}
                </span>
              </span>
            </div>
            <button
              type="button"
              disabled={syncing || !snap.dataDirValid}
              onClick={() => void handleSyncNow()}
              className="td-border inline-flex shrink-0 items-center gap-1 rounded border px-2 py-0.5 text-[11px] font-medium hover:bg-black/5 disabled:opacity-40 dark:hover:bg-white/5"
            >
              <RefreshCw className={`h-3 w-3 ${syncing ? 'animate-spin' : ''}`} aria-hidden="true" />
              {syncing ? t.settings.syncing : t.settings.syncNowBtn}
            </button>
          </div>

          {diag.missing_local_vars.length > 0 && (
            <p role="alert" className="mt-1.5 text-[11px] text-amber-700 dark:text-amber-300">
              {t.settings.missingVarsWarning}{' '}
              <span className="font-mono font-semibold">{diag.missing_local_vars.join(', ')}</span>
            </p>
          )}

          <div className="mt-2.5 grid grid-cols-1 gap-2 sm:grid-cols-12">
            <div className="sm:col-span-5">
              <PathField
                label={t.settings.dataDirLabel}
                value={draft.data_dir ?? ''}
                onChange={(v) => setDraft({ ...draft, data_dir: v.trim() || null })}
                placeholder={'C:\\Users\\you\\TaskDock-Data'}
                openAriaLabel={t.settings.openHubFolder}
                onOpen={draft.data_dir ? () => void openLocalPath(draft.data_dir!) : undefined}
              />
            </div>
            <div className="sm:col-span-5">
              <label className="td-muted mb-0.5 block text-[10.5px] font-semibold">
                {t.settings.remoteUrlLabel}
              </label>
              <div className="flex gap-1.5">
                <input
                  value={remoteDraft}
                  onChange={(e) => setRemoteDraft(e.target.value)}
                  placeholder="https://github.com/<user>/TaskDock-Data.git"
                  className="td-border min-w-0 flex-1 rounded border bg-transparent px-2 py-1 font-mono text-[11px]"
                />
                <button
                  type="button"
                  disabled={!snap.dataDirValid || !remoteDraft.trim()}
                  onClick={() => void handleSaveRemote()}
                  className="td-border shrink-0 rounded border px-2 py-1 text-[11px] font-medium hover:bg-black/5 disabled:opacity-40 dark:hover:bg-white/5"
                >
                  {t.settings.saveRemoteBtn}
                </button>
              </div>
            </div>
            <div className="sm:col-span-2">
              <label className="td-muted mb-0.5 block text-[10.5px] font-semibold">
                {t.settings.machineRoleLabel}
              </label>
              <input
                value={draft.machine_role}
                onChange={(e) => setDraft({ ...draft, machine_role: e.target.value })}
                className="td-border w-full rounded border bg-transparent px-2 py-1 font-mono text-[11px]"
              />
            </div>
          </div>

          {syncResult && (
            <div className="td-muted mt-1.5 flex flex-wrap items-center justify-between gap-2 text-[10.5px]">
              <span>
                <span className="font-mono font-semibold text-[color:var(--td-text)]">
                  {syncResult.status}
                </span>{' '}
                — {snap.config.lang === 'vi' ? syncResult.message_vi : syncResult.message_en}
              </span>
              <span className="font-mono tabular-nums">{syncResult.timestamp_utc}</span>
            </div>
          )}

          {/* Progressive disclosure: TD1 Join Code, Clone 1-click & Local Vars */}
          <details className="mt-2.5">
            <summary className="td-muted cursor-pointer select-none text-[11px] font-medium hover:text-[color:var(--td-text)]">
              {t.settings.hubAdvancedToggle}
            </summary>

            <div className="mt-2.5 space-y-3 border-l border-[var(--td-border)] pl-3">
              {/* TD1:... Join Code */}
              <div data-join-code-card="true" className="space-y-1.5">
                <div className="text-[11px] font-semibold">{t.settings.joinCodeSection}</div>
                {!diag.has_remote ? (
                  <p className="td-muted text-[11px]">{t.settings.joinCodeNoRemote}</p>
                ) : joinLoading ? (
                  <p className="td-muted text-[11px]">{t.settings.joinCodeLoading}</p>
                ) : joinError ? (
                  <ErrorCard3Part title={t.common.errorTitle} cause={joinError} />
                ) : joinInfo ? (
                  <>
                    <div className="flex flex-wrap items-center gap-1.5">
                      <code
                        data-join-code-value="true"
                        className="td-surface-subtle td-border min-w-0 flex-1 select-all truncate rounded border px-2 py-1 font-mono text-[10.5px]"
                        title={joinInfo.code}
                      >
                        {joinInfo.code}
                      </code>
                      <button
                        type="button"
                        onClick={() => void handleCopyJoinCode()}
                        className="td-border inline-flex shrink-0 items-center gap-1 rounded border px-2 py-1 text-[11px] font-medium hover:bg-black/5 dark:hover:bg-white/5"
                      >
                        {copiedCode ? <Check className="h-3 w-3 text-emerald-600" /> : <Copy className="h-3 w-3" />}
                        {copiedCode ? t.settings.joinCodeCopied : t.settings.joinCodeCopyBtn}
                      </button>
                      <button
                        type="button"
                        onClick={() => void handleCopyFallbackCmd()}
                        className="td-muted shrink-0 rounded px-1.5 py-1 text-[10.5px] hover:bg-black/5 hover:text-inherit dark:hover:bg-white/5"
                      >
                        {copiedCmd ? t.settings.joinCodeCopiedCmd : 'git clone'}
                      </button>
                    </div>
                    <p className="td-muted text-[10.5px]">{t.settings.joinCodeSafetyNote}</p>
                  </>
                ) : null}
              </div>

              {/* Clone 1-click */}
              <form
                data-clone-panel="true"
                onSubmit={(e) => void handleCloneSubmit(e)}
                className="space-y-2"
              >
                <div className="text-[11px] font-semibold">{t.settings.cloneSection}</div>
                <div className="grid grid-cols-1 gap-2 sm:grid-cols-12">
                  <input
                    value={cloneCodeOrUrl}
                    onChange={(e) => setCloneCodeOrUrl(e.target.value)}
                    placeholder={t.settings.cloneCodeOrUrlPlaceholder}
                    className="td-border rounded border bg-transparent px-2 py-1 font-mono text-[11px] sm:col-span-5"
                  />
                  <input
                    value={cloneTargetDir}
                    onChange={(e) => setCloneTargetDir(e.target.value)}
                    placeholder={'C:\\Users\\you\\TaskDock-Data'}
                    className="td-border rounded border bg-transparent px-2 py-1 font-mono text-[11px] sm:col-span-3"
                  />
                  <select
                    value={cloneRole}
                    onChange={(e) => {
                      setCloneRole(e.target.value);
                      setCloneRoleTouched(true);
                    }}
                    className="td-surface td-border rounded border px-1.5 py-1 text-[11px] sm:col-span-2"
                  >
                    <option value="personal-pc">personal-pc</option>
                    <option value="work-pc">work-pc</option>
                  </select>
                  <button
                    type="submit"
                    disabled={cloning || !cloneCodeOrUrl.trim() || !cloneTargetDir.trim()}
                    className="td-border rounded border px-2 py-1 text-[11px] font-medium hover:bg-black/5 disabled:opacity-40 dark:hover:bg-white/5 sm:col-span-2"
                  >
                    {cloning ? t.settings.cloning : t.settings.cloneBtn}
                  </button>
                </div>
                {parsedJoin && (
                  <p className="font-mono text-[10.5px] text-emerald-700 dark:text-emerald-400">
                    {t.settings.cloneParsedOk}: {parsedJoin.remoteUrl} ({parsedJoin.branch})
                  </p>
                )}
                {parseError && (
                  <p className="text-[11px] text-red-700 dark:text-red-400">{parseError}</p>
                )}
                {cloneSuccess && (
                  <p className="text-[11px] text-emerald-700 dark:text-emerald-400">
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

              {/* Local Variables */}
              {snap.dataDirValid && (
                <div className="space-y-1.5">
                  <div className="flex items-center justify-between">
                    <span className="text-[11px] font-semibold">{t.settings.localVarsSection}</span>
                    <button
                      type="button"
                      onClick={() => void handleSaveVars()}
                      className="td-border rounded border px-2 py-0.5 text-[10.5px] font-medium hover:bg-black/5 dark:hover:bg-white/5"
                    >
                      {t.settings.saveVarsBtn}
                    </button>
                  </div>
                  <div className="space-y-1">
                    {Object.entries(varsState.vars).map(([k, v]) => (
                      <div key={k} className="flex items-center gap-1.5">
                        <span className="w-36 shrink-0 truncate font-mono text-[10.5px] font-semibold">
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
                          className="td-border min-w-0 flex-1 rounded border bg-transparent px-2 py-0.5 font-mono text-[10.5px]"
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
                          <Trash2 className="h-3 w-3" aria-hidden="true" />
                        </button>
                      </div>
                    ))}
                    <div className="flex items-center gap-1.5 pt-1">
                      <input
                        placeholder={t.settings.varNamePlaceholder}
                        value={newVarKey}
                        onChange={(e) => setNewVarKey(e.target.value)}
                        className="td-border w-36 rounded border bg-transparent px-2 py-0.5 font-mono text-[10.5px]"
                      />
                      <input
                        placeholder={t.settings.varPathPlaceholder}
                        value={newVarVal}
                        onChange={(e) => setNewVarVal(e.target.value)}
                        className="td-border min-w-0 flex-1 rounded border bg-transparent px-2 py-0.5 font-mono text-[10.5px]"
                      />
                      <button
                        type="button"
                        onClick={handleAddVar}
                        className="td-border inline-flex shrink-0 items-center gap-1 rounded border px-2 py-0.5 text-[10.5px] font-medium hover:bg-black/5 dark:hover:bg-white/5"
                      >
                        <Plus className="h-3 w-3" aria-hidden="true" />
                        {t.settings.addVarBtn}
                      </button>
                    </div>
                  </div>
                </div>
              )}
            </div>
          </details>
        </section>

        {/* 4. LOCAL AGENT API (127.0.0.1) — 1 compact line + collapsible details */}
        <section data-settings-local-api="true" className="p-3.5">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex min-w-0 flex-wrap items-center gap-2.5">
              <label className="flex cursor-pointer items-center gap-1.5 text-[11px] font-semibold uppercase tracking-wide">
                <input
                  type="checkbox"
                  checked={draft.local_api_enabled}
                  onChange={(e) => setDraft({ ...draft, local_api_enabled: e.target.checked })}
                />
                <span>{t.settings.localApiSection}</span>
              </label>
              <span className="inline-flex items-center gap-1.5 font-mono text-[11px]">
                <span
                  className={`h-1.5 w-1.5 rounded-full ${
                    apiRunning ? 'bg-emerald-600 dark:bg-emerald-400' : 'bg-slate-400'
                  }`}
                />
                <span>{activeApiBaseUrl ?? t.settings.localApiStatusStopped}</span>
              </span>
              <span className="td-muted hidden text-[10.5px] md:inline">
                · {t.settings.localApiSecurityBadge}
              </span>
            </div>

            <div className="flex shrink-0 items-center gap-1.5">
              <button
                type="button"
                disabled={!activeApiBaseUrl}
                onClick={() => void handleCopyApiUrl()}
                className="td-border inline-flex items-center gap-1 rounded border px-2 py-0.5 text-[11px] font-medium hover:bg-black/5 disabled:opacity-40 dark:hover:bg-white/5"
              >
                {apiCopiedUrl ? <Check className="h-3 w-3 text-emerald-600" /> : <Copy className="h-3 w-3" />}
                {apiCopiedUrl ? t.settings.localApiCopiedUrl : t.settings.localApiCopyUrlBtn}
              </button>
              <button
                type="button"
                disabled={!apiRunning}
                onClick={() => void handleCopyApiToken()}
                className="td-border inline-flex items-center gap-1 rounded border px-2 py-0.5 text-[11px] font-medium hover:bg-black/5 disabled:opacity-40 dark:hover:bg-white/5"
              >
                {apiCopiedToken ? <Check className="h-3 w-3 text-emerald-600" /> : <Copy className="h-3 w-3" />}
                {apiCopiedToken ? t.settings.localApiCopiedToken : t.settings.localApiCopyTokenBtn}
              </button>
            </div>
          </div>

          {apiNotice && (
            <p role="status" className="mt-1.5 text-[11px] text-emerald-700 dark:text-emerald-400">
              {apiNotice}
            </p>
          )}
          {apiError && (
            <div className="mt-2">
              <ErrorCard3Part
                title={t.common.errorTitle}
                cause={apiError}
                actionLabel={t.common.close}
                onAction={() => setApiError(null)}
              />
            </div>
          )}

          <details className="mt-2">
            <summary className="td-muted cursor-pointer select-none text-[11px] font-medium hover:text-[color:var(--td-text)]">
              {t.settings.localApiAdvancedToggle}
            </summary>
            <div className="mt-2 space-y-2 border-l border-[var(--td-border)] pl-3">
              <div className="grid grid-cols-1 gap-2 sm:grid-cols-12">
                <div className="sm:col-span-2">
                  <label className="td-muted mb-0.5 block text-[10.5px]">{t.settings.localApiPortLabel}</label>
                  <input
                    type="number"
                    min={1024}
                    max={65535}
                    value={draft.local_api_port}
                    onChange={(e) =>
                      setDraft({
                        ...draft,
                        local_api_port: Math.min(65535, Math.max(1024, Number(e.target.value) || 47821)),
                      })
                    }
                    className="td-border w-full rounded border bg-transparent px-2 py-1 font-mono text-[11px]"
                  />
                </div>
                <div className="sm:col-span-6">
                  <label className="td-muted mb-0.5 block text-[10.5px]">{t.settings.localApiDiscoveryLabel}</label>
                  <input
                    readOnly
                    value={activeApiDiscoveryPath}
                    className="td-surface-subtle td-border w-full rounded border px-2 py-1 font-mono text-[10.5px]"
                  />
                </div>
                <div className="sm:col-span-4">
                  <label className="td-muted mb-0.5 block text-[10.5px]">{t.settings.localApiTokenLabel}</label>
                  <div className="flex gap-1.5">
                    <input
                      readOnly
                      value={localApiInfo?.tokenPreview || '—'}
                      className="td-surface-subtle td-border min-w-0 flex-1 rounded border px-2 py-1 font-mono text-[10.5px]"
                    />
                    <button
                      type="button"
                      disabled={apiRotating || !apiRunning}
                      onClick={() => void handleRotateApiToken()}
                      className="td-border shrink-0 rounded border px-2 py-1 text-[10.5px] font-medium hover:bg-black/5 disabled:opacity-40 dark:hover:bg-white/5"
                    >
                      {apiRotating ? t.settings.localApiRotatingToken : t.settings.localApiRotateTokenBtn}
                    </button>
                  </div>
                </div>
              </div>

              <div className="relative">
                <pre className="td-surface-subtle td-border overflow-x-auto rounded border p-2 font-mono text-[10px] leading-relaxed">
                  {localApiExampleSnippet}
                </pre>
                <button
                  type="button"
                  onClick={() => void handleCopyApiExample()}
                  className="td-surface td-border absolute right-1.5 top-1.5 inline-flex items-center gap-1 rounded border px-1.5 py-0.5 text-[10px] font-medium hover:bg-black/5 dark:hover:bg-white/5"
                >
                  {apiCopiedExample ? <Check className="h-2.5 w-2.5 text-emerald-600" /> : <Copy className="h-2.5 w-2.5" />}
                  {apiCopiedExample ? t.settings.localApiCopiedExample : t.settings.localApiCopyExampleBtn}
                </button>
              </div>
            </div>
          </details>
        </section>
      </div>

      {/* Minimal footer row */}
      <div className="flex items-center justify-end pt-0.5">
        <button
          type="button"
          onClick={() => void quitApp()}
          className="inline-flex shrink-0 items-center gap-1 rounded border border-red-500/35 px-2.5 py-1 text-[11px] font-medium text-red-700 hover:bg-red-500/10 dark:text-red-300"
        >
          <Power className="h-3 w-3" aria-hidden="true" />
          {t.settings.quitApp}
        </button>
      </div>

      {/* Single Primary CTA on Settings: Sticky Save Bar when dirty */}
      {isDirty && (
        <div className="td-surface td-border sticky bottom-2 z-30 flex items-center justify-between gap-3 rounded-md border border-l-4 border-l-amber-500 px-3.5 py-2 shadow-md">
          <div className="flex items-center gap-2">
            <AlertTriangle className="h-4 w-4 shrink-0 text-amber-600 dark:text-amber-400" aria-hidden="true" />
            <span className="font-semibold">{t.settings.dirtyBanner}</span>
          </div>
          <div className="flex shrink-0 items-center gap-2">
            <button
              type="button"
              onClick={() => setDraft(snap.config)}
              className="td-border inline-flex items-center gap-1 rounded border px-2.5 py-1 font-medium hover:bg-black/5 dark:hover:bg-white/5"
            >
              <Undo2 className="h-3 w-3" aria-hidden="true" />
              {t.settings.discardChangesBtn}
            </button>
            <button
              type="button"
              onClick={() => void handleSaveSettings()}
              className="td-cta inline-flex items-center gap-1 rounded px-3 py-1 font-semibold"
            >
              <Save className="h-3 w-3" aria-hidden="true" />
              {t.settings.saveChangesBtn}
            </button>
          </div>
        </div>
      )}
    </div>
  );
}
