import {
  AlertTriangle,
  ArrowLeft,
  ImagePlus,
  Loader2,
  Settings,
  ShieldAlert,
  ShieldCheck,
  Sparkles,
  X,
} from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import type { TranslationDict } from '../../i18n/vi';
import { commitIntakeTasks, runAiIntake } from '../../lib/host';
import { resizeImageToJpeg, type ResizedImage } from '../../lib/imageResize';
import type {
  CommitIntakeItem,
  IntakeResult,
  Priority,
  ProposedTask,
  Snapshot,
  UndoEntry,
} from '../../types/api';
import { ErrorCard3Part } from './ErrorCard3Part';

interface SmartIntakeModalProps {
  open: boolean;
  snap: Snapshot;
  t: TranslationDict;
  onClose: () => void;
  onOpenSettings: () => void;
  onRefresh: () => void;
  onUndoCreated: (entry: UndoEntry) => void;
}

interface EditableProposalRow {
  key: string;
  checked: boolean;
  title: string;
  clusterChoice: string;
  suggestedNewCluster: string | null;
  priority: Priority;
  dueDate: string;
  focusToday: boolean;
  notes: string;
  duplicateOfTodoId: string | null;
  duplicateOfTitle: string | null;
  duplicateReason: string | null;
  confidence: 'high' | 'medium' | 'low';
}

const MAX_IMAGES = 3;
const NEW_CLUSTER_SENTINEL = '__new_cluster__';

function buildEditableRows(tasks: ProposedTask[], snap: Snapshot): EditableProposalRow[] {
  const knownIds = new Set(snap.clusters.map((c) => c.id));
  const fallbackClusterId = snap.clusters[0]?.id ?? 'default';

  return tasks.map((task, idx) => {
    let clusterChoice = fallbackClusterId;
    if (knownIds.has(task.clusterId)) {
      clusterChoice = task.clusterId;
    } else if (task.suggestedNewCluster && task.suggestedNewCluster.trim()) {
      clusterChoice = NEW_CLUSTER_SENTINEL;
    }

    return {
      key: `row-${idx}-${task.title.slice(0, 16)}`,
      // UX: G2 duplicate protection — default unchecked whenever potential duplicate detected.
      checked: !task.duplicateOfTodoId,
      title: task.title,
      clusterChoice,
      suggestedNewCluster: task.suggestedNewCluster?.trim() || null,
      priority: task.priority,
      dueDate: task.dueDate ?? '',
      focusToday: task.focusToday,
      notes: task.notes,
      duplicateOfTodoId: task.duplicateOfTodoId,
      duplicateOfTitle: task.duplicateOfTitle,
      duplicateReason: task.duplicateReason,
      confidence: task.confidence,
    };
  });
}

