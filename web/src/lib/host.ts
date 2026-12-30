import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type {
  AppConfig,
  Cluster,
  JobDef,
  LocalVars,
  RunLogEvent,
  Snapshot,
  SyncReport,
  TodoItem,
  UiAlert,
  UndoEntry,
} from '../types/api';

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown;
  }
}

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && typeof window.__TAURI_INTERNALS__ !== 'undefined';
}

const DEMO_SNAPSHOT: Snapshot = {
  counts: {
    overdue: 1,
    due_today: 1,
    upcoming: 1,
    done_today: 0,
    total_open: 3,
    missed_jobs: 1,
    running_jobs: 0,
    reminder_ready: 0,
  },
  clusters: [
    {
      id: 'demo-general',
      slug: 'demo-general',
      name: 'Getting Started',
      description: 'Browser preview mode',
      color: '#0ea5e9',
      sort_order: 0,
      updated_at_utc: '2026-12-30T03:00:00Z',
      updated_by_host: 'preview',
      deleted_at_utc: null,
    },
  ],
  todos: [
    {
      id: 'd1',
      cluster_id: 'demo-general',
      title: 'Overdue sample task',
      notes: '',
      priority: 'high',
      status: 'open',
      due_date: '2026-12-29',
      due_time_vn: null,
      source_job_id: null,
      sort_order: 0,
      created_at_utc: '2026-12-29T00:00:00Z',
      completed_at_utc: null,
      updated_at_utc: '2026-12-29T00:00:00Z',
      updated_by_host: 'preview',
      deleted_at_utc: null,
    },
    {
      id: 'd2',
      cluster_id: 'demo-general',
      title: 'Today sample task',
      notes: '',
      priority: 'normal',
      status: 'open',
      due_date: '2026-12-30',
      due_time_vn: '10:00',
      source_job_id: null,
      sort_order: 1,
      created_at_utc: '2026-12-30T00:00:00Z',
      completed_at_utc: null,
      updated_at_utc: '2026-12-30T00:00:00Z',
      updated_by_host: 'preview',
      deleted_at_utc: null,
    },
  ],
  jobs: [],
  jobNext: [],
  runs: [],
  missedRuns: [],
  activeRunIds: [],
  config: {
    data_dir: null,
    machine_role: 'personal-pc',
    machine_name: 'preview',
    theme: 'dark',
    lang: 'vi',
    dock_mode: 'taskbar_left',
    pill_offset_x: 0,
    hide_on_fullscreen: true,
    autostart: false,
    hotkey: 'Ctrl+Alt+T',
    sync_debounce_secs: 120,
    toast_enabled: true,
    pill_visible: true,
    seasonal_ui: true,
    seasonal_preview: null,
  },
  remoteUrl: null,
  lastSync: null,
  nowVn: '30/12 11:00 VN',
  nowLocal: '29/12 22:00 CST',
  todayVn: '2026-12-30',
  shortcutWarning: null,
  dataDirValid: false,
};

export async function getSnapshot(): Promise<Snapshot> {
  if (!isTauriRuntime()) return DEMO_SNAPSHOT;
  return invoke<Snapshot>('get_snapshot');
}

export async function setAppearance(patch: {
  theme?: AppConfig['theme'];
  lang?: AppConfig['lang'];
  seasonalUi?: boolean;
  seasonalPreview?: string | null;
}): Promise<AppConfig> {
  if (!isTauriRuntime()) {
    return {
      ...DEMO_SNAPSHOT.config,
      ...(patch.theme ? { theme: patch.theme } : {}),
      ...(patch.lang ? { lang: patch.lang } : {}),
      ...(patch.seasonalUi !== undefined ? { seasonal_ui: patch.seasonalUi } : {}),
      ...(patch.seasonalPreview !== undefined ? { seasonal_preview: patch.seasonalPreview } : {}),
    };
  }
  return invoke<AppConfig>('set_appearance', {
    theme: patch.theme ?? null,
    lang: patch.lang ?? null,
    seasonalUi: patch.seasonalUi ?? null,
    seasonalPreview:
      patch.seasonalPreview === undefined ? null : (patch.seasonalPreview ?? ''),
  });
}

export async function saveSettings(config: AppConfig): Promise<AppConfig> {
  if (!isTauriRuntime()) return config;
  return invoke<AppConfig>('save_settings', { config });
}

export async function saveCluster(input: {
  id?: string | null;
  name: string;
  description?: string;
  color?: string;
}): Promise<Cluster> {
  return invoke<Cluster>('create_or_update_cluster', { input });
}

export async function deleteCluster(clusterId: string): Promise<boolean> {
  return invoke<boolean>('delete_cluster', { clusterId });
}

