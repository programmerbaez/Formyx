import { useEffect, useRef } from 'react';
import { createPortal } from 'react-dom';
import {
  CalendarDays,
  CalendarRange,
  Clock,
  FileText,
  GitCommit,
  Hash,
  ListChecks,
  Pencil,
  Tag,
  Target,
  UserRound,
  X,
} from 'lucide-react';
import { useProduct } from './context';
import { checklistForTask, checklistProgress, type ChecklistEntry } from './checklistModel';
import { SafeMarkdown } from './MarkdownEditor';
import { text, type Row } from './model';
import { AvatarChip, KindBadge, PriorityBadge } from './ui';

/** Vista de solo lectura de una tarea. */
export function TaskViewer({ task, close, edit }: { task: Row; close: () => void; edit: () => void }) {
  const c = useProduct();
  const box = useRef<HTMLDivElement>(null);
  const entries = checklistForTask(task, c.data.task_checklist_items);
  const column = c.data.project_columns.find((x) => x.id === task.column_id);
  const assignee = c.data.members.find((x) => x.id === task.assignee_id);
  const cycle = c.data.cycles.find((x) => x.id === task.cycle_id);
  const milestone = c.data.milestones.find((x) => x.id === task.milestone_id);
  const labels = c.data.task_labels
    .filter((link) => link.task_id === task.id)
    .map((link) => c.data.labels.find((label) => label.id === text(link, 'label_id')))
    .filter((label): label is Row => Boolean(label));
  const commits = c.data.task_commit_links.filter((link) => link.task_id === task.id).length;
  const description = text(task, 'description');
  const columnCategory = column ? text(column, 'category') : text(task, 'status');
  const progress = checklistProgress(entries);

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
      <div className="task-view-group">
        <div className="task-view-group-head">
          <h5>{title}</h5>
          <span className="pill">{p.done}/{p.total}</span>
        </div>
        <ul className="task-view-list">
          {rows.map((e, i) => (
            <li key={e.id ?? i} className={e.completed ? 'done' : ''}>
              <input type="checkbox" checked={e.completed} readOnly disabled aria-label={e.title} />
              <span>{e.title}</span>
            </li>
          ))}
        </ul>
      </div>
    );
  };

  return createPortal(
    <div className="modal-backdrop" onClick={(e) => e.target === e.currentTarget && close()}>
      <div ref={box} tabIndex={-1} className="modal wide-modal task-view" role="dialog" aria-modal="true" aria-labelledby="task-view-title">
        <div className="section-heading">
          <h2 id="task-view-title">{c.t('Ver', 'View')} · {c.word('tasks')}</h2>
          <button type="button" className="icon-button" onClick={close} aria-label={c.t('Cerrar', 'Close')}><X size={18} /></button>
        </div>

        <div className="task-view-scroll">
          <header className="task-view-hero">
            <div className="task-view-eyebrow">
              <span className="task-view-code">
                <Hash size={11} aria-hidden="true" />
                {c.project?.prefix}-{String(task.number).padStart(3, '0')}
              </span>
              <span className={`pill status-${columnCategory}`}>
                {column ? text(column, 'name') : c.word(text(task, 'status'))}
              </span>
            </div>
            <h3 className="task-view-title">{text(task, 'title')}</h3>
            <div className="tags">
              <PriorityBadge value={text(task, 'priority') || 'none'} />
              <KindBadge value={text(task, 'kind') || 'feature'} />
              {task.estimate != null && <span className="pill">{task.estimate} pts</span>}
            </div>
          </header>

          <div className="task-view-facts">
            <div className="task-view-fact">
              <span className="task-view-fact-label"><UserRound size={13} aria-hidden="true" /> {c.t('Responsable', 'Assignee')}</span>
              <div className="task-view-fact-value">
                {assignee ? <AvatarChip name={text(assignee, 'name')} /> : <span className="muted">{c.t('Sin asignar', 'Unassigned')}</span>}
              </div>
            </div>
            <div className="task-view-fact">
              <span className="task-view-fact-label"><Clock size={13} aria-hidden="true" /> {c.t('Estimación', 'Estimate')}</span>
              <div className="task-view-fact-value">
                {task.estimate != null ? `${task.estimate} pts` : <span className="muted">{c.t('Sin estimar', 'Not estimated')}</span>}
              </div>
            </div>
            <div className="task-view-fact">
              <span className="task-view-fact-label"><CalendarDays size={13} aria-hidden="true" /> {c.t('Vencimiento', 'Due date')}</span>
              <div className="task-view-fact-value">
                {task.due_date ? String(task.due_date) : <span className="muted">{c.t('Sin fecha', 'No date')}</span>}
              </div>
            </div>
            <div className="task-view-fact">
              <span className="task-view-fact-label"><CalendarRange size={13} aria-hidden="true" /> {c.t('Ciclo', 'Cycle')}</span>
              <div className="task-view-fact-value">
                {cycle ? text(cycle, 'name') : <span className="muted">{c.t('Sin ciclo', 'No cycle')}</span>}
              </div>
            </div>
            {milestone && (
              <div className="task-view-fact">
                <span className="task-view-fact-label"><Target size={13} aria-hidden="true" /> {c.t('Hito', 'Milestone')}</span>
                <div className="task-view-fact-value">{text(milestone, 'name')}</div>
              </div>
            )}
            {commits > 0 && (
              <div className="task-view-fact">
                <span className="task-view-fact-label"><GitCommit size={13} aria-hidden="true" /> {c.t('Commits vinculados', 'Linked commits')}</span>
                <div className="task-view-fact-value">{commits}</div>
              </div>
            )}
            {labels.length > 0 && (
              <div className="task-view-fact task-view-fact-wide">
                <span className="task-view-fact-label"><Tag size={13} aria-hidden="true" /> {c.t('Etiquetas', 'Labels')}</span>
                <div className="tags">
                  {labels.map((label) => (
                    <span className="pill" key={label.id}>
                      <span className="color-dot" style={{ background: text(label, 'color'), marginRight: 0 }} />
                      {text(label, 'name')}
                    </span>
                  ))}
                </div>
              </div>
            )}
          </div>

          {description && (
            <section className="task-view-section">
              <h4 className="task-view-section-title"><FileText size={14} aria-hidden="true" /> {c.t('Descripción', 'Description')}</h4>
              <div className="task-view-description"><SafeMarkdown>{description}</SafeMarkdown></div>
            </section>
          )}

          {entries.length > 0 && (
            <section className="task-view-section">
              <h4 className="task-view-section-title">
                <ListChecks size={14} aria-hidden="true" /> {c.t('Avance de la tarea', 'Task progress')}
                <span className="pill task-view-progress-pill">{progress.done}/{progress.total} · {progress.percent}%</span>
              </h4>
              <div className="progress-track" aria-hidden="true">
                <div style={{ width: `${progress.percent ?? 0}%` }} />
              </div>
              {group('item', c.t('Ítems de avance', 'Progress items'))}
              {group('criterion', c.t('Criterios de aceptación', 'Acceptance criteria'))}
            </section>
          )}

          {!description && !entries.length && (
            <div className="task-view-empty">
              <FileText size={22} aria-hidden="true" />
              <p>{c.t('Esta tarea aún no tiene descripción ni ítems.', 'This task has no description or items yet.')}</p>
            </div>
          )}
        </div>

        <div className="actions task-view-actions">
          <button type="button" onClick={close}>{c.t('Cerrar', 'Close')}</button>
          <button type="button" className="primary" onClick={edit}><Pencil size={14} /> {c.t('Editar', 'Edit')}</button>
        </div>
      </div>
    </div>,
    document.body,
  );
}
