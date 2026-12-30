import {
  AlertTriangle,
  Check,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  Circle,
  Copy,
  GitBranch,
  KeyRound,
  Plus,
  Power,
  RefreshCw,
  Save,
  ShieldCheck,
  Trash2,
  Undo2,
} from 'lucide-react';
import { useEffect, useState } from 'react';
import type { TranslationDict } from '../../i18n/vi';
import {
  cloneAndConnectHub,
  copyToClipboard,
  getLocalVars,
  getSyncJoinCode,
  openLocalPath,
  parseSyncJoinCode,
  quitApp,
  saveLocalVars,
  saveSettings,
  setRemoteUrl,
  syncNow,
} from '../../lib/host';
import { ALL_HOLIDAYS } from '../../lib/seasonal';
import type {
  AppConfig,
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
}

// UX: Dense 2-column hairline settings rows (3-step Sync Readiness + TD1 Join Code + 1-click Clone + Sticky Save Bar).
export function SettingsTab({ snap, t, onRefresh }: SettingsTabProps) {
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

  // Clone 1-click panel state (expanded by default when Private Hub is not connected yet)
  const [cloneOpen, setCloneOpen] = useState(!snap.dataDirValid);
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
      // Keep all form inputs intact so user can retry after gh auth login / credential popup
      setCloneError(String(err));
    } finally {
      setCloning(false);
    }
  };

  // 3-step Sync Readiness evaluation
  const step1State: 'ok' | 'warn' | 'idle' =
    diag.data_dir_valid && diag.has_git_dir ? 'ok' : diag.data_dir_valid ? 'warn' : 'idle';
  const step1Detail =
    step1State === 'ok'
      ? `${t.settings.readinessStep1Ok} · ${diag.branch}`
      : diag.data_dir_valid
        ? t.settings.readinessStep1NoGit
        : t.settings.readinessStep1NoDir;

  const step2State: 'ok' | 'idle' = diag.has_remote ? 'ok' : 'idle';
  const step2Detail = diag.has_remote
    ? diag.remote_url ?? t.settings.readinessStep2Ok
    : t.settings.readinessStep2Missing;

  const isSyncedUpstream =
    diag.has_upstream ||
    snap.lastSync?.status === 'SYNCED' ||
    snap.lastSync?.status === 'NO_CHANGES';

  const step3State: 'ok' | 'warn' | 'idle' = !diag.git_available
    ? 'warn'
    : step1State === 'ok' && step2State === 'ok' && isSyncedUpstream
      ? 'ok'
      : step1State === 'ok' && step2State === 'ok'
        ? 'warn'
        : 'idle';

  const step3Detail = !diag.git_available
    ? t.settings.readinessStep3NoGitBin
    : step3State === 'ok'
      ? t.settings.readinessStep3Ok
      : step1State === 'ok' && step2State === 'ok'
        ? t.settings.readinessStep3NeedPush
        : t.settings.readinessStep3Pending;

  const readinessSteps = [
    { key: 's1', title: t.settings.readinessStep1Title, detail: step1Detail, state: step1State },
    { key: 's2', title: t.settings.readinessStep2Title, detail: step2Detail, state: step2State },
    { key: 's3', title: t.settings.readinessStep3Title, detail: step3Detail, state: step3State },
  ];

  return (
    <div className="max-w-4xl space-y-4 pb-16 text-xs">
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
          className="rounded border border-emerald-500/40 bg-emerald-500/10 px-3 py-1.5 font-medium text-emerald-700 dark:text-emerald-300"
        >
          {t.settings.savedOk}
        </div>
      )}

      {/* 1. Private Hub & Git Sync + 3-Step Sync Readiness Strip */}
      <section className="td-surface td-border overflow-hidden rounded-md border">
        <div className="td-border td-surface-subtle flex flex-wrap items-center justify-between gap-2 border-b px-3.5 py-2">
          <div>
            <h3 className="text-[11px] font-semibold uppercase tracking-wide">
              {t.settings.hubSection}
            </h3>
            <p className="td-muted text-[11px]">{t.settings.hubNote}</p>
          </div>
          <button
            type="button"
            disabled={syncing || !snap.dataDirValid}
            onClick={() => void handleSyncNow()}
            className="td-cta inline-flex shrink-0 items-center gap-1.5 rounded px-2.5 py-1 text-[11px] font-semibold disabled:opacity-40"
          >
            <RefreshCw className={`h-3 w-3 ${syncing ? 'animate-spin' : ''}`} aria-hidden="true" />
            {syncing ? t.settings.syncing : t.settings.syncNowBtn}
          </button>
        </div>

        {/* 3-Step Sync Readiness Strip */}
        <div
          data-sync-readiness="true"
          className="td-border grid grid-cols-1 divide-y divide-[var(--td-border)] border-b sm:grid-cols-3 sm:divide-x sm:divide-y-0"
        >
          {readinessSteps.map((step) => (
            <div key={step.key} className="flex items-start gap-2 px-3.5 py-2.5">
              {step.state === 'ok' ? (
                <CheckCircle2
                  className="mt-0.5 h-3.5 w-3.5 shrink-0 text-emerald-700 dark:text-emerald-400"
                  aria-hidden="true"
                />
              ) : step.state === 'warn' ? (
                <AlertTriangle
                  className="mt-0.5 h-3.5 w-3.5 shrink-0 text-amber-700 dark:text-amber-300"
                  aria-hidden="true"
                />
              ) : (
                <Circle className="td-muted mt-0.5 h-3.5 w-3.5 shrink-0" aria-hidden="true" />
              )}
              <div className="min-w-0 flex-1">
                <div className="text-[11px] font-semibold">{step.title}</div>
                <div
                  title={step.detail}
                  className={`mt-0.5 truncate text-[10.5px] ${
                    step.state === 'ok'
                      ? 'text-emerald-700 dark:text-emerald-300'
                      : step.state === 'warn'
                        ? 'text-amber-700 dark:text-amber-300'
                        : 'td-muted'
                  }`}
                >
                  {step.detail}
                </div>
              </div>
            </div>
          ))}
        </div>

        {/* Missing local-vars warning line */}
        {diag.missing_local_vars.length > 0 && (
          <div
            role="alert"
            className="flex items-start gap-2 border-b border-amber-500/40 bg-amber-50 px-3.5 py-2 text-[11px] text-amber-950 dark:bg-amber-950/60 dark:text-amber-100"
          >
            <AlertTriangle
              className="mt-0.5 h-3.5 w-3.5 shrink-0 text-amber-700 dark:text-amber-300"
              aria-hidden="true"
            />
            <div className="min-w-0 flex-1">
              <span>{t.settings.missingVarsWarning} </span>
              <span className="font-mono font-semibold">
                {diag.missing_local_vars.join(', ')}
              </span>
            </div>
          </div>
        )}

        <div className="space-y-3 p-3.5">
          <PathField
            label={t.settings.dataDirLabel}
            value={draft.data_dir ?? ''}
            onChange={(v) => setDraft({ ...draft, data_dir: v.trim() || null })}
            placeholder={'C:\\Users\\you\\TaskDock-Data'}
            openAriaLabel={t.settings.openHubFolder}
            onOpen={draft.data_dir ? () => void openLocalPath(draft.data_dir!) : undefined}
          />

          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <div>
              <label className="td-muted mb-1 block text-[11px] font-semibold">
                {t.settings.machineRoleLabel}
              </label>
              <input
                value={draft.machine_role}
                onChange={(e) => setDraft({ ...draft, machine_role: e.target.value })}
                className="td-border w-full rounded border bg-transparent px-2.5 py-1 font-mono"
              />
            </div>
            <div>
              <label className="td-muted mb-1 block text-[11px] font-semibold">
                {t.settings.machineNameLabel}
              </label>
              <input
                value={draft.machine_name}
                onChange={(e) => setDraft({ ...draft, machine_name: e.target.value })}
                className="td-border w-full rounded border bg-transparent px-2.5 py-1 font-mono"
              />
            </div>
          </div>

          <div>
            <label className="td-muted mb-1 block text-[11px] font-semibold">
              {t.settings.remoteUrlLabel}
            </label>
            <div className="flex gap-2">
              <input
                value={remoteDraft}
                onChange={(e) => setRemoteDraft(e.target.value)}
                placeholder="https://github.com/<user>/TaskDock-Data.git"
                className="td-border min-w-0 flex-1 rounded border bg-transparent px-2.5 py-1 font-mono"
              />
              <button
                type="button"
                disabled={!snap.dataDirValid || !remoteDraft.trim()}
                onClick={() => void handleSaveRemote()}
                className="td-border shrink-0 rounded border px-2.5 py-1 font-medium hover:bg-black/5 disabled:opacity-40 dark:hover:bg-white/5"
              >
                {t.settings.saveRemoteBtn}
              </button>
            </div>
          </div>

          {syncResult && (
            <div className="td-border flex flex-wrap items-center justify-between gap-2 border-t pt-2.5 text-[11px]">
              <div className="flex items-center gap-2">
                <span className="font-mono font-semibold">{syncResult.status}</span>
                <span className="td-muted">
                  {snap.config.lang === 'vi' ? syncResult.message_vi : syncResult.message_en}
                </span>
              </div>
              <span className="td-muted font-mono text-[10px] tabular-nums">
                {syncResult.timestamp_utc}
              </span>
            </div>
          )}
        </div>
      </section>

      {/* 1b. Sync Join Code for Machine 2 (TD1:...) */}
      <section
        data-join-code-card="true"
        className="td-surface td-border overflow-hidden rounded-md border"
      >
        <div className="td-border td-surface-subtle flex items-center justify-between gap-2 border-b px-3.5 py-2">
          <div className="flex items-center gap-1.5">
            <KeyRound className="td-muted h-3.5 w-3.5 shrink-0" aria-hidden="true" />
            <h3 className="text-[11px] font-semibold uppercase tracking-wide">
              {t.settings.joinCodeSection}
            </h3>
          </div>
          {joinInfo && (
            <span className="td-muted font-mono text-[10px]">{joinInfo.branch}</span>
          )}
        </div>

        <div className="space-y-2.5 p-3.5">
          {!diag.has_remote ? (
            <p className="td-muted text-[11.5px]">{t.settings.joinCodeNoRemote}</p>
          ) : joinLoading ? (
            <p className="td-muted text-[11.5px]" aria-busy="true">
              {t.settings.joinCodeLoading}
            </p>
          ) : joinError ? (
            <ErrorCard3Part title={t.common.errorTitle} cause={joinError} />
          ) : joinInfo ? (
            <>
              <div className="flex flex-col gap-2 sm:flex-row sm:items-center">
                <code
                  data-join-code-value="true"
                  className="td-surface-subtle td-border min-w-0 flex-1 select-all break-all rounded border px-2.5 py-1.5 font-mono text-[11px]"
                >
                  {joinInfo.code}
                </code>
                <button
                  type="button"
                  onClick={() => void handleCopyJoinCode()}
                  className="td-cta inline-flex shrink-0 items-center justify-center gap-1.5 whitespace-nowrap rounded px-3 py-1.5 text-[11px] font-semibold"
                >
                  {copiedCode ? (
                    <Check className="h-3.5 w-3.5" aria-hidden="true" />
                  ) : (
                    <Copy className="h-3.5 w-3.5" aria-hidden="true" />
                  )}
                  {copiedCode ? t.settings.joinCodeCopied : t.settings.joinCodeCopyBtn}
                </button>
              </div>

              <div className="flex items-center gap-1.5 text-[11px] text-emerald-700 dark:text-emerald-300">
                <ShieldCheck className="h-3.5 w-3.5 shrink-0" aria-hidden="true" />
                <span>{t.settings.joinCodeSafetyNote}</span>
              </div>

              <details className="td-border rounded border">
                <summary className="td-muted cursor-pointer select-none px-2.5 py-1.5 text-[11px] font-medium hover:text-[color:var(--td-text)]">
                  {t.settings.joinCodeFallbackToggle}
                </summary>
                <div className="td-border flex flex-col gap-2 border-t px-2.5 py-2 sm:flex-row sm:items-center">
                  <code className="min-w-0 flex-1 select-all break-all font-mono text-[10.5px]">
                    {fallbackPowerShellCmd}
                  </code>
                  <button
                    type="button"
                    onClick={() => void handleCopyFallbackCmd()}
                    className="td-border inline-flex shrink-0 items-center gap-1 whitespace-nowrap rounded border px-2 py-1 text-[10.5px] font-medium hover:bg-black/5 dark:hover:bg-white/5"
                  >
                    {copiedCmd ? (
                      <Check className="h-3 w-3 text-emerald-600 dark:text-emerald-400" aria-hidden="true" />
                    ) : (
                      <Copy className="h-3 w-3" aria-hidden="true" />
                    )}
                    {copiedCmd ? t.settings.joinCodeCopiedCmd : t.settings.joinCodeCopyCmd}
                  </button>
                </div>
              </details>
            </>
          ) : null}
        </div>
      </section>

      {/* 1c. Connect this PC to an existing Private Hub (1-click Clone) */}
      <section
        data-clone-panel="true"
        className="td-surface td-border overflow-hidden rounded-md border"
      >
        <button
          type="button"
          data-clone-toggle="true"
          aria-expanded={cloneOpen}
          onClick={() => setCloneOpen((v) => !v)}
          className="td-surface-subtle flex w-full items-center justify-between gap-2 px-3.5 py-2 text-left hover:bg-black/[0.03] focus:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--td-focus)] dark:hover:bg-white/[0.03]"
        >
          <div className="flex items-center gap-1.5">
            <GitBranch className="td-muted h-3.5 w-3.5 shrink-0" aria-hidden="true" />
            <span className="text-[11px] font-semibold uppercase tracking-wide">
              {t.settings.cloneSection}
            </span>
          </div>
          {cloneOpen ? (
            <ChevronDown className="td-muted h-4 w-4 shrink-0" aria-hidden="true" />
          ) : (
            <ChevronRight className="td-muted h-4 w-4 shrink-0" aria-hidden="true" />
          )}
        </button>

        {cloneOpen && (
          <form
            onSubmit={(e) => void handleCloneSubmit(e)}
            className="td-border space-y-3 border-t p-3.5"
          >
            <p className="td-muted text-[11px]">{t.settings.cloneHint}</p>

            {cloneSuccess && (
              <div
                role="status"
                className="rounded border border-emerald-500/40 bg-emerald-500/10 px-3 py-1.5 font-medium text-emerald-700 dark:text-emerald-300"
              >
                {t.settings.cloneSuccess}
              </div>
            )}

            {cloneError && (
              <ErrorCard3Part
                title={t.settings.cloneErrorTitle}
                cause={`${cloneError} — ${t.settings.cloneErrorGuidance}`}
                actionLabel={t.common.retry}
                onAction={() => void handleCloneSubmit()}
              />
            )}

            <div>
              <label className="td-muted mb-1 block text-[11px] font-semibold">
                {t.settings.cloneCodeOrUrlLabel}
              </label>
              <input
                type="text"
                value={cloneCodeOrUrl}
                onChange={(e) => setCloneCodeOrUrl(e.target.value)}
                placeholder={t.settings.cloneCodeOrUrlPlaceholder}
                className="td-border w-full rounded border bg-transparent px-2.5 py-1.5 font-mono text-[11px] placeholder:text-[#8b94a3] focus:border-[var(--td-focus)] focus:outline-none"
              />
              {parsedJoin && (
                <div className="mt-1.5 flex flex-wrap items-center gap-x-2 gap-y-0.5 rounded border border-emerald-500/40 bg-emerald-500/10 px-2.5 py-1 text-[11px] text-emerald-800 dark:text-emerald-200">
                  <CheckCircle2 className="h-3.5 w-3.5 shrink-0" aria-hidden="true" />
                  <span className="font-semibold">{t.settings.cloneParsedOk}:</span>
                  <span className="break-all font-mono">{parsedJoin.remoteUrl}</span>
                  <span className="font-mono text-[10px]">
                    ({t.settings.cloneParsedBranch}: {parsedJoin.branch})
                  </span>
                </div>
              )}
              {parseError && (
                <p className="mt-1 text-[11px] text-red-700 dark:text-red-400">{parseError}</p>
              )}
            </div>

            <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
              <div className="sm:col-span-3">
                <label className="td-muted mb-1 block text-[11px] font-semibold">
                  {t.settings.cloneTargetDirLabel}
                </label>
                <input
                  type="text"
                  value={cloneTargetDir}
                  onChange={(e) => setCloneTargetDir(e.target.value)}
                  placeholder={'C:\\Users\\you\\TaskDock-Data'}
                  className="td-border w-full rounded border bg-transparent px-2.5 py-1.5 font-mono text-[11px] placeholder:text-[#8b94a3] focus:border-[var(--td-focus)] focus:outline-none"
                />
              </div>

              <div>
                <label className="td-muted mb-1 block text-[11px] font-semibold">
                  {t.settings.machineRoleLabel}
                </label>
                <select
                  value={cloneRole}
                  onChange={(e) => {
                    setCloneRole(e.target.value);
                    setCloneRoleTouched(true);
                  }}
                  className="td-surface td-border w-full rounded border px-2 py-1.5 font-mono text-[11px]"
                >
                  <option value="personal-pc">{t.settings.cloneRolePersonal}</option>
                  <option value="work-pc">{t.settings.cloneRoleWork}</option>
                </select>
              </div>

              <div className="sm:col-span-2">
                <label className="td-muted mb-1 block text-[11px] font-semibold">
                  {t.settings.machineNameLabel}
                </label>
                <input
                  type="text"
                  value={cloneMachineName}
                  onChange={(e) => setCloneMachineName(e.target.value)}
                  className="td-border w-full rounded border bg-transparent px-2.5 py-1.5 font-mono text-[11px] focus:border-[var(--td-focus)] focus:outline-none"
                />
              </div>
            </div>

            <div className="flex flex-wrap items-center justify-between gap-2 pt-1">
              <p className="td-muted min-w-0 flex-1 text-[10.5px]">{t.settings.cloneAuthNote}</p>
              <button
                type="submit"
                disabled={cloning || !cloneCodeOrUrl.trim() || !cloneTargetDir.trim()}
                className="td-cta inline-flex shrink-0 items-center gap-1.5 rounded px-3 py-1.5 text-[11px] font-semibold disabled:opacity-40"
              >
                <RefreshCw
                  className={`h-3 w-3 ${cloning ? 'animate-spin' : ''}`}
                  aria-hidden="true"
                />
                {cloning ? t.settings.cloning : t.settings.cloneBtn}
              </button>
            </div>
          </form>
        )}
      </section>

      {/* 2. Appearance, INS Mode & Vietnamese Seasonal UI */}
      <section className="td-surface td-border overflow-hidden rounded-md border">
        <div className="td-border td-surface-subtle border-b px-3.5 py-2">
          <h3 className="text-[11px] font-semibold uppercase tracking-wide">
            {t.settings.appearanceSection}
          </h3>
        </div>

        <div className="grid grid-cols-1 gap-3 p-3.5 sm:grid-cols-2 lg:grid-cols-4">
          <div>
            <label className="td-muted mb-1 block text-[11px] font-semibold">
              {t.settings.themeLabel}
            </label>
            <select
              value={draft.theme}
              onChange={(e) => setDraft({ ...draft, theme: e.target.value as AppConfig['theme'] })}
              className="td-surface td-border w-full rounded border px-2 py-1"
            >
              <option value="dark">{t.settings.themeDark}</option>
              <option value="light">{t.settings.themeLight}</option>
              <option value="ins">{t.settings.themeIns}</option>
              <option value="system">{t.settings.themeSystem}</option>
            </select>
          </div>
          <div>
            <label className="td-muted mb-1 block text-[11px] font-semibold">
              {t.settings.langLabel}
            </label>
            <select
              value={draft.lang}
              onChange={(e) => setDraft({ ...draft, lang: e.target.value as AppConfig['lang'] })}
              className="td-surface td-border w-full rounded border px-2 py-1"
            >
              <option value="vi">Tiếng Việt</option>
              <option value="en">English</option>
            </select>
          </div>
          <div>
            <label className="td-muted mb-1 block text-[11px] font-semibold">
              {t.settings.dockLabel}
            </label>
            <select
              value={draft.dock_mode}
              onChange={(e) =>
                setDraft({ ...draft, dock_mode: e.target.value as AppConfig['dock_mode'] })
              }
              className="td-surface td-border w-full rounded border px-2 py-1"
            >
              <option value="taskbar_left">{t.settings.dockLeft}</option>
              <option value="bottom_right">{t.settings.dockRight}</option>
            </select>
          </div>
          <div>
            <label className="td-muted mb-1 block text-[11px] font-semibold">
              {t.settings.offsetLabel}
            </label>
            <input
              type="number"
              value={draft.pill_offset_x}
              onChange={(e) => setDraft({ ...draft, pill_offset_x: Number(e.target.value) || 0 })}
              className="td-border w-full rounded border bg-transparent px-2.5 py-1 font-mono"
            />
          </div>
        </div>

        <div className="td-border grid grid-cols-1 gap-3 border-t p-3.5 sm:grid-cols-2">
          <div className="flex flex-col justify-center gap-2">
            <label className="flex items-center gap-2 text-[11.5px]">
              <input
                type="checkbox"
                checked={draft.seasonal_ui}
                onChange={(e) => setDraft({ ...draft, seasonal_ui: e.target.checked })}
              />
              <span>{t.settings.seasonalLabel}</span>
            </label>
          </div>
          <div>
            <label className="td-muted mb-1 block text-[11px] font-semibold">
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
              className="td-surface td-border w-full rounded border px-2 py-1 disabled:opacity-50"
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

        <div className="td-border grid grid-cols-1 gap-3 border-t p-3.5 sm:grid-cols-2">
          <div>
            <label className="td-muted mb-1 block text-[11px] font-semibold">
              {t.settings.hotkeyLabel}
            </label>
            <input
              value={draft.hotkey}
              onChange={(e) => setDraft({ ...draft, hotkey: e.target.value })}
              className="td-border w-full rounded border bg-transparent px-2.5 py-1 font-mono"
            />
            {snap.shortcutWarning && (
              <p className="mt-1 text-[11px] text-amber-700 dark:text-amber-400">
                {snap.shortcutWarning}
              </p>
            )}
          </div>
          <div className="flex flex-col justify-center gap-1.5 text-[11.5px]">
            <label className="flex items-center gap-2">
              <input
                type="checkbox"
                checked={draft.hide_on_fullscreen}
                onChange={(e) => setDraft({ ...draft, hide_on_fullscreen: e.target.checked })}
              />
              <span>{t.settings.fullscreenLabel}</span>
            </label>
            <label className="flex items-center gap-2">
              <input
                type="checkbox"
                checked={draft.toast_enabled}
                onChange={(e) => setDraft({ ...draft, toast_enabled: e.target.checked })}
              />
              <span>{t.settings.toastLabel}</span>
            </label>
            <label className="flex items-center gap-2">
              <input
                type="checkbox"
                checked={draft.autostart}
                onChange={(e) => setDraft({ ...draft, autostart: e.target.checked })}
              />
              <span>{t.settings.autostartLabel}</span>
            </label>
          </div>
        </div>
      </section>

      {/* 3. Local Variables */}
      {snap.dataDirValid && (
        <section className="td-surface td-border overflow-hidden rounded-md border">
          <div className="td-border td-surface-subtle flex items-center justify-between border-b px-3.5 py-2">
            <h3 className="text-[11px] font-semibold uppercase tracking-wide">
              {t.settings.localVarsSection}
            </h3>
            <button
              type="button"
              onClick={() => void handleSaveVars()}
              className="td-border rounded border px-2 py-0.5 text-[11px] font-medium hover:bg-black/5 dark:hover:bg-white/5"
            >
              {t.settings.saveVarsBtn}
            </button>
          </div>
          <div className="divide-y divide-[var(--td-border)] p-2">
            {Object.entries(varsState.vars).map(([k, v]) => (
              <div key={k} className="flex items-center gap-2 px-1.5 py-1">
                <span className="w-40 shrink-0 truncate font-mono text-[11px] font-semibold">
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
                  className="td-border min-w-0 flex-1 rounded border bg-transparent px-2 py-0.5 font-mono text-[11px]"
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
            <div className="flex items-center gap-2 px-1.5 pt-2">
              <input
                placeholder={t.settings.varNamePlaceholder}
                value={newVarKey}
                onChange={(e) => setNewVarKey(e.target.value)}
                className="td-border w-40 rounded border bg-transparent px-2 py-1 font-mono text-[11px]"
              />
              <input
                placeholder={t.settings.varPathPlaceholder}
                value={newVarVal}
                onChange={(e) => setNewVarVal(e.target.value)}
                className="td-border min-w-0 flex-1 rounded border bg-transparent px-2 py-1 font-mono text-[11px]"
              />
              <button
                type="button"
                onClick={handleAddVar}
                className="td-border inline-flex shrink-0 items-center gap-1 rounded border px-2 py-1 text-[11px] font-medium hover:bg-black/5 dark:hover:bg-white/5"
              >
                <Plus className="h-3 w-3" aria-hidden="true" />
                {t.settings.addVarBtn}
              </button>
            </div>
          </div>
        </section>
      )}

      <div className="flex justify-end">
        <button
          type="button"
          onClick={() => void quitApp()}
          className="inline-flex items-center gap-1.5 rounded border border-red-500/40 px-3 py-1 text-[11.5px] font-medium text-red-700 hover:bg-red-500/10 dark:text-red-300"
        >
          <Power className="h-3.5 w-3.5" aria-hidden="true" />
          {t.settings.quitApp}
        </button>
      </div>

      {/* Sticky Save Bar */}
      {isDirty && (
        <div className="sticky bottom-2 z-30 flex items-center justify-between gap-3 rounded-md border border-amber-500/70 bg-amber-50 px-3.5 py-2 shadow-md dark:bg-amber-950">
          <div className="flex items-center gap-2 text-amber-900 dark:text-amber-100">
            <AlertTriangle className="h-4 w-4 shrink-0 text-amber-700 dark:text-amber-400" aria-hidden="true" />
            <span className="font-semibold">{t.settings.dirtyBanner}</span>
          </div>
          <div className="flex shrink-0 items-center gap-2">
            <button
              type="button"
              onClick={() => setDraft(snap.config)}
              className="td-border inline-flex items-center gap-1 rounded border bg-white px-2.5 py-1 font-medium text-slate-800 hover:bg-slate-100 dark:bg-slate-900 dark:text-slate-100"
            >
              <Undo2 className="h-3 w-3" aria-hidden="true" />
              {t.settings.discardChangesBtn}
            </button>
            <button
              type="button"
              onClick={() => void handleSaveSettings()}
              className="inline-flex items-center gap-1 rounded bg-red-600 px-3 py-1 font-semibold text-white hover:bg-red-700"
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
