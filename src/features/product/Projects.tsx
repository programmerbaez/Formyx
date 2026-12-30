import { useEffect, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { ArrowRight, Calendar, GitBranch, LayoutGrid, List } from 'lucide-react';
import { useProduct } from './context';
import { projectProgress, text, type Row } from './model';
import { PriorityBadge, StatusBadge } from './ui';
import { Empty, EntityActions, Title } from './viewShared';

export function Projects() {
  const c = useProduct();
  const navigate = useNavigate();
  const [q, setQ] = useState('');
  const [status, setStatus] = useState('');
  const [sort, setSort] = useState('recent');
  const [grid, setGrid] = useState(c.data.settings.projects_view !== 'list');
  useEffect(() => {
    setGrid(c.data.settings.projects_view !== 'list');
  }, [c.data.settings.projects_view]);

  const list = c.projects
    .filter(
      (p) =>
        (!status || p.status === status) &&
        (!q || `${p.name} ${p.prefix} ${p.description} ${text(c.data.github_repositories.find((r) => r.project_id === p.id), 'language')}`.toLowerCase().includes(q.toLowerCase())),
    )
    .sort((a, b) => {
      if (sort === 'name') return text(a, 'name').localeCompare(text(b, 'name'));
      if (sort === 'progress') {
        const metric = (id: Row['id']) => c.metrics?.projects.find((m) => m.project_id === id);
        const progressOf = (project: Row) =>
          metric(project.id)?.percent ??
          (c.metrics
            ? -1
            : projectProgress(
                c.data.tasks.filter((t) => t.project_id === project.id),
                c.data.project_columns.filter((column) => column.project_id === project.id && !column.archived_at),
              ).percent ?? -1);
        return (progressOf(b) ?? -1) - (progressOf(a) ?? -1);
      }
      return text(b, 'updated_at').localeCompare(text(a, 'updated_at'));
    });

  return (
    <section className="dashboard">
      <Title
        title={c.t('Proyectos', 'Projects')}
        description={c.t('Administra tus repositorios y productos locales.', 'Manage your local repositories and products.')}
        action={
          c.workspace
            ? { label: c.t('Nuevo proyecto', 'New project'), onClick: () => c.edit({ table: 'projects' }) }
            : undefined
        }
      />

      <div className="filter-panel">
        <div className="toolbar">
          <input
            placeholder={c.t('Buscar nombre, prefijo, descripción o lenguaje…', 'Search name, prefix, description or language…')}
            value={q}
            onChange={(e) => setQ(e.target.value)}
          />
          <select aria-label={c.t('Estado', 'Status')} value={status} onChange={(e) => setStatus(e.target.value)}>
            <option value="">{c.t('Todos los estados', 'All statuses')}</option>
            {['planned', 'active', 'paused', 'completed', 'archived'].map((s) => (
              <option key={s} value={s}>
                {c.word(s)}
              </option>
            ))}
          </select>
          <select value={sort} onChange={(e) => setSort(e.target.value)} aria-label={c.t('Ordenar', 'Sort')}>
            <option value="recent">{c.t('Más recientes', 'Most recent')}</option>
            <option value="name">{c.t('Nombre A–Z', 'Name A–Z')}</option>
            <option value="progress">{c.t('Mayor progreso', 'Highest progress')}</option>
          </select>
          <div className="segmented" role="group" aria-label={c.t('Modo de vista', 'View mode')}>
            <button
              type="button"
              className={grid ? 'active' : ''}
              onClick={() => { setGrid(true); void c.set('projects_view', 'grid'); }}
              aria-label={c.t('Cuadrícula', 'Grid')}
            >
              <LayoutGrid size={15} />
            </button>
            <button
              type="button"
              className={!grid ? 'active' : ''}
              onClick={() => { setGrid(false); void c.set('projects_view', 'list'); }}
              aria-label={c.t('Lista', 'List')}
            >
              <List size={15} />
            </button>
          </div>
        </div>
      </div>

      <div className={grid ? 'module-grid' : 'record-list'}>
        {list.map((p) => {
          const isCurrent = c.project?.id === p.id;
          const repo = c.data.github_repositories.find((row) => row.project_id === p.id);
          const syncRows = c.data.github_sync_state.filter((row) => row.project_id === p.id);
          const syncStatus = ['syncing', 'auth_required', 'error', 'offline', 'partial', 'changes_available', 'ok', 'not_modified']
            .find((value) => syncRows.some((row) => text(row, 'last_status') === value));
          const lastSync = [...syncRows.map((row) => text(row, 'last_synced_at')), text(repo, 'last_synced_at')]
            .filter(Boolean)
            .sort()
            .slice(-1)[0];
          const projectTasks = c.data.tasks.filter((t) => t.project_id === p.id);
          const metricProject = c.metrics?.projects.find((m) => m.project_id === p.id);
          const updatedAt = text(p, 'updated_at');
          return (
            <article className={`module project-card ${isCurrent ? 'project-card-selectable selected' : ''}`} key={p.id}>
              <div className="spread">
                <strong style={{ display: 'inline-flex', alignItems: 'center' }}>
                  <span className="color-dot" style={{ background: text(p, 'color') }} />
                  {p.name}
                </strong>
                <StatusBadge value={text(p, 'status')} />
              </div>

              <p className="muted" style={{ margin: '8px 0 10px' }}>
                {p.description || c.t('Sin descripción', 'No description')}
              </p>

              <div className="tags" style={{ marginBottom: 12 }}>
                <span className="prefix-pill">{p.prefix}</span>
                <PriorityBadge value={text(p, 'priority') || 'none'} />
                {p.version && <span className="pill">v{p.version}</span>}
                {p.target_date && (
                  <span className="pill tabular">
                    <Calendar size={11} />
                    {p.target_date}
                  </span>
                )}
                {p.repository_url && (
                  <span className="pill">
                    <GitBranch size={11} />
                    GitHub
                  </span>
                )}
                {text(repo, 'language') && <span className="pill">{text(repo, 'language')}</span>}
              </div>

              {(() => {
                const stats = metricProject
                  ? { ...metricProject, nonCancelled: metricProject.non_cancelled }
                  : projectProgress(
                      projectTasks,
                      c.data.project_columns.filter((column) => column.project_id === p.id && !column.archived_at),
                    );
                return (
                  <div className="progress-wrap">
                    <div className="spread">
                      <small>{c.t('Progreso', 'Progress')}</small>
                      <small className="tabular">
                        {stats.done}/{stats.nonCancelled}
                        {stats.percent == null ? '' : ` · ${stats.percent}%`}
                      </small>
                    </div>
                    <div className="progress-track" role={stats.percent === null ? undefined : 'progressbar'} aria-hidden={stats.percent === null || undefined} aria-label={c.t('Progreso de tareas', 'Task progress')} aria-valuenow={stats.percent ?? undefined} aria-valuemin={0} aria-valuemax={100}>
                      <div className="progress-fill" style={{ width: `${stats.percent ?? 0}%` }} />
                    </div>
                    <small className="muted">
                      {stats.pending} {c.t('pendientes', 'pending')} · {stats.active} {c.t('activas', 'active')} · {stats.done} {c.t('completadas', 'completed')} · {stats.cancelled} {c.t('canceladas', 'cancelled')}
                    </small>
                    <small className="muted project-meta" title={updatedAt}>
                      {c.t('Actividad', 'Activity')}: {updatedAt.slice(0, 10) || '—'} · {metricProject?.total ?? projectTasks.length} {c.t('tareas', 'tasks')}
                    </small>
                    <small className="muted project-meta" title={syncRows.map((row) => text(row, 'last_error')).filter(Boolean).join('\n')}>
                      {syncStatus === 'syncing' ? c.t('Sincronizando', 'Syncing')
                        : syncStatus === 'auth_required' ? c.t('Autenticación requerida', 'Authentication required')
                          : syncStatus === 'offline' ? c.t('Sin conexión', 'Offline')
                            : syncStatus === 'error' || syncStatus === 'partial' ? c.t('Error de sincronización', 'Sync error')
                              : syncStatus === 'changes_available' ? c.t('Cambios disponibles', 'Changes available')
                                : syncStatus ? c.t('Sincronizado', 'Synced')
                                  : p.repository_url ? c.t('Pendiente de sincronización', 'Sync pending') : c.t('Proyecto local', 'Local project')}
                      {lastSync ? ` · ${lastSync.slice(0, 10)}` : ''}
                    </small>
                  </div>
                );
              })()}

              <div className="spread section-space">
                <button
                  type="button"
                  className={isCurrent ? 'primary' : ''}
                  disabled={!!p.archived_at || p.status === 'archived'}
                  onClick={() => void c.selectProject(p.id).then(() => navigate(`/projects/${p.id}/board`))}
                >
                  {isCurrent ? c.t('Ir al resumen', 'Go to overview') : c.t('Abrir proyecto', 'Open project')}
                  <ArrowRight size={14} />
                </button>
                <EntityActions table="projects" row={p} archive />
              </div>
            </article>
          );
        })}
      </div>

      {!list.length && (
        <Empty
          message={c.t('No hay proyectos que coincidan con tu filtro.', 'No projects match your filter.')}
          action={
            q || status
              ? {
                  label: c.t('Limpiar filtros', 'Clear filters'),
                  onClick: () => {
                    setQ('');
                    setStatus('');
                  },
                }
              : c.workspace
                ? { label: c.t('Nuevo proyecto', 'New project'), onClick: () => c.edit({ table: 'projects' }) }
                : undefined
          }
        />
      )}
    </section>
  );
}

