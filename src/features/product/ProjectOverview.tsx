import { useNavigate } from 'react-router-dom';
import { ArrowRight, GitBranch, Map as MapIcon } from 'lucide-react';
import { useProduct } from './context';
import { api, text } from './model';
import { PriorityBadge, StatusBadge } from './ui';
import { EntityActions, Progress, ProjectRequired, TaskTitle, Title } from './viewShared';

export function ProjectOverview() {
  const c = useProduct();
  const navigate = useNavigate();
  const p = c.project;
  const active = c.data.cycles.filter((r) => r.project_id === p?.id && r.status === 'active');
  const milestones = c.data.milestones.filter((r) => r.project_id === p?.id && r.status !== 'completed');
  const docsCount = c.data.documents.filter((d) => d.project_id === p?.id).length;
  const metricProject = c.metrics?.projects.find((metric) => metric.project_id === p?.id);

  return (
    <section className="dashboard">
      <Title
        title={c.t('Resumen del proyecto', 'Project overview')}
        action={
          p ? { label: c.t('Nueva tarea', 'New task'), onClick: () => c.edit({ table: 'tasks' }) } : undefined
        }
      />
      <ProjectRequired>
        {p && (
          <>
            <div className="module">
              <div className="spread">
                <div className="tags">
                  <span className="prefix-pill" style={{ display: 'inline-flex', alignItems: 'center' }}>
                    <span className="color-dot" style={{ background: text(p, 'color') }} />
                    {p.prefix}
                  </span>
                  <StatusBadge value={text(p, 'status')} />
                  <PriorityBadge value={text(p, 'priority') || 'none'} />
                </div>
                <EntityActions table="projects" row={p} archive />
              </div>

              <div className="form-grid section-space" style={{ marginBottom: 14 }}>
                <div>
                  <small className="muted">{c.t('Versión actual', 'Current version')}</small>
                  <p style={{ margin: '2px 0 0', fontWeight: 600 }}>{p.version ?? '—'}</p>
                </div>
                <div>
                  <small className="muted">{c.t('Fecha objetivo', 'Target date')}</small>
                  <p style={{ margin: '2px 0 0', fontWeight: 600 }} className="tabular">
                    {p.target_date ?? '—'}
                  </p>
                </div>
              </div>

              <Progress rows={c.tasks} columns={c.data.project_columns.filter((column) => column.project_id === p.id)} stats={metricProject} />

              {p.repository_url && (
                <button
                  type="button"
                  className="section-space"
                  onClick={() => void c.run(() => api('open_repository', { id: p.id }))}
                >
                  <GitBranch size={14} />
                  {c.t('Abrir repositorio', 'Open repository')}
                </button>
              )}
            </div>

            <div className="toolbar" style={{ marginTop: 14 }}>
              {[
                ['/tasks', `${c.t('Tareas', 'Tasks')} (${metricProject?.total ?? c.tasks.filter((t) => !t.archived_at).length})`],
                ['/boards', c.t('Tablero Kanban', 'Kanban board')],
                ['/cycles', `${c.t('Ciclos', 'Cycles')} (${c.data.cycles.filter((r) => r.project_id === p.id).length})`],
                ['/roadmap', `${c.t('Roadmap', 'Roadmap')} (${c.data.milestones.filter((r) => r.project_id === p.id).length})`],
                ['/documents', `${c.t('Documentación', 'Docs')} (${docsCount})`],
                ['/integrations', 'GitHub'],
              ].map(([path, label]) => (
                <button type="button" key={path} onClick={() => navigate(path)}>
                  {label}
                  <ArrowRight size={14} />
                </button>
              ))}
            </div>

            <div className="two-col section-space">
              <div className="module">
                <h2>{c.t('Ciclos activos', 'Active cycles')}</h2>
                {active.map((r) => (
                  <div key={r.id} className="section-space">
                    <div className="spread" style={{ marginBottom: 4 }}>
                      <strong>{r.name}</strong>
                      <small className="muted tabular">
                        {r.start_date} — {r.end_date}
                      </small>
                    </div>
                    <Progress rows={c.tasks.filter((t) => t.cycle_id === r.id)} columns={c.data.project_columns.filter((column) => column.project_id === p.id)} stats={c.metrics?.cycles.find((metric) => metric.id === r.id)} />
                  </div>
                ))}
                {!active.length && <p className="muted">{c.t('Sin ciclos activos.', 'No active cycles.')}</p>}
              </div>

              <div className="module">
                <h2>{c.t('Hitos pendientes', 'Upcoming milestones')}</h2>
                {milestones.map((r) => (
                  <div className="record-row" key={r.id}>
                    <MapIcon size={14} className="muted" />
                    <span style={{ fontWeight: 550 }}>{r.name}</span>
                    {r.version && <span className="pill">v{r.version}</span>}
                    <small className="muted tabular">{r.target_date ?? ''}</small>
                  </div>
                ))}
                {!milestones.length && <p className="muted">{c.t('Sin hitos pendientes.', 'No pending milestones.')}</p>}
              </div>
            </div>

            <div className="module section-space">
              <h2>{c.t('Tareas recientes', 'Recent tasks')}</h2>
              {[...c.tasks]
                .filter((t) => !t.archived_at)
                .sort((a, b) => text(b, 'updated_at').localeCompare(text(a, 'updated_at')))
                .slice(0, 8)
                .map((r) => (
                  <div className="record-row" key={r.id}>
                    <button
                      type="button"
                      className="task-title"
                      onClick={() => c.edit({ table: 'tasks', row: r })}
                    >
                      <TaskTitle row={r} />
                    </button>
                    <PriorityBadge value={text(r, 'priority') || 'none'} />
                    <StatusBadge value={text(r, 'status')} />
                  </div>
                ))}
              {!(metricProject?.total ?? c.tasks.length) && <p className="muted">{c.t('Sin tareas todavía.', 'No tasks yet.')}</p>}
            </div>
          </>
        )}
      </ProjectRequired>
    </section>
  );
}

