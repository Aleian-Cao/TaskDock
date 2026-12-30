import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type {
  AppConfig,
  Cluster,
  JobDef,
  LocalVars,
  RunLogEvent,
  Snapshot,
  SyncDiagnostics,
  SyncJoinInfo,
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
    focused_today: 0,
    due_soon_7d: 1,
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
      focus_date: null,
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
      focus_date: null,
      source_job_id: null,
      sort_order: 1,
      created_at_utc: '2026-12-30T00:00:00Z',
      completed_at_utc: null,
      updated_at_utc: '2026-12-30T00:00:00Z',
      updated_by_host: 'preview',
      deleted_at_utc: null,
    },
    {
      id: 'd3',
      cluster_id: 'demo-general',
      title: 'Upcoming high-priority sample task',
      notes: '',
      priority: 'high',
      status: 'open',
      due_date: '2027-01-01',
      due_time_vn: null,
      focus_date: null,
      source_job_id: null,
      sort_order: 2,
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
  syncDiagnostics: {
    data_dir_valid: false,
    has_git_dir: false,
    has_remote: false,
    has_upstream: false,
    branch: 'main',
    remote_url: null,
    git_available: true,
    gh_available: false,
    missing_local_vars: [],
  },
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

export async function setTodoFocus(
  todoId: string,
  focusDate: string | null
): Promise<UndoEntry> {
  if (!isTauriRuntime()) {
    const target = DEMO_SNAPSHOT.todos.find((item) => item.id === todoId);
    const prevJson = JSON.stringify(target ?? {});
    if (target) {
      target.focus_date = focusDate;
      DEMO_SNAPSHOT.counts.focused_today = DEMO_SNAPSHOT.todos.filter(
        (item) =>
          !item.deleted_at_utc &&
          item.status === 'open' &&
          item.focus_date !== null &&
          item.focus_date <= DEMO_SNAPSHOT.todayVn
      ).length;
    }
    return {
      id: `preview-focus-${Date.now()}`,
      entity_type: 'todo',
      entity_id: todoId,
      action: focusDate ? 'focus_today' : 'unpin_focus',
      prev_json: prevJson,
      label_vi: focusDate
        ? `Đã ghim làm hôm nay: ${target?.title ?? todoId}`
        : `Đã bỏ ghim hôm nay: ${target?.title ?? todoId}`,
      label_en: focusDate
        ? `Pinned for today: ${target?.title ?? todoId}`
        : `Unpinned from today: ${target?.title ?? todoId}`,
      created_at_utc: new Date().toISOString(),
    };
  }
  return invoke<UndoEntry>('set_todo_focus', { todoId, focusDate });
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
  if (!isTauriRuntime()) {
    return {
      provider: 'git',
      status: 'LOCAL_ONLY_NO_REMOTE',
      message_vi: 'Chế độ xem trước trình duyệt — chưa kết nối Private Hub.',
      message_en: 'Browser preview mode — no Private Hub connected.',
      detail: '',
      files_committed: 0,
      imported_clusters: 0,
      imported_todos: 0,
      imported_jobs: 0,
      imported_runs: 0,
      timestamp_utc: new Date().toISOString(),
    };
  }
  return invoke<SyncReport>('sync_now');
}

export async function getSyncJoinCode(): Promise<SyncJoinInfo> {
  if (!isTauriRuntime()) {
    const remoteUrl =
      DEMO_SNAPSHOT.remoteUrl ?? 'https://github.com/you/TaskDock-Data.git';
    const payload = JSON.stringify({
      v: 1,
      remote_url: remoteUrl,
      branch: 'main',
      suggested_role: 'personal-pc',
    });
    const b64 = btoa(payload).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/g, '');
    return {
      code: `TD1:${b64}`,
      remoteUrl,
      branch: 'main',
      suggestedRole: 'personal-pc',
    };
  }
  return invoke<SyncJoinInfo>('get_sync_join_code');
}

export async function parseSyncJoinCode(code: string): Promise<SyncJoinInfo> {
  if (!isTauriRuntime()) {
    const trimmed = code.trim();
    if (!trimmed.startsWith('TD1:')) {
      throw new Error('Join code must start with TD1:');
    }
    const raw = trimmed.slice(4).replace(/-/g, '+').replace(/_/g, '/');
    const pad = raw.length % 4 === 0 ? '' : '='.repeat(4 - (raw.length % 4));
    const parsed = JSON.parse(atob(raw + pad)) as {
      remote_url?: string;
      remoteUrl?: string;
      branch?: string;
      suggested_role?: string;
      suggestedRole?: string;
    };
    const remoteUrl = parsed.remote_url ?? parsed.remoteUrl ?? '';
    if (!remoteUrl) throw new Error('Missing remoteUrl in TD1 code');
    return {
      code: trimmed,
      remoteUrl,
      branch: parsed.branch ?? 'main',
      suggestedRole: parsed.suggested_role ?? parsed.suggestedRole ?? 'personal-pc',
    };
  }
  return invoke<SyncJoinInfo>('parse_sync_join_code', { code });
}

export async function cloneAndConnectHub(input: {
  codeOrUrl: string;
  targetDir: string;
  machineRole: string;
  machineName: string;
}): Promise<SyncReport> {
  if (!isTauriRuntime()) {
    return {
      provider: 'git',
      status: 'SYNCED',
      message_vi: `Đã mô phỏng clone về ${input.targetDir}.`,
      message_en: `Preview clone simulated to ${input.targetDir}.`,
      detail: '',
      files_committed: 0,
      imported_clusters: 1,
      imported_todos: 3,
      imported_jobs: 0,
      imported_runs: 0,
      timestamp_utc: new Date().toISOString(),
    };
  }
  return invoke<SyncReport>('clone_and_connect_hub', input);
}

export async function getSyncDiagnostics(): Promise<SyncDiagnostics> {
  if (!isTauriRuntime()) {
    return DEMO_SNAPSHOT.syncDiagnostics;
  }
  return invoke<SyncDiagnostics>('get_sync_diagnostics');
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