export async function saveTodo(input: {
  id?: string | null;
  clusterId: string;
  title: string;
  notes?: string;
  priority?: string;
  dueDate?: string | null;
  dueTimeVn?: string | null;
}): Promise<TodoItem> {
  return invoke<TodoItem>('create_or_update_todo', { input });
}

export async function setTodoStatus(todoId: string, status: 'open' | 'done' | 'archived'): Promise<UndoEntry> {
  return invoke<UndoEntry>('set_todo_status', { todoId, status });
}

export async function deferTodo(todoId: string, targetDate: string): Promise<UndoEntry> {
  return invoke<UndoEntry>('defer_todo', { todoId, targetDate });
}

export async function deleteTodo(todoId: string): Promise<boolean> {
  return invoke<boolean>('delete_todo', { todoId });
}

export async function undoLast(undoId?: string | null): Promise<UndoEntry | null> {
  return invoke<UndoEntry | null>('undo_last', { undoId: undoId ?? null });
}

export async function saveJob(job: JobDef): Promise<JobDef> {
  return invoke<JobDef>('save_job', { job });
}

export async function toggleJob(jobId: string, enabled: boolean): Promise<UndoEntry> {
  return invoke<UndoEntry>('toggle_job', { jobId, enabled });
}

export async function deleteJob(jobId: string): Promise<boolean> {
  return invoke<boolean>('delete_job', { jobId });
}

export async function runJobNow(jobId: string): Promise<string> {
  return invoke<string>('run_job_now', { jobId });
}

export async function stopRun(runId: string): Promise<boolean> {
  return invoke<boolean>('stop_run', { runId });
}

export async function catchUpRuns(runIds: string[]): Promise<number> {
  return invoke<number>('catch_up_runs', { runIds });
}

export async function dismissMissed(runId: string): Promise<boolean> {
  return invoke<boolean>('dismiss_missed', { runId });
}

export async function ackReminder(runId: string): Promise<boolean> {
  return invoke<boolean>('ack_reminder', { runId });
}

export async function snoozeJob(
  jobId: string,
  mode: '15m' | '1h' | 'tomorrow_morning'
): Promise<string> {
  return invoke<string>('snooze_job', { jobId, mode });
}

export async function syncNow(): Promise<SyncReport> {
  return invoke<SyncReport>('sync_now');
}

export async function setRemoteUrl(url: string): Promise<void> {
  return invoke<void>('set_remote_url', { url });
}

export async function getLocalVars(): Promise<LocalVars> {
  if (!isTauriRuntime()) {
    return { machine_role: 'personal-pc', machine_name: 'preview', vars: {} };
  }
  return invoke<LocalVars>('get_local_vars');
}

export async function saveLocalVars(vars: LocalVars): Promise<void> {
  return invoke<void>('save_local_vars_cmd', { vars });
}

export async function openLocalPath(rawPath: string): Promise<void> {
  return invoke<void>('open_local_path', { rawPath });
}

export async function setDockMode(mode: 'taskbar_left' | 'bottom_right'): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>('set_dock_mode', { mode });
}

export async function togglePopover(): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>('toggle_popover');
}

export async function hidePopover(): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>('hide_popover');
}

export async function showMain(): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>('show_main');
}

export async function setPopoverDismissLock(locked: boolean): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>('set_popover_dismiss_lock', { locked });
}

export async function quitApp(): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>('quit_app');
}

export async function copyToClipboard(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    return false;
  }
}

export function onChanged(cb: () => void): () => void {
  if (!isTauriRuntime()) return () => { };
  let unlisten: (() => void) | undefined;
  void listen('taskdock-changed', () => cb()).then((fn) => {
    unlisten = fn;
  });
  return () => unlisten?.();
}

export function onDockChanged(cb: (mode: 'taskbar_left' | 'bottom_right') => void): () => void {
  if (!isTauriRuntime()) return () => { };
  let unlisten: (() => void) | undefined;
  void listen<string>('pill-dock-changed', (ev) => {
    cb(ev.payload === 'bottom_right' ? 'bottom_right' : 'taskbar_left');
  }).then((fn) => {
    unlisten = fn;
  });
  return () => unlisten?.();
}

export function onRunLog(cb: (ev: RunLogEvent) => void): () => void {
  if (!isTauriRuntime()) return () => { };
  let unlisten: (() => void) | undefined;
  void listen<RunLogEvent>('run-log', (ev) => cb(ev.payload)).then((fn) => {
    unlisten = fn;
  });
  return () => unlisten?.();
}

export function onAlert(cb: (alert: UiAlert) => void): () => void {
  if (!isTauriRuntime()) return () => { };
  let unlisten: (() => void) | undefined;
  void listen<UiAlert>('taskdock-alert', (ev) => cb(ev.payload)).then((fn) => {
    unlisten = fn;
  });
  return () => unlisten?.();
}

