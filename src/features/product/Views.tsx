import { useEffect, useCallback, useMemo, useRef, useState, type FormEvent, type ReactNode } from 'react';
import { useNavigate } from 'react-router-dom';
import {
  AlertTriangle,
  ArrowLeft,
  Archive,
  ArrowRight,
  GripVertical,
  BarChart3,
  BookOpen,
  Calendar,
  CalendarRange,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  Clock,
  Eye,
  FileText,
  FolderKanban,
  GitBranch,
  GitCommit,
  Kanban,
  Layers,
  LayoutGrid,
  List,
  ListChecks,
  Map as MapIcon,
  MoreHorizontal,
  Pencil,
  Plus,
  RotateCcw,
  Search,
  Trash2,
  Workflow,
  X,
} from 'lucide-react';
import { TeamSync } from './TeamSync';
import { ProjectGuests } from './ProjectGuests';
import { McpPanel } from './McpPanel';
import { TaskChecklistProgress } from './TaskChecklist';
import { checklistForTask } from './checklistModel';
import { SafeMarkdown } from './MarkdownEditor';
import { useProduct } from './context';
import { TaskViewer } from './TaskViewer';
import { DashboardV1, DashboardV2, DashboardV2Summary } from './DashboardViews';
import { commitPanelKeys, commitPanelWidth } from './commitPanelPreferences';
import { workspaceActivity, type ActivityEvent, type ActivityKind, type ActivityPage } from './activity';
import {
  api,
  cycleCloseCounts,
  cycleCloseTargets,
  dateNow,
  errorText,
  kinds,
  overdue,
  priorities,
  projectProgress,
  progress,
  statuses,
  text,
  type Row,
  type Table,
  type TaskStats,
} from './model';
import { useDialogFocus } from './focus';
import {
  AvatarChip,
  KindBadge,
  PriorityBadge,
  STATUS_DOT_COLOR,
  StatusBadge,
} from './ui';

const PRIORITY_RANK: Record<string, number> = {
  urgent: 0,
  high: 1,
  medium: 2,
  low: 3,
  none: 4,
};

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

export function ProjectSettings() {
  const c = useProduct();
  const navigate = useNavigate();
  const [provider, setProvider] = useState('__inherit');
  const [inherited, setInherited] = useState('local_static');
  const [providers, setProviders] = useState<{ id: string; name: string; available: boolean }[]>([]);
  const [providerError, setProviderError] = useState('');
  const projectIdRef = useRef(c.project?.id);
  projectIdRef.current = c.project?.id;
  useEffect(() => {
    if (!c.project) return;
    let active = true;
    const projectId = c.project.id;
    setProviderError('');
    void Promise.all([api<string | null>('analysis_project_provider_override_get', { project: projectId }), api<string>('analysis_provider_get'), api<typeof providers>('analysis_providers_list')])
      .then(([override, global, items]) => { if (active) { setProvider(override ?? '__inherit'); setInherited(global); setProviders(items); } })
      .catch((error) => { if (active) setProviderError(String(error)); });
    return () => { active = false; };
  }, [c.project]);
  if (!c.project) return null;
  return (
    <section className="dashboard">
      <Title title={c.t('Configuración del proyecto', 'Project settings')} description={c.t('Ajustes locales del proyecto y conexión con GitHub.', 'Local project settings and GitHub connection.')} />
      <div className="module">
        <h2>{text(c.project, 'name')}</h2>
        <p className="muted">{text(c.project, 'description') || c.t('Sin descripción.', 'No description.')}</p>
        <div className="tags">
          <span className="pill">{c.t('Estado', 'Status')}: {c.word(text(c.project, 'status'))}</span>
          {c.project.repository_url && <span className="pill"><GitBranch size={12} />{text(c.project, 'repository_url')}</span>}
        </div>
        <div className="actions section-space">
          <button type="button" className="primary" onClick={() => c.edit({ table: 'projects', row: c.project })}><Pencil size={14} />{c.t('Editar proyecto', 'Edit project')}</button>
          <button type="button" onClick={() => navigate('/integrations')}><GitBranch size={14} />{c.t('Configuración de GitHub', 'GitHub settings')}</button>
        </div>
      </div>
      <ProjectGuests key={`guests-${c.project.id}`} project={c.project.id} />
      <TeamSync key={c.project.id} project={c.project.id} />
      <McpPanel key={`mcp-${c.project.id}`} project={c.project.id} />
      <div className="module section-space">
        <h2>{c.t('Proveedor de análisis', 'Analysis provider')}</h2>
        <label><span>{c.t('Proveedor para este proyecto', 'Provider for this project')}</span>
          <select value={provider} onChange={(e) => {
            const id = e.target.value;
            const projectId = projectIdRef.current;
            if (!projectId) return;
            setProviderError('');
            void (id === '__inherit'
              ? api('analysis_provider_clear', { project: projectId })
              : api('analysis_provider_set', { project: projectId, providerId: id }))
              .then(() => { if (projectIdRef.current === projectId) setProvider(id); })
              .catch((error) => { if (projectIdRef.current === projectId) setProviderError(String(error)); });
          }}>
            <option value="__inherit">{c.t('Heredar predeterminado', 'Inherit default')} ({providers.find((p) => p.id === inherited)?.name ?? inherited})</option>
            {providers.filter((p) => p.available && p.id !== 'deepwiki').map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}
          </select>
        </label>
        {providerError && <p role="alert" className="error-banner" aria-live="assertive" aria-atomic="true">{providerError}</p>}
        <p className="muted">{c.t('Proveedor efectivo', 'Effective provider')}: {providers.find((p) => p.id === (provider === '__inherit' ? inherited : provider))?.name ?? inherited}</p>
      </div>
    </section>
  );
}

