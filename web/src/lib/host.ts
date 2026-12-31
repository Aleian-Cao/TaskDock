import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type {
  AiConfig,
  AiHealthReport,
  AiProfileInfo,
  AppConfig,
  Cluster,
  CommitIntakeItem,
  CommitIntakeResult,
  IntakeInput,
  IntakeResult,
  JobDef,
  LocalApiInfo,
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
    ai: {
      profile_name: 'Local AI Gateway',
      lan_base_url: 'http://192.168.1.10:8443/v1',
      wan_base_url: 'https://ai-gateway.example.com/v1',
      model: 'Qwen3.5-4B',
      custom_headers: { 'ngrok-skip-browser-warning': '1' },
      private_ai_only: true,
      from_sidecar: true,
      timeout_secs: 45,
    },
    local_api_enabled: true,
    local_api_port: 47821,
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
  aiConfigured: true,
  aiHasApiKey: true,
  aiPrivateOnly: true,
  aiProfileName: 'Local AI Gateway',
  localApiPort: 47821,
  localApiBaseUrl: 'http://127.0.0.1:47821/v1',
  localApiDiscoveryPath: '%LOCALAPPDATA%\\TaskDock\\local-api.json',
};

let previewLocalToken = 'td_loc_preview_8f91a2b3c4d5e6f708192a3b4c5d6e7f';

function maskPreviewToken(tok: string): string {
  if (tok.length <= 10) return '••••';
  return `${tok.slice(0, 7)}••••${tok.slice(-4)}`;
}

function syncPreviewDerivedFields(): void {
  const ai = DEMO_SNAPSHOT.config.ai;
  const hasEndpoint = Boolean(ai.lan_base_url?.trim() || ai.wan_base_url?.trim());
  DEMO_SNAPSHOT.aiPrivateOnly = ai.private_ai_only;
  DEMO_SNAPSHOT.aiProfileName = ai.profile_name;
  DEMO_SNAPSHOT.aiConfigured = hasEndpoint && DEMO_SNAPSHOT.aiHasApiKey;
  DEMO_SNAPSHOT.localApiPort = DEMO_SNAPSHOT.config.local_api_enabled
    ? DEMO_SNAPSHOT.config.local_api_port
    : null;
  DEMO_SNAPSHOT.localApiBaseUrl = DEMO_SNAPSHOT.config.local_api_enabled
    ? `http://127.0.0.1:${DEMO_SNAPSHOT.config.local_api_port}/v1`
    : null;
}

function encodeBase64Url(jsonText: string): string {
  const bytes = new TextEncoder().encode(jsonText);
  let binary = '';
  for (const b of bytes) binary += String.fromCharCode(b);
  return btoa(binary).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/g, '');
}

function decodeBase64Url(b64: string): string {
  const normalized = b64.replace(/-/g, '+').replace(/_/g, '/');
  const pad = normalized.length % 4 === 0 ? '' : '='.repeat(4 - (normalized.length % 4));
  const binary = atob(normalized + pad);
  const bytes = Uint8Array.from(binary, (c) => c.charCodeAt(0));
  return new TextDecoder().decode(bytes);
}

export async function getSnapshot(): Promise<Snapshot> {
  if (!isTauriRuntime()) {
    syncPreviewDerivedFields();
    return {
      ...DEMO_SNAPSHOT,
      counts: { ...DEMO_SNAPSHOT.counts },
      clusters: [...DEMO_SNAPSHOT.clusters],
      todos: [...DEMO_SNAPSHOT.todos],
      config: {
        ...DEMO_SNAPSHOT.config,
        ai: {
          ...DEMO_SNAPSHOT.config.ai,
          custom_headers: { ...DEMO_SNAPSHOT.config.ai.custom_headers },
        },
      },
    };
  }
  return invoke<Snapshot>('get_snapshot');
}

