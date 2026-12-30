export type Priority = 'high' | 'normal' | 'low';
export type TodoStatus = 'open' | 'done' | 'archived';
export type JobKind = 'zero_llm_script' | 'reminder_only' | 'composite';
export type RiskTier = 'G1' | 'G2';
export type RunTrigger = 'scheduled' | 'manual' | 'catch_up' | 'cli';
export type RunStatus =
  | 'running'
  | 'success'
  | 'failed'
  | 'stopped_by_user'
  | 'missed'
  | 'skipped_host'
  | 'reminder_ready'
  | 'dismissed';

export type SyncStatusCode =
  | 'SYNCED'
  | 'NO_CHANGES'
  | 'LOCAL_ONLY_NO_REMOTE'
  | 'SKIPPED_USER_STAGED'
  | 'BLOCKED_SECRET'
  | 'BLOCKED_HOOK'
  | 'BLOCKED_CONFLICT'
  | 'GIT_ERROR';

export interface Cluster {
  id: string;
  slug: string;
  name: string;
  description: string;
  color: string;
  sort_order: number;
  updated_at_utc: string;
  updated_by_host: string;
  deleted_at_utc: string | null;
}

export interface TodoItem {
  id: string;
  cluster_id: string;
  title: string;
  notes: string;
  priority: Priority;
  status: TodoStatus;
  due_date: string | null;
  due_time_vn: string | null;
  focus_date: string | null;
  source_job_id: string | null;
  sort_order: number;
  created_at_utc: string;
  completed_at_utc: string | null;
  updated_at_utc: string;
  updated_by_host: string;
  deleted_at_utc: string | null;
}

export type JobSchedule =
  | { type: 'daily'; hour: number; minute: number }
  | { type: 'weekly'; weekdays: number[]; hour: number; minute: number }
  | { type: 'monthly'; day_of_month: number; hour: number; minute: number };

export interface JobAction {
  command: string | null;
  args: string[];
  working_dir: string | null;
  timeout_secs: number;
  copy_prompt: string | null;
  open_path: string | null;
}

export interface JobDef {
  id: string;
  slug: string;
  name: string;
  description: string;
  cluster_id: string | null;
  enabled: boolean;
  timezone: string;
  schedule: JobSchedule;
  kind: JobKind;
  risk_tier: RiskTier;
  auto_run: boolean;
  allowed_hosts: string[];
  create_todo_on_trigger: boolean;
  todo_title_template: string | null;
  action: JobAction;
  last_triggered_slot: string | null;
  last_run_at_utc: string | null;
  last_run_status: string | null;
  snoozed_until_utc: string | null;
  updated_at_utc: string;
  updated_by_host: string;
  deleted_at_utc: string | null;
}

export interface JobNextInfo {
  job_id: string;
  next_run_utc: string | null;
  next_run_vn: string | null;
  next_run_local: string | null;
  host_allowed: boolean;
  is_missed: boolean;
  missed_slot_key: string | null;
}

export interface RunRecord {
  id: string;
  job_id: string;
  job_name: string;
  slot_key: string | null;
  trigger: RunTrigger;
  status: RunStatus;
  started_at_utc: string;
  ended_at_utc: string | null;
  duration_ms: number;
  summary_vi: string;
  summary_en: string;
  exit_code: number | null;
  log_excerpt: string;
  host_name: string;
}

export interface UndoEntry {
  id: string;
  entity_type: string;
  entity_id: string;
  action: string;
  prev_json: string;
  label_vi: string;
  label_en: string;
  created_at_utc: string;
}

export interface DashboardCounts {
  overdue: number;
  due_today: number;
  focused_today: number;
  due_soon_7d: number;
  upcoming: number;
  done_today: number;
  total_open: number;
  missed_jobs: number;
  running_jobs: number;
  reminder_ready: number;
}

export type ThemeMode = 'dark' | 'light' | 'ins' | 'system';

export interface AiConfig {
  profile_name: string;
  lan_base_url: string | null;
  wan_base_url: string | null;
  model: string;
  custom_headers: Record<string, string>;
  private_ai_only: boolean;
  from_sidecar: boolean;
  timeout_secs: number;
}

