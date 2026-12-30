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
import type { AppConfig, LocalVars, Snapshot, SyncReport } from '../../types/api';
import { ErrorCard3Part } from '../ui/ErrorCard3Part';
import { PathField } from '../ui/PathField';

interface SettingsTabProps {
  snap: Snapshot;
  t: TranslationDict;
  onRefresh: () => void;
}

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
    void getLocalVars().then(setVarsState).catch(() => { });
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
    <div className="space-y-4 pb-16 text-xs">
      <h2 className="text-sm font-semibold">{t.settings.heading}</h2>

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
          className="rounded-md border border-emerald-300 bg-emerald-50 px-3 py-2 text-emerald-800 dark:border-emerald-800 dark:bg-emerald-950/50 dark:text-emerald-200"
        >
          {t.settings.savedOk}
        </div>
      )}

      {/* Appearance & Taskbar */}
      <section className="space-y-3 rounded-lg border border-slate-200 bg-white p-4 dark:border-slate-800 dark:bg-slate-900">
        <h3 className="text-xs font-semibold uppercase tracking-wider text-slate-500 dark:text-slate-400">
          {t.settings.appearanceSection}
        </h3>
        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
          <div>
            <label className="mb-1 block font-semibold">{t.settings.themeLabel}</label>
            <select
              value={draft.theme}
              onChange={(e) => setDraft({ ...draft, theme: e.target.value as AppConfig['theme'] })}
              className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 dark:border-slate-600 dark:bg-slate-800"
            >
              <option value="dark">{t.settings.themeDark}</option>
              <option value="light">{t.settings.themeLight}</option>
              <option value="system">{t.settings.themeSystem}</option>
            </select>
          </div>
          <div>
            <label className="mb-1 block font-semibold">{t.settings.langLabel}</label>
            <select
              value={draft.lang}
              onChange={(e) => setDraft({ ...draft, lang: e.target.value as AppConfig['lang'] })}
              className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 dark:border-slate-600 dark:bg-slate-800"
            >
              <option value="vi">Tiếng Việt</option>
              <option value="en">English</option>
            </select>
          </div>
          <div>
            <label className="mb-1 block font-semibold">{t.settings.dockLabel}</label>
            <select
              value={draft.dock_mode}
              onChange={(e) =>
                setDraft({ ...draft, dock_mode: e.target.value as AppConfig['dock_mode'] })
              }
              className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 dark:border-slate-600 dark:bg-slate-800"
            >
              <option value="taskbar_left">{t.settings.dockLeft}</option>
              <option value="bottom_right">{t.settings.dockRight}</option>
            </select>
          </div>
          <div>
            <label className="mb-1 block font-semibold">{t.settings.offsetLabel}</label>
            <input
              type="number"
              value={draft.pill_offset_x}
              onChange={(e) => setDraft({ ...draft, pill_offset_x: Number(e.target.value) || 0 })}
              className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 font-mono dark:border-slate-600 dark:bg-slate-800"
            />
          </div>
        </div>

        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
          <div>
            <label className="mb-1 block font-semibold">{t.settings.hotkeyLabel}</label>
            <input
              value={draft.hotkey}
              onChange={(e) => setDraft({ ...draft, hotkey: e.target.value })}
              className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 font-mono dark:border-slate-600 dark:bg-slate-800"
            />
            {snap.shortcutWarning && (
              <p className="mt-1 text-[11px] text-amber-600 dark:text-amber-400">
                {snap.shortcutWarning}
              </p>
            )}
          </div>
          <div className="flex flex-col justify-end gap-1.5">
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

      {/* Private Hub & Git Sync */}
      <section className="space-y-3 rounded-lg border border-slate-200 bg-white p-4 dark:border-slate-800 dark:bg-slate-900">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h3 className="text-xs font-semibold uppercase tracking-wider text-slate-500 dark:text-slate-400">
              {t.settings.hubSection}
            </h3>
            <p className="mt-0.5 text-[11px] text-slate-500 dark:text-slate-400">
              {t.settings.hubNote}
            </p>
          </div>
          <button
            type="button"
            disabled={syncing || !snap.dataDirValid}
            onClick={() => void handleSyncNow()}
            className="inline-flex items-center gap-1.5 rounded-md bg-sky-600 px-3 py-1.5 text-xs font-semibold text-white hover:bg-sky-700 disabled:opacity-40"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${syncing ? 'animate-spin' : ''}`} aria-hidden="true" />
            {syncing ? t.settings.syncing : t.settings.syncNowBtn}
          </button>
        </div>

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
            <label className="mb-1 block font-semibold">{t.settings.machineRoleLabel}</label>
            <input
              value={draft.machine_role}
              onChange={(e) => setDraft({ ...draft, machine_role: e.target.value })}
              className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 font-mono dark:border-slate-600 dark:bg-slate-800"
            />
          </div>
          <div>
            <label className="mb-1 block font-semibold">{t.settings.machineNameLabel}</label>
            <input
              value={draft.machine_name}
              onChange={(e) => setDraft({ ...draft, machine_name: e.target.value })}
              className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 font-mono dark:border-slate-600 dark:bg-slate-800"
            />
          </div>
        </div>

        <div>
          <label className="mb-1 block font-semibold">{t.settings.remoteUrlLabel}</label>
          <div className="flex gap-2">
            <input
              value={remoteDraft}
              onChange={(e) => setRemoteDraft(e.target.value)}
              placeholder="https://github.com/<user>/TaskDock-Data.git"
              className="min-w-0 flex-1 rounded-md border border-slate-300 bg-white px-2.5 py-1.5 font-mono dark:border-slate-600 dark:bg-slate-800"
            />
            <button
              type="button"
              disabled={!snap.dataDirValid || !remoteDraft.trim()}
              onClick={() => void handleSaveRemote()}
              className="shrink-0 rounded-md border border-slate-300 px-3 py-1.5 font-medium hover:bg-slate-50 disabled:opacity-40 dark:border-slate-600 dark:hover:bg-slate-800"
            >
              {t.settings.saveRemoteBtn}
            </button>
          </div>
        </div>

        {syncResult && (
          <div className="rounded-md border border-slate-200 bg-slate-50 p-2.5 dark:border-slate-700 dark:bg-slate-800/60">
            <div className="flex items-center justify-between gap-2">
              <span className="font-mono text-[11px] font-semibold">{syncResult.status}</span>
              <span className="font-mono text-[10px] text-slate-500">{syncResult.timestamp_utc}</span>
            </div>
            <p className="mt-1 text-xs">
              {snap.config.lang === 'vi' ? syncResult.message_vi : syncResult.message_en}
            </p>
          </div>
        )}
      </section>

      {/* Local Variables */}
      {snap.dataDirValid && (
        <section className="space-y-2.5 rounded-lg border border-slate-200 bg-white p-4 dark:border-slate-800 dark:bg-slate-900">
          <div className="flex items-center justify-between">
            <h3 className="text-xs font-semibold uppercase tracking-wider text-slate-500 dark:text-slate-400">
              {t.settings.localVarsSection}
            </h3>
            <button
              type="button"
              onClick={() => void handleSaveVars()}
              className="rounded-md border border-slate-300 px-2.5 py-1 font-semibold hover:bg-slate-50 dark:border-slate-600 dark:hover:bg-slate-800"
            >
              {t.settings.saveVarsBtn}
            </button>
          </div>
          <div className="space-y-1.5">
            {Object.entries(varsState.vars).map(([k, v]) => (
              <div key={k} className="flex items-center gap-2">
                <span className="w-40 shrink-0 truncate font-mono text-[11px] font-semibold">{k}</span>
                <input
                  value={v}
                  onChange={(e) =>
                    setVarsState((prev) => ({ ...prev, vars: { ...prev.vars, [k]: e.target.value } }))
                  }
                  className="min-w-0 flex-1 rounded-md border border-slate-300 bg-white px-2 py-1 font-mono text-[11px] dark:border-slate-600 dark:bg-slate-800"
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
                  className="rounded p-1 text-slate-400 hover:text-red-500"
                >
                  <Trash2 className="h-3.5 w-3.5" aria-hidden="true" />
                </button>
              </div>
            ))}
          </div>
          <div className="flex items-center gap-2 pt-1">
            <input
              placeholder="VAR_NAME"
              value={newVarKey}
              onChange={(e) => setNewVarKey(e.target.value)}
              className="w-40 rounded-md border border-slate-300 bg-white px-2 py-1 font-mono text-[11px] dark:border-slate-600 dark:bg-slate-800"
            />
            <input
              placeholder="C:\\path\\to\\dir"
              value={newVarVal}
              onChange={(e) => setNewVarVal(e.target.value)}
              className="min-w-0 flex-1 rounded-md border border-slate-300 bg-white px-2 py-1 font-mono text-[11px] dark:border-slate-600 dark:bg-slate-800"
            />
            <button
              type="button"
              onClick={handleAddVar}
              className="inline-flex shrink-0 items-center gap-1 rounded-md border border-slate-300 px-2.5 py-1 font-medium hover:bg-slate-50 dark:border-slate-600 dark:hover:bg-slate-800"
            >
              <Plus className="h-3.5 w-3.5" aria-hidden="true" />
              {t.settings.addVarBtn}
            </button>
          </div>
        </section>
      )}

      {/* Quit */}
      <div className="flex justify-end">
        <button
          type="button"
          onClick={() => void quitApp()}
          className="inline-flex items-center gap-1.5 rounded-md border border-red-300 px-3 py-1.5 text-xs font-medium text-red-700 hover:bg-red-50 dark:border-red-900 dark:text-red-300 dark:hover:bg-red-950/50"
        >
          <Power className="h-3.5 w-3.5" aria-hidden="true" />
          {t.settings.quitApp}
        </button>
      </div>

      {/* UX: PocketHID lesson §8 — sticky bottom Save bar with warning + prominent action + Discard */}
      {isDirty && (
        <div className="sticky bottom-2 z-30 flex items-center justify-between gap-3 rounded-lg border border-amber-400 bg-amber-50 px-4 py-2.5 shadow-md dark:border-amber-700 dark:bg-amber-950">
          <div className="flex items-center gap-2 text-amber-900 dark:text-amber-100">
            <AlertTriangle className="h-4 w-4 shrink-0 text-amber-600 dark:text-amber-400" aria-hidden="true" />
            <span className="font-semibold">{t.settings.dirtyBanner}</span>
          </div>
          <div className="flex shrink-0 items-center gap-2">
            <button
              type="button"
              onClick={() => setDraft(snap.config)}
              className="inline-flex items-center gap-1 rounded-md border border-slate-300 bg-white px-3 py-1.5 font-medium text-slate-700 hover:bg-slate-100 dark:border-slate-600 dark:bg-slate-800 dark:text-slate-200"
            >
              <Undo2 className="h-3.5 w-3.5" aria-hidden="true" />
              {t.settings.discardChangesBtn}
            </button>
            <button
              type="button"
              onClick={() => void handleSaveSettings()}
              className="inline-flex items-center gap-1 rounded-md bg-red-600 px-3 py-1.5 font-semibold text-white hover:bg-red-700"
            >
              <Save className="h-3.5 w-3.5" aria-hidden="true" />
              {t.settings.saveChangesBtn}
            </button>
          </div>
        </div>
      )}
    </div>
  );
}