function ProjectCommitsPanel({
  open,
  onOpenChange,
  standalone = false,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  standalone?: boolean;
}) {
  const c = useProduct();
  const projectId = c.project?.id ?? '';
  const repo = c.data.github_repositories.find((row) => row.project_id === projectId);
  const commits = c.data.github_commits
    .filter((row) => row.project_id === projectId)
    .sort((a, b) => text(b, 'committed_at').localeCompare(text(a, 'committed_at')));
  const [query, setQuery] = useState('');
  const [filter, setFilter] = useState('all');
  const [author, setAuthor] = useState('');
  const [date, setDate] = useState('');
  const [limit, setLimit] = useState(50);
  const [page, setPage] = useState(1);
  const [hasMore, setHasMore] = useState(false);
  const [detail, setDetail] = useState<Record<string, unknown> | null>(null);
  const widthKey = commitPanelKeys(projectId).width;
  const savedWidth = c.data.settings[widthKey];
  const [width, setWidth] = useState(() => commitPanelWidth(savedWidth));
  const resize = useRef<{ startX: number; startWidth: number; finalWidth: number } | null>(null);
  const [draggingWidth, setDraggingWidth] = useState(false);
  const branchRows = c.data.github_cache.filter((row) => row.project_id === projectId && row.kind === 'branches');
  const syncState = c.data.github_sync_state.find((row) => row.project_id === projectId);
  const selectedBranch = text(repo ?? undefined, 'selected_branch') || text(c.project, 'selected_branch');
  useEffect(() => {
    setWidth(commitPanelWidth(savedWidth));
  }, [savedWidth, projectId]);
  const filtered = commits.filter((commit) => {
    const linked = c.data.task_commit_links.some((link) => link.commit_id === commit.id);
    const matches = `${text(commit, 'message')} ${text(commit, 'sha')} ${text(commit, 'author_name')}`.toLowerCase().includes(query.toLowerCase());
    return matches && (!selectedBranch || text(commit, 'branch') === selectedBranch) && (!author || text(commit, 'author_name') === author) && (!date || text(commit, 'committed_at').startsWith(date)) && (filter === 'all' || (filter === 'linked' ? linked : !linked));
  });
  const saveWidth = (next: number) => {
    setWidth(next);
    void c.set(widthKey, String(next));
  };
  const endResize = (event: React.PointerEvent<HTMLDivElement>, cancelled = false) => {
    if (!resize.current) return;
    const { finalWidth, startWidth } = resize.current;
    resize.current = null;
    setDraggingWidth(false);
    if (event.currentTarget.hasPointerCapture(event.pointerId)) event.currentTarget.releasePointerCapture(event.pointerId);
    if (cancelled) setWidth(startWidth);
    else if (finalWidth !== startWidth) saveWidth(finalWidth);
  };

  return (
    <>
      {open && (
        <aside className={`project-commits-panel ${standalone ? 'standalone' : ''} ${draggingWidth ? 'resizing' : ''}`} style={{ width: standalone ? '100%' : width }} aria-label={c.t('Commits del proyecto', 'Project commits')}>
          {!standalone && <div className="commits-resize-handle" role="separator" aria-orientation="vertical" aria-valuemin={260} aria-valuemax={560} aria-valuenow={width} aria-label={c.t('Cambiar ancho del panel', 'Resize commits panel')} tabIndex={0} onKeyDown={(event) => {
            if (event.key !== 'ArrowLeft' && event.key !== 'ArrowRight') return;
            event.preventDefault();
            if (!c.busy) saveWidth(commitPanelWidth(width + (event.key === 'ArrowLeft' ? 16 : -16)));
          }} onPointerDown={(event) => {
            if (c.busy || event.button !== 0) return;
            event.preventDefault();
            event.currentTarget.setPointerCapture(event.pointerId);
            // Use the rendered width in case the viewport caps the stored width.
            const startWidth = Math.round(event.currentTarget.parentElement?.getBoundingClientRect().width ?? width);
            resize.current = { startX: event.clientX, startWidth, finalWidth: startWidth };
            setDraggingWidth(true);
          }} onPointerMove={(event) => {
            if (!resize.current) return;
            const next = commitPanelWidth(resize.current.startWidth + resize.current.startX - event.clientX);
            resize.current.finalWidth = next;
            setWidth(next);
          }} onPointerUp={(event) => endResize(event)} onPointerCancel={(event) => endResize(event, true)} onLostPointerCapture={(event) => endResize(event, true)} /> }
          <div className="spread">
            <div>
              <strong>{c.t('Commits', 'Commits')}</strong>
              <small className="muted" style={{ display: 'block' }}>{text(repo ?? undefined, 'full_name') || text(c.project, 'repository_url') || c.t('Sin repositorio', 'No repository')}</small>
            </div>
             {!standalone && <button type="button" className="icon-button" aria-label={c.t('Cerrar commits', 'Close commits')} disabled={c.busy} onClick={() => onOpenChange(false)}><X size={15} /></button>}
          </div>
          <div className="commits-panel-meta">
            <span>{text(repo ?? undefined, 'selected_branch') || text(c.project, 'selected_branch') || c.t('Rama no seleccionada', 'No branch selected')}</span>
            <span>{commits.length} · {repo?.last_synced_at ? text(repo, 'last_synced_at') : c.t('Sincronización pendiente', 'Not synced')}</span>
          </div>
          <div className="toolbar commits-panel-tools">
            <input aria-label={c.t('Buscar commits', 'Search commits')} placeholder={c.t('Mensaje, SHA o autor…', 'Message, SHA or author…')} value={query} onChange={(event) => { setQuery(event.target.value); setLimit(50); }} />
            <select aria-label={c.t('Filtro de commits', 'Commit filter')} value={filter} onChange={(event) => setFilter(event.target.value)}>
              <option value="all">{c.t('Todos', 'All')}</option>
              <option value="linked">{c.t('Vinculados', 'Linked')}</option>
              <option value="unlinked">{c.t('Sin vincular', 'Unlinked')}</option>
            </select>
            <select aria-label={c.t('Filtrar por autor', 'Filter by author')} value={author} onChange={(event) => setAuthor(event.target.value)}>
              <option value="">{c.t('Todos los autores', 'All authors')}</option>
              {[...new Set(commits.map((commit) => text(commit, 'author_name')).filter(Boolean))].sort().map((name) => <option key={name}>{name}</option>)}
            </select>
            <input aria-label={c.t('Filtrar por fecha', 'Filter by date')} type="date" value={date} onChange={(event) => setDate(event.target.value)} />
            {branchRows.length > 0 && (
              <select aria-label={c.t('Rama', 'Branch')} value={text(repo ?? undefined, 'selected_branch')} onChange={(event) => void c.run(async () => {
                await api('github_select_branch', { project: projectId, branch: event.target.value });
                const result = await api<{ hasMore?: boolean }>('github_sync_project_repo', { project: projectId, branch: event.target.value, page: 1 });
                setPage(1);
                setHasMore(!!result.hasMore);
              })}>
                {branchRows.map((row) => <option key={row.id} value={text(row, 'title')}>{text(row, 'title')}</option>)}
              </select>
            )}
            <button type="button" disabled={!c.project?.repository_url || c.busy} onClick={() => void c.run(async () => {
              await api('github_sync_project', { project: projectId });
              await c.refresh();
              setPage(1);
            }, c.t('Commits sincronizados', 'Commits synchronized'))}>{c.t('Sincronizar', 'Sync')}</button>
          </div>
          {!repo && !c.project?.repository_url && !commits.length ? (
            <p className="muted">{c.t('Vincula un repositorio en la configuración del proyecto para consultar commits.', 'Link a repository in project settings to view commits.')}</p>
          ) : filtered.length ? (
            <div className="commits-panel-list">
              {filtered.slice(0, limit).map((commit, index) => {
                const day = text(commit, 'committed_at').slice(0, 10);
                const links = c.data.task_commit_links.filter((link) => link.commit_id === commit.id);
                const linkedTasks = links.map((link) => c.tasks.find((task) => task.id === link.task_id)).filter(Boolean);
                return (
                  <article key={commit.id} className="commit-panel-item" draggable onDragStart={(event) => {
                    event.stopPropagation();
                    event.dataTransfer.effectAllowed = 'copy';
                    event.dataTransfer.setData('application/x-devflow-commit', commit.id);
                    event.dataTransfer.setData('text/plain', `commit:${commit.id}`);
                  }}>
                    {(index === 0 || text(filtered[index - 1], 'committed_at').slice(0, 10) !== day) && (
                      <h4 className="commit-day-heading">{day}</h4>
                    )}
                    <div className="spread">
                      <GitCommit size={14} />
                      <small className="muted">{day}</small>
                      <span className="top-spacer" />
                      <code>{text(commit, 'short_sha')}</code>
                    </div>
                    <strong>{text(commit, 'message').split('\n')[0]}</strong>
                    <small className="muted">{text(commit, 'author_name')} · {text(commit, 'branch')}</small>
                    {linkedTasks.length > 0 && <small className="muted">{c.t('Tarjetas:', 'Cards:')} {linkedTasks.map((task) => task?.title).filter(Boolean).join(', ')}</small>}
                    <div className="actions compact">
                      <select aria-label={c.t('Vincular commit a tarjeta', 'Link commit to card')} defaultValue="" onChange={(event) => {
                        const taskId = event.target.value;
                        if (taskId && !links.some((link) => link.task_id === taskId)) void c.run(() => api('link_task_commit', { taskId, commitId: commit.id }), c.t('Commit vinculado', 'Commit linked'));
                        event.target.value = '';
                      }}>
                        <option value="">{c.t('Vincular tarjeta…', 'Link card…')}</option>
                        {c.tasks.filter((task) => !task.archived_at).map((task) => <option key={task.id} value={task.id} disabled={links.some((link) => link.task_id === task.id)}>{task.title}</option>)}
                      </select>
                      <button type="button" onClick={() => void c.run(async () => setDetail(await api<Record<string, unknown>>('github_fetch_commit_detail', { project: projectId, commitId: commit.id })))}>{c.t('Detalles', 'Details')}</button>
                    </div>
                  </article>
                );
              })}
              {limit < filtered.length && <button type="button" onClick={() => setLimit((value) => value + 50)}>{c.t('Mostrar más en caché', 'Show more cached')}</button>}
              {hasMore && <button type="button" disabled={c.busy} onClick={() => void c.run(async () => {
                const nextPage = page + 1;
                const result = await api<{ hasMore?: boolean }>('github_sync_project_repo', { project: projectId, branch: text(repo ?? undefined, 'selected_branch') || null, page: nextPage });
                setPage(nextPage);
                setHasMore(!!result.hasMore);
                setLimit((value) => value + 50);
              })}>{c.t('Cargar siguiente página', 'Load next page')}</button>}
            </div>
          ) : commits.length ? <p className="muted">{c.t('No hay resultados para este filtro.', 'No commits match this filter.')}</p> : (
            <p className="muted">{syncState ? c.t('La caché está vacía. Sincroniza cuando tengas conexión; los commits almacenados estarán disponibles sin conexión.', 'Cache is empty. Sync when online; stored commits remain available offline.') : c.t('Aún no hay commits en caché.', 'No commits cached yet.')}</p>
          )}
          {branchRows.length > 0 && <small className="muted">{c.t('Ramas disponibles en caché:', 'Cached branches:')} {branchRows.map((branch) => text(branch, 'title')).join(', ')}</small>}
          {detail && <div className="commit-detail-panel">
            <div className="spread"><strong>{String(detail.message ?? '')}</strong><button type="button" aria-label={c.t('Cerrar detalle', 'Close details')} onClick={() => setDetail(null)}><X size={14} /></button></div>
            <small>{String(detail.sha ?? '')} · {String(detail.author_name ?? '')}</small>
            <p>{String(detail.description ?? '')}</p>
            <p>{c.t('Cambios', 'Changes')}: +{String(detail.additions ?? 0)} / −{String(detail.deletions ?? 0)}</p>
            {typeof detail.url === 'string' && <a href={detail.url} target="_blank" rel="noreferrer">{c.t('Abrir en GitHub', 'Open on GitHub')}</a>}
          </div>}
        </aside>
      )}
    </>
  );
}