// UX: G2 Plan-and-Execute modal — Input (Text + Ctrl+V Vision) -> Human-reviewed preview table -> Batch commit with Undo.
export function SmartIntakeModal({
  open,
  snap,
  t,
  onClose,
  onOpenSettings,
  onRefresh,
  onUndoCreated,
}: SmartIntakeModalProps) {
  const [step, setStep] = useState<'input' | 'preview'>('input');
  const [text, setText] = useState('');
  const [hint, setHint] = useState('');
  const [images, setImages] = useState<ResizedImage[]>([]);
  const [imageNotice, setImageNotice] = useState<string | null>(null);
  const [analyzing, setAnalyzing] = useState(false);
  const [analyzeError, setAnalyzeError] = useState<string | null>(null);

  const [result, setResult] = useState<IntakeResult | null>(null);
  const [rows, setRows] = useState<EditableProposalRow[]>([]);
  const [saving, setSaving] = useState(false);
  const [commitError, setCommitError] = useState<string | null>(null);

  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const textareaRef = useRef<HTMLTextAreaElement | null>(null);

  useEffect(() => {
    if (!open) return;
    if (step === 'input') {
      window.setTimeout(() => textareaRef.current?.focus(), 0);
    }
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && !saving) {
        e.stopPropagation();
        onClose();
      }
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  }, [open, step, saving, onClose]);

  if (!open) return null;

  const appendImageBlobs = async (blobs: Blob[]) => {
    if (blobs.length === 0) return;
    setImageNotice(null);
    const remaining = MAX_IMAGES - images.length;
    if (remaining <= 0) {
      setImageNotice(t.intake.imageLimitReached);
      return;
    }
    const accepted = blobs.slice(0, remaining);
    if (blobs.length > remaining) {
      setImageNotice(t.intake.imageLimitReached);
    }
    const next: ResizedImage[] = [];
    for (const blob of accepted) {
      try {
        const resized = await resizeImageToJpeg(blob);
        next.push(resized);
      } catch {
        setImageNotice(t.intake.imageResizeError);
      }
    }
    if (next.length > 0) {
      setImages((prev) => [...prev, ...next].slice(0, MAX_IMAGES));
    }
  };

  const handlePaste = (e: React.ClipboardEvent<HTMLElement>) => {
    const items = Array.from(e.clipboardData?.items ?? []);
    const imgBlobs: Blob[] = [];
    for (const item of items) {
      if (item.type.startsWith('image/')) {
        const file = item.getAsFile();
        if (file) imgBlobs.push(file);
      }
    }
    if (imgBlobs.length > 0) {
      const plainText = e.clipboardData.getData('text/plain');
      if (!plainText) {
        e.preventDefault();
      }
      void appendImageBlobs(imgBlobs);
    }
  };

  const handleFileChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const files = Array.from(e.target.files ?? []);
    e.target.value = '';
    void appendImageBlobs(files);
  };

  const handleRemoveImage = (index: number) => {
    setImages((prev) => prev.filter((_, i) => i !== index));
    setImageNotice(null);
  };

  const handleAnalyze = async () => {
    if (analyzing || !snap.aiConfigured) return;
    if (!text.trim() && images.length === 0) return;
    setAnalyzing(true);
    setAnalyzeError(null);
    setCommitError(null);
    try {
      const res = await runAiIntake({
        text: text.trim(),
        hint: hint.trim() || null,
        images: images.map((img) => img.dataUrl),
      });
      setResult(res);
      setRows(buildEditableRows(res.tasks, snap));
      setStep('preview');
    } catch (e: unknown) {
      // Preserve text, hint, and images so user never loses pasted work on failure.
      setAnalyzeError(String(e));
    } finally {
      setAnalyzing(false);
    }
  };

  const updateRow = (index: number, patch: Partial<EditableProposalRow>) => {
    setRows((prev) => prev.map((r, i) => (i === index ? { ...r, ...patch } : r)));
  };

  const selectedRows = rows.filter((r) => r.checked && r.title.trim().length > 0);

  const handleCommit = async () => {
    if (saving || selectedRows.length === 0) return;
    setSaving(true);
    setCommitError(null);
    try {
      const payload: CommitIntakeItem[] = selectedRows.map((row) => {
        const useNewCluster =
          row.clusterChoice === NEW_CLUSTER_SENTINEL && !!row.suggestedNewCluster;
        return {
          title: row.title.trim(),
          clusterId: useNewCluster ? '' : row.clusterChoice,
          newClusterName: useNewCluster ? row.suggestedNewCluster : null,
          priority: row.priority,
          dueDate: row.dueDate.trim() || null,
          focusToday: row.focusToday,
          notes: row.notes.trim(),
        };
      });
      const res = await commitIntakeTasks(payload);
      onRefresh();
      if (res.lastUndo) {
        onUndoCreated(res.lastUndo);
      }
      // Reset state cleanly after successful batch save
      setStep('input');
      setText('');
      setHint('');
      setImages([]);
      setResult(null);
      setRows([]);
      setAnalyzeError(null);
      setCommitError(null);
      onClose();
    } catch (e: unknown) {
      setCommitError(String(e));
    } finally {
      setSaving(false);
    }
  };

  const profileLabel = snap.aiProfileName || snap.config.ai.profile_name;
  const modelLabel = snap.config.ai.model;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/60 p-3 sm:p-4"
      role="dialog"
      aria-modal="true"
      aria-labelledby="smart-intake-title"
      data-smart-intake-modal="true"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget && !saving) {
          onClose();
        }
      }}
    >
      <div className="td-surface td-border flex max-h-[90vh] w-full max-w-3xl flex-col overflow-hidden rounded-lg border shadow-lg">
        {/* Header */}
        <div className="td-border td-surface-subtle flex items-center justify-between gap-2 border-b px-4 py-2.5">
          <div className="flex min-w-0 items-center gap-2">
            <Sparkles className="h-4 w-4 shrink-0 text-blue-600 dark:text-blue-400" aria-hidden="true" />
            <h2 id="smart-intake-title" className="truncate text-[13px] font-semibold">
              {t.intake.title}
            </h2>
            <span className="td-muted hidden font-mono text-[11px] sm:inline">
              · {step === 'input' ? t.intake.stepInput : t.intake.stepPreview}
            </span>
          </div>
          <button
            type="button"
            disabled={saving}
            onClick={onClose}
            aria-label={t.common.close}
            className="td-muted rounded p-1 hover:bg-black/5 hover:text-inherit disabled:opacity-40 dark:hover:bg-white/5"
          >
            <X className="h-4 w-4" aria-hidden="true" />
          </button>
        </div>

        {/* Privacy Trust Banner (always visible) */}
        <div
          data-privacy-banner="true"
          className={`flex flex-wrap items-center justify-between gap-2 border-b px-4 py-2 text-[11.5px] ${
            snap.aiPrivateOnly
              ? 'border-emerald-500/35 bg-emerald-50 text-emerald-950 dark:bg-emerald-950/50 dark:text-emerald-100'
              : 'border-amber-500/45 bg-amber-50 text-amber-950 dark:bg-amber-950/60 dark:text-amber-100'
          }`}
        >
          <div className="flex min-w-0 flex-wrap items-center gap-2">
            {snap.aiPrivateOnly ? (
              <ShieldCheck
                className="h-4 w-4 shrink-0 text-emerald-700 dark:text-emerald-400"
                aria-hidden="true"
              />
            ) : (
              <AlertTriangle
                className="h-4 w-4 shrink-0 text-amber-700 dark:text-amber-300"
                aria-hidden="true"
              />
            )}
            <span className="font-semibold">
              {snap.aiPrivateOnly
                ? t.intake.privacyPrivateBadge
                : t.intake.privacyCustomCloudBadge}
            </span>
            {profileLabel && (
              <span className="font-mono text-[11px] opacity-90">· {profileLabel}</span>
            )}
          </div>
          {modelLabel && (
            <span className="rounded border border-current/25 px-1.5 py-0.5 font-mono text-[10.5px] font-medium">
              {modelLabel}
            </span>
          )}
        </div>

        {/* Inline setup notice when AI endpoint or DPAPI API key is not configured */}
        {!snap.aiConfigured && (
          <div
            role="alert"
            className="flex flex-wrap items-center justify-between gap-2 border-b border-amber-500/45 bg-amber-50 px-4 py-2.5 text-[11.5px] text-amber-950 dark:bg-amber-950/60 dark:text-amber-100"
          >
            <div className="flex min-w-0 flex-1 items-start gap-2">
              <AlertTriangle
                className="mt-0.5 h-4 w-4 shrink-0 text-amber-700 dark:text-amber-300"
                aria-hidden="true"
              />
              <span>
                {!snap.aiHasApiKey ? t.intake.setupMissingKey : t.intake.setupMissingEndpoint}
              </span>
            </div>
            <button
              type="button"
              onClick={() => {
                onClose();
                onOpenSettings();
              }}
              className="td-cta inline-flex shrink-0 items-center gap-1.5 rounded px-2.5 py-1 text-[11px] font-semibold"
            >
              <Settings className="h-3.5 w-3.5" aria-hidden="true" />
              {t.intake.openAiSettingsBtn}
            </button>
          </div>
        )}

        {/* Body */}
        <div className="min-h-0 flex-1 overflow-y-auto p-4">
          {step === 'input' ? (
            <div className="space-y-3" data-intake-step="input" onPaste={handlePaste}>
              <div>
                <label
                  htmlFor="smart-intake-text"
                  className="td-muted mb-1 block text-[11px] font-semibold"
                >
                  {t.intake.textLabel}
                </label>
                <textarea
                  ref={textareaRef}
                  id="smart-intake-text"
                  rows={6}
                  value={text}
                  onChange={(e) => setText(e.target.value)}
                  placeholder={t.intake.textPlaceholder}
                  disabled={analyzing}
                  className="td-surface td-border w-full resize-y rounded border px-3 py-2 text-[12.5px] leading-relaxed placeholder:text-[#8b94a3] focus:border-[var(--td-focus)] focus:outline-none disabled:opacity-60"
                />
              </div>

              {/* Screenshot attachments (Ctrl+V or File upload, max 3) */}
              <div className="space-y-2">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex items-center gap-2">
                    <input
                      ref={fileInputRef}
                      type="file"
                      accept="image/*"
                      multiple
                      onChange={handleFileChange}
                      className="hidden"
                    />
                    <button
                      type="button"
                      disabled={analyzing || images.length >= MAX_IMAGES}
                      onClick={() => fileInputRef.current?.click()}
                      className="td-surface td-border inline-flex items-center gap-1.5 rounded border px-2.5 py-1 text-[11.5px] font-medium hover:bg-black/5 disabled:opacity-40 dark:hover:bg-white/5"
                    >
                      <ImagePlus className="h-3.5 w-3.5" aria-hidden="true" />
                      <span>
                        {t.intake.attachImageBtn} ({images.length}/{MAX_IMAGES})
                      </span>
                    </button>
                    <span className="td-muted text-[11px]">{t.intake.attachHint}</span>
                  </div>
                </div>

                {imageNotice && (
                  <p className="text-[11px] text-amber-700 dark:text-amber-300">{imageNotice}</p>
                )}

                {images.length > 0 && (
                  <div className="flex flex-wrap gap-2" data-intake-thumbnails="true">
                    {images.map((img, idx) => (
                      <div
                        key={`${idx}-${img.sizeKb}-${img.width}`}
                        className="td-surface-subtle td-border relative flex items-center gap-2 rounded border p-1.5 pr-7"
                      >
                        <img
                          src={img.dataUrl}
                          alt=""
                          className="td-border h-12 w-16 shrink-0 rounded border object-cover"
                        />
                        <div className="font-mono text-[10.5px] leading-tight">
                          <div className="font-medium">
                            {img.width}×{img.height}
                          </div>
                          <div className="td-muted">{img.sizeKb} KB</div>
                        </div>
                        <button
                          type="button"
                          onClick={() => handleRemoveImage(idx)}
                          aria-label={t.intake.removeImageAria}
                          className="td-muted absolute right-1 top-1 rounded p-0.5 hover:bg-black/10 hover:text-inherit dark:hover:bg-white/10"
                        >
                          <X className="h-3 w-3" aria-hidden="true" />
                        </button>
                      </div>
                    ))}
                  </div>
                )}
              </div>

              {/* Optional short context */}
              <div>
                <label
                  htmlFor="smart-intake-hint"
                  className="td-muted mb-1 block text-[11px] font-semibold"
                >
                  {t.intake.hintLabel}
                </label>
                <input
                  id="smart-intake-hint"
                  type="text"
                  value={hint}
                  onChange={(e) => setHint(e.target.value)}
                  placeholder={t.intake.hintPlaceholder}
                  disabled={analyzing}
                  className="td-surface td-border w-full rounded border px-2.5 py-1.5 text-[12px] placeholder:text-[#8b94a3] focus:border-[var(--td-focus)] focus:outline-none disabled:opacity-60"
                />
              </div>

              {analyzeError && (
                <ErrorCard3Part
                  title={t.intake.analyzeErrorTitle}
                  cause={analyzeError}
                  actionLabel={t.common.retry}
                  onAction={() => void handleAnalyze()}
                />
              )}

              <p className="td-muted text-[11px]">{t.intake.redactionNote}</p>
            </div>
          ) : (
            <div className="space-y-3" data-intake-step="preview">
              {/* Step 2 Meta bar: LAN/WAN, model, latency, X-Request-ID, Redaction pill */}
              {result && (
                <div className="td-surface-subtle td-border flex flex-wrap items-center justify-between gap-2 rounded border px-3 py-2 text-[11px]">
                  <div className="flex flex-wrap items-center gap-2 font-mono">
                    <span
                      className={`rounded px-1.5 py-0.5 text-[10px] font-semibold uppercase ${
                        result.endpointKind === 'lan'
                          ? 'bg-emerald-700 text-white'
                          : 'bg-blue-600 text-white'
                      }`}
                    >
                      {result.endpointKind === 'lan'
                        ? t.intake.endpointLan
                        : t.intake.endpointWan}
                    </span>
                    <span className="font-semibold">{result.model}</span>
                    <span className="td-muted tabular-nums">{result.durationMs} ms</span>
                    {result.requestId && (
                      <span className="td-muted">
                        {t.intake.requestIdPrefix}: {result.requestId}
                      </span>
                    )}
                  </div>
                  <span className="td-muted font-mono text-[10.5px] tabular-nums">
                    {t.intake.selectedSummary(selectedRows.length, rows.length)}
                  </span>
                </div>
              )}

              {result && result.redactedCount > 0 && (
                <div
                  role="status"
                  data-redacted-banner="true"
                  title={result.redactedKinds.join(', ')}
                  className="flex items-center gap-2 rounded border border-amber-500/45 bg-amber-50 px-3 py-1.5 text-[11.5px] font-medium text-amber-950 dark:bg-amber-950/60 dark:text-amber-100"
                >
                  <ShieldAlert
                    className="h-4 w-4 shrink-0 text-amber-700 dark:text-amber-300"
                    aria-hidden="true"
                  />
                  <span>{t.intake.redactedNotice(result.redactedCount)}</span>
                  {result.redactedKinds.length > 0 && (
                    <span className="font-mono text-[10.5px] opacity-80">
                      ({result.redactedKinds.join(', ')})
                    </span>
                  )}
                </div>
              )}

              {commitError && (
                <ErrorCard3Part
                  title={t.intake.commitErrorTitle}
                  cause={commitError}
                  actionLabel={t.common.retry}
                  onAction={() => void handleCommit()}
                />
              )}

              {/* Empty state when AI extracted 0 tasks */}
              {rows.length === 0 ? (
                <div className="td-border rounded-md border border-dashed p-8 text-center">
                  <p className="text-sm font-semibold">{t.intake.emptyExtractTitle}</p>
                  <p className="td-muted mt-1 text-xs">{t.intake.emptyExtractDesc}</p>
                  <button
                    type="button"
                    onClick={() => setStep('input')}
                    className="td-border mt-3 inline-flex items-center gap-1.5 rounded border px-3 py-1.5 text-xs font-medium hover:bg-black/5 dark:hover:bg-white/5"
                  >
                    <ArrowLeft className="h-3.5 w-3.5" aria-hidden="true" />
                    {t.intake.backToEditBtn}
                  </button>
                </div>
              ) : (
                <div className="td-border overflow-hidden rounded-md border">
                  <div className="td-border td-surface-subtle flex items-center justify-between border-b px-3 py-1.5 text-[10.5px] font-semibold uppercase tracking-wide">
                    <span className="td-muted">{t.intake.colTask}</span>
                    <span className="td-muted hidden sm:inline">
                      {t.intake.colCluster} · {t.intake.colPriority} · {t.intake.colDue} ·{' '}
                      {t.intake.colFocus}
                    </span>
                  </div>
                  <div className="divide-y divide-[var(--td-border)]">
                    {rows.map((row, idx) => (
                      <div
                        key={row.key}
                        data-intake-row={idx}
                        className={`space-y-2 px-3 py-2.5 ${
                          row.checked ? '' : 'opacity-75'
                        }`}
                      >
                        <div className="flex items-start gap-2.5">
                          <input
                            type="checkbox"
                            checked={row.checked}
                            aria-label={`${t.intake.selectAllLabel}: ${row.title}`}
                            onChange={(e) => updateRow(idx, { checked: e.target.checked })}
                            className="mt-1.5 h-3.5 w-3.5 shrink-0 cursor-pointer"
                          />
                          <div className="min-w-0 flex-1 space-y-1.5">
                            <div className="flex flex-wrap items-center gap-2">
                              <input
                                type="text"
                                value={row.title}
                                onChange={(e) => updateRow(idx, { title: e.target.value })}
                                aria-label={t.todos.titleLabel}
                                className="td-surface td-border min-w-0 flex-1 rounded border px-2 py-1 text-[12.5px] font-medium focus:border-[var(--td-focus)] focus:outline-none"
                              />
                              <span
                                className={`shrink-0 rounded border px-1.5 py-0.5 text-[10px] font-medium ${
                                  row.confidence === 'high'
                                    ? 'border-emerald-500/35 bg-emerald-50 text-emerald-800 dark:bg-emerald-950/50 dark:text-emerald-200'
                                    : row.confidence === 'medium'
                                      ? 'border-blue-500/35 bg-blue-50 text-blue-800 dark:bg-blue-950/50 dark:text-blue-200'
                                      : 'border-amber-500/45 bg-amber-50 text-amber-900 dark:bg-amber-950/50 dark:text-amber-200'
                                }`}
                              >
                                {row.confidence === 'high'
                                  ? t.intake.confidenceHigh
                                  : row.confidence === 'medium'
                                    ? t.intake.confidenceMedium
                                    : t.intake.confidenceLow}
                              </span>
                            </div>

                            {row.duplicateOfTodoId && (
                              <div
                                data-duplicate-pill="true"
                                className="inline-flex flex-wrap items-center gap-1.5 rounded border border-amber-500/50 bg-amber-50 px-2 py-0.5 text-[11px] text-amber-950 dark:bg-amber-950/60 dark:text-amber-100"
                              >
                                <AlertTriangle
                                  className="h-3 w-3 shrink-0 text-amber-700 dark:text-amber-300"
                                  aria-hidden="true"
                                />
                                <span className="font-semibold">
                                  {t.intake.duplicateWarning(
                                    row.duplicateOfTitle || row.duplicateOfTodoId
                                  )}
                                </span>
                                {row.duplicateReason && (
                                  <span className="opacity-85">— {row.duplicateReason}</span>
                                )}
                              </div>
                            )}

                            <div className="grid grid-cols-1 gap-2 sm:grid-cols-12">
                              <select
                                value={row.clusterChoice}
                                aria-label={t.intake.colCluster}
                                onChange={(e) =>
                                  updateRow(idx, { clusterChoice: e.target.value })
                                }
                                className="td-surface td-border rounded border px-2 py-1 text-[11.5px] sm:col-span-4"
                              >
                                {snap.clusters.map((c) => (
                                  <option key={c.id} value={c.id}>
                                    {c.name}
                                  </option>
                                ))}
                                {row.suggestedNewCluster && (
                                  <option value={NEW_CLUSTER_SENTINEL}>
                                    {t.intake.newClusterOption(row.suggestedNewCluster)}
                                  </option>
                                )}
                              </select>

                              <select
                                value={row.priority}
                                aria-label={t.intake.colPriority}
                                onChange={(e) =>
                                  updateRow(idx, { priority: e.target.value as Priority })
                                }
                                className="td-surface td-border rounded border px-2 py-1 text-[11.5px] sm:col-span-3"
                              >
                                <option value="high">{t.todos.priorityHigh}</option>
                                <option value="normal">{t.todos.priorityNormal}</option>
                                <option value="low">{t.todos.priorityLow}</option>
                              </select>

                              <input
                                type="date"
                                value={row.dueDate}
                                aria-label={t.intake.colDue}
                                onChange={(e) => updateRow(idx, { dueDate: e.target.value })}
                                className="td-surface td-border rounded border px-2 py-1 font-mono text-[11px] sm:col-span-3"
                              />

                              <label className="flex cursor-pointer items-center gap-1.5 px-1 text-[11.5px] sm:col-span-2">
                                <input
                                  type="checkbox"
                                  checked={row.focusToday}
                                  onChange={(e) =>
                                    updateRow(idx, { focusToday: e.target.checked })
                                  }
                                />
                                <span className="truncate">{t.intake.colFocus}</span>
                              </label>
                            </div>

                            <input
                              type="text"
                              value={row.notes}
                              onChange={(e) => updateRow(idx, { notes: e.target.value })}
                              placeholder={t.todos.notesLabel}
                              aria-label={t.todos.notesLabel}
                              className="td-border w-full rounded border bg-transparent px-2 py-1 text-[11.5px] placeholder:text-[#8b94a3] focus:border-[var(--td-focus)] focus:outline-none"
                            />
                          </div>
                        </div>
                      </div>
                    ))}
                  </div>
                </div>
              )}
            </div>
          )}
        </div>

        {/* Footer actions */}
        <div className="td-border td-surface-subtle flex flex-wrap items-center justify-between gap-2 border-t px-4 py-2.5">
          {step === 'input' ? (
            <>
              <button
                type="button"
                disabled={analyzing}
                onClick={onClose}
                className="td-surface td-border rounded border px-3 py-1.5 text-xs font-medium hover:bg-black/5 disabled:opacity-40 dark:hover:bg-white/5"
              >
                {t.common.cancel}
              </button>
              <button
                type="button"
                data-intake-analyze-btn="true"
                disabled={
                  analyzing || !snap.aiConfigured || (!text.trim() && images.length === 0)
                }
                onClick={() => void handleAnalyze()}
                className="td-cta inline-flex items-center gap-1.5 rounded px-3.5 py-1.5 text-xs font-semibold disabled:opacity-40"
              >
                {analyzing ? (
                  <Loader2 className="h-3.5 w-3.5 animate-spin" aria-hidden="true" />
                ) : (
                  <Sparkles className="h-3.5 w-3.5" aria-hidden="true" />
                )}
                <span>{analyzing ? t.intake.analyzingBtn : t.intake.analyzeBtn}</span>
              </button>
            </>
          ) : (
            <>
              <button
                type="button"
                disabled={saving}
                onClick={() => {
                  setCommitError(null);
                  setStep('input');
                }}
                className="td-surface td-border inline-flex items-center gap-1.5 rounded border px-3 py-1.5 text-xs font-medium hover:bg-black/5 disabled:opacity-40 dark:hover:bg-white/5"
              >
                <ArrowLeft className="h-3.5 w-3.5" aria-hidden="true" />
                {t.intake.backToEditBtn}
              </button>
              <div className="flex items-center gap-2">
                <button
                  type="button"
                  disabled={saving}
                  onClick={onClose}
                  className="td-surface td-border rounded border px-3 py-1.5 text-xs font-medium hover:bg-black/5 disabled:opacity-40 dark:hover:bg-white/5"
                >
                  {t.common.cancel}
                </button>
                <button
                  type="button"
                  data-intake-commit-btn="true"
                  disabled={saving || selectedRows.length === 0}
                  onClick={() => void handleCommit()}
                  className="td-cta inline-flex items-center gap-1.5 rounded px-3.5 py-1.5 text-xs font-semibold disabled:opacity-40"
                >
                  {saving && <Loader2 className="h-3.5 w-3.5 animate-spin" aria-hidden="true" />}
                  <span>
                    {saving
                      ? t.intake.committingBtn
                      : t.intake.commitBtn(selectedRows.length)}
                  </span>
                </button>
              </div>
            </>
          )}
        </div>
      </div>
    </div>
  );
}
