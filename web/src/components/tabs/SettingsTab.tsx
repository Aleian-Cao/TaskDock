import {
  AlertTriangle,
  Plus,
  Power,
  RefreshCw,
  Save,
  Trash2,
  Undo2,
} from 'lucide-react';
import { useEffect, useState } from 'react';
import type { TranslationDict } from '../../i18n/vi';
import {
  getLocalVars,
  openLocalPath,
  quitApp,
  saveLocalVars,
  saveSettings,
  setRemoteUrl,
  syncNow,
} from '../../lib/host';
import { ALL_HOLIDAYS } from '../../lib/seasonal';
import type { AppConfig, LocalVars, Snapshot, SyncReport } from '../../types/api';
import { ErrorCard3Part } from '../ui/ErrorCard3Part';
import { PathField } from '../ui/PathField';

interface SettingsTabProps {
  snap: Snapshot;
  t: TranslationDict;
  onRefresh: () => void;
}

// UX: Dense 2-column hairline settings rows (real SQLite/Git status + Sticky Save Bar when dirty).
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

  useEffect(() => {
    setDraft(snap.config);
    setRemoteDraft(snap.remoteUrl ?? '');
    setSyncResult(snap.lastSync);
  }, [snap.config, snap.remoteUrl, snap.lastSync]);

  useEffect(() => {
    void getLocalVars().then(setVarsState).catch(() => {});
  }, [snap.config.data_dir]);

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
    } catch (e: unknown) {
      setErrorMsg(String(e));
    }
  };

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

      {/* 1. Private Hub & Git Sync */}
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

        <div className="space-y-3 p-3.5">
          <PathField
            label={t.settings.dataDirLabel}
            value={draft.data_dir ?? ''}
            onChange={(v) => setDraft({ ...draft, data_dir: v.trim() || null })}
            placeholder="C:\\Users\\you\\TaskDock-Data"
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
              <p className="mt-1 text-[11px] text-amber-600 dark:text-amber-400">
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
                  aria-label={`Remove ${k}`}
                  className="td-muted rounded p-1 hover:text-red-500"
                >
                  <Trash2 className="h-3 w-3" aria-hidden="true" />
                </button>
              </div>
            ))}
            <div className="flex items-center gap-2 px-1.5 pt-2">
              <input
                placeholder="VAR_NAME"
                value={newVarKey}
                onChange={(e) => setNewVarKey(e.target.value)}
                className="td-border w-40 rounded border bg-transparent px-2 py-1 font-mono text-[11px]"
              />
              <input
                placeholder="C:\\path\\to\\dir"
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

      {/* Sticky Save Bar (PocketHID §8 lesson) */}
      {isDirty && (
        <div className="sticky bottom-2 z-30 flex items-center justify-between gap-3 rounded-md border border-amber-500/70 bg-amber-50 px-3.5 py-2 shadow-md dark:bg-amber-950">
          <div className="flex items-center gap-2 text-amber-900 dark:text-amber-100">
            <AlertTriangle className="h-4 w-4 shrink-0 text-amber-600 dark:text-amber-400" aria-hidden="true" />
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
