import {
  Archive,
  Check,
  FolderPlus,
  Plus,
  RotateCcw,
  Trash2,
} from 'lucide-react';
import { useState } from 'react';
import type { TranslationDict } from '../../i18n/vi';
import { addDaysToIsoDate } from '../../lib/format';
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

export function TodosTab({ snap, t, onRefresh, onUndoCreated }: TodosTabProps) {
  const [filter, setFilter] = useState<StatusFilter>('open');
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
  const [clusterColor, setClusterColor] = useState('#38bdf8');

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

  const filterTodo = (item: TodoItem) => {
    if (item.deleted_at_utc || item.status === 'archived') return false;
    if (filter === 'open') return item.status === 'open';
    if (filter === 'done') return item.status === 'done';
    if (filter === 'overdue') {
      return item.status === 'open' && !!item.due_date && item.due_date < snap.todayVn;
    }
    return true;
  };

  const filteredTodos = snap.todos.filter(filterTodo);

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h2 className="text-sm font-semibold">{t.todos.heading}</h2>
          <p className="font-mono text-[11px] text-slate-500 dark:text-slate-400">
            {t.counts.overdue}: {snap.counts.overdue} · {t.counts.today}: {snap.counts.due_today} ·{' '}
            {t.counts.upcoming}: {snap.counts.upcoming} · {t.counts.doneToday}: {snap.counts.done_today}
          </p>
        </div>
        <div className="flex items-center gap-2">
          <div className="inline-flex rounded-md border border-slate-300 bg-white p-0.5 text-xs dark:border-slate-700 dark:bg-slate-900">
            {(
              [
                ['open', t.todos.filterOpen],
                ['overdue', t.todos.filterOverdue],
                ['done', t.todos.filterDone],
                ['all', t.todos.filterAll],
              ] as const
            ).map(([k, lbl]) => (
              <button
                key={k}
                type="button"
                onClick={() => setFilter(k)}
                className={`rounded px-2.5 py-1 font-medium ${filter === k
                    ? 'bg-slate-900 text-white dark:bg-sky-600'
                    : 'text-slate-600 hover:bg-slate-100 dark:text-slate-300 dark:hover:bg-slate-800'
                  }`}
              >
                {lbl}
              </button>
            ))}
          </div>
          <button
            type="button"
            onClick={() => setShowClusterForm((v) => !v)}
            className="inline-flex items-center gap-1 rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs font-medium text-slate-700 hover:bg-slate-50 dark:border-slate-700 dark:bg-slate-900 dark:text-slate-200 dark:hover:bg-slate-800"
          >
            <FolderPlus className="h-3.5 w-3.5" aria-hidden="true" />
            {t.todos.newCluster}
          </button>
          <button
            type="button"
            onClick={() => openNewTodo()}
            className="inline-flex items-center gap-1 rounded-md bg-sky-600 px-3 py-1.5 text-xs font-semibold text-white hover:bg-sky-700"
          >
            <Plus className="h-3.5 w-3.5" aria-hidden="true" />
            {t.todos.newTodo}
          </button>
        </div>
      </div>

      {showClusterForm && (
        <form
          onSubmit={(e) => void handleSaveCluster(e)}
          className="grid grid-cols-1 gap-2 rounded-lg border border-slate-300 bg-white p-3 sm:grid-cols-4 dark:border-slate-700 dark:bg-slate-900"
        >
          <input
            required
            placeholder={t.todos.clusterNameLabel}
            value={clusterName}
            onChange={(e) => setClusterName(e.target.value)}
            className="rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs dark:border-slate-600 dark:bg-slate-800"
          />
          <input
            placeholder={t.todos.clusterDescLabel}
            value={clusterDesc}
            onChange={(e) => setClusterDesc(e.target.value)}
            className="rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs sm:col-span-2 dark:border-slate-600 dark:bg-slate-800"
          />
          <div className="flex items-center gap-2">
            <input
              type="color"
              value={clusterColor}
              onChange={(e) => setClusterColor(e.target.value)}
              aria-label="Cluster color"
              className="h-8 w-8 cursor-pointer rounded border border-slate-300 bg-transparent"
            />
            <button
              type="submit"
              className="flex-1 rounded-md bg-sky-600 px-2.5 py-1.5 text-xs font-semibold text-white hover:bg-sky-700"
            >
              {t.todos.saveCluster}
            </button>
          </div>
        </form>
      )}

      {showTodoForm && (
        <form
          onSubmit={(e) => void handleSaveTodo(e)}
          className="space-y-2.5 rounded-lg border border-slate-300 bg-white p-4 dark:border-slate-700 dark:bg-slate-900"
        >
          <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-3">
            <div className="sm:col-span-2">
              <label className="mb-1 block text-xs font-semibold text-slate-600 dark:text-slate-300">
                {t.todos.titleLabel}
              </label>
              <input
                required
                value={todoTitle}
                onChange={(e) => setTodoTitle(e.target.value)}
                className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs dark:border-slate-600 dark:bg-slate-800"
              />
            </div>
            <div>
              <label className="mb-1 block text-xs font-semibold text-slate-600 dark:text-slate-300">
                {t.todos.clusterLabel}
              </label>
              <select
                value={todoCluster}
                onChange={(e) => setTodoCluster(e.target.value)}
                className="w-full rounded-md border border-slate-300 bg-white px-2 py-1.5 text-xs dark:border-slate-600 dark:bg-slate-800"
              >
                {snap.clusters.map((c) => (
                  <option key={c.id} value={c.id}>
                    {c.name}
                  </option>
                ))}
              </select>
            </div>
          </div>
          <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-3">
            <div>
              <label className="mb-1 block text-xs font-semibold text-slate-600 dark:text-slate-300">
                {t.todos.priorityLabel}
              </label>
              <select
                value={todoPriority}
                onChange={(e) => setTodoPriority(e.target.value as 'high' | 'normal' | 'low')}
                className="w-full rounded-md border border-slate-300 bg-white px-2 py-1.5 text-xs dark:border-slate-600 dark:bg-slate-800"
              >
                <option value="high">{t.todos.priorityHigh}</option>
                <option value="normal">{t.todos.priorityNormal}</option>
                <option value="low">{t.todos.priorityLow}</option>
              </select>
            </div>
            <div>
              <label className="mb-1 block text-xs font-semibold text-slate-600 dark:text-slate-300">
                {t.todos.dueDateLabel}
              </label>
              <input
                type="date"
                value={todoDue}
                onChange={(e) => setTodoDue(e.target.value)}
                className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 font-mono text-xs dark:border-slate-600 dark:bg-slate-800"
              />
            </div>
            <div>
              <label className="mb-1 block text-xs font-semibold text-slate-600 dark:text-slate-300">
                {t.todos.notesLabel}
              </label>
              <input
                value={todoNotes}
                onChange={(e) => setTodoNotes(e.target.value)}
                className="w-full rounded-md border border-slate-300 bg-white px-2.5 py-1.5 text-xs dark:border-slate-600 dark:bg-slate-800"
              />
            </div>
          </div>
          <div className="flex justify-end gap-2">
            <button
              type="button"
              onClick={() => setShowTodoForm(false)}
              className="rounded-md border border-slate-300 px-3 py-1.5 text-xs font-medium dark:border-slate-600"
            >
              {t.todos.cancelBtn}
            </button>
            <button
              type="submit"
              className="rounded-md bg-sky-600 px-3 py-1.5 text-xs font-semibold text-white hover:bg-sky-700"
            >
              {t.todos.saveBtn}
            </button>
          </div>
        </form>
      )}

      {snap.clusters.length === 0 ? (
        <div className="rounded-lg border border-dashed border-slate-300 p-8 text-center dark:border-slate-700">
          <p className="text-sm font-semibold">{t.todos.noClustersTitle}</p>
          <p className="mt-1 text-xs text-slate-500 dark:text-slate-400">{t.todos.noClustersDesc}</p>
        </div>
      ) : filteredTodos.length === 0 && filter !== 'all' ? (
        <div className="rounded-lg border border-dashed border-slate-300 p-8 text-center dark:border-slate-700">
          <p className="text-sm font-semibold">{t.todos.noFilteredTitle}</p>
          <p className="mt-1 text-xs text-slate-500 dark:text-slate-400">{t.todos.noFilteredDesc}</p>
        </div>
      ) : (
        <div className="space-y-3">
          {snap.clusters.map((cluster) => {
            const items = filteredTodos.filter((i) => i.cluster_id === cluster.id);
            if (items.length === 0 && filter !== 'all') return null;
            return (
              <section
                key={cluster.id}
                className="rounded-lg border border-slate-200 bg-white dark:border-slate-800 dark:bg-slate-900"
              >
                <div className="flex items-center justify-between border-b border-slate-200 px-3.5 py-2.5 dark:border-slate-800">
                  <div className="min-w-0">
                    <div className="flex items-center gap-2">
                      <span
                        className="h-2.5 w-2.5 shrink-0 rounded-full"
                        style={{ backgroundColor: cluster.color }}
                      />
                      <h3 className="truncate text-sm font-semibold">{cluster.name}</h3>
                      <span className="font-mono text-[11px] text-slate-500 dark:text-slate-400">
                        ({items.length})
                      </span>
                    </div>
                    {cluster.description && (
                      <p className="mt-0.5 truncate text-[11px] text-slate-500 dark:text-slate-400">
                        {cluster.description}
                      </p>
                    )}
                  </div>
                  <div className="flex shrink-0 items-center gap-1">
                    <button
                      type="button"
                      onClick={() => openNewTodo(cluster.id)}
                      className="rounded-md px-2 py-1 text-[11px] font-medium text-sky-600 hover:bg-sky-50 dark:text-sky-400 dark:hover:bg-sky-950/60"
                    >
                      + {t.todos.newTodo}
                    </button>
                    <button
                      type="button"
                      onClick={() => setPendingDeleteCluster(cluster)}
                      aria-label={`${t.todos.deleteClusterTitle} ${cluster.name}`}
                      className="rounded-md p-1 text-slate-400 hover:bg-red-50 hover:text-red-600 dark:hover:bg-red-950/60 dark:hover:text-red-400"
                    >
                      <Trash2 className="h-3.5 w-3.5" aria-hidden="true" />
                    </button>
                  </div>
                </div>
                <div className="divide-y divide-slate-100 dark:divide-slate-800/80">
                  {items.map((item) => {
                    const isOverdue =
                      item.status === 'open' && !!item.due_date && item.due_date < snap.todayVn;
                    return (
                      <div
                        key={item.id}
                        className="flex items-start gap-2.5 px-3.5 py-2.5 text-xs hover:bg-slate-50 dark:hover:bg-slate-800/40"
                      >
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
                          className={`mt-0.5 flex h-4 w-4 shrink-0 items-center justify-center rounded border ${item.status === 'done'
                              ? 'border-emerald-600 bg-emerald-600 text-white'
                              : 'border-slate-400 hover:border-emerald-500 dark:border-slate-500'
                            }`}
                        >
                          {item.status === 'done' && <Check className="h-3 w-3" aria-hidden="true" />}
                        </button>
                        <div className="min-w-0 flex-1">
                          <div
                            className={`font-medium ${item.status === 'done'
                                ? 'text-slate-400 line-through'
                                : 'text-slate-900 dark:text-slate-100'
                              }`}
                          >
                            {item.title}
                          </div>
                          {item.notes && (
                            <p className="mt-0.5 text-[11px] text-slate-500 dark:text-slate-400">
                              {item.notes}
                            </p>
                          )}
                          <div className="mt-1 flex flex-wrap items-center gap-1.5 text-[10px]">
                            {item.priority === 'high' && (
                              <span className="rounded bg-red-100 px-1.5 py-0.5 font-semibold text-red-700 dark:bg-red-900/50 dark:text-red-300">
                                {t.todos.priorityHigh}
                              </span>
                            )}
                            {item.due_date && (
                              <span
                                className={`rounded px-1.5 py-0.5 font-mono ${isOverdue
                                    ? 'bg-red-100 font-semibold text-red-700 dark:bg-red-900/50 dark:text-red-300'
                                    : 'bg-slate-100 text-slate-600 dark:bg-slate-800 dark:text-slate-300'
                                  }`}
                              >
                                {item.due_date}
                              </span>
                            )}
                            {item.source_job_id && (
                              <span className="rounded bg-sky-100 px-1.5 py-0.5 text-sky-700 dark:bg-sky-900/50 dark:text-sky-300">
                                {t.todos.sourceAuto}
                              </span>
                            )}
                          </div>
                        </div>
                        <div className="flex shrink-0 items-center gap-1">
                          {item.status === 'open' && (
                            <button
                              type="button"
                              onClick={() =>
                                void deferTodo(item.id, addDaysToIsoDate(snap.todayVn, 1)).then(
                                  (u) => {
                                    onUndoCreated(u);
                                    onRefresh();
                                  }
                                )
                              }
                              className="rounded px-1.5 py-1 text-[11px] text-slate-500 hover:bg-slate-200 dark:text-slate-400 dark:hover:bg-slate-700"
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
                            className="rounded p-1 text-slate-400 hover:bg-slate-200 hover:text-slate-700 dark:hover:bg-slate-700"
                          >
                            {item.status === 'done' ? (
                              <RotateCcw className="h-3.5 w-3.5" aria-hidden="true" />
                            ) : (
                              <Archive className="h-3.5 w-3.5" aria-hidden="true" />
                            )}
                          </button>
                          <button
                            type="button"
                            onClick={() => setPendingDeleteTodo(item)}
                            aria-label={t.todos.deletePermanent}
                            title={t.todos.deletePermanent}
                            className="rounded p-1 text-slate-400 hover:bg-red-50 hover:text-red-600 dark:hover:bg-red-950/60 dark:hover:text-red-400"
                          >
                            <Trash2 className="h-3.5 w-3.5" aria-hidden="true" />
                          </button>
                        </div>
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