export function ProjectCommits() {
  return <ProjectCommitsPanel open onOpenChange={() => undefined} standalone />;
}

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

const activityKinds: Record<ActivityKind, [string, string]> = {
  workspaces: ['Espacio', 'Workspace'], projects: ['Proyecto', 'Project'],
  project_columns: ['Columna', 'Column'], tasks: ['Tarea', 'Task'],
  cycles: ['Ciclo', 'Cycle'], milestones: ['Hito', 'Milestone'],
  documents: ['Documento', 'Document'], members: ['Miembro', 'Member'],
  labels: ['Etiqueta', 'Label'], rules: ['Regla', 'Rule'],
  commit: ['Commit de GitHub', 'GitHub commit'], unknown: ['Registro', 'Record'],
};

const activityActions: Record<string, [string, string]> = {
  created: ['Creación', 'Created'], updated: ['Actualización', 'Updated'],
  deleted: ['Eliminación', 'Deleted'], moved: ['Cambio de columna', 'Moved'],
  automation: ['Automatización', 'Automation'], imported: ['Importación', 'Imported'],
  synced: ['Sincronización', 'Synced'], completed: ['Completada', 'Completed'],
  reopened: ['Reabierta', 'Reopened'], priority_changed: ['Cambio de prioridad', 'Priority changed'],
  checklist_added: ['Elemento añadido', 'Checklist item added'],
  checklist_removed: ['Elemento eliminado', 'Checklist item removed'],
  checklist_toggled: ['Checklist actualizado', 'Checklist updated'],
  checklist_updated: ['Elemento actualizado', 'Checklist item updated'],
  commit_linked: ['Commit vinculado', 'Commit linked'], commit_unlinked: ['Commit desvinculado', 'Commit unlinked'],
  cycle_changed: ['Cambio de ciclo', 'Cycle changed'],
  commit: ['Commit de GitHub', 'GitHub commit'],
};

function ActivityIcon({ event }: { event: ActivityEvent }) {
  const Icon = event.kind === 'commit' || event.action.startsWith('commit_') ? GitCommit :
    event.action === 'deleted' ? Trash2 : event.action === 'created' ? Plus :
    event.action === 'completed' ? CheckCircle2 : event.action === 'moved' ? ArrowRight :
    event.kind === 'projects' ? FolderKanban : event.kind === 'documents' ? FileText :
    event.kind === 'tasks' ? ListChecks : Pencil;
  const tone = event.action === 'deleted' ? 'danger' : ['created', 'completed'].includes(event.action) ? 'success' :
    event.source === 'github' || event.action.startsWith('commit_') ? 'info' : 'accent';
  return <span aria-hidden="true" className={`activity-icon ${tone}`}><Icon size={15} /></span>;
}

