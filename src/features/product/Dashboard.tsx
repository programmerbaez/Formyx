import { useNavigate } from 'react-router-dom';
import { ArrowRight, Calendar, CheckCircle2, Plus } from 'lucide-react';
import { useProduct } from './context';
import { overdue, text } from './model';
import { StatusBadge } from './ui';
import { DashboardV1, DashboardV2, DashboardV2Summary } from './DashboardViews';
import { Empty, Progress, TaskTitle, Title } from './viewShared';
import { Activity } from './ActivityView';

export function Dashboard() {
  const c = useProduct();
  const navigate = useNavigate();
  const all = c.data.tasks.filter(
    (t) => c.projects.some((p) => p.id === t.project_id && !p.archived_at) && !t.archived_at,
  );
  const design = c.data.settings.dashboard === 'v2' ? 'v2' : 'v1';
  const recentProjects = [...c.projects]
    .filter((p) => !p.archived_at)
    .sort((a, b) => text(b, 'updated_at').localeCompare(text(a, 'updated_at')))
    .slice(0, 6);

  const upcomingDeadlines = c.metrics?.deadlines ?? all
    .filter((t) => t.due_date && !['completed', 'cancelled'].includes(text(t, 'status')))
    .sort((a, b) => text(a, 'due_date').localeCompare(text(b, 'due_date')))
    .slice(0, 7);

  const deadlines = (
        <section className="module home-deadlines">
          <div className="spread" style={{ marginBottom: 6 }}>
            <h2 style={{ margin: 0 }}>{c.t('Vencimientos', 'Deadlines')}</h2>
            <button type="button" className="ghost-btn" onClick={() => navigate('/inbox')}>
              {c.t('Bandeja', 'Inbox')}
              <ArrowRight size={14} />
            </button>
          </div>
          {upcomingDeadlines.map((t) => (
            <div className="record-row" key={t.id}>
              <Calendar size={15} className={overdue(t) ? 'danger' : 'muted'} aria-hidden="true" />
              <button type="button" className="task-title" onClick={() => c.edit({ table: 'tasks', row: t })}>
                <TaskTitle row={t} />
              </button>
              <StatusBadge value={text(t, 'status')} />
              <small className={`tabular ${overdue(t) ? 'danger' : 'muted'}`}>{t.due_date}</small>
            </div>
          ))}
          {!upcomingDeadlines.length && (
            <p className="home-empty-state"><CheckCircle2 size={17} aria-hidden="true" />{c.t('Sin fechas límite pendientes.', 'No pending deadlines.')}</p>
          )}
        </section>
  );

  return (
    <section className="dashboard home-dashboard">
      <Title
        title={c.t('Centro de desarrollo', 'Development center')}
        description={
          c.workspace
            ? `${text(c.workspace, 'name')} · ${c.t('Resumen operativo local', 'Local operational overview')}`
            : c.t('Crea tu primer espacio de trabajo', 'Create your first workspace')
        }
        extra={
          c.project ? (
            <button type="button" onClick={() => c.edit({ table: 'tasks' })}>
              <Plus size={15} />
              {c.t('Nueva tarea', 'New task')}
            </button>
          ) : undefined
        }
        action={{
          label: c.workspace ? c.t('Nuevo proyecto', 'New project') : c.t('Nuevo espacio', 'New workspace'),
          onClick: () => (c.workspace ? c.edit({ table: 'projects' }) : c.edit({ table: 'workspaces' })),
        }}
      />

      <div className="dash-ranges" role="group" aria-label={c.t('Diseño de Inicio', 'Home design')}>
        {(['v1', 'v2'] as const).map((v) => (
          <button type="button" key={v} aria-pressed={design === v} disabled={c.busy} onClick={() => void c.set('dashboard', v)}>
            {c.t('Diseño', 'Design')} {v.toUpperCase()}
          </button>
        ))}
      </div>
      {design === 'v1' && <DashboardV1 tasks={all} />}

      <div className={design === 'v2' ? 'home-v2' : 'home-layout'}>
        <div className="home-main">
          {design === 'v2' && <DashboardV2Summary tasks={all} />}
          <section aria-label={c.t('Proyectos recientes', 'Recent projects')}>
            <div className="section-heading">
              <h2>{c.t('Proyectos recientes', 'Recent projects')}</h2>
              <button type="button" className="ghost-btn" onClick={() => navigate('/projects')}>
                {c.t('Ver todos', 'View all')}
                <ArrowRight size={14} />
              </button>
            </div>

            <div className="home-project-grid">
              {recentProjects.map((p) => (
                <button
                  type="button"
                  className="project-card home-project-card"
                  key={p.id}
                  onClick={() => void c.selectProject(p.id).then(() => navigate(`/projects/${p.id}/board`))}
                >
                  <div className="spread">
                    <strong style={{ display: 'inline-flex', alignItems: 'center' }}>
                      <span className="color-dot" style={{ background: text(p, 'color') }} />
                      {p.name}
                    </strong>
                    <StatusBadge value={text(p, 'status')} />
                  </div>
                  {p.description && p.description !== p.prefix && <p className="muted home-project-description" title={text(p, 'description')}>{p.description}</p>}
                  <div className="tags">
                    <span className="prefix-pill">{p.prefix}</span>
                    {p.version && <span className="pill">v{p.version}</span>}
                    {p.target_date && (
                      <span className="pill tabular">
                        <Calendar size={11} />
                        {p.target_date}
                      </span>
                    )}
                  </div>
                  <Progress rows={all.filter((t) => t.project_id === p.id)} columns={c.data.project_columns.filter((column) => column.project_id === p.id && !column.archived_at)} stats={c.metrics?.projects.find((m) => m.project_id === p.id)} />
                </button>
              ))}
            </div>

            {!recentProjects.length && (
              <Empty
                message={c.t('No hay proyectos todavía. Crea uno para comenzar a planificar.', 'No projects yet. Create one to start planning.')}
                action={
                  c.workspace
                    ? { label: c.t('Crear primer proyecto', 'Create first project'), onClick: () => c.edit({ table: 'projects' }) }
                    : undefined
                }
              />
            )}

          </section>

          {design === 'v1' && deadlines}
        </div>

        <div className="home-side">
        <section className="module home-activity">
          <div className="section-heading">
            <h2>{c.t('Actividad reciente', 'Recent activity')}</h2>
            <button type="button" className="ghost-btn" onClick={() => navigate('/inbox')}>{c.t('Ver historial', 'View history')} <ArrowRight size={13} /></button>
          </div>
          <Activity />
        </section>
          {design === 'v2' && deadlines}
          {design === 'v2' && <DashboardV2 tasks={all} />}
        </div>
      </div>
    </section>
  );
}