export async function setAppearance(patch: {
  theme?: AppConfig['theme'];
  lang?: AppConfig['lang'];
  seasonalUi?: boolean;
  seasonalPreview?: string | null;
}): Promise<AppConfig> {
  if (!isTauriRuntime()) {
    DEMO_SNAPSHOT.config = {
      ...DEMO_SNAPSHOT.config,
      ...(patch.theme ? { theme: patch.theme } : {}),
      ...(patch.lang ? { lang: patch.lang } : {}),
      ...(patch.seasonalUi !== undefined ? { seasonal_ui: patch.seasonalUi } : {}),
      ...(patch.seasonalPreview !== undefined ? { seasonal_preview: patch.seasonalPreview } : {}),
    };
    return { ...DEMO_SNAPSHOT.config };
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
  if (!isTauriRuntime()) {
    DEMO_SNAPSHOT.config = {
      ...config,
      ai: { ...config.ai, custom_headers: { ...config.ai.custom_headers } },
    };
    syncPreviewDerivedFields();
    return { ...DEMO_SNAPSHOT.config };
  }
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
  if (!isTauriRuntime()) {
    const target = DEMO_SNAPSHOT.todos.find((item) => item.id === todoId);
    const prevJson = target ? JSON.stringify(target) : '{}';
    if (target) {
      target.status = status;
      if (status === 'archived') target.focus_date = null;
      target.completed_at_utc = status === 'done' ? new Date().toISOString() : null;
      target.updated_at_utc = new Date().toISOString();
    }
    const title = target?.title ?? todoId;
    return {
      id: `preview-undo-${Date.now()}`,
      entity_type: 'todo',
      entity_id: todoId,
      action: 'status',
      prev_json: prevJson,
      label_vi:
        status === 'archived'
          ? `Đã bỏ qua (không làm): ${title}`
          : status === 'done'
            ? `Đã hoàn thành: ${title}`
            : `Đã mở lại: ${title}`,
      label_en:
        status === 'archived'
          ? `Skipped (won't do): ${title}`
          : status === 'done'
            ? `Completed: ${title}`
            : `Reopened: ${title}`,
      created_at_utc: new Date().toISOString(),
    };
  }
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

export async function saveAiConfig(aiConfig: AiConfig): Promise<AppConfig> {
  if (!isTauriRuntime()) {
    DEMO_SNAPSHOT.config = {
      ...DEMO_SNAPSHOT.config,
      ai: { ...aiConfig, custom_headers: { ...aiConfig.custom_headers } },
    };
    syncPreviewDerivedFields();
    return { ...DEMO_SNAPSHOT.config };
  }
  return invoke<AppConfig>('save_ai_config', { aiConfig });
}

export async function saveAiApiKey(apiKey: string): Promise<boolean> {
  if (!isTauriRuntime()) {
    if (!apiKey.trim()) throw new Error('API key cannot be empty');
    DEMO_SNAPSHOT.aiHasApiKey = true;
    syncPreviewDerivedFields();
    return true;
  }
  return invoke<boolean>('save_ai_api_key', { apiKey });
}

export async function clearAiApiKey(): Promise<boolean> {
  if (!isTauriRuntime()) {
    DEMO_SNAPSHOT.aiHasApiKey = false;
    syncPreviewDerivedFields();
    return true;
  }
  return invoke<boolean>('clear_ai_api_key');
}

export async function exportAiProfileCode(): Promise<AiProfileInfo> {
  if (!isTauriRuntime()) {
    const ai = DEMO_SNAPSHOT.config.ai;
    if (!ai.lan_base_url && !ai.wan_base_url) {
      throw new Error('Configure at least a LAN or WAN Base URL first');
    }
    const payload = {
      version: 1,
      profile_name: ai.profile_name,
      lan_base_url: ai.lan_base_url,
      wan_base_url: ai.wan_base_url,
      model: ai.model,
      custom_headers: ai.custom_headers,
      private_ai_only: ai.private_ai_only,
    };
    return {
      code: `TDAI1:${encodeBase64Url(JSON.stringify(payload))}`,
      profileName: ai.profile_name,
      lanBaseUrl: ai.lan_base_url,
      wanBaseUrl: ai.wan_base_url,
      model: ai.model,
      customHeaders: { ...ai.custom_headers },
      privateAiOnly: ai.private_ai_only,
    };
  }
  return invoke<AiProfileInfo>('export_ai_profile_code');
}

export async function parseAiProfileCode(code: string): Promise<AiProfileInfo> {
  if (!isTauriRuntime()) {
    const trimmed = code.trim();
    if (!trimmed.startsWith('TDAI1:')) {
      throw new Error('AI profile code must start with TDAI1:');
    }
    const parsed = JSON.parse(decodeBase64Url(trimmed.slice(6))) as {
      profile_name?: string;
      profileName?: string;
      lan_base_url?: string | null;
      lanBaseUrl?: string | null;
      wan_base_url?: string | null;
      wanBaseUrl?: string | null;
      model?: string;
      custom_headers?: Record<string, string>;
      customHeaders?: Record<string, string>;
      private_ai_only?: boolean;
      privateAiOnly?: boolean;
      api_key?: string;
    };
    if (parsed.api_key) {
      throw new Error('Profile codes must never embed api_key secrets');
    }
    return {
      code: trimmed,
      profileName: parsed.profile_name ?? parsed.profileName ?? 'Local AI Profile',
      lanBaseUrl: parsed.lan_base_url ?? parsed.lanBaseUrl ?? null,
      wanBaseUrl: parsed.wan_base_url ?? parsed.wanBaseUrl ?? null,
      model: parsed.model ?? 'local-model',
      customHeaders: parsed.custom_headers ?? parsed.customHeaders ?? {},
      privateAiOnly: parsed.private_ai_only ?? parsed.privateAiOnly ?? true,
    };
  }
  return invoke<AiProfileInfo>('parse_ai_profile_code', { code });
}

export async function testAiConnection(): Promise<AiHealthReport> {
  if (!isTauriRuntime()) {
    const ai = DEMO_SNAPSHOT.config.ai;
    const activeUrl = ai.lan_base_url || ai.wan_base_url;
    const endpointKind: 'lan' | 'wan' | 'none' = ai.lan_base_url
      ? 'lan'
      : ai.wan_base_url
        ? 'wan'
        : 'none';
    if (!activeUrl || !DEMO_SNAPSHOT.aiHasApiKey) {
      return {
        ok: false,
        endpointKind,
        activeUrl,
        modelFound: false,
        availableModels: [],
        latencyMs: 12,
        requestId: 'req-preview-missing',
        messageVi: 'Thiếu URL endpoint hoặc API Key cá nhân (DPAPI).',
        messageEn: 'Missing AI endpoint URL or personal API key (DPAPI).',
      };
    }
    return {
      ok: true,
      endpointKind,
      activeUrl,
      modelFound: true,
      availableModels: [ai.model || 'Qwen3.5-4B'],
      latencyMs: 42,
      requestId: 'req-preview-health-01',
      messageVi: `Kết nối ${endpointKind.toUpperCase()} thành công — model ${ai.model || 'Qwen3.5-4B'} sẵn sàng (xem trước).`,
      messageEn: `${endpointKind.toUpperCase()} connection OK — model ${ai.model || 'Qwen3.5-4B'} ready (preview).`,
    };
  }
  return invoke<AiHealthReport>('test_ai_connection');
}

export async function runAiIntake(input: IntakeInput): Promise<IntakeResult> {
  if (!isTauriRuntime()) {
    const ai = DEMO_SNAPSHOT.config.ai;
    const secretKinds: string[] = [];
    if (/(?:password|secret|api_key|token)\s*[:=]\s*\S+/i.test(input.text)) {
      secretKinds.push('credential');
    }
    if (/\b(?:sk-|ghp_|gho_|AIza)[A-Za-z0-9_-]{6,}/.test(input.text)) {
      secretKinds.push('api_key');
    }
    const redactedCount = secretKinds.length > 0 ? secretKinds.length : 1;
    const redactedKinds = secretKinds.length > 0 ? secretKinds : ['token'];
    const firstClusterId = DEMO_SNAPSHOT.clusters[0]?.id ?? 'demo-general';
    const existingDup = DEMO_SNAPSHOT.todos.find((item) => item.status === 'open');
    const isVi = DEMO_SNAPSHOT.config.lang === 'vi';
    return {
      tasks: [
        {
          title: isVi
            ? 'Rà soát báo cáo tiến độ tuần & gửi phản hồi kỹ thuật'
            : 'Review weekly progress report & send engineering feedback',
          clusterId: firstClusterId,
          suggestedNewCluster: null,
          priority: 'high',
          dueDate: '2026-12-31',
          focusToday: true,
          notes:
            input.images.length > 0
              ? isVi
                ? `Tách từ nội dung dán + ${input.images.length} ảnh chụp màn hình`
                : `Extracted from pasted notes + ${input.images.length} screenshot(s)`
              : isVi
                ? 'Tách từ email nội bộ (chế độ xem trước)'
                : 'Extracted from internal email (preview mode)',
          duplicateOfTodoId: null,
          duplicateOfTitle: null,
          duplicateReason: null,
          confidence: 'high',
        },
        {
          title: isVi
            ? 'Chốt danh sách đầu mục bàn giao khách hàng Q1'
            : 'Finalize Q1 client handover checklist',
          clusterId: firstClusterId,
          suggestedNewCluster: isVi ? 'Bàn giao Q1' : 'Q1 Handover',
          priority: 'normal',
          dueDate: '2027-01-04',
          focusToday: false,
          notes: input.hint?.trim() || '',
          duplicateOfTodoId: null,
          duplicateOfTitle: null,
          duplicateReason: null,
          confidence: 'medium',
        },
        {
          title: existingDup ? existingDup.title : 'Today sample task',
          clusterId: firstClusterId,
          suggestedNewCluster: null,
          priority: 'normal',
          dueDate: '2026-12-30',
          focusToday: false,
          notes: '',
          duplicateOfTodoId: existingDup?.id ?? 'd2',
          duplicateOfTitle: existingDup?.title ?? 'Today sample task',
          duplicateReason: isVi
            ? 'Trùng tên và hạn xử lý với công việc đang mở'
            : 'Matches title and due date of an open task',
          confidence: 'medium',
        },
      ],
      endpointKind: ai.lan_base_url ? 'lan' : 'wan',
      activeUrl: ai.lan_base_url ?? ai.wan_base_url ?? 'http://192.168.1.10:8443/v1',
      model: ai.model || 'Qwen3.5-4B',
      durationMs: 680,
      redactedCount,
      redactedKinds,
      requestId: 'req-preview-intake-01',
    };
  }
  return invoke<IntakeResult>('run_ai_intake', { input });
}

export async function commitIntakeTasks(
  items: CommitIntakeItem[]
): Promise<CommitIntakeResult> {
  if (!isTauriRuntime()) {
    const nowIso = new Date().toISOString();
    let createdClusters = 0;
    const clusterByName = new Map<string, string>();
    for (const c of DEMO_SNAPSHOT.clusters) {
      clusterByName.set(c.name.toLowerCase(), c.id);
    }
    for (const item of items) {
      let targetClusterId = item.clusterId;
      if (item.newClusterName?.trim()) {
        const key = item.newClusterName.trim().toLowerCase();
        const existingId = clusterByName.get(key);
        if (existingId) {
          targetClusterId = existingId;
        } else {
          const newId = `cluster-preview-${Date.now()}-${createdClusters}`;
          DEMO_SNAPSHOT.clusters.push({
            id: newId,
            slug: key.replace(/[^a-z0-9]+/g, '-'),
            name: item.newClusterName.trim(),
            description: '',
            color: '#2563eb',
            sort_order: DEMO_SNAPSHOT.clusters.length,
            updated_at_utc: nowIso,
            updated_by_host: 'preview',
            deleted_at_utc: null,
          });
          clusterByName.set(key, newId);
          targetClusterId = newId;
          createdClusters += 1;
        }
      }
      DEMO_SNAPSHOT.todos.push({
        id: `intake-preview-${Date.now()}-${DEMO_SNAPSHOT.todos.length}`,
        cluster_id: targetClusterId || DEMO_SNAPSHOT.clusters[0]?.id || 'demo-general',
        title: item.title,
        notes: item.notes,
        priority: item.priority,
        status: 'open',
        due_date: item.dueDate,
        due_time_vn: null,
        focus_date: item.focusToday ? DEMO_SNAPSHOT.todayVn : null,
        source_job_id: null,
        sort_order: DEMO_SNAPSHOT.todos.length,
        created_at_utc: nowIso,
        completed_at_utc: null,
        updated_at_utc: nowIso,
        updated_by_host: 'preview',
        deleted_at_utc: null,
      });
    }
    DEMO_SNAPSHOT.counts.total_open = DEMO_SNAPSHOT.todos.filter(
      (i) => !i.deleted_at_utc && i.status === 'open'
    ).length;
    const lastUndo: UndoEntry | null =
      items.length > 0
        ? {
            id: `preview-intake-undo-${Date.now()}`,
            entity_type: 'todo',
            entity_id: 'batch',
            action: 'create_intake_batch',
            prev_json: '{}',
            label_vi: `Đã thêm ${items.length} việc từ Tách việc AI`,
            label_en: `Added ${items.length} task(s) from Smart Intake`,
            created_at_utc: nowIso,
          }
        : null;
    return {
      createdCount: items.length,
      createdClusters,
      lastUndo,
    };
  }
  return invoke<CommitIntakeResult>('commit_intake_tasks', { items });
}

export async function getLocalApiInfo(includeToken: boolean): Promise<LocalApiInfo> {
  if (!isTauriRuntime()) {
    const enabled = DEMO_SNAPSHOT.config.local_api_enabled;
    const port = enabled ? DEMO_SNAPSHOT.config.local_api_port : null;
    return {
      enabled,
      running: enabled,
      baseUrl: port ? `http://127.0.0.1:${port}/v1` : null,
      port,
      discoveryPath: DEMO_SNAPSHOT.localApiDiscoveryPath,
      tokenPreview: maskPreviewToken(previewLocalToken),
      token: includeToken ? previewLocalToken : null,
    };
  }
  return invoke<LocalApiInfo>('get_local_api_info', { includeToken });
}

export async function rotateLocalApiToken(): Promise<LocalApiInfo> {
  if (!isTauriRuntime()) {
    const suffix = Math.random().toString(16).slice(2, 10).padEnd(8, '0');
    previewLocalToken = `td_loc_preview_${suffix}a1b2c3d4e5f60718293a`;
    return getLocalApiInfo(false);
  }
  return invoke<LocalApiInfo>('rotate_local_api_token');
}

export async function openMainIntake(): Promise<void> {
  if (!isTauriRuntime()) {
    window.dispatchEvent(new CustomEvent('taskdock-open-smart-intake'));
    return;
  }
  return invoke<void>('open_main_intake');
}

export function onOpenSmartIntake(cb: () => void): () => void {
  if (!isTauriRuntime()) {
    const handler = () => cb();
    window.addEventListener('taskdock-open-smart-intake', handler);
    return () => window.removeEventListener('taskdock-open-smart-intake', handler);
  }
  let unlisten: (() => void) | undefined;
  void listen('open-smart-intake', () => cb()).then((fn) => {
    unlisten = fn;
  });
  return () => unlisten?.();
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

