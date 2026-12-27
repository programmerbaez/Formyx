import { useEffect, useRef } from 'react';
import { createPortal } from 'react-dom';
import { X, Pencil } from 'lucide-react';
import { useProduct } from './context';
import { checklistForTask, checklistProgress, type ChecklistEntry } from './checklistModel';
import { SafeMarkdown } from './MarkdownEditor';
import { text, type Row } from './model';
import { KindBadge, PriorityBadge } from './ui';

/** Vista de solo lectura de una tarea. */
export function TaskViewer({ task, close, edit }: { task: Row; close: () => void; edit: () => void }) {
  const c = useProduct();
  const box = useRef<HTMLDivElement>(null);
  const entries = checklistForTask(task, c.data.task_checklist_items);
  const column = c.data.project_columns.find((x) => x.id === task.column_id);
  const assignee = c.data.members.find((x) => x.id === task.assignee_id);

  useEffect(() => {
    const before = document.activeElement as HTMLElement | null;
    box.current?.focus();
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') close();
    };
    window.addEventListener('keydown', onKey);
    return () => {
      window.removeEventListener('keydown', onKey);
      before?.focus();
    };
  }, [close]);

  const group = (type: ChecklistEntry['item_type'], title: string) => {
    const rows = entries.filter((e) => e.item_type === type);
    if (!rows.length) return null;
    const p = checklistProgress(rows);
    return (
      <section>
        <h3>{title} <small className="muted">{p.done}/{p.total} · {p.percent}%</small></h3>
        <ul className="task-view-list">
          {rows.map((e, i) => (
            <li key={e.id ?? i}>
              <input type="checkbox" checked={e.completed} disabled aria-label={e.title} />
              <span>{e.title}</span>
            </li>
          ))}
        </ul>
      </section>
    );
  };

  return createPortal(
    <div className="modal-backdrop" onClick={(e) => e.target === e.currentTarget && close()}>
      <div ref={box} tabIndex={-1} className="modal wide-modal task-view" role="dialog" aria-modal="true" aria-labelledby="task-view-title">
        <div className="section-heading">
          <h2 id="task-view-title">{c.t('Ver', 'View')} · {c.word('tasks')}</h2>
          <button type="button" className="icon-button" onClick={close} aria-label={c.t('Cerrar', 'Close')}><X size={18} /></button>
        </div>
        <div className="task-view-heading">
          <small className="muted">{c.project?.prefix}-{String(task.number).padStart(3, '0')}</small>
          <h3>{task.title}</h3>
        </div>
        <div className="tags">
          <span className="pill">{column ? text(column, 'name') : c.word(text(task, 'status'))}</span>
          <PriorityBadge value={text(task, 'priority') || 'none'} />
          <KindBadge value={text(task, 'kind') || 'feature'} />
          {task.estimate != null && <span className="pill">{task.estimate} pt</span>}
          {assignee && <span className="pill">{text(assignee, 'name')}</span>}
          {task.due_date && <span className="pill">{c.t('Vence', 'Due')} {task.due_date}</span>}
        </div>
        {text(task, 'description') && <SafeMarkdown>{text(task, 'description')}</SafeMarkdown>}
        {group('item', c.t('Ítems de avance', 'Progress items'))}
        {group('criterion', c.t('Criterios de aceptación', 'Acceptance criteria'))}
        {!text(task, 'description') && !entries.length && <p className="muted">{c.t('Sin descripción ni ítems.', 'No description or items.')}</p>}
        <div className="actions">
          <button type="button" onClick={close}>{c.t('Cerrar', 'Close')}</button>
          <button type="button" className="primary" onClick={edit}><Pencil size={14} /> {c.t('Editar', 'Edit')}</button>
        </div>
      </div>
    </div>,
    document.body,
  );
}
