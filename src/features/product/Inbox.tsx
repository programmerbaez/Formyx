import { AlertTriangle, Clock } from 'lucide-react';
import { useProduct } from './context';
import { overdue, text } from './model';
import { PriorityBadge, StatusBadge } from './ui';
import { TaskTitle, Title } from './viewShared';
import { Activity } from './ActivityView';

export function Inbox() {
  const c = useProduct();
  const rows = c.data.tasks
    .filter(
      (t) =>
        c.projects.some((p) => p.id === t.project_id && !p.archived_at) &&
        !t.archived_at &&
        t.due_date &&
        !['completed', 'cancelled'].includes(text(t, 'status')),
    )
    .sort((a, b) => text(a, 'due_date').localeCompare(text(b, 'due_date')));

  const limit = new Date();
  limit.setDate(limit.getDate() + 7);
  const date = limit.toISOString().slice(0, 10);

  const overdueRows = rows.filter((t) => overdue(t));
  const dueSoonRows = rows.filter((t) => !overdue(t) && text(t, 'due_date') <= date);

  return (
    <section className="dashboard inbox-page">
      <Title
        title={c.t('Bandeja de entrada', 'Inbox')}
        description={c.t('Vencimientos próximos y actividad local del espacio.', 'Upcoming deadlines and local workspace activity.')}
      />

      <div className="two-col">
        <div className="module">
          <div className="spread" style={{ marginBottom: 8 }}>
            <h2 style={{ margin: 0 }}>
              <AlertTriangle size={16} className="danger" />
              {c.t('Vencidas', 'Overdue')}
            </h2>
            <span className="kanban-count">{overdueRows.length}</span>
          </div>
          {overdueRows.map((t) => (
            <div className="record-row" key={t.id}>
              <button type="button" className="task-title" onClick={() => c.edit({ table: 'tasks', row: t })}>
                <TaskTitle row={t} />
              </button>
              <PriorityBadge value={text(t, 'priority') || 'none'} />
              <small className="danger tabular">{t.due_date}</small>
            </div>
          ))}
          {!overdueRows.length && (
            <p className="muted">{c.t('Sin tareas vencidas.', 'No overdue tasks.')}</p>
          )}
        </div>

        <div className="module">
          <div className="spread" style={{ marginBottom: 8 }}>
            <h2 style={{ margin: 0 }}>
              <Clock size={16} style={{ color: 'var(--info)' }} />
              {c.t('Próximos 7 días', 'Next 7 days')}
            </h2>
            <span className="kanban-count">{dueSoonRows.length}</span>
          </div>
          {dueSoonRows.map((t) => (
            <div className="record-row" key={t.id}>
              <button type="button" className="task-title" onClick={() => c.edit({ table: 'tasks', row: t })}>
                <TaskTitle row={t} />
              </button>
              <StatusBadge value={text(t, 'status')} />
              <small className="muted tabular">{t.due_date}</small>
            </div>
          ))}
          {!dueSoonRows.length && (
            <p className="muted">{c.t('Sin vencimientos en los próximos 7 días.', 'No deadlines in the next 7 days.')}</p>
          )}
        </div>
      </div>

      <div className="module section-space">
        <h2>{c.t('Historial del espacio', 'Workspace history')}</h2>
        <Activity />
      </div>
    </section>
  );
}
