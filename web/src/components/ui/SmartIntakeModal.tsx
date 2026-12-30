import {
  AlertTriangle,
  ArrowLeft,
  ImagePlus,
  ListPlus,
  Loader2,
  Settings,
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
      // G2 duplicate guard: potential duplicates default unchecked so users never create accidental dupes.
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
    };
  });
}

// UX: High-density G2 Plan-and-Execute intake modal (zero sparkles, zero nested cards, single hairline status strip).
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
      if (!plainText) e.preventDefault();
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
      if (res.lastUndo) onUndoCreated(res.lastUndo);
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
      className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/60 p-3"
      role="dialog"
      aria-modal="true"
      aria-labelledby="smart-intake-title"
      data-smart-intake-modal="true"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget && !saving) onClose();
      }}
    >
      <div className="td-surface td-border flex max-h-[88vh] w-full max-w-5xl flex-col overflow-hidden rounded-md border shadow-lg">
        {/* Single compact 38px header merging title + privacy status dot (zero extra pastel banner slab) */}
        <div
          data-privacy-banner="true"
          className="td-border td-surface-subtle flex items-center justify-between gap-2 border-b px-3.5 py-2"
        >
          <div className="flex min-w-0 flex-wrap items-center gap-2">
            <ListPlus className="h-3.5 w-3.5 shrink-0" aria-hidden="true" />
            <h2 id="smart-intake-title" className="text-[13px] font-semibold">
              {t.intake.title}
            </h2>
            <span className="td-muted text-[11px]">
              · {step === 'input' ? t.intake.stepInput : t.intake.stepPreview}
            </span>
            <span className="td-muted hidden sm:inline">|</span>
            <span
              className={`inline-flex items-center gap-1.5 text-[11px] font-medium ${
                snap.aiPrivateOnly
                  ? 'text-emerald-700 dark:text-emerald-400'
                  : 'text-amber-700 dark:text-amber-300'
              }`}
            >
              <span
                className={`h-1.5 w-1.5 rounded-full ${
                  snap.aiPrivateOnly ? 'bg-emerald-600 dark:bg-emerald-400' : 'bg-amber-500'
                }`}
                aria-hidden="true"
              />
              <span>
                {snap.aiPrivateOnly
                  ? t.intake.privacyPrivateBadge
                  : t.intake.privacyCustomCloudBadge}
              </span>
            </span>
            {(profileLabel || modelLabel) && (
              <span className="td-muted hidden font-mono text-[10.5px] md:inline">
                · {[profileLabel, modelLabel].filter(Boolean).join(' · ')}
              </span>
            )}
          </div>
          <button
            type="button"
            disabled={saving}
            onClick={onClose}
            aria-label={t.common.close}
            className="td-muted rounded p-1 hover:bg-black/5 hover:text-inherit disabled:opacity-40 dark:hover:bg-white/5"
          >
            <X className="h-3.5 w-3.5" aria-hidden="true" />
          </button>
        </div>

        {/* Inline hairline setup prompt when AI key/endpoint missing */}
        {!snap.aiConfigured && (
          <div
            role="alert"
            className="td-border flex flex-wrap items-center justify-between gap-2 border-b border-l-2 border-l-amber-500 px-3.5 py-2 text-[11.5px]"
          >
            <span className="min-w-0 flex-1">
              {!snap.aiHasApiKey ? t.intake.setupMissingKey : t.intake.setupMissingEndpoint}
            </span>
            <button
              type="button"
              onClick={() => {
                onClose();
                onOpenSettings();
              }}
              className="td-border inline-flex shrink-0 items-center gap-1 rounded border px-2 py-0.5 text-[11px] font-medium hover:bg-black/5 dark:hover:bg-white/5"
            >
              <Settings className="h-3 w-3" aria-hidden="true" />
              {t.intake.openAiSettingsBtn}
            </button>
          </div>
        )}

        {/* Body */}
        <div className="min-h-0 flex-1 overflow-y-auto">
          {step === 'input' ? (
            <div className="space-y-3 p-3.5" data-intake-step="input" onPaste={handlePaste}>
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
                  className="td-surface td-border w-full resize-y rounded border px-2.5 py-2 text-[12.5px] leading-relaxed placeholder:text-[#8b94a3] focus:border-[var(--td-focus)] focus:outline-none disabled:opacity-60"
                />
              </div>

              {/* Compact single row: attach screenshot + optional context side-by-side */}
              <div className="grid grid-cols-1 gap-2 sm:grid-cols-12 sm:items-center">
                <div className="flex flex-wrap items-center gap-2 sm:col-span-5">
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
                    className="td-surface td-border inline-flex shrink-0 items-center gap-1.5 rounded border px-2 py-1 text-[11.5px] font-medium hover:bg-black/5 disabled:opacity-40 dark:hover:bg-white/5"
                  >
                    <ImagePlus className="h-3.5 w-3.5" aria-hidden="true" />
                    <span>
                      {t.intake.attachImageBtn} ({images.length}/{MAX_IMAGES})
                    </span>
                  </button>
                  <span className="td-muted text-[10.5px]">Ctrl+V · ≤1280px</span>
                </div>

                <div className="sm:col-span-7">
                  <input
                    id="smart-intake-hint"
                    type="text"
                    value={hint}
                    onChange={(e) => setHint(e.target.value)}
                    placeholder={t.intake.hintPlaceholder}
                    aria-label={t.intake.hintLabel}
                    disabled={analyzing}
                    className="td-surface td-border w-full rounded border px-2.5 py-1 text-[11.5px] placeholder:text-[#8b94a3] focus:border-[var(--td-focus)] focus:outline-none disabled:opacity-60"
                  />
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
                      className="td-surface-subtle td-border relative flex items-center gap-2 rounded border p-1 pr-6"
                    >
                      <img
                        src={img.dataUrl}
                        alt=""
                        className="td-border h-10 w-14 shrink-0 rounded border object-cover"
                      />
                      <div className="font-mono text-[10px] leading-tight">
                        <div>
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

              {analyzeError && (
                <ErrorCard3Part
                  title={t.intake.analyzeErrorTitle}
                  cause={analyzeError}
                  actionLabel={t.common.retry}
                  onAction={() => void handleAnalyze()}
                />
              )}

              <p className="td-muted text-[10.5px]">{t.intake.redactionNote}</p>
            </div>
          ) : (
            <div data-intake-step="preview">
              {/* Single compact 28px hairline status strip merging endpoint + latency + redaction + count */}
              {result && (
                <div className="td-border flex flex-wrap items-center justify-between gap-2 border-b px-3.5 py-1.5 text-[11px]">
                  <div className="flex flex-wrap items-center gap-2 font-mono">
                    <span className="font-semibold text-emerald-700 dark:text-emerald-400">
                      {result.endpointKind === 'lan' ? t.intake.endpointLan : t.intake.endpointWan}
                    </span>
                    <span className="td-muted">·</span>
                    <span>{result.model}</span>
                    <span className="td-muted tabular-nums">{result.durationMs} ms</span>
                    {result.requestId && (
                      <span className="td-muted hidden sm:inline">· {result.requestId}</span>
                    )}
                    {result.redactedCount > 0 && (
                      <span
                        data-redacted-banner="true"
                        title={result.redactedKinds.join(', ')}
                        className="font-sans font-medium text-amber-700 dark:text-amber-300"
                      >
                        · {t.intake.redactedNotice(result.redactedCount)}
                      </span>
                    )}
                  </div>
                  <span className="td-muted font-mono text-[10.5px] tabular-nums">
                    {t.intake.selectedSummary(selectedRows.length, rows.length)}
                  </span>
                </div>
              )}

              {commitError && (
                <div className="p-3">
                  <ErrorCard3Part
                    title={t.intake.commitErrorTitle}
                    cause={commitError}
                    actionLabel={t.common.retry}
                    onAction={() => void handleCommit()}
                  />
                </div>
              )}

              {rows.length === 0 ? (
                <div className="p-8 text-center">
                  <p className="text-sm font-semibold">{t.intake.emptyExtractTitle}</p>
                  <p className="td-muted mt-1 text-xs">{t.intake.emptyExtractDesc}</p>
                  <button
                    type="button"
                    onClick={() => setStep('input')}
                    className="td-border mt-3 inline-flex items-center gap-1.5 rounded border px-3 py-1 text-xs font-medium hover:bg-black/5 dark:hover:bg-white/5"
                  >
                    <ArrowLeft className="h-3.5 w-3.5" aria-hidden="true" />
                    {t.intake.backToEditBtn}
                  </button>
                </div>
              ) : (
                <div className="overflow-x-auto">
                  {/* Flat high-density hairline table — zero nested cards, zero confidence pastel pills */}
                  <div className="td-border td-surface-subtle hidden gap-2 border-b px-3.5 py-1 text-[10px] font-semibold uppercase tracking-wider sm:grid sm:grid-cols-[minmax(0,1fr)_144px_104px_124px_54px]">
                    <span className="td-muted pl-5">{t.intake.colTask}</span>
                    <span className="td-muted">{t.intake.colCluster}</span>
                    <span className="td-muted">{t.intake.colPriority}</span>
                    <span className="td-muted">{t.intake.colDue}</span>
                    <span className="td-muted text-right">{t.intake.colFocus}</span>
                  </div>
                  <div className="divide-y divide-[var(--td-border)]">
                    {rows.map((row, idx) => (
                      <div
                        key={row.key}
                        data-intake-row={idx}
                        className={`grid grid-cols-1 items-start gap-1.5 px-3.5 py-2 sm:grid-cols-[minmax(0,1fr)_144px_104px_124px_54px] sm:gap-2 ${
                          row.checked ? '' : 'opacity-60'
                        }`}
                      >
                        <div className="flex min-w-0 items-start gap-2">
                          <input
                            type="checkbox"
                            checked={row.checked}
                            aria-label={`${t.intake.selectAllLabel}: ${row.title}`}
                            onChange={(e) => updateRow(idx, { checked: e.target.checked })}
                            className="mt-1 h-3.5 w-3.5 shrink-0 cursor-pointer"
                          />
                          <div className="min-w-0 flex-1 space-y-0.5">
                            <input
                              type="text"
                              value={row.title}
                              onChange={(e) => updateRow(idx, { title: e.target.value })}
                              aria-label={t.todos.titleLabel}
                              className="w-full rounded border border-transparent bg-transparent px-1 py-0.5 text-[12.5px] font-medium hover:border-[var(--td-border)] focus:border-[var(--td-focus)] focus:outline-none"
                            />
                            <input
                              type="text"
                              value={row.notes}
                              onChange={(e) => updateRow(idx, { notes: e.target.value })}
                              placeholder={t.todos.notesLabel}
                              aria-label={t.todos.notesLabel}
                              className="td-muted w-full rounded border border-transparent bg-transparent px-1 py-0 text-[11px] placeholder:text-[#8b94a3]/70 hover:border-[var(--td-border)] focus:border-[var(--td-focus)] focus:text-[color:var(--td-text)] focus:outline-none"
                            />
                            {row.duplicateOfTodoId && (
                              <div
                                data-duplicate-pill="true"
                                className="flex items-center gap-1 px-1 text-[10.5px] font-medium text-amber-700 dark:text-amber-300"
                              >
                                <AlertTriangle className="h-3 w-3 shrink-0" aria-hidden="true" />
                                <span className="truncate">
                                  {t.intake.duplicateWarning(
                                    row.duplicateOfTitle || row.duplicateOfTodoId
                                  )}
                                  {row.duplicateReason ? ` — ${row.duplicateReason}` : ''}
                                </span>
                              </div>
                            )}
                          </div>
                        </div>

                        <div className="pl-5 sm:pl-0">
                          <select
                            value={row.clusterChoice}
                            aria-label={t.intake.colCluster}
                            onChange={(e) => updateRow(idx, { clusterChoice: e.target.value })}
                            className="td-surface td-border w-full rounded border px-1.5 py-1 text-[11px]"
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
                        </div>

                        <div className="pl-5 sm:pl-0">
                          <select
                            value={row.priority}
                            aria-label={t.intake.colPriority}
                            onChange={(e) =>
                              updateRow(idx, { priority: e.target.value as Priority })
                            }
                            className="td-surface td-border w-full rounded border px-1.5 py-1 text-[11px]"
                          >
                            <option value="high">{t.todos.priorityHigh}</option>
                            <option value="normal">{t.todos.priorityNormal}</option>
                            <option value="low">{t.todos.priorityLow}</option>
                          </select>
                        </div>

                        <div className="pl-5 sm:pl-0">
                          <input
                            type="date"
                            value={row.dueDate}
                            aria-label={t.intake.colDue}
                            onChange={(e) => updateRow(idx, { dueDate: e.target.value })}
                            className="td-surface td-border w-full rounded border px-1.5 py-1 font-mono text-[10.5px]"
                          />
                        </div>

                        <div className="flex items-center pl-5 sm:justify-end sm:pl-0 sm:pt-1">
                          <label className="inline-flex cursor-pointer items-center gap-1 text-[11px]">
                            <input
                              type="checkbox"
                              checked={row.focusToday}
                              onChange={(e) => updateRow(idx, { focusToday: e.target.checked })}
                            />
                            <span className="sm:hidden">{t.intake.colFocus}</span>
                          </label>
                        </div>
                      </div>
                    ))}
                  </div>
                </div>
              )}
            </div>
          )}
        </div>

        {/* Footer — strictly 1 primary CTA */}
        <div className="td-border td-surface-subtle flex flex-wrap items-center justify-between gap-2 border-t px-3.5 py-2">
          {step === 'input' ? (
            <>
              <button
                type="button"
                disabled={analyzing}
                onClick={onClose}
                className="td-muted rounded px-2.5 py-1 text-xs font-medium hover:bg-black/5 hover:text-inherit disabled:opacity-40 dark:hover:bg-white/5"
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
                className="td-cta inline-flex items-center gap-1.5 rounded px-3 py-1 text-xs font-semibold disabled:opacity-40"
              >
                {analyzing && <Loader2 className="h-3.5 w-3.5 animate-spin" aria-hidden="true" />}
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
                className="td-muted inline-flex items-center gap-1 rounded px-2 py-1 text-xs font-medium hover:bg-black/5 hover:text-inherit disabled:opacity-40 dark:hover:bg-white/5"
              >
                <ArrowLeft className="h-3.5 w-3.5" aria-hidden="true" />
                {t.intake.backToEditBtn}
              </button>
              <div className="flex items-center gap-2">
                <button
                  type="button"
                  disabled={saving}
                  onClick={onClose}
                  className="td-muted rounded px-2.5 py-1 text-xs font-medium hover:bg-black/5 hover:text-inherit disabled:opacity-40 dark:hover:bg-white/5"
                >
                  {t.common.cancel}
                </button>
                <button
                  type="button"
                  data-intake-commit-btn="true"
                  disabled={saving || selectedRows.length === 0}
                  onClick={() => void handleCommit()}
                  className="td-cta inline-flex items-center gap-1.5 rounded px-3 py-1 text-xs font-semibold disabled:opacity-40"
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
