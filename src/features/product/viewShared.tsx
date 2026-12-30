import type { ReactNode } from 'react';
import { useNavigate } from 'react-router-dom';
import { Archive, Pencil, Plus, RotateCcw, Trash2, Workflow } from 'lucide-react';
import { useProduct } from './context';
import { api, dateNow, progress, projectProgress, type Row, type Table, type TaskStats } from './model';

export function Empty({
  message,
  action,
}: {
  message: string;
  action?: { label: string; onClick: () => void };
}) {
  return (
    <div className="empty">
      <div className="empty-icon" aria-hidden="true">
        <Workflow size={22} />
      </div>
      <p className="muted" style={{ margin: 0, maxWidth: 420 }}>
        {message}
      </p>
      {action && (
        <button type="button" className="primary" onClick={action.onClick}>
          <Plus size={15} />
          {action.label}
        </button>
      )}
    </div>
  );
}

export function Title({
  title,
  description,
  action,
  extra,
}: {
  title: string;
  description?: string;
  action?: { label: string; onClick: () => void };
  extra?: ReactNode;
}) {
  return (
    <div className="page-title">
      <div>
        <h1>{title}</h1>
        {description && <p className="muted">{description}</p>}
      </div>
      {(extra || action) && (
        <div className="page-title-actions">
          {extra}
          {action && (
            <button type="button" className="primary" onClick={action.onClick}>
              <Plus size={16} />
              {action.label}
            </button>
          )}
        </div>
      )}
    </div>
  );
}

export function Progress({ rows, columns, stats }: { rows: Row[]; columns?: Row[]; stats?: TaskStats }) {
  const c = useProduct();
  const semantic = columns ? projectProgress(rows, columns) : undefined;
  const p = stats ? { done: stats.done, total: stats.non_cancelled, percent: stats.percent } : semantic ? { ...semantic, total: semantic.nonCancelled } : progress(rows);
  if (!p.total) return <div className="progress-group"><small className="muted">{c.t('Sin tareas para calcular', 'No tasks to measure')}</small></div>;
  return (
    <div className="progress-group">
      <div className="spread">
        <small>
          {p.done}/{p.total} {c.t('tareas', 'tasks')}
        </small>
        <small>{p.percent === null ? '—' : `${p.percent}%`}</small>
      </div>
      <div className="progress-track" role={p.percent === null ? undefined : 'progressbar'} aria-hidden={p.percent === null || undefined} aria-label={c.t('Tareas completadas', 'Tasks completed')} aria-valuemin={0} aria-valuemax={100} aria-valuenow={p.percent ?? undefined}>
        <div style={{ width: `${p.percent ?? 0}%` }} />
      </div>
    </div>
  );
}

export function EntityActions({
  table,
  row,
  archive = false,
}: {
  table: Table;
  row: Row;
  archive?: boolean;
}) {
  const c = useProduct();
  return (
    <div className="actions compact">
      <button
        type="button"
        title={c.t('Editar', 'Edit')}
        aria-label={c.t('Editar', 'Edit')}
        onClick={() => c.edit({ table, row })}
      >
        <Pencil size={14} />
      </button>
      {archive && (
        <button
          type="button"
          title={row.archived_at ? c.t('Restaurar', 'Restore') : c.t('Archivar', 'Archive')}
          aria-label={row.archived_at ? c.t('Restaurar', 'Restore') : c.t('Archivar', 'Archive')}
          onClick={() =>
            void c.run(() =>
              api('save_entity', {
                table,
                id: row.id,
                scope: null,
                values: {
                  archived_at: row.archived_at ? null : dateNow(),
                  ...(table === 'projects' ? { status: row.archived_at ? 'active' : 'archived' } : {}),
                },
              }),
            )
          }
        >
          {row.archived_at ? <RotateCcw size={14} /> : <Archive size={14} />}
        </button>
      )}
      <button
        type="button"
        className="danger"
        title={c.t('Eliminar', 'Delete')}
        aria-label={c.t('Eliminar', 'Delete')}
        onClick={() => c.remove(table, row)}
      >
        <Trash2 size={14} />
      </button>
    </div>
  );
}

export function ProjectRequired({ children }: { children: ReactNode }) {
  const c = useProduct();
  const navigate = useNavigate();
  if (c.project) return <>{children}</>;
  return (
    <Empty
      message={c.t('Selecciona o crea un proyecto para trabajar aquí.', 'Select or create a project to work here.')}
      action={
        c.workspace
          ? {
              label: c.projects.length ? c.t('Ir a Proyectos', 'Go to Projects') : c.t('Crear proyecto', 'Create project'),
              onClick: () => (c.projects.length ? navigate('/projects') : c.edit({ table: 'projects' })),
            }
          : undefined
      }
    />
  );
}

export function TaskTitle({ row }: { row: Row }) {
  const c = useProduct();
  const p = c.data.projects.find((x) => x.id === row.project_id);
  return (
    <>
      <small className="prefix-pill">
        {p?.prefix}-{String(row.number).padStart(3, '0')}
      </small>
      <strong>{row.title}</strong>
    </>
  );
}

