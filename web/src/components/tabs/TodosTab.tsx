import {
  Archive,
  Check,
  FolderPlus,
  Plus,
  RotateCcw,
  Search,
  Trash2,
} from 'lucide-react';
import { useState } from 'react';
import type { TranslationDict } from '../../i18n/vi';
import { addDaysToIsoDate, formatShortDue } from '../../lib/format';
import {
  deferTodo,
  deleteCluster,
  deleteTodo,
  saveCluster,
  saveTodo,
  setTodoStatus,
} from '../../lib/host';
import type { Cluster, Snapshot, TodoItem, UndoEntry } from '../../types/api';
import { ConfirmG2Dialog } from '../ui/ConfirmG2Dialog';

interface TodosTabProps {
  snap: Snapshot;
  t: TranslationDict;
  onRefresh: () => void;
  onUndoCreated: (entry: UndoEntry) => void;
}

type StatusFilter = 'open' | 'overdue' | 'done' | 'all';

// UX: Dense single-line cluster rows (zero card-ception). Clicking a row reveals full notes inline.
export function TodosTab({ snap, t, onRefresh, onUndoCreated }: TodosTabProps) {
  const [filter, setFilter] = useState<StatusFilter>('open');
  const [query, setQuery] = useState('');
  const [expandedId, setExpandedId] = useState<string | null>(null);
  const [showTodoForm, setShowTodoForm] = useState(false);
  const [showClusterForm, setShowClusterForm] = useState(false);
  const [editingTodo, setEditingTodo] = useState<TodoItem | null>(null);

  const [todoTitle, setTodoTitle] = useState('');
  const [todoCluster, setTodoCluster] = useState(snap.clusters[0]?.id ?? 'default');
  const [todoPriority, setTodoPriority] = useState<'high' | 'normal' | 'low'>('normal');
  const [todoDue, setTodoDue] = useState('');
  const [todoNotes, setTodoNotes] = useState('');

  const [clusterName, setClusterName] = useState('');
  const [clusterDesc, setClusterDesc] = useState('');
  const [clusterColor, setClusterColor] = useState('#3b82f6');

  const [pendingDeleteTodo, setPendingDeleteTodo] = useState<TodoItem | null>(null);
  const [pendingDeleteCluster, setPendingDeleteCluster] = useState<Cluster | null>(null);

  const openNewTodo = (clusterId?: string) => {
    setEditingTodo(null);
    setTodoTitle('');
    setTodoCluster(clusterId ?? snap.clusters[0]?.id ?? 'default');
    setTodoPriority('normal');
    setTodoDue(snap.todayVn);
    setTodoNotes('');
    setShowTodoForm(true);
  };

  const handleSaveTodo = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!todoTitle.trim()) return;
    await saveTodo({
      id: editingTodo?.id ?? null,
      clusterId: todoCluster,
      title: todoTitle.trim(),
      notes: todoNotes.trim(),
      priority: todoPriority,
      dueDate: todoDue.trim() || null,
    });
    setShowTodoForm(false);
    onRefresh();
  };

  const handleSaveCluster = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!clusterName.trim()) return;
    await saveCluster({
      name: clusterName.trim(),
      description: clusterDesc.trim(),
      color: clusterColor,
    });
    setClusterName('');
    setClusterDesc('');
    setShowClusterForm(false);
    onRefresh();
  };

  const q = query.trim().toLowerCase();
  const filterTodo = (item: TodoItem) => {
    if (item.deleted_at_utc || item.status === 'archived') return false;
    if (q && !item.title.toLowerCase().includes(q) && !item.notes.toLowerCase().includes(q)) {
      return false;
    }
    if (filter === 'open') return item.status === 'open';
    if (filter === 'done') return item.status === 'done';
    if (filter === 'overdue') {
      return item.status === 'open' && !!item.due_date && item.due_date < snap.todayVn;
    }
    return true;
  };

  const filteredTodos = snap.todos.filter(filterTodo);
  const doneCount = snap.todos.filter((i) => !i.deleted_at_utc && i.status === 'done').length;

  return (
    <div className="space-y-3">
      {/* Compact single toolbar — single monochrome CTA + hairline filters + search */}
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="td-no-scrollbar flex min-w-0 items-center gap-1 overflow-x-auto">
          {(
            [
              ['open', t.todos.filterOpen, snap.counts.total_open],
              ['overdue', t.todos.filterOverdue, snap.counts.overdue],
              ['done', t.todos.filterDone, doneCount],
              ['all', t.todos.filterAll, snap.counts.total_open + doneCount],
            ] as const
          ).map(([k, lbl, cnt]) => {
            const active = filter === k;
            return (
              <button
                key={k}
                type="button"
                onClick={() => setFilter(k)}
                className={`inline-flex shrink-0 items-center gap-1.5 whitespace-nowrap rounded px-2.5 py-1 text-[12px] transition-colors ${
                  active
                    ? 'bg-black/10 font-semibold text-[#14181f] dark:bg-white/10 dark:text-[#e6e9ef]'
                    : 'td-muted hover:bg-black/5 hover:text-[#14181f] dark:hover:bg-white/5 dark:hover:text-[#e6e9ef]'
                }`}
              >
                <span>{lbl}</span>
                <span
                  className={`font-mono text-[10px] tabular-nums ${
                    k === 'overdue' && cnt > 0 ? 'font-semibold text-red-600 dark:text-red-400' : ''
                  }`}
                >
                  {cnt}
                </span>
              </button>
            );
          })}
        </div>

        <div className="flex flex-wrap items-center gap-1.5">
          <div className="relative">
            <Search
              className="td-muted pointer-events-none absolute left-2 top-1/2 h-3 w-3 -translate-y-1/2"
              aria-hidden="true"
            />
            <input
              type="text"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={snap.config.lang === 'vi' ? 'Lọc nhanh…' : 'Filter…'}
              aria-label="Filter tasks"
              className="td-surface td-border w-36 rounded border py-1 pl-6 pr-2 text-[12px] placeholder:text-[#8b94a3] focus:border-[#5b6472] focus:outline-none sm:w-44"
            />
          </div>
          <button
            type="button"
            onClick={() => setShowClusterForm((v) => !v)}
            className="td-surface td-border inline-flex shrink-0 items-center gap-1 whitespace-nowrap rounded border px-2 py-1 text-[12px] font-medium hover:bg-black/5 dark:hover:bg-white/5"
          >
            <FolderPlus className="h-3.5 w-3.5" aria-hidden="true" />
            <span>{t.todos.newCluster}</span>
          </button>
          <button
            type="button"
            onClick={() => openNewTodo()}
            className="td-cta inline-flex shrink-0 items-center gap-1 whitespace-nowrap rounded px-2.5 py-1 text-[12px] font-semibold"
          >
            <Plus className="h-3.5 w-3.5" aria-hidden="true" />
            <span>{t.todos.newTodo}</span>
          </button>
        </div>
      </div>

      {showClusterForm && (
        <form
          onSubmit={(e) => void handleSaveCluster(e)}
          className="td-surface td-border grid grid-cols-1 gap-2 rounded-md border p-3 sm:grid-cols-4"
        >
          <input
            required
            placeholder={t.todos.clusterNameLabel}
            value={clusterName}
            onChange={(e) => setClusterName(e.target.value)}
            className="td-border rounded border bg-transparent px-2.5 py-1 text-xs"
          />
          <input
            placeholder={t.todos.clusterDescLabel}
            value={clusterDesc}
            onChange={(e) => setClusterDesc(e.target.value)}
            className="td-border rounded border bg-transparent px-2.5 py-1 text-xs sm:col-span-2"
          />
          <div className="flex items-center gap-2">
            <input
              type="color"
              value={clusterColor}
              onChange={(e) => setClusterColor(e.target.value)}
              aria-label="Cluster color"
              className="h-7 w-7 cursor-pointer rounded border border-[#374151] bg-transparent"
            />
            <button
              type="submit"
              className="td-cta flex-1 rounded px-2.5 py-1 text-xs font-semibold"
            >
              {t.todos.saveCluster}
            </button>
          </div>
        </form>
      )}

      {showTodoForm && (
        <form
          onSubmit={(e) => void handleSaveTodo(e)}
          className="td-surface td-border space-y-2 rounded-md border p-3"
        >
          <div className="grid grid-cols-1 gap-2 sm:grid-cols-4">
            <input
              required
              autoFocus
              placeholder={t.todos.titleLabel}
              value={todoTitle}
              onChange={(e) => setTodoTitle(e.target.value)}
              className="td-border rounded border bg-transparent px-2.5 py-1 text-xs sm:col-span-2"
            />
            <select
              value={todoCluster}
              onChange={(e) => setTodoCluster(e.target.value)}
              className="td-surface td-border rounded border px-2 py-1 text-xs"
            >
              {snap.clusters.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.name}
                </option>
              ))}
            </select>
            <input
              type="date"
              value={todoDue}
              onChange={(e) => setTodoDue(e.target.value)}
              className="td-border rounded border bg-transparent px-2 py-1 font-mono text-xs"
            />
          </div>
          <div className="grid grid-cols-1 gap-2 sm:grid-cols-4">
            <input
              placeholder={t.todos.notesLabel}
              value={todoNotes}
              onChange={(e) => setTodoNotes(e.target.value)}
              className="td-border rounded border bg-transparent px-2.5 py-1 text-xs sm:col-span-2"
            />
            <select
              value={todoPriority}
              onChange={(e) => setTodoPriority(e.target.value as 'high' | 'normal' | 'low')}
              className="td-surface td-border rounded border px-2 py-1 text-xs"
            >
              <option value="high">{t.todos.priorityHigh}</option>
              <option value="normal">{t.todos.priorityNormal}</option>
              <option value="low">{t.todos.priorityLow}</option>
            </select>
            <div className="flex justify-end gap-1.5">
              <button
                type="button"
                onClick={() => setShowTodoForm(false)}
                className="td-border rounded border px-2.5 py-1 text-xs"
              >
                {t.todos.cancelBtn}
              </button>
              <button
                type="submit"
                className="td-cta rounded px-3 py-1 text-xs font-semibold"
              >
                {t.todos.saveBtn}
              </button>
            </div>
          </div>
        </form>
      )}

      {/* Flat hairline list — zero nested boxes */}
      {snap.clusters.length === 0 ? (
        <div className="td-border rounded-md border border-dashed p-8 text-center">
          <p className="text-sm font-semibold">{t.todos.noClustersTitle}</p>
          <p className="td-muted mt-1 text-xs">{t.todos.noClustersDesc}</p>
        </div>
      ) : filteredTodos.length === 0 && filter !== 'all' ? (
        <div className="td-border rounded-md border border-dashed p-8 text-center">
          <p className="text-sm font-semibold">{t.todos.noFilteredTitle}</p>
          <p className="td-muted mt-1 text-xs">{t.todos.noFilteredDesc}</p>
        </div>
      ) : (
        <div className="td-surface td-border overflow-hidden rounded-md border">
          {snap.clusters.map((cluster, cIdx) => {
            const items = filteredTodos
              .filter((i) => i.cluster_id === cluster.id)
              .sort((a, b) => {
                const da = a.due_date ?? '9999-12-31';
                const db = b.due_date ?? '9999-12-31';
                return da.localeCompare(db);
              });
            if (items.length === 0 && filter !== 'all') return null;
            return (
              <section
                key={cluster.id}
                className={cIdx > 0 ? 'td-border border-t' : ''}
              >
                {/* Cluster divider bar */}
                <div className="td-border flex items-center justify-between gap-2 border-b bg-[#f0f2f5]/70 px-3 py-1.5 dark:bg-[#1c222b]/70">
                  <div className="flex min-w-0 items-center gap-2">
                    <span
                      className="h-2 w-2 shrink-0 rounded-full"
                      style={{ backgroundColor: cluster.color }}
                    />
                    <h3 className="truncate text-[11px] font-semibold uppercase tracking-wide">
                      {cluster.name}
                    </h3>
                    <span className="td-muted font-mono text-[10px] tabular-nums">
                      {items.length}
                    </span>
                    {cluster.description && (
                      <span className="td-muted hidden truncate text-[11px] lg:inline">
                        — {cluster.description}
                      </span>
                    )}
                  </div>
                  <div className="flex shrink-0 items-center gap-1">
                    <button
                      type="button"
                      onClick={() => openNewTodo(cluster.id)}
                      aria-label={`${t.todos.newTodo}: ${cluster.name}`}
                      title={t.todos.newTodo}
                      className="td-muted rounded p-0.5 hover:bg-black/10 hover:text-inherit dark:hover:bg-white/10"
                    >
                      <Plus className="h-3.5 w-3.5" aria-hidden="true" />
                    </button>
                    <button
                      type="button"
                      onClick={() => setPendingDeleteCluster(cluster)}
                      aria-label={`${t.todos.deleteClusterTitle} ${cluster.name}`}
                      title={t.todos.deleteClusterTitle}
                      className="td-muted rounded p-0.5 hover:bg-red-500/10 hover:text-red-600 dark:hover:text-red-400"
                    >
                      <Trash2 className="h-3 w-3" aria-hidden="true" />
                    </button>
                  </div>
                </div>

                {/* Dense 34px hairline rows */}
                <div className="divide-y divide-[#e1e4ea] dark:divide-[#262e39]">
                  {items.map((item) => {
                    const isOverdue =
                      item.status === 'open' && !!item.due_date && item.due_date < snap.todayVn;
                    const isToday = item.status === 'open' && item.due_date === snap.todayVn;
                    const isExpanded = expandedId === item.id;
                    return (
                      <div
                        key={item.id}
                        className="group hover:bg-black/[0.02] dark:hover:bg-white/[0.025]"
                      >
                        <div className="flex items-center gap-2.5 px-3 py-1.5">
                          <button
                            type="button"
                            onClick={() =>
                              void setTodoStatus(
                                item.id,
                                item.status === 'done' ? 'open' : 'done'
                              ).then((undo) => {
                                onUndoCreated(undo);
                                onRefresh();
                              })
                            }
                            aria-label={item.status === 'done' ? t.todos.reopen : t.todos.markDone}
                            className={`flex h-3.5 w-3.5 shrink-0 items-center justify-center rounded-sm border transition-colors ${
                              item.status === 'done'
                                ? 'border-emerald-600 bg-emerald-600 text-white'
                                : 'border-[#8b94a3] hover:border-emerald-500'
                            }`}
                          >
                            {item.status === 'done' && <Check className="h-2.5 w-2.5" aria-hidden="true" />}
                          </button>

                          <button
                            type="button"
                            onClick={() => setExpandedId(isExpanded ? null : item.id)}
                            className="flex min-w-0 flex-1 items-baseline gap-2 text-left focus:outline-none"
                          >
                            <span
                              className={`truncate text-[12.5px] ${
                                item.status === 'done'
                                  ? 'td-muted line-through'
                                  : 'font-medium'
                              }`}
                            >
                              {item.title}
                            </span>
                            {item.notes && !isExpanded && (
                              <span className="td-muted hidden min-w-0 flex-1 truncate text-[11.5px] xl:inline">
                                {item.notes}
                              </span>
                            )}
                          </button>

                          <div className="flex shrink-0 items-center gap-2.5">
                            {item.priority === 'high' && item.status === 'open' && (
                              <span
                                className="inline-flex shrink-0 items-center gap-1 text-[10px] font-semibold uppercase tracking-wide text-red-600 dark:text-red-400"
                                title={t.todos.priorityHigh}
                              >
                                <span className="h-1.5 w-1.5 rounded-full bg-red-500" />
                                <span className="hidden sm:inline">{t.todos.priorityHigh}</span>
                              </span>
                            )}
                            {item.source_job_id && (
                              <span className="td-muted hidden font-mono text-[10px] md:inline">
                                AUTO
                              </span>
                            )}
                            {item.due_date && (
                              <span
                                title={item.due_date}
                                className={`w-10 text-right font-mono text-[11px] tabular-nums ${
                                  isOverdue
                                    ? 'font-semibold text-red-600 dark:text-red-400'
                                    : isToday
                                      ? 'font-semibold text-blue-600 dark:text-blue-400'
                                      : 'td-muted'
                                }`}
                              >
                                {formatShortDue(item.due_date)}
                              </span>
                            )}

                            {/* Actions hidden at rest so due dates align flush right; hover or expand row reveals them */}
                            <div className="hidden shrink-0 items-center gap-0.5 sm:group-hover:flex sm:group-focus-within:flex">
                              {item.status === 'open' && (
                                <button
                                  type="button"
                                  onClick={() =>
                                    void deferTodo(
                                      item.id,
                                      addDaysToIsoDate(snap.todayVn, 1)
                                    ).then((u) => {
                                      onUndoCreated(u);
                                      onRefresh();
                                    })
                                  }
                                  className="td-muted whitespace-nowrap rounded px-1.5 py-0.5 text-[10px] hover:bg-black/10 hover:text-inherit dark:hover:bg-white/10"
                                >
                                  {t.todos.moveTomorrow}
                                </button>
                              )}
                              <button
                                type="button"
                                onClick={() =>
                                  void setTodoStatus(
                                    item.id,
                                    item.status === 'done' ? 'open' : 'archived'
                                  ).then((u) => {
                                    onUndoCreated(u);
                                    onRefresh();
                                  })
                                }
                                aria-label={item.status === 'done' ? t.todos.reopen : t.todos.archive}
                                title={item.status === 'done' ? t.todos.reopen : t.todos.archive}
                                className="td-muted rounded p-1 hover:bg-black/10 hover:text-inherit dark:hover:bg-white/10"
                              >
                                {item.status === 'done' ? (
                                  <RotateCcw className="h-3 w-3" aria-hidden="true" />
                                ) : (
                                  <Archive className="h-3 w-3" aria-hidden="true" />
                                )}
                              </button>
                              <button
                                type="button"
                                onClick={() => setPendingDeleteTodo(item)}
                                aria-label={t.todos.deletePermanent}
                                title={t.todos.deletePermanent}
                                className="td-muted rounded p-1 hover:bg-red-500/10 hover:text-red-600 dark:hover:text-red-400"
                              >
                                <Trash2 className="h-3 w-3" aria-hidden="true" />
                              </button>
                            </div>
                          </div>
                        </div>
                        {isExpanded && (
                          <div className="space-y-1.5 px-9 pb-2 text-[11.5px]">
                            {item.notes && (
                              <p className="td-muted leading-relaxed">{item.notes}</p>
                            )}
                            <div className="flex flex-wrap items-center gap-1.5 sm:hidden">
                              {item.status === 'open' && (
                                <button
                                  type="button"
                                  onClick={() =>
                                    void deferTodo(
                                      item.id,
                                      addDaysToIsoDate(snap.todayVn, 1)
                                    ).then((u) => {
                                      onUndoCreated(u);
                                      onRefresh();
                                    })
                                  }
                                  className="td-border rounded border px-2 py-0.5 text-[11px]"
                                >
                                  {t.todos.moveTomorrow}
                                </button>
                              )}
                              <button
                                type="button"
                                onClick={() =>
                                  void setTodoStatus(
                                    item.id,
                                    item.status === 'done' ? 'open' : 'archived'
                                  ).then((u) => {
                                    onUndoCreated(u);
                                    onRefresh();
                                  })
                                }
                                className="td-border rounded border px-2 py-0.5 text-[11px]"
                              >
                                {item.status === 'done' ? t.todos.reopen : t.todos.archive}
                              </button>
                              <button
                                type="button"
                                onClick={() => setPendingDeleteTodo(item)}
                                className="rounded border border-red-500/40 px-2 py-0.5 text-[11px] text-red-600 dark:text-red-400"
                              >
                                {t.todos.deletePermanent}
                              </button>
                            </div>
                          </div>
                        )}
                      </div>
                    );
                  })}
                </div>
              </section>
            );
          })}
        </div>
      )}

      <ConfirmG2Dialog
        open={!!pendingDeleteTodo}
        title={t.todos.deleteTodoTitle}
        consequence={`${pendingDeleteTodo?.title ?? ''} — ${t.todos.deleteTodoConsequence}`}
        confirmLabel={t.todos.deleteTodoConfirm}
        cancelLabel={t.common.cancel}
        onConfirm={() => {
          if (pendingDeleteTodo) {
            void deleteTodo(pendingDeleteTodo.id).then(() => {
              setPendingDeleteTodo(null);
              onRefresh();
            });
          }
        }}
        onCancel={() => setPendingDeleteTodo(null)}
      />

      <ConfirmG2Dialog
        open={!!pendingDeleteCluster}
        title={t.todos.deleteClusterTitle}
        consequence={`${pendingDeleteCluster?.name ?? ''} — ${t.todos.deleteTodoConsequence}`}
        confirmLabel={t.todos.deleteClusterConfirm}
        cancelLabel={t.common.cancel}
        onConfirm={() => {
          if (pendingDeleteCluster) {
            void deleteCluster(pendingDeleteCluster.id).then(() => {
              setPendingDeleteCluster(null);
              onRefresh();
            });
          }
        }}
        onCancel={() => setPendingDeleteCluster(null)}
      />
    </div>
  );
}