export function Activity({ limit = 5 }: { limit?: number }) {
  const c = useProduct();
  const navigate = useNavigate();
  const [filter, setFilter] = useState<'all' | 'local' | 'github'>('all');
  const [server, setServer] = useState<ActivityPage | null>(null);
  const [loadingMore, setLoadingMore] = useState(false);
  const [loadError, setLoadError] = useState('');
  const fallback = useMemo(() => workspaceActivity(c.data, c.workspace?.id), [c.data, c.workspace?.id]);
  const filtered = (server?.events ?? fallback).filter((event) => filter === 'all' || event.source === filter);
  const total = server?.total ?? filtered.length;
  const [expanded, setExpanded] = useState(false);
  const rows = expanded ? filtered : filtered.slice(0, limit);

  useEffect(() => {
    if (!c.workspace?.id) { setServer(null); return; }
    let active = true;
    setLoadError('');
    api<ActivityPage>('activity_page_cmd', { workspaceId: c.workspace.id, source: filter, limit: 20, offset: 0 })
      .then((page) => { if (active) setServer(page); })
      .catch((e) => { if (active) { setServer(null); setLoadError(typeof e === 'object' && e !== null && 'message' in e ? String(e.message) : String(e)); } });
    return () => { active = false; };
  }, [c.workspace?.id, filter, c.data.tasks, c.data.task_activity, c.data.activity_logs, c.data.github_commits, c.data.projects]);

  async function loadMoreActivity() {
    if (!c.workspace?.id || loadingMore || !server?.has_more) return;
    setLoadingMore(true);
    setLoadError('');
    try {
      const page = await api<ActivityPage>('activity_page_cmd', { workspaceId: c.workspace.id, source: filter, limit: 20, offset: server.next_offset });
      setServer((current) => {
        const seen = new Set(current?.events.map((event) => event.id) ?? []);
        return { ...page, events: [...(current?.events ?? []), ...page.events.filter((event) => !seen.has(event.id))] };
      });
    } catch (e) {
      setLoadError(typeof e === 'object' && e !== null && 'message' in e ? String(e.message) : String(e));
    } finally { setLoadingMore(false); }
  }
  const locale = c.language === 'es' ? 'es' : 'en';
  const dayFormat = new Intl.DateTimeFormat(locale, { day: 'numeric', month: 'long', year: 'numeric' });
  const timeFormat = new Intl.DateTimeFormat(locale, { hour: '2-digit', minute: '2-digit' });
  const today = dayFormat.format(new Date());
  const yesterdayDate = new Date();
  yesterdayDate.setDate(yesterdayDate.getDate() - 1);
  const yesterday = dayFormat.format(yesterdayDate);

  return (
    <div className="activity-feed">
      <div className="activity-filter segmented" role="group" aria-label={c.t('Origen de actividad', 'Activity source')}>
        {([
          ['all', c.t('Todo', 'All')],
          ['local', c.t('Local', 'Local')],
          ['github', 'GitHub'],
        ] as const).map(([value, label]) => (
          <button key={value} type="button" className={filter === value ? 'active' : ''} aria-pressed={filter === value} onClick={() => setFilter(value)}>{label}</button>
        ))}
      </div>
      {rows.length ? (
        <ol className="activity-list">
          {rows.map((event, index) => {
            const day = dayFormat.format(event.timestamp);
            const previousDay = index > 0 ? dayFormat.format(rows[index - 1].timestamp) : '';
            const label = c.t(...activityKinds[event.kind]);
            const action = Object.prototype.hasOwnProperty.call(activityActions, event.action) ? c.t(...activityActions[event.action]) : c.t('Actividad', 'Activity');
            const name = event.kind === 'commit' ? text(event.entity, 'message').split('\n')[0] : text(event.entity, 'title') || text(event.entity, 'name');
            const title = name || c.t('Registro no disponible', 'Record unavailable');
            const projectName = text(event.project, 'name');
            const taskCode = event.kind === 'tasks' && event.entity && event.project && event.entity.number != null ?
              `${event.project.prefix}-${String(event.entity.number).padStart(3, '0')}` : '';
            const reference = event.kind === 'commit' ?
              [projectName, text(event.entity, 'short_sha'), text(event.entity, 'branch'), text(event.entity, 'author_name') || text(event.entity, 'author_login')].filter(Boolean).join(' · ') :
              [event.kind !== 'projects' ? projectName : '', taskCode || label, !event.entity ? event.entityId.slice(0, 8) : ''].filter(Boolean).join(' · ');
            const projectAvailable = event.project && !event.project.archived_at && event.project.status !== 'archived';
            const canOpen = !!(event.entity && projectAvailable && ['projects', 'tasks', 'commit'].includes(event.kind));
            const open = () => {
              if (!event.project || !event.entity || !canOpen) return;
              const projectId = event.project.id;
              const route = event.kind === 'commit' ? 'commits' : event.kind === 'tasks' ? 'board' : 'overview';
              void c.selectProject(projectId).then(() => {
                navigate(`/projects/${projectId}/${route}`);
                if (event.kind === 'tasks') c.edit({ table: 'tasks', row: event.entity });
              });
            };
            return (
              <li key={event.id} className="activity-entry">
                {day !== previousDay && <h3 className="activity-day">{day === today ? c.t('Hoy', 'Today') : day === yesterday ? c.t('Ayer', 'Yesterday') : day}</h3>}
                <div className="activity-item">
                  <ActivityIcon event={event} />
                  <div className="activity-body">
                    <div className="activity-action">
                      <span>{action}{event.count > 1 && <span className="muted"> · {event.count} {c.t('cambios', 'changes')}</span>}</span>
                      <time dateTime={new Date(event.timestamp).toISOString()} title={new Date(event.timestamp).toLocaleString(locale)}>{timeFormat.format(event.timestamp)}</time>
                    </div>
                    {canOpen ? (
                      <button type="button" className="activity-title" title={title} disabled={c.busy} onClick={open}>{title}</button>
                    ) : <strong className="activity-title static" title={title}>{title}</strong>}
                    {reference && <small className="activity-reference">{reference}</small>}
                    {event.detail && <p className="activity-detail" title={event.detail}>{event.detail}</p>}
                  </div>
                </div>
              </li>
            );
          })}
        </ol>
      ) : <p className="home-empty-state"><Clock size={16} aria-hidden="true" />{c.t('Sin actividad en esta vista.', 'No activity in this view.')}</p>}
      {loadError && <p role="alert" className="error-banner" aria-live="assertive" aria-atomic="true">{loadError}</p>}
      {total > limit && (
        <button type="button" className="activity-more" aria-expanded={expanded} onClick={() => setExpanded(!expanded)}>
          {expanded ? c.t('Ver menos', 'Show less') : c.t(`Ver más (${total})`, `Show more (${total})`)}
        </button>
      )}
      {expanded && server?.has_more && (
        <button type="button" className="activity-more" disabled={loadingMore} onClick={() => void loadMoreActivity()}>
          {loadingMore ? c.t('Cargando…', 'Loading…') : c.t('Cargar más actividad', 'Load more activity')}
        </button>
      )}
    </div>
  );
}

