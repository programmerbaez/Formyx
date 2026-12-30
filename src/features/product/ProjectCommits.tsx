import { useEffect, useRef, useState } from 'react';
import { GitCommit, X } from 'lucide-react';
import { useProduct } from './context';
import { commitPanelKeys, commitPanelWidth } from './commitPanelPreferences';
import { api, text } from './model';

export function ProjectCommitsPanel({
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