export interface AppConfig {
  data_dir: string | null;
  machine_role: string;
  machine_name: string;
  theme: ThemeMode;
  lang: 'vi' | 'en';
  dock_mode: 'taskbar_left' | 'bottom_right';
  pill_offset_x: number;
  hide_on_fullscreen: boolean;
  autostart: boolean;
  hotkey: string;
  sync_debounce_secs: number;
  toast_enabled: boolean;
  pill_visible: boolean;
  seasonal_ui: boolean;
  seasonal_preview: string | null;
  ai: AiConfig;
  local_api_enabled: boolean;
  local_api_port: number;
}

export interface LocalVars {
  machine_role: string;
  machine_name: string;
  vars: Record<string, string>;
}

export interface SyncReport {
  provider: string;
  status: SyncStatusCode;
  message_vi: string;
  message_en: string;
  detail: string;
  files_committed: number;
  imported_clusters: number;
  imported_todos: number;
  imported_jobs: number;
  imported_runs: number;
  timestamp_utc: string;
}

export interface SyncDiagnostics {
  data_dir_valid: boolean;
  has_git_dir: boolean;
  has_remote: boolean;
  has_upstream: boolean;
  branch: string;
  remote_url: string | null;
  git_available: boolean;
  gh_available: boolean;
  missing_local_vars: string[];
}

export interface SyncJoinInfo {
  code: string;
  remoteUrl: string;
  branch: string;
  suggestedRole: string;
}

export interface Snapshot {
  counts: DashboardCounts;
  clusters: Cluster[];
  todos: TodoItem[];
  jobs: JobDef[];
  jobNext: JobNextInfo[];
  runs: RunRecord[];
  missedRuns: RunRecord[];
  activeRunIds: string[];
  config: AppConfig;
  remoteUrl: string | null;
  lastSync: SyncReport | null;
  syncDiagnostics: SyncDiagnostics;
  nowVn: string;
  nowLocal: string;
  todayVn: string;
  shortcutWarning: string | null;
  dataDirValid: boolean;
  aiConfigured: boolean;
  aiHasApiKey: boolean;
  aiPrivateOnly: boolean;
  aiProfileName: string;
  localApiPort: number | null;
  localApiBaseUrl: string | null;
  localApiDiscoveryPath: string;
}

export interface AiProfileInfo {
  code: string;
  profileName: string;
  lanBaseUrl: string | null;
  wanBaseUrl: string | null;
  model: string;
  customHeaders: Record<string, string>;
  privateAiOnly: boolean;
}

export interface AiHealthReport {
  ok: boolean;
  endpointKind: 'lan' | 'wan' | 'none';
  activeUrl: string | null;
  modelFound: boolean;
  availableModels: string[];
  latencyMs: number;
  requestId: string | null;
  messageVi: string;
  messageEn: string;
}

export interface IntakeInput {
  text: string;
  hint?: string | null;
  images: string[];
}

export interface ProposedTask {
  title: string;
  clusterId: string;
  suggestedNewCluster: string | null;
  priority: Priority;
  dueDate: string | null;
  focusToday: boolean;
  notes: string;
  duplicateOfTodoId: string | null;
  duplicateOfTitle: string | null;
  duplicateReason: string | null;
  confidence: 'high' | 'medium' | 'low';
}

export interface IntakeResult {
  tasks: ProposedTask[];
  endpointKind: 'lan' | 'wan';
  activeUrl: string;
  model: string;
  durationMs: number;
  redactedCount: number;
  redactedKinds: string[];
  requestId: string | null;
}

export interface CommitIntakeItem {
  title: string;
  clusterId: string;
  newClusterName?: string | null;
  priority: Priority;
  dueDate: string | null;
  focusToday: boolean;
  notes: string;
}

export interface CommitIntakeResult {
  createdCount: number;
  createdClusters: number;
  lastUndo: UndoEntry | null;
}

export interface LocalApiInfo {
  enabled: boolean;
  running: boolean;
  baseUrl: string | null;
  port: number | null;
  discoveryPath: string;
  tokenPreview: string;
  token: string | null;
}

export interface RunLogEvent {
  runId: string;
  jobId: string;
  stream: string;
  line: string;
}

export interface UiAlert {
  id: string;
  kind: string;
  jobId: string | null;
  runId: string | null;
  title: string;
  body: string;
}