export function Stages({ table }: { table: 'cycles' | 'milestones' }) {
  const c = useProduct();
  const [selected, setSelected] = useState('');
  const [closing, setClosing] = useState(false);
  const list = c.data[table]
    .filter((r) => r.project_id === c.project?.id)
    .sort((a, b) =>
      text(a, table === 'cycles' ? 'start_date' : 'target_date').localeCompare(
        text(b, table === 'cycles' ? 'start_date' : 'target_date'),
      ),
    );
  const item = list.find((r) => r.id === selected) ?? list[0];
  const field = table === 'cycles' ? 'cycle_id' : 'milestone_id';

  return (
    <section className="dashboard">
      <Title
        title={table === 'cycles' ? c.t('Ciclos y sprints', 'Cycles and sprints') : c.t('Roadmap y versiones', 'Roadmap and versions')}
        description={c.project ? text(c.project, 'name') : undefined}
        action={
          c.project
            ? {
                label: table === 'cycles' ? c.t('Nuevo ciclo', 'New cycle') : c.t('Nuevo hito', 'New milestone'),
                onClick: () => c.edit({ table }),
              }
            : undefined
        }
      />

      <ProjectRequired>
        <div className="module-grid">
          {list.map((r) => {
            const isSelected = item?.id === r.id;
            return (
              <article
                className={`module ${isSelected ? 'project-card-selectable selected' : ''}`}
                key={r.id}
              >
                <div className="spread">
                  <button type="button" className="text-button" onClick={() => setSelected(r.id)}>
                    <strong style={{ fontSize: 15 }}>{r.name}</strong>
                  </button>
                  <div className="actions">
                    <StatusBadge value={text(r, 'status')} />
                    <EntityActions table={table} row={r} />
                  </div>
                </div>
                {r.description && (
                  <p className="muted" style={{ margin: '6px 0 8px' }}>
                    {r.description}
                  </p>
                )}
                <div className="tags" style={{ margin: '8px 0 12px' }}>
                  {table === 'cycles' ? (
                    <span className="pill tabular">
                      <Calendar size={11} />
                      {r.start_date} — {r.end_date}
                    </span>
                  ) : (
                    <>
                      {r.version && <span className="pill">v{r.version}</span>}
                      {r.target_date && (
                        <span className="pill tabular">
                          <Calendar size={11} />
                          {r.target_date}
                        </span>
                      )}
                    </>
                  )}
                </div>
                <Progress
                  rows={c.tasks.filter((t) => t[field] === r.id)}
                  columns={c.data.project_columns.filter((column) => column.project_id === r.project_id)}
                  stats={c.metrics?.[table].find((metric) => metric.id === r.id)}
                />
                <div className="section-space">
                  <button
                    type="button"
                    className={isSelected ? 'primary' : ''}
                    onClick={() => setSelected(r.id)}
                  >
                    {isSelected ? c.t('Planificación abierta', 'Planning open') : c.t('Ver planificación', 'View planning')}
                  </button>
                </div>
              </article>
            );
          })}
        </div>

        {!list.length && (
          <Empty
            message={c.t('Todavía no hay elementos planificados.', 'No planned items yet.')}
            action={{
              label: table === 'cycles' ? c.t('Crear primer ciclo', 'Create first cycle') : c.t('Crear primer hito', 'Create first milestone'),
              onClick: () => c.edit({ table }),
            }}
          />
        )}

        {item && (
          <div className="module section-space">
            <div className="spread" style={{ marginBottom: 8 }}>
              <div style={{ display: 'flex', alignItems: 'center', gap: 10, flexWrap: 'wrap' }}>
                <h2 style={{ margin: 0 }}>{item.name}</h2>
                <StatusBadge value={text(item, 'status')} />
              </div>
              <div className="actions">
                {table === 'cycles' && text(item, 'status') !== 'completed' && (
                  <button type="button" onClick={() => setClosing(true)} disabled={c.busy}>
                    <CheckCircle2 size={15} />
                    {c.t('Cerrar ciclo', 'Close cycle')}
                  </button>
                )}
                <button type="button" className="ghost-btn" onClick={() => setSelected('')}>
                  {c.t('Contraer', 'Collapse')}
                </button>
              </div>
            </div>

            <div className="toolbar">
              <button
                type="button"
                className="primary"
                onClick={() => c.edit({ table: 'tasks', defaults: { [field]: item.id } })}
              >
                <Plus size={15} />
                {c.t('Nueva tarea', 'New task')}
              </button>
              <select
                aria-label={c.t('Añadir tarea existente', 'Add existing task')}
                value=""
                onChange={(e) => {
                  if (e.target.value) {
                    void c.run(() =>
                      api('save_entity', {
                        table: 'tasks',
                        id: e.target.value,
                        scope: null,
                        values: { [field]: item.id },
                      }),
                    );
                  }
                }}
              >
                <option value="">{c.t('Asignar tarea existente…', 'Assign existing task…')}</option>
                {c.tasks
                  .filter((t) => t[field] !== item.id && !t.archived_at)
                  .map((t) => (
                    <option key={t.id} value={t.id}>
                      {c.project?.prefix}-{String(t.number).padStart(3, '0')} · {t.title}
                    </option>
                  ))}
              </select>
            </div>

            {c.tasks
              .filter((t) => t[field] === item.id)
              .map((t) => (
                <div className="record-row" key={t.id}>
                  <button
                    type="button"
                    className="task-title"
                    onClick={() => c.edit({ table: 'tasks', row: t })}
                  >
                    <TaskTitle row={t} />
                  </button>
                  <PriorityBadge value={text(t, 'priority') || 'none'} />
                  <StatusBadge value={text(t, 'status')} />
                  <button
                    type="button"
                    className="ghost-btn"
                    onClick={() =>
                      void c.run(() =>
                        api('save_entity', {
                          table: 'tasks',
                          id: t.id,
                          scope: null,
                          values: { [field]: null },
                        }),
                      )
                    }
                  >
                    {c.t('Quitar', 'Remove')}
                  </button>
                </div>
              ))}

            {!c.tasks.some((t) => t[field] === item.id) && (
              <p className="muted">
                {c.t('Sin tareas asignadas aún. Crea una nueva o asigna una existente.', 'No assigned tasks yet. Create one or assign an existing task.')}
              </p>
            )}

            {table === 'cycles' && <BurnDown cycle={item} />}
          </div>
        )}
      </ProjectRequired>
      {closing && table === 'cycles' && item && (
        <CloseCycleDialog cycle={item} close={() => setClosing(false)} />
      )}
    </section>
  );
}

export function CloseCycleDialog({ cycle, close }: { cycle: Row; close: () => void }) {
  const c = useProduct();
  const projectCycles = c.data.cycles.filter((row) => row.project_id === cycle.project_id);
  const targets = cycleCloseTargets(projectCycles, cycle.id);
  const [target, setTarget] = useState(
    () => targets.find((row) => text(row, 'start_date') > text(cycle, 'start_date'))?.id ?? '',
  );
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState('');
  const dialogRef = useRef<HTMLDivElement>(null);
  const counts = cycleCloseCounts(c.tasks, cycle.id);
  const titleId = 'close-cycle-title';
  const descriptionId = 'close-cycle-description';

  useDialogFocus(
    true,
    dialogRef,
    () => {
      if (!saving) close();
    },
    'select:not(:disabled)',
  );

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (saving) return;
    setSaving(true);
    setError('');
    try {
      await api<number>('close_cycle', { id: cycle.id, targetCycleId: target || null });
      await c.refresh();
      close();
    } catch (err) {
      setError(errorText(err));
      await c.refresh().catch(() => undefined);
    } finally {
      setSaving(false);
    }
  }

  const movingLabel = c.t(
    `${counts.moving} ${counts.moving === 1 ? 'tarea se trasladará' : 'tareas se trasladarán'}`,
    `${counts.moving} ${counts.moving === 1 ? 'task will move' : 'tasks will move'}`,
  );
  const keptLabel = c.t(
    `${counts.kept} ${counts.kept === 1 ? 'se conservará' : 'se conservarán'}`,
    `${counts.kept} ${counts.kept === 1 ? 'will stay' : 'will stay'}`,
  );

  return (
    <div
      className="modal-backdrop"
      onClick={(event) => {
        if (event.target === event.currentTarget && !saving) close();
      }}
    >
      <div
        ref={dialogRef}
        className="modal small-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        aria-describedby={descriptionId}
      >
        <div className="section-heading">
          <h2 id={titleId}>{c.t('Cerrar ciclo', 'Close cycle')}</h2>
          <button
            type="button"
            className="icon-button"
            disabled={saving}
            onClick={close}
            aria-label={c.t('Cerrar', 'Close')}
          >
            <X size={18} />
          </button>
        </div>
        <form onSubmit={submit}>
          <p id={descriptionId} className="muted">
            {c.t(
              'El ciclo se marcará como completado. Las tareas completadas o canceladas permanecerán en él; las demás se trasladarán al destino elegido.',
              'The cycle will be marked as completed. Completed or cancelled tasks will stay in it; all others will move to the chosen destination.',
            )}
          </p>
          <p style={{ fontWeight: 600, margin: '8px 0 4px' }}>{cycle.name}</p>
          <p className="muted" style={{ marginTop: 4 }}>
            {movingLabel} · {keptLabel}
          </p>
          <label>
            <span>{c.t('Destino de las tareas incompletas', 'Destination for incomplete tasks')}</span>
            <select
              data-autofocus
              value={target}
              disabled={saving}
              onChange={(event) => setTarget(event.target.value)}
            >
              <option value="">{c.t('Backlog (sin ciclo)', 'Backlog (no cycle)')}</option>
              {targets.map((row) => (
                <option key={row.id} value={row.id}>
                  {row.name} · {c.word(text(row, 'status'))}
                </option>
              ))}
            </select>
          </label>
          {error && (
            <p role="alert" className="error-banner" aria-live="assertive" aria-atomic="true">
              {error}
            </p>
          )}
          <div className="actions">
            <button type="button" onClick={close} disabled={saving}>
              {c.t('Cancelar', 'Cancel')}
            </button>
            <button type="submit" className="primary" disabled={saving || c.busy}>
              {saving ? c.t('Cerrando…', 'Closing…') : c.t('Cerrar ciclo', 'Close cycle')}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}

