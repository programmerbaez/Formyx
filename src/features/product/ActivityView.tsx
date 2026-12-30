import { useEffect, useMemo, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { ArrowRight, CheckCircle2, Clock, FileText, FolderKanban, GitCommit, ListChecks, Pencil, Plus, Trash2 } from 'lucide-react';
import { useProduct } from './context';
import { api, text } from './model';
import { workspaceActivity, type ActivityEvent, type ActivityKind, type ActivityPage } from './activity';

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

