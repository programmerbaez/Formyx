const PRIORITY_RANK: Record<string, number> = {
  urgent: 0,
  high: 1,
  medium: 2,
  low: 3,
  none: 4,
};

import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { ArrowLeft, ArrowRight, Archive, ChevronDown, ChevronRight, Eye, GitCommit, GripVertical, Kanban, Layers, ListChecks, MoreHorizontal, Pencil, Plus, Trash2, X } from 'lucide-react';
import { useProduct } from './context';
import { checklistForTask } from './checklistModel';
import { commitPanelKeys } from './commitPanelPreferences';
import { api, dateNow, kinds, overdue, priorities, statuses, text, type Row } from './model';
import { AvatarChip, KindBadge, PriorityBadge, STATUS_DOT_COLOR, StatusBadge } from './ui';
import { TaskChecklistProgress } from './TaskChecklist';
import { TaskViewer } from './TaskViewer';
import { ProjectCommitsPanel } from './ProjectCommits';
import { Empty, EntityActions, ProjectRequired, TaskTitle, Title } from './viewShared';

export function Tasks({ board = false }: { board?: boolean }) {
  const c = useProduct();
  const navigate = useNavigate();
  const [q, setQ] = useState('');
  const [priority, setPriority] = useState('');
  const [kind, setKind] = useState('');
  const [cycle, setCycle] = useState('');
  const [label, setLabel] = useState('');
  const [status, setStatus] = useState('');
  const [assigned, setAssigned] = useState('');
  const [sort, setSort] = useState('order');
  const [grouped, setGrouped] = useState(true);
  const [showArchived, setShowArchived] = useState(false);

  const [drag, setDrag] = useState('');
  const [dragLane, setDragLane] = useState('');
  const [dragBefore, setDragBefore] = useState('');
  const [collapsedColumns, setCollapsedColumns] = useState<string[]>([]);
  const [columnDrag, setColumnDrag] = useState('');
  const [commitTarget, setCommitTarget] = useState('');
  const boardRef = useRef<HTMLDivElement>(null);
  const projectId = c.project?.id ?? '';
  const openKey = commitPanelKeys(projectId).open;
  const savedOpen = c.data.settings[openKey] === 'true';
  const [commitsOpen, setCommitsOpen] = useState(savedOpen);
  const [columnMenu, setColumnMenu] = useState('');
  const commitCount = c.data.github_commits.filter((row) => row.project_id === projectId).length;

  useEffect(() => {
    setCommitsOpen(savedOpen);
    setColumnMenu('');
  }, [savedOpen, projectId]);

  function changeCommitsOpen(next: boolean) {
    if (!projectId || c.busy) return;
    setCommitsOpen(next);
    void c.set(openKey, String(next));
  }

  useEffect(() => {
    const close = (event: PointerEvent) => {
      if (!(event.target instanceof Element) || !event.target.closest('[data-column-menu]')) setColumnMenu('');
    };
    window.addEventListener('pointerdown', close);
    return () => window.removeEventListener('pointerdown', close);
  }, []);

  useEffect(() => {
    const cancel = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        setDrag('');
        setDragLane('');
        setDragBefore('');
        setColumnDrag('');
        setCommitTarget('');
        setColumnMenu('');
      }
    };
    window.addEventListener('keydown', cancel);
    return () => window.removeEventListener('keydown', cancel);
  }, []);

  const memberById = useMemo(
    () => new Map(c.data.members.map((m) => [m.id, text(m, 'name')])),
    [c.data.members],
  );

  const hasFilters = !!(q || priority || kind || cycle || label || status || assigned || showArchived);

  const clearFilters = () => {
    setQ('');
    setPriority('');
    setKind('');
    setCycle('');
    setLabel('');
    setStatus('');
    setAssigned('');
    setShowArchived(false);
  };

  const localRows = useMemo(() => {
    const filtered = c.tasks.filter(
      (t) =>
        (showArchived || !t.archived_at) &&
        (!priority || t.priority === priority) &&
        (!kind || t.kind === kind) &&
        (!cycle || t.cycle_id === cycle) &&
        (!status || t.status === status) &&
        (!assigned || t.assignee_id === assigned) &&
        (!label || c.data.task_labels.some((l) => l.task_id === t.id && l.label_id === label)) &&
        (!q ||
          `${c.project?.prefix}-${String(t.number).padStart(3, '0')} ${t.title} ${t.description}`
            .toLowerCase()
            .includes(q.toLowerCase())),
    );
    if (sort === 'priority') {
      return [...filtered].sort(
        (a, b) => (PRIORITY_RANK[text(a, 'priority')] ?? 9) - (PRIORITY_RANK[text(b, 'priority')] ?? 9),
      );
    }
    if (sort === 'due') {
      return [...filtered].sort((a, b) =>
        (text(a, 'due_date') || '9999-99-99').localeCompare(text(b, 'due_date') || '9999-99-99'),
      );
    }
    if (sort === 'updated') {
      return [...filtered].sort((a, b) => text(b, 'updated_at').localeCompare(text(a, 'updated_at')));
    }
    return filtered;
  }, [
    assigned,
    c.data.task_labels,
    c.project?.prefix,
    c.tasks,
    cycle,
    kind,
    label,
    priority,
    q,
    showArchived,
    sort,
    status,
  ]);

  const [pageRows, setPageRows] = useState<Row[] | null>(null);
  const [pageTotal, setPageTotal] = useState<number | null>(null);
  const [pageHasMore, setPageHasMore] = useState(false);
  const [pageLoading, setPageLoading] = useState(false);
  const [pageError, setPageError] = useState('');
  const pageParams = useMemo(
    () => ({
      projectId,
      q,
      status,
      priority,
      kind,
      cycleId: cycle,
      labelId: label,
      assigneeId: assigned,
      includeArchived: showArchived,
      sort,
    }),
    [assigned, cycle, kind, label, priority, projectId, q, showArchived, sort, status],
  );

  useEffect(() => {
    if (!projectId) return;
    let active = true;
    setPageLoading(true);
    setPageError('');
    setPageRows(null);
    setPageTotal(null);
    setPageHasMore(false);
    void api<{ items: Row[]; total: number; has_more: boolean }>('tasks_page_cmd', {
      ...pageParams,
      limit: 50,
      offset: 0,
    })
      .then((page) => {
        if (!active) return;
        setPageRows(page.items);
        setPageTotal(page.total);
        setPageHasMore(page.has_more);
      })
      .catch((e) => {
        if (!active) return;
        setPageRows(null);
        setPageTotal(null);
        setPageError(typeof e === 'object' && e !== null && 'message' in e ? String(e.message) : String(e));
      })
      .finally(() => {
        if (active) setPageLoading(false);
      });
    return () => {
      active = false;
    };
  }, [c.data.tasks, pageParams, projectId]);

  async function loadMoreTasks() {
    if (pageLoading || !pageHasMore) return;
    setPageLoading(true);
    setPageError('');
    try {
      const page = await api<{ items: Row[]; total: number; has_more: boolean }>('tasks_page_cmd', {
        ...pageParams,
        limit: 50,
        offset: pageRows?.length ?? 0,
      });
      setPageRows((current) => {
        const merged = [...(current ?? [])];
        const seen = new Set(merged.map((t) => t.id));
        for (const row of page.items) {
          if (!seen.has(row.id)) merged.push(row);
        }
        return merged;
      });
      setPageTotal(page.total);
      setPageHasMore(page.has_more);
    } catch (e) {
      setPageError(typeof e === 'object' && e !== null && 'message' in e ? String(e.message) : String(e));
    } finally {
      setPageLoading(false);
    }
  }

  const rows = pageRows ?? localRows;
  const totalCount = pageTotal ?? localRows.length;

  function move(id: string, s: string, before: string | null = null) {
    if (id && id !== before) {
      void c.run(() => api('move_task', { id, status: s, before }));
    }
    setDrag('');
    setDragLane('');
    setDragBefore('');
  }

  const columns = c.data.project_columns
    .filter((column) => column.project_id === c.project?.id && !column.archived_at)
    .sort((a, b) => Number(a.position ?? 0) - Number(b.position ?? 0));

  function moveToColumn(id: string, columnId: string, before: string | null = null) {
    if (id && id !== before) void c.run(() => api('move_task_to_column', { id, columnId, before }));
    setDrag('');
    setDragLane('');
    setDragBefore('');
  }

  function reorderColumns(source: string, target: string) {
    if (!source || source === target || !c.project) return;
    const ids = columns.map((column) => column.id);
    const from = ids.indexOf(source);
    const to = ids.indexOf(target);
    if (from < 0 || to < 0) return;
    ids.splice(to, 0, ids.splice(from, 1)[0]);
    void c.run(() => api('reorder_columns', { projectId: c.project!.id, orderedIds: ids }));
    setColumnDrag('');
  }

  const labelsFor = (t: Row) =>
    c.data.labels.filter((l) =>
      c.data.task_labels.some((x) => x.task_id === t.id && x.label_id === l.id),
    );

  const [viewing, setViewing] = useState<string | null>(null);
  const [menu, setMenu] = useState<string | null>(null);
  const viewed = rows.find((t) => t.id === viewing) ?? c.tasks.find((t) => t.id === viewing);
  const closeViewer = useCallback(() => setViewing(null), []);

  useEffect(() => {
    const close = (event: PointerEvent) => {
      if (!(event.target instanceof Element) || !event.target.closest('[data-card-menu]')) setMenu(null);
    };
    window.addEventListener('pointerdown', close);
    return () => window.removeEventListener('pointerdown', close);
  }, []);
  const checklistByTask = useMemo(() => {
    const grouped = new Map<string, Row[]>();
    for (const item of c.data.task_checklist_items) {
      if (item.project_id !== projectId || typeof item.task_id !== 'string') continue;
      const rows = grouped.get(item.task_id) ?? [];
      rows.push(item);
      grouped.set(item.task_id, rows);
    }
    return grouped;
  }, [c.data.task_checklist_items, projectId]);
  const taskChecklist = (task: Row) => checklistForTask(task, checklistByTask.get(task.id) ?? []);

  const renderTaskRow = (t: Row) => {
    const assignee = t.assignee_id ? memberById.get(text(t, 'assignee_id')) : undefined;
                  return (
      <article key={t.id} className="record-row task-row">
        <button type="button" className="task-title" onClick={() => c.edit({ table: 'tasks', row: t })}>
          <TaskTitle row={t} />
        </button>
        <TaskChecklistProgress entries={taskChecklist(t)} t={c.t} compact />
        <div className="tags">
          {labelsFor(t).map((l) => (
            <span className="pill" key={l.id}>
              <span className="color-dot" style={{ background: text(l, 'color') }} />
              {l.name}
            </span>
          ))}
        </div>
        <KindBadge value={text(t, 'kind') || 'feature'} />
        <PriorityBadge value={text(t, 'priority') || 'none'} />
        {assignee && <AvatarChip name={assignee} />}
        <select
          aria-label={c.t('Estado', 'Status')}
          value={text(t, 'status')}
          disabled={c.busy}
          onChange={(e) => move(t.id, e.target.value)}
        >
          {statuses.map((x) => (
            <option key={x} value={x}>
              {c.word(x)}
            </option>
          ))}
        </select>
        {t.due_date && (
          <small className={`tabular ${overdue(t) ? 'danger' : 'muted'}`}>{t.due_date}</small>
        )}
        <EntityActions table="tasks" row={t} archive />
      </article>
    );
  };

  return (
    <section className={`dashboard ${board ? 'board-page' : ''}`}>
      <Title
        title={board ? c.t('Tablero Kanban', 'Kanban board') : c.t('Tareas e incidencias', 'Tasks and issues')}
        description={
          c.project
            ? `${text(c.project, 'name')} · ${rows.length} / ${totalCount} ${c.t('elementos visibles', 'visible items')}`
            : undefined
        }
        extra={
          c.project ? (
            <div className="actions">
            {board && <button type="button" className={`commits-trigger ${commitsOpen ? 'selected' : ''}`} aria-expanded={commitsOpen} disabled={c.busy} onClick={() => changeCommitsOpen(!commitsOpen)}><GitCommit size={14} />{c.t('Commits', 'Commits')}<span className="kanban-count">{commitCount}</span></button>}
            <div className="segmented" role="group" aria-label={c.t('Vista de tareas', 'Task view')}>
              <button
                type="button"
                className={!board ? 'active' : ''}
                onClick={() => navigate('/tasks')}
              >
                <ListChecks size={14} />
                {c.t('Lista', 'List')}
              </button>
              <button
                type="button"
                className={board ? 'active' : ''}
                onClick={() => navigate('/boards')}
              >
                <Kanban size={14} />
                {c.t('Tablero', 'Board')}
              </button>
            </div>
            </div>
          ) : undefined
        }
        action={
          c.project
            ? { label: c.t('Nueva tarea', 'New task'), onClick: () => c.edit({ table: 'tasks' }) }
            : undefined
        }
      />

      <ProjectRequired>
        <div className="filter-panel task-filters">
          <div className="toolbar">
            <input
              placeholder={c.t('Buscar por clave, título o descripción…', 'Search by key, title or description…')}
              value={q}
              onChange={(e) => setQ(e.target.value)}
            />
            <select aria-label={c.t('Estado', 'Status')} value={status} onChange={(e) => setStatus(e.target.value)}>
              <option value="">{c.t('Estado: todos', 'Status: all')}</option>
              {statuses.map((s) => (
                <option key={s} value={s}>
                  {c.word(s)}
                </option>
              ))}
            </select>
            <select
              aria-label={c.t('Prioridad', 'Priority')}
              value={priority}
              onChange={(e) => setPriority(e.target.value)}
            >
              <option value="">{c.t('Prioridad: todas', 'Priority: all')}</option>
              {priorities.map((s) => (
                <option key={s} value={s}>
                  {c.word(s)}
                </option>
              ))}
            </select>
            <select aria-label={c.t('Tipo', 'Type')} value={kind} onChange={(e) => setKind(e.target.value)}>
              <option value="">{c.t('Tipo: todos', 'Type: all')}</option>
              {kinds.map((s) => (
                <option key={s} value={s}>
                  {c.word(s)}
                </option>
              ))}
            </select>
          </div>

          <div className="toolbar">
            <select aria-label={c.t('Ciclo', 'Cycle')} value={cycle} onChange={(e) => setCycle(e.target.value)}>
              <option value="">{c.t('Ciclo: todos', 'Cycle: all')}</option>
              {c.data.cycles
                .filter((r) => r.project_id === c.project?.id)
                .map((r) => (
                  <option key={r.id} value={r.id}>
                    {r.name}
                  </option>
                ))}
            </select>
            <select aria-label={c.t('Etiqueta', 'Label')} value={label} onChange={(e) => setLabel(e.target.value)}>
              <option value="">{c.t('Etiqueta: todas', 'Label: all')}</option>
              {c.data.labels
                .filter((r) => r.project_id === c.project?.id)
                .map((r) => (
                  <option key={r.id} value={r.id}>
                    {r.name}
                  </option>
                ))}
            </select>
            <select
              aria-label={c.t('Responsable', 'Assignee')}
              value={assigned}
              onChange={(e) => setAssigned(e.target.value)}
            >
              <option value="">{c.t('Responsable: todos', 'Assignee: all')}</option>
              {c.data.members
                .filter((r) => r.workspace_id === c.workspace?.id)
                .map((r) => (
                  <option key={r.id} value={r.id}>
                    {r.name}
                  </option>
                ))}
            </select>
            {!board && (
              <select aria-label={c.t('Ordenar', 'Sort')} value={sort} onChange={(e) => setSort(e.target.value)}>
                <option value="order">{c.t('Orden del tablero', 'Board order')}</option>
                <option value="priority">{c.t('Por prioridad', 'By priority')}</option>
                <option value="due">{c.t('Por vencimiento', 'By due date')}</option>
                <option value="updated">{c.t('Más recientes', 'Recently updated')}</option>
              </select>
            )}
            {!board && (
              <label className="inline-check">
                <input type="checkbox" checked={grouped} onChange={(e) => setGrouped(e.target.checked)} />
                {c.t('Agrupar por estado', 'Group by status')}
              </label>
            )}
            <label className="inline-check">
              <input type="checkbox" checked={showArchived} onChange={(e) => setShowArchived(e.target.checked)} />
              {c.t('Incluir archivadas', 'Include archived')}
            </label>
            {hasFilters && (
              <button type="button" className="ghost-btn" onClick={clearFilters}>
                <X size={14} />
                {c.t('Limpiar filtros', 'Clear filters')}
              </button>
            )}
          </div>
        </div>

        {board ? (
          <div className="board-workspace">
          <div className="kanban" ref={boardRef} onDragOver={(event) => {
            const rect = event.currentTarget.getBoundingClientRect();
            const edge = 54;
            if (event.clientX < rect.left + edge) event.currentTarget.scrollLeft -= Math.max(4, (rect.left + edge - event.clientX) / 3);
            else if (event.clientX > rect.right - edge) event.currentTarget.scrollLeft += Math.max(4, (event.clientX - rect.right + edge) / 3);
          }}>
            {columns.map((column) => {
                const laneRows = rows.filter((t) => t.column_id === column.id);
                const collapsed = collapsedColumns.includes(column.id);
                return (
                  <section
                    key={column.id}
                    onDragStart={(e) => {
                      if (!(e.target as HTMLElement).closest('.column-drag-handle')) return;
                      setColumnDrag(column.id);
                      e.dataTransfer.effectAllowed = 'move';
                      e.dataTransfer.setData('application/x-devflow-column', column.id);
                      e.dataTransfer.setData('text/plain', `column:${column.id}`);
                    }}
                    onDragOver={(e) => {
                      if (columnDrag && columnDrag !== column.id) e.preventDefault();
                      else if (drag) { e.preventDefault(); setDragLane(column.id); }
                      const rect = e.currentTarget.getBoundingClientRect();
                      const edge = 44;
                      if (e.clientY < rect.top + edge) e.currentTarget.scrollTop -= 8;
                      else if (e.clientY > rect.bottom - edge) e.currentTarget.scrollTop += 8;
                    }}
                    onDrop={(e) => {
                      e.preventDefault();
                      const transfer = e.dataTransfer.getData('text/plain');
                      if (transfer.startsWith('column:')) reorderColumns(transfer.slice(7), column.id);
                      else if (transfer.startsWith('task:')) moveToColumn(transfer.slice(5), column.id);
                    }}
                    onDragEnd={() => setColumnDrag('')}
                    className={`kanban-lane ${collapsed ? 'collapsed' : ''} ${dragLane === column.id ? 'drag-over' : ''}`}
                    onDragLeave={(e) => {
                      if (!e.currentTarget.contains(e.relatedTarget as Node)) {
                        setDragLane('');
                        setDragBefore('');
                      }
                    }}
                  >
                    <div className="kanban-lane-header">
                      <button type="button" className="column-drag-handle icon-button" draggable={!c.busy} title={c.t('Arrastrar para reordenar columna', 'Drag to reorder column')} aria-label={`${c.t('Reordenar columna', 'Reorder column')} ${column.name}`}><GripVertical size={14} /></button>
                      <div className="kanban-lane-title">
                        <span className="pill-dot" style={{ background: text(column, 'color') || STATUS_DOT_COLOR[text(column, 'category') || ''] || '#64748b' }} />
                        <span className="lane-name" title={text(column, 'name')}>{column.name}</span>
                        <span className="kanban-count">{laneRows.length}</span>
                      </div>
                      <button type="button" className="icon-button" aria-label={`${c.t('Añadir tarea en', 'Add task in')} ${column.name}`} disabled={c.busy} onClick={() => c.edit({ table: 'tasks', defaults: { column_id: column.id } })}><Plus size={15} /></button>
                      <button type="button" data-column-menu className="icon-button" aria-expanded={columnMenu === column.id} aria-label={`${c.t('Opciones de columna', 'Column options')}: ${column.name}`} onClick={() => setColumnMenu((current) => current === column.id ? '' : column.id)}><MoreHorizontal size={17} /></button>
                    </div>
                    {columnMenu === column.id && <div className="column-menu" data-column-menu onClick={() => setColumnMenu('')}>
                      {columns.indexOf(column) > 0 && <button type="button" disabled={c.busy} onClick={() => reorderColumns(column.id, columns[columns.indexOf(column) - 1].id)}><ArrowLeft size={14} />{c.t('Mover a la izquierda', 'Move left')}</button>}
                      {columns.indexOf(column) < columns.length - 1 && <button type="button" disabled={c.busy} onClick={() => reorderColumns(column.id, columns[columns.indexOf(column) + 1].id)}><ArrowRight size={14} />{c.t('Mover a la derecha', 'Move right')}</button>}
                      <button type="button" onClick={() => setCollapsedColumns((prev) => collapsed ? prev.filter((id) => id !== column.id) : [...prev, column.id])}>{collapsed ? <ChevronRight size={14} /> : <ChevronDown size={14} />}{collapsed ? c.t('Expandir', 'Expand') : c.t('Contraer', 'Collapse')}</button>
                      <button type="button" disabled={c.busy} onClick={() => c.edit({ table: 'project_columns', row: column })}><Pencil size={14} />{c.t('Editar columna', 'Edit column')}</button>
                      <button type="button" disabled={c.busy} onClick={() => void c.run(() => api('duplicate_column', { id: column.id }))}><Layers size={14} />{c.t('Duplicar columna', 'Duplicate column')}</button>
                      <button type="button" disabled={c.busy} onClick={() => void c.run(() => api('save_entity', { table: 'project_columns', id: column.id, scope: null, values: { archived_at: dateNow() } }))}><Archive size={14} />{c.t('Archivar columna', 'Archive column')}</button>
                      <button type="button" className="danger" disabled={c.busy} onClick={() => {
                        const targets = columns.filter((item) => item.id !== column.id);
                        if (!targets.length) { window.alert(c.t('Crea otra columna antes de eliminar esta.', 'Create another column before deleting this one.')); return; }
                        const target = window.prompt(`${c.t('Escribe el nombre de la columna de destino para trasladar sus tareas:', 'Enter the target column name to transfer its tasks:')} ${targets.map((item) => item.name).join(', ')}`, text(targets[0], 'name'));
                        const selected = targets.find((item) => item.name === target);
                        if (selected && window.confirm(c.t('Eliminar columna y trasladar sus tareas a la columna elegida?', 'Delete this column and transfer its tasks to the selected column?'))) void c.run(() => api('delete_column_with_transfer', { id: column.id, targetColumnId: selected.id }));
                      }}><Trash2 size={14} />{c.t('Eliminar columna', 'Delete column')}</button>
                    </div>}

                    {!collapsed && laneRows.map((t) => {
                      const assignee = t.assignee_id ? memberById.get(text(t, 'assignee_id')) : undefined;
                      return (
                        <article
                          key={t.id}
                    draggable={!c.busy}
                          onDragStart={(e) => {
                            if ((e.target as HTMLElement).closest('button,input,select,textarea,a,[contenteditable=true]')) {
                              e.preventDefault();
                              return;
                            }
                            setDrag(t.id);
                            e.dataTransfer.setData('text/plain', `task:${t.id}`);
                            e.dataTransfer.effectAllowed = 'move';
                          }}
                          onDragEnd={() => {
                            setDrag('');
                            setDragLane('');
                            setDragBefore('');
                          }}
                          onDragOver={(e) => {
                            if (e.dataTransfer.types.includes('application/x-devflow-commit')) {
                              e.preventDefault();
                              e.stopPropagation();
                              setCommitTarget(t.id);
                              return;
                            }
                            if (drag && drag !== t.id) {
                              e.preventDefault();
                              setDragLane(column.id);
                              setDragBefore(t.id);
                            }
                          }}
                          onDrop={(e) => {
                            e.preventDefault();
                            e.stopPropagation();
                            const transfer = e.dataTransfer.getData('text/plain');
                            if (transfer.startsWith('column:')) {
                              reorderColumns(transfer.slice(7), column.id);
                              return;
                            }
                            const commitId = e.dataTransfer.getData('application/x-devflow-commit') || (transfer.startsWith('commit:') ? transfer.slice(7) : '');
                            if (commitId) {
                              setCommitTarget('');
                              const linked = c.data.task_commit_links.some((link) => link.task_id === t.id && link.commit_id === commitId);
                              if (!linked) void c.run(() => api('link_task_commit', { taskId: t.id, commitId }), c.t('Commit vinculado', 'Commit linked'));
                            } else {
                              moveToColumn(drag, column.id, t.id);
                            }
                          }}
                          onDragLeave={() => setCommitTarget((current) => current === t.id ? '' : current)}
                          className={`kanban-card ${drag === t.id ? 'dragging' : ''} ${commitTarget === t.id ? 'commit-drop-target' : ''} ${
                            dragBefore === t.id && drag !== t.id ? 'drop-before' : ''
                          }`}
                        >
                          <div className="kanban-card-meta">
                            <span className="prefix-pill">
                              {c.project?.prefix}-{String(t.number).padStart(3, '0')}
                            </span>
                            {t.estimate != null && (
                              <span className="pill tabular">{t.estimate} pt</span>
                            )}
                            {c.data.task_commit_links.filter((link) => link.task_id === t.id).length > 0 && (
                              <span className="pill commit-count" title={c.t('Commits vinculados', 'Linked commits')}>
                                <GitCommit size={12} /> {c.data.task_commit_links.filter((link) => link.task_id === t.id).length}
                              </span>
                            )}
                          </div>

                          <div className="kanban-card-head">
                            <button
                              type="button"
                              className="task-title"
                              title={c.t('Ver tarea', 'View task')}
                              onClick={() => setViewing(t.id)}
                            >
                              <strong>{t.title}</strong>
                            </button>
                            <div
                              className="card-menu"
                              data-card-menu=""
                              onKeyDown={(e) => {
                                if (e.key === 'Escape') {
                                  e.stopPropagation();
                                  setMenu(null);
                                  e.currentTarget.querySelector<HTMLButtonElement>('.card-menu-trigger')?.focus();
                                }
                              }}
                            >
                              <button
                                type="button"
                                className="icon-button card-menu-trigger"
                                aria-label={`${c.t('Opciones de', 'Options for')} ${t.title}`}
                                aria-haspopup="menu"
                                aria-expanded={menu === t.id}
                                aria-controls={menu === t.id ? `card-menu-${t.id}` : undefined}
                                onClick={(e) => { e.currentTarget.focus(); setMenu(menu === t.id ? null : t.id); }}
                              >
                                <MoreHorizontal size={16} />
                              </button>
                              {menu === t.id && (
                                <div className="card-menu-list" role="menu" id={`card-menu-${t.id}`}>
                                  <button
                                    type="button"
                                    role="menuitem"
                                    className="card-menu-item"
                                    onClick={(event) => {
                                      event.currentTarget.closest('.card-menu')?.querySelector<HTMLButtonElement>('.card-menu-trigger')?.focus();
                                      setMenu(null);
                                      setViewing(t.id);
                                    }}
                                  >
                                    <Eye size={15} /><span>{c.t('Ver', 'View')}</span>
                                  </button>
                                  <button
                                    type="button"
                                    role="menuitem"
                                    className="card-menu-item"
                                    onClick={(event) => {
                                      event.currentTarget.closest('.card-menu')?.querySelector<HTMLButtonElement>('.card-menu-trigger')?.focus();
                                      setMenu(null);
                                      c.edit({ table: 'tasks', row: t });
                                    }}
                                  >
                                    <Pencil size={15} /><span>{c.t('Editar', 'Edit')}</span>
                                  </button>
                                </div>
                              )}
                            </div>
                          </div>
                          <TaskChecklistProgress entries={taskChecklist(t)} t={c.t} compact />
                          <select
                            aria-label={`${c.t('Mover tarjeta de columna', 'Move card to column')}: ${t.title}`}
                            value={text(t, 'column_id')}
                            onChange={(event) => moveToColumn(t.id, event.target.value)}
                          >
                            {columns.map((target) => <option key={target.id} value={target.id}>{target.name}</option>)}
                          </select>

                          <div className="tags">
                            <PriorityBadge value={text(t, 'priority') || 'none'} />
                            <KindBadge value={text(t, 'kind') || 'feature'} />
                            {labelsFor(t).map((l) => (
                              <span className="pill" key={l.id}>
                                <span className="color-dot" style={{ background: text(l, 'color') }} />
                                {l.name}
                              </span>
                            ))}
                          </div>

                          {(assignee || t.due_date) && (
                            <div className="kanban-card-meta">
                              {assignee ? <AvatarChip name={assignee} /> : <span />}
                              {t.due_date && (
                                <small className={`tabular ${overdue(t) ? 'danger' : 'muted'}`}>
                                  {t.due_date}
                                </small>
                              )}
                            </div>
                          )}

                        </article>
                      );
                    })}

                    {!collapsed && !laneRows.length && (
                      <button type="button" className="kanban-empty-drop" disabled={c.busy} onClick={() => c.edit({ table: 'tasks', defaults: { column_id: column.id } })}>
                        <Plus size={14} />{c.t('Añadir tarea', 'Add task')}
                      </button>
                    )}
                  </section>
                );
              })}
            <button type="button" className="ghost-btn add-column" aria-label={c.t('Añadir columna', 'Add column')} title={c.t('Añadir columna', 'Add column')} onClick={() => c.project && c.edit({ table: 'project_columns', defaults: { project_id: c.project.id } })}><Plus size={16} /></button>
          </div>
          <ProjectCommitsPanel key={c.project?.id} open={commitsOpen} onOpenChange={changeCommitsOpen} />
          </div>
        ) : grouped && !status ? (
          <div>
            {statuses.map((s) => {
              const groupRows = rows.filter((t) => t.status === s);
              if (!groupRows.length) return null;
              return (
                <div className="task-group" key={s}>
                  <div className="task-group-header">
                    <div className="kanban-lane-title">
                      <StatusBadge value={s} />
                      <span className="kanban-count">{groupRows.length}</span>
                    </div>
                    <button
                      type="button"
                      className="ghost-btn"
                      onClick={() => c.edit({ table: 'tasks', defaults: { status: s } })}
                    >
                      <Plus size={14} />
                      {c.t('Añadir', 'Add')}
                    </button>
                  </div>
                  <div className="record-list">{groupRows.map(renderTaskRow)}</div>
                </div>
              );
            })}
          </div>
        ) : (
          <div className="record-list">{rows.map(renderTaskRow)}</div>
        )}

        {!rows.length && !board && (
          <Empty
            message={
              hasFilters
                ? c.t('Ninguna tarea coincide con los filtros actuales.', 'No tasks match your current filters.')
                : c.t('No hay tareas en este proyecto todavía.', 'No tasks in this project yet.')
            }
            action={
              hasFilters
                ? { label: c.t('Limpiar filtros', 'Clear filters'), onClick: clearFilters }
                : { label: c.t('Crear primera tarea', 'Create first task'), onClick: () => c.edit({ table: 'tasks' }) }
            }
          />
        )}
        {pageError && <p role="alert" className="error-banner" aria-live="assertive" aria-atomic="true">{pageError}</p>}
        {pageHasMore && (
          <div className="toolbar">
            <button type="button" disabled={pageLoading} onClick={() => void loadMoreTasks()}>
              {pageLoading ? c.t('Cargando…', 'Loading…') : c.t('Cargar más tareas', 'Load more tasks')}
            </button>
            <span className="muted">{rows.length} / {totalCount}</span>
          </div>
        )}
      </ProjectRequired>
      {viewed && (
        <TaskViewer task={viewed} close={closeViewer} edit={() => { closeViewer(); c.edit({ table: 'tasks', row: viewed }); }} />
      )}
    </section>
  );
}