function BurnDown({ cycle }: { cycle: Row }) {
  const c = useProduct();
  const tasks = c.tasks.filter(
    (t) => t.cycle_id === cycle.id && t.status !== 'cancelled' && !t.archived_at,
  );
  const start = Date.parse(`${cycle.start_date}T00:00:00Z`);
  const end = Date.parse(`${cycle.end_date}T00:00:00Z`);
  const days = Math.max(1, Math.min(366, Math.round((end - start) / 86400000) + 1));
  const total = tasks.reduce((s, t) => s + Number(t.estimate ?? 1), 0);
  const series = Array.from({ length: days }, (_, i) => {
    const day = new Date(start + i * 86400000).toISOString().slice(0, 10);
    const done = tasks
      .filter((t) => t.completed_at && text(t, 'completed_at').slice(0, 10) <= day)
      .reduce((s, t) => s + Number(t.estimate ?? 1), 0);
    return { day, remaining: total - done };
  });

  const max = Math.max(total, 1);
  const x = (i: number) => 42 + (i * 556) / Math.max(1, days - 1);
  const y = (n: number) => 145 - (n * 118) / max;
  const actual = series.filter((s) => s.day <= dateNow());

  return (
    <div className="section-space">
      <div className="spread">
        <h3 style={{ margin: 0 }}>Burndown</h3>
        <div className="status-legend" style={{ fontSize: 11.5 }}>
          <span className="status-legend-item">
            <span className="pill-dot" style={{ background: 'var(--muted)' }} />
            {c.t('Ideal', 'Ideal')}
          </span>
          <span className="status-legend-item">
            <span className="pill-dot" style={{ background: 'var(--accent)' }} />
            {c.t('Restante real', 'Actual remaining')}
          </span>
        </div>
      </div>
      <p className="muted" style={{ fontSize: 12, marginTop: 4 }}>
        {c.t(
          'Estimación retrospectiva basada en el alcance actual y fechas de cierre; no conserva cambios históricos de alcance.',
          'Retrospective estimate based on current scope and completion dates; historical scope changes are not retained.',
        )}
      </p>
      <svg className="chart" viewBox="0 0 630 185" role="img" aria-label="Burndown">
        {[0, 0.25, 0.5, 0.75, 1].map((ratio) => {
          const val = Math.round(max * ratio);
          const py = y(val);
          return (
            <g key={ratio}>
              <line x1={42} y1={py} x2={598} y2={py} stroke="currentColor" opacity={0.1} />
              <text x={34} y={py + 4} fontSize="10.5" fill="currentColor" opacity={0.65} textAnchor="end">
                {val}
              </text>
            </g>
          );
        })}
        <path d="M42 18V145H598" fill="none" stroke="currentColor" opacity={0.35} />
        <line
          x1={42}
          y1={y(total)}
          x2={598}
          y2={145}
          stroke="currentColor"
          opacity={0.45}
          strokeDasharray="5 5"
        />
        {actual.length > 0 && (
          <polyline
            points={actual.map((s, i) => `${x(i)},${y(s.remaining)}`).join(' ')}
            fill="none"
            stroke="var(--accent)"
            strokeWidth="2.8"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        )}
        {actual.map((s, i) => (
          <circle key={s.day} cx={x(i)} cy={y(s.remaining)} r="3.5" fill="var(--accent)">
            <title>{`${s.day}: ${s.remaining} pt`}</title>
          </circle>
        ))}
        <text x={42} y={168} fontSize="11" fill="currentColor" opacity={0.7}>
          {series[0]?.day}
        </text>
        <text x={598} y={168} fontSize="11" fill="currentColor" opacity={0.7} textAnchor="end">
          {series[series.length - 1]?.day}
        </text>
      </svg>
    </div>
  );
}

