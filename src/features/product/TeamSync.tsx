import { useCallback, useEffect, useState } from 'react';
import { GitBranch, RefreshCw, ShieldCheck, Users } from 'lucide-react';
import { useProduct } from './context';
import { api } from './model';

type Team = { config: { repository: string; enabled: boolean; status: string; error: string | null; commit: string | null; synced_at: string | null; share_analysis: boolean; conflicts: string[] } | null; members: { id: string; login: string }[] };
export function TeamSync({ project }: { project: string }) {
  const { t, refresh } = useProduct();
  const [state, setState] = useState<Team | null>(null);
  const [repo, setRepo] = useState('');
  const [login, setLogin] = useState('');
  const [history, setHistory] = useState<{ sha: string; actor: string; occurred_at: string; message: string }[]>([]);
  const [historyFilter, setHistoryFilter] = useState('');
  const [notice, setNotice] = useState('');
  const [consent, setConsent] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const load = useCallback(async () => {
    const [team, events] = await Promise.all([api<Team>('team_status', { project }), api<typeof history>('team_history', { project })]);
    setState(team); setHistory(events);
  }, [project]);
  useEffect(() => {
    void load().catch((e) => setError(String(e)));
    const id = window.setInterval(() => void load().catch(() => undefined), 15000);
    return () => window.clearInterval(id);
  }, [load]);
  const run = async (command: string, args: Record<string, unknown>) => {
    setBusy(true); setError('');
    try { const result = await api<{ status?: string } | null>(command, { project, ...args }); await refresh();
      if (command === 'team_sync_now') window.dispatchEvent(new Event('formyx:team-sync'));
      if (command === 'team_invite') { setNotice(result?.status === 'already_member' ? t('El usuario ya tiene acceso.', 'User already has access.') : t('Invitación enviada. El destinatario debe aceptarla.', 'Invitation sent. The recipient must accept.')); setLogin(''); }
    }
    catch (e) { setError(typeof e === 'object' && e !== null && 'message' in e ? String(e.message) : String(e)); }
    finally { await load().catch(() => undefined); setBusy(false); }
  };
  const config = state?.config;
  function resolve(resolution: 'local' | 'remote' | 'merge_local' | 'merge_remote') {
    const onlyFields = resolution.startsWith('merge_');
    if (window.confirm(onlyFields
      ? t('¿Fusionar las modificaciones independientes y resolver solamente los campos incompatibles con la versión elegida?', 'Merge independent edits and resolve only conflicting fields using the chosen version?')
      : resolution === 'remote'
      ? t('¿Reemplazar los datos compartidos locales por los de GitHub? Se guardará una copia SQLite antes de aplicar los cambios.', 'Replace shared local data with GitHub data? A SQLite backup will be made first.')
      : t('¿Publicar tus datos locales en el repositorio privado, sustituyendo la versión compartida? La versión anterior quedará en el historial Git.', 'Publish your local data to the private repository, replacing the shared version? The previous version remains in Git history.'))) {
      void run('team_sync_now', { resolution });
    }
  }
  return <div className="module section-space">
    <h2><Users size={16}/> {t('Colaboración de proyecto', 'Project collaboration')}</h2>
    <p className="muted">{t('Sincroniza tareas, columnas, ciclos, hitos, documentos y colaboradores mediante GitHub. Los datos locales funcionan sin conexión.', 'Sync tasks, columns, cycles, milestones, documents and collaborators through GitHub. Local data works offline.')}</p>
    {!state ? <p role="status" aria-live="polite">{t('Cargando…', 'Loading…')}</p> : !config ? <form onSubmit={(e) => { e.preventDefault(); if (consent) void run('team_configure', { repository: repo }); }}>
      <label>{t('Repositorio privado de colaboración', 'Private collaboration repository')}<input placeholder="owner/project-formyx" value={repo} onChange={(e) => setRepo(e.target.value)} required /></label>
      <p className="muted">{t('Crea un repositorio privado con un commit inicial en GitHub. Si el código es público, usa un repositorio independiente. Instala allí la GitHub App con permiso Contents de lectura y escritura.', 'Create a private repository with an initial commit on GitHub. If code is public, use a separate repository. Install the GitHub App there with read/write Contents permission.')}</p>
      <label className="inline-check"><input type="checkbox" checked={consent} onChange={(e) => setConsent(e.target.checked)} />{t('Autorizo sincronizar los datos de este proyecto con el repositorio privado seleccionado.', 'I authorize syncing this project’s data with the selected private repository.')}</label>
      <button className="primary" disabled={busy || !consent || !repo.trim()} type="submit"><ShieldCheck size={14}/>{t('Activar colaboración', 'Enable collaboration')}</button>
    </form> : <>
      <div className="spread"><span className="path"><GitBranch size={14}/> {config.repository}</span><span className="pill">{config.enabled ? t('Activa', 'Active') : t('Pausada', 'Paused')}</span></div>
      <p className="muted">{t('Estado', 'Status')}: {config.status === 'ok' ? t('Sincronizado', 'Synced') : config.status === 'conflict' ? t('Conflicto', 'Conflict') : config.status === 'error' ? t('Error', 'Error') : t('Pendiente', 'Pending')}{config.synced_at ? ` · ${new Date(config.synced_at).toLocaleString()}` : ''}</p>
      {config.error && <p role="alert" aria-live="assertive" aria-atomic="true">{config.error}</p>}
      {config.conflicts?.length > 0 && <ul>{config.conflicts.map((field) => <li key={field}><code>{field}</code></li>)}</ul>}
      <label className="inline-check"><input type="checkbox" checked={config.share_analysis} disabled={busy} onChange={(event) => {
        if (!event.target.checked || window.confirm(t('¿Publicar los informes Wiki y Arquitectura generados desde el repositorio GitHub vinculado? Los análisis de carpetas locales no se publicarán.', 'Publish Wiki and Architecture generated from the linked GitHub repository? Local-folder analyses will not be published.'))) {
          void run('team_share_analysis', { enabled: event.target.checked });
        }
      }}/>{t('Compartir mis informes Wiki y Arquitectura de GitHub', 'Share my GitHub Wiki and Architecture reports')}</label>
      <p className="muted">{t('Se reciben informes compartidos incluso si no publicas los tuyos. Desactivar la opción no borra el historial remoto.', 'Shared reports are received even if you do not publish yours. Disabling does not erase remote history.')}</p>
      <div className="toolbar">
        <button type="button" disabled={busy || !config.enabled} onClick={() => void run('team_sync_now', { resolution: 'auto' })}><RefreshCw size={14}/>{t('Sincronizar ahora', 'Sync now')}</button>
        <button type="button" disabled={busy} onClick={() => void run('team_toggle', { enabled: !config.enabled })}>{config.enabled ? t('Pausar', 'Pause') : t('Reanudar', 'Resume')}</button>
        <button type="button" onClick={() => void run('team_open', { kind: 'access' })}>{t('Gestionar accesos en GitHub', 'Manage access on GitHub')}</button>
        {config.commit && <button type="button" onClick={() => void run('team_open', { kind: 'history' })}>{t('Historial de cambios', 'Change history')}</button>}
      </div>
      {config.status === 'conflict' && <div className="toolbar"><button type="button" disabled={busy || !config.enabled} onClick={() => resolve('merge_local')}>{t('Fusionar: priorizar campos locales', 'Merge: prefer local fields')}</button><button type="button" disabled={busy || !config.enabled} onClick={() => resolve('merge_remote')}>{t('Fusionar: priorizar campos remotos', 'Merge: prefer remote fields')}</button><button type="button" disabled={busy || !config.enabled} onClick={() => resolve('remote')}>{t('Conservar versión remota', 'Keep remote version')}</button><button type="button" disabled={busy || !config.enabled} onClick={() => resolve('local')}>{t('Conservar versión local', 'Keep local version')}</button></div>}
    </>}
    <h3>{t('Equipo del proyecto', 'Project team')}</h3>
    <p className="muted">{t('Invita a usuarios al repositorio privado de sincronización desde Formyx. Necesitas permisos de administración; la invitación no concede acceso hasta ser aceptada. Los invitados permitidos en el repositorio original de GitHub se gestionan en «Invitados del repositorio».', 'Invite users to the private sync repository from Formyx. Admin permissions are required; access is granted after acceptance. Guests allowed in the original GitHub repository are managed in “Repository guests”.')}</p>
    <form className="toolbar" onSubmit={(e) => { e.preventDefault(); if (config && window.confirm(t(`¿Invitar a @${login} con acceso de escritura a ${config.repository}?`, `Invite @${login} with write access to ${config.repository}?`))) { setNotice(''); void run('team_invite', { login }); } }}>
      <input aria-label={t('Usuario GitHub', 'GitHub username')} placeholder="usuario-github" value={login} onChange={(e) => setLogin(e.target.value)} required />
      <button type="submit" disabled={busy || !login.trim() || !config}>{t('Enviar invitación', 'Send invitation')}</button>
    </form>
    {state?.members.map((m) => <div className="record-row" key={m.id}><span>@{m.login}</span><button type="button" disabled={busy} onClick={() => void run('team_member', { login: m.login, remove: true })}>{t('Quitar de la lista', 'Remove from list')}</button></div>)}
    {notice && <p role="status" aria-live="polite">{notice}</p>}
    <div className="spread section-space"><h3>{t('Historial compartido', 'Shared history')}</h3><button type="button" disabled={busy || !config} onClick={() => void run('team_refresh_history', {})}><RefreshCw size={14}/>{t('Actualizar historial', 'Refresh history')}</button></div>
    <p className="muted">{t('Autor GitHub, fecha y cambios publicados por sincronización. Disponible sin conexión después de descargarlo.', 'GitHub author, date and changes published by sync. Available offline after download.')}</p>
    <label>{t('Filtrar por usuario o cambio', 'Filter by user or change')}<input value={historyFilter} onChange={(e) => setHistoryFilter(e.target.value)}/></label>
    {history.filter((e) => `${e.actor} ${e.message}`.toLowerCase().includes(historyFilter.toLowerCase())).map((event) => <details className="record-row" key={event.sha}><summary><strong>{event.actor === 'unknown' ? t('Autor no identificado', 'Unknown author') : `@${event.actor}`}</strong> · {event.message.split('\n')[0]} · <small>{event.occurred_at ? new Date(event.occurred_at).toLocaleString() : ''} · {event.sha.slice(0, 7)}</small></summary><pre style={{ whiteSpace: 'pre-wrap', overflowWrap: 'anywhere' }}>{event.message.split('\n').slice(1).join('\n') || t('No hay detalle adicional registrado.', 'No additional detail recorded.')}</pre></details>)}
    {history.length === 0 && <p className="muted">{t('No hay historial descargado.', 'No history downloaded.')}</p>}
    {error && <p role="alert" className="error-banner" aria-live="assertive" aria-atomic="true">{error}</p>}
  </div>;
}