export function Documents() {
  const c = useProduct();
  const [selected, setSelected] = useState('');
  const [query, setQuery] = useState('');
  const docs = c.data.documents.filter((d) => d.project_id === c.project?.id);

  const tree = useMemo(() => {
    const seen = new Set<string>();
    const result: { row: Row; depth: number }[] = [];
    function visit(parent: string | null, depth: number) {
      for (const row of docs.filter((d) => (d.parent_id ?? null) === parent)) {
        if (seen.has(row.id)) continue;
        seen.add(row.id);
        result.push({ row, depth });
        visit(row.id, depth + 1);
      }
    }
    visit(null, 0);
    return result;
  }, [docs]);

  const item = docs.find((d) => d.id === selected) ?? tree[0]?.row;
  const parentDoc = item?.parent_id ? docs.find((d) => d.id === item.parent_id) : undefined;
  const wordsCount = item ? text(item, 'body').trim().split(/\s+/).filter(Boolean).length : 0;

  return (
    <section className="dashboard">
      <Title
        title={c.t('Documentación', 'Documentation')}
        description={c.t('Páginas jerárquicas y notas Markdown locales.', 'Hierarchical pages and local Markdown notes.')}
        action={
          c.project
            ? { label: c.t('Nueva página', 'New page'), onClick: () => c.edit({ table: 'documents' }) }
            : undefined
        }
      />
      <ProjectRequired>
        <div className="doc-layout">
          <aside className="module doc-list">
            <div className="spread" style={{ marginBottom: 4 }}>
              <small className="muted" style={{ fontWeight: 650 }}>
                {c.t('PÁGINAS', 'PAGES')} ({docs.length})
              </small>
              <button
                type="button"
                className="icon-button"
                aria-label={c.t('Nueva página', 'New page')}
                onClick={() => c.edit({ table: 'documents' })}
              >
                <Plus size={15} />
              </button>
            </div>
            <input
              placeholder={c.t('Filtrar páginas…', 'Filter pages…')}
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              style={{ marginBottom: 6 }}
            />
            {tree
              .filter(
                ({ row }) =>
                  !query || `${row.title} ${row.body}`.toLowerCase().includes(query.toLowerCase()),
              )
              .map(({ row, depth }) => (
                <button
                  type="button"
                  key={row.id}
                  className={row.id === item?.id ? 'selected' : ''}
                  style={{ paddingLeft: 10 + Math.min(depth, 8) * 14 }}
                  onClick={() => setSelected(row.id)}
                >
                  <FileText size={14} style={{ flexShrink: 0 }} />
                  <span>{row.title}</span>
                </button>
              ))}
            {!docs.length && (
              <p className="muted" style={{ fontSize: 12, padding: '6px 4px' }}>
                {c.t('Sin páginas aún.', 'No pages yet.')}
              </p>
            )}
          </aside>

          <article className="module doc-content">
            {item ? (
              <>
                {parentDoc && (
                  <button
                    type="button"
                    className="ghost-btn"
                    style={{ marginBottom: 6, padding: '2px 6px', minHeight: 24, fontSize: 12 }}
                    onClick={() => setSelected(parentDoc.id)}
                  >
                    ↑ {parentDoc.title}
                  </button>
                )}
                <div className="spread">
                  <h2 style={{ fontSize: 20, margin: 0 }}>{item.title}</h2>
                  <EntityActions table="documents" row={item} />
                </div>
                <div className="toolbar" style={{ marginTop: 10 }}>
                  <button
                    type="button"
                    onClick={() => c.edit({ table: 'documents', defaults: { parent_id: item.id } })}
                  >
                    <Plus size={14} />
                    {c.t('Subpágina', 'Subpage')}
                  </button>
                  <button type="button" onClick={() => c.edit({ table: 'documents', row: item })}>
                    <Pencil size={14} />
                    {c.t('Editar contenido', 'Edit content')}
                  </button>
                  <small className="muted tabular" style={{ marginLeft: 'auto' }}>
                    {wordsCount} {c.t('palabras', 'words')}
                  </small>
                </div>
                <SafeMarkdown>{text(item, 'body') || `*${c.t('Página vacía', 'Empty page')}*`}</SafeMarkdown>
              </>
            ) : (
              <Empty
                message={c.t('Selecciona una página o crea la primera.', 'Select a page or create the first one.')}
                action={{
                  label: c.t('Crear página', 'Create page'),
                  onClick: () => c.edit({ table: 'documents' }),
                }}
              />
            )}
          </article>
        </div>
      </ProjectRequired>
    </section>
  );
}

export function Analytics() {
  const c = useProduct();
  const list = c.projects.filter((p) => !p.archived_at);
  const all = c.data.tasks.filter(
    (t) => list.some((p) => p.id === t.project_id) && !t.archived_at && t.status !== 'cancelled',
  );
  const weeks = Array.from({ length: 8 }, (_, i) => {
    const end = new Date();
    end.setDate(end.getDate() - (7 - i) * 7);
    const start = new Date(end);
    start.setDate(start.getDate() - 6);
    const a = start.toISOString().slice(0, 10);
    const b = end.toISOString().slice(0, 10);
    if (c.metrics) {
      const days = c.metrics.daily.filter((d) => d.day >= a && d.day <= b);
      return {
        label: a,
        count: days.reduce((s, d) => s + d.count, 0),
        points: days.reduce((s, d) => s + d.points, 0),
      };
    }
    const completed = all.filter(
      (t) => t.completed_at && text(t, 'completed_at').slice(0, 10) >= a && text(t, 'completed_at').slice(0, 10) <= b,
    );
    return {
      label: a,
      count: completed.length,
      points: completed.reduce((s, t) => s + Number(t.estimate ?? 1), 0),
    };
  });

  const max = Math.max(1, ...weeks.map((w) => w.points));
  const totalPoints = weeks.reduce((s, w) => s + w.points, 0);
  const avgPoints = (totalPoints / 8).toFixed(1);
  const overallProgress = c.metrics
    ? { total: c.metrics.summary.non_cancelled, done: c.metrics.summary.done, percent: c.metrics.summary.percent }
    : progress(all);
  const statusTotal = c.metrics
    ? Object.values(c.metrics.status_counts).reduce((s, n) => s + n, 0)
    : c.data.tasks.filter((t) => list.some((p) => p.id === t.project_id) && !t.archived_at).length;
  const priorityTotal = c.metrics
    ? Object.values(c.metrics.priority_counts).reduce((s, n) => s + n, 0)
    : all.length;

  return (
    <section className="dashboard">
      <Title
        title={c.t('Estadísticas de desarrollo', 'Development analytics')}
        description={c.t('Métricas locales del espacio de trabajo activo.', 'Local metrics for the active workspace.')}
      />

      <div className="metric-grid">
        <div className="metric">
          <div className="metric-copy">
            <small>{c.t('Puntos (8 semanas)', 'Points (8 weeks)')}</small>
            <strong>{totalPoints}</strong>
          </div>
          <div className="metric-icon accent">
            <BarChart3 size={18} />
          </div>
        </div>
        <div className="metric">
          <div className="metric-copy">
            <small>{c.t('Media semanal', 'Weekly average')}</small>
            <strong>{avgPoints} pt</strong>
          </div>
          <div className="metric-icon info">
            <Clock size={18} />
          </div>
        </div>
        <div className="metric">
          <div className="metric-copy">
            <small>{c.t('Tasa de finalización', 'Completion rate')}</small>
            <strong>{overallProgress.percent === null ? '—' : `${overallProgress.percent}%`}</strong>
          </div>
          <div className="metric-icon success">
            <CheckCircle2 size={18} />
          </div>
        </div>
      </div>

      <div className="module">
        <div className="spread">
          <h2>
            <BarChart3 size={17} /> {c.t('Velocidad: últimas 8 semanas', 'Velocity: last 8 weeks')}
          </h2>
          <small className="muted">{c.t('1 punto por defecto si no hay estimación', '1 pt default when unestimated')}</small>
        </div>
        <div className="bar-chart">
          {weeks.map((w) => (
            <div key={w.label} title={`${w.label}: ${w.points} pt (${w.count} ${c.t('tareas', 'tasks')})`}>
              <strong className="tabular">{w.points}</strong>
              <div className="bar-column" style={{ height: `${Math.max(4, (w.points / max) * 140)}px` }} />
              <small className="tabular">{w.label.slice(5)}</small>
              <small className="muted tabular">
                {w.count} {c.t('t.', 't.')}
              </small>
            </div>
          ))}
        </div>
      </div>

      <div className="module section-space">
        <h2>{c.t('Progreso por proyecto', 'Progress by project')}</h2>
        {list.map((p) => (
          <div key={p.id} className="section-space">
            <div className="spread" style={{ marginBottom: 4 }}>
              <strong style={{ display: 'inline-flex', alignItems: 'center' }}>
                <span className="color-dot" style={{ background: text(p, 'color') }} />
                {p.name}
              </strong>
              <StatusBadge value={text(p, 'status')} />
            </div>
            <Progress
              rows={all.filter((t) => t.project_id === p.id)}
              columns={c.data.project_columns.filter((column) => column.project_id === p.id)}
              stats={c.metrics?.projects.find((m) => m.project_id === p.id)}
            />
          </div>
        ))}
        {!list.length && <p className="muted">{c.t('No hay proyectos activos.', 'No active projects.')}</p>}
      </div>

      <div className="two-col section-space">
        <div className="module">
          <h2>{c.t('Distribución de estados', 'Status distribution')}</h2>
          {statuses.map((s) => {
            const count = c.metrics
              ? (c.metrics.status_counts[s] ?? 0)
              : c.data.tasks.filter(
                  (t) => list.some((p) => p.id === t.project_id) && !t.archived_at && t.status === s,
                ).length;
            const totalTasks = Math.max(1, statusTotal);
            return (
              <div key={s} style={{ marginTop: 10 }}>
                <div className="spread" style={{ marginBottom: 4 }}>
                  <StatusBadge value={s} />
                  <strong className="tabular">{count}</strong>
                </div>
                <div className="progress-track">
                  <div
                    style={{
                      width: `${(count / totalTasks) * 100}%`,
                      background: STATUS_DOT_COLOR[s],
                    }}
                  />
                </div>
              </div>
            );
          })}
        </div>

        <div className="module">
          <h2>{c.t('Distribución por prioridad', 'Priority distribution')}</h2>
          {priorities.map((pr) => {
            const count = c.metrics ? (c.metrics.priority_counts[pr] ?? 0) : all.filter((t) => t.priority === pr).length;
            const totalTasks = Math.max(1, priorityTotal);
            return (
              <div key={pr} style={{ marginTop: 10 }}>
                <div className="spread" style={{ marginBottom: 4 }}>
                  <PriorityBadge value={pr} />
                  <strong className="tabular">{count}</strong>
                </div>
                <div className="progress-track">
                  <div style={{ width: `${(count / totalTasks) * 100}%` }} />
                </div>
              </div>
            );
          })}
        </div>
      </div>
    </section>
  );
}

export function SearchView({ query }: { query: string }) {
  const c = useProduct();
  const navigate = useNavigate();
  const q = query.trim().toLowerCase();

  const projects = q
    ? c.projects.filter((p) => `${p.name} ${p.description} ${p.prefix}`.toLowerCase().includes(q))
    : [];
  const tasks = q
    ? c.data.tasks.filter(
        (t) =>
          c.projects.some((p) => p.id === t.project_id) &&
          `${t.title} ${t.description} ${t.number} ${c.projects.find((p) => p.id === t.project_id)?.prefix}-${String(t.number).padStart(3, '0')}`
            .toLowerCase()
            .includes(q),
      )
    : [];
  const docs = q
    ? c.data.documents.filter(
        (d) =>
          c.projects.some((p) => p.id === d.project_id) &&
          `${d.title} ${d.body}`.toLowerCase().includes(q),
      )
    : [];
  const cycles = q
    ? c.data.cycles.filter(
        (cy) =>
          c.projects.some((p) => p.id === cy.project_id) &&
          `${cy.name} ${cy.description}`.toLowerCase().includes(q),
      )
    : [];
  const milestones = q
    ? c.data.milestones.filter(
        (m) =>
          c.projects.some((p) => p.id === m.project_id) &&
          `${m.name} ${m.description} ${m.version ?? ''}`.toLowerCase().includes(q),
      )
    : [];

  const totalMatches = projects.length + tasks.length + docs.length + cycles.length + milestones.length;

  return (
    <section className="dashboard">
      <Title
        title={c.t('Búsqueda global', 'Global search')}
        description={
          q
            ? `${totalMatches} ${c.t('resultados para', 'results for')} "${query.trim()}"`
            : c.t('Busca proyectos, tareas, documentos, ciclos e hitos.', 'Search projects, tasks, documents, cycles and milestones.')
        }
      />

      {!q ? (
        <Empty message={c.t('Escribe en la barra superior o pulsa ⌘K para buscar.', 'Type in the top bar or press ⌘K to search.')} />
      ) : totalMatches === 0 ? (
        <Empty message={c.t('No se encontraron coincidencias.', 'No matching records found.')} />
      ) : (
        <div className="record-list" style={{ gap: 14 }}>
          {projects.length > 0 && (
            <div className="module">
              <h2>
                <FolderKanban size={16} /> {c.t('Proyectos', 'Projects')} ({projects.length})
              </h2>
              {projects.slice(0, 50).map((p) => (
                <div key={p.id} className="record-row">
                  <Search size={14} className="muted" />
                  <button
                    type="button"
                    className="text-button"
                    onClick={() => void c.selectProject(p.id).then(() => navigate('/project'))}
                  >
                    <strong>{p.name}</strong>
                  </button>
                  <span className="prefix-pill">{p.prefix}</span>
                  <StatusBadge value={text(p, 'status')} />
                </div>
              ))}
            </div>
          )}

          {tasks.length > 0 && (
            <div className="module">
              <h2>
                <ListChecks size={16} /> {c.t('Tareas', 'Tasks')} ({tasks.length})
              </h2>
              {tasks.slice(0, 100).map((t) => (
                <div key={t.id} className="record-row">
                  <button
                    type="button"
                    className="task-title"
                    onClick={() => c.edit({ table: 'tasks', row: t })}
                  >
                    <TaskTitle row={t} />
                  </button>
                  <PriorityBadge value={text(t, 'priority') || 'none'} />
                  <StatusBadge value={text(t, 'status')} />
                </div>
              ))}
            </div>
          )}

          {docs.length > 0 && (
            <div className="module">
              <h2>
                <BookOpen size={16} /> {c.t('Documentación', 'Documentation')} ({docs.length})
              </h2>
              {docs.slice(0, 50).map((d) => (
                <div key={d.id} className="record-row">
                  <FileText size={14} className="muted" />
                  <button
                    type="button"
                    className="text-button"
                    onClick={() =>
                      void c.selectProject(text(d, 'project_id')).then(() => navigate('/documents'))
                    }
                  >
                    <strong>{d.title}</strong>
                  </button>
                </div>
              ))}
            </div>
          )}

          {(cycles.length > 0 || milestones.length > 0) && (
            <div className="module">
              <h2>
                <CalendarRange size={16} /> {c.t('Ciclos e hitos', 'Cycles and milestones')} (
                {cycles.length + milestones.length})
              </h2>
              {cycles.map((cy) => (
                <div key={cy.id} className="record-row">
                  <CalendarRange size={14} className="muted" />
                  <button
                    type="button"
                    className="text-button"
                    onClick={() =>
                      void c.selectProject(text(cy, 'project_id')).then(() => navigate('/cycles'))
                    }
                  >
                    <strong>{cy.name}</strong>
                  </button>
                  <StatusBadge value={text(cy, 'status')} />
                </div>
              ))}
              {milestones.map((m) => (
                <div key={m.id} className="record-row">
                  <MapIcon size={14} className="muted" />
                  <button
                    type="button"
                    className="text-button"
                    onClick={() =>
                      void c.selectProject(text(m, 'project_id')).then(() => navigate('/roadmap'))
                    }
                  >
                    <strong>{m.name}</strong>
                  </button>
                  <StatusBadge value={text(m, 'status')} />
                </div>
              ))}
            </div>
          )}
        </div>
      )}
    </section>
  );
}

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
