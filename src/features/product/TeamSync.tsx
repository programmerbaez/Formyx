import { useCallback, useEffect, useState } from 'react';
import { GitBranch, RefreshCw, ShieldCheck, Users } from 'lucide-react';
import { useProduct } from './context';
import { api } from './model';

type Team = { config: { repository: string; enabled: boolean; status: string; error: string | null; commit: string | null; synced_at: string | null } | null; members: { id: string; login: string }[] };
export function TeamSync({ project }: { project: string }) {
  const { t, refresh } = useProduct();
  const [state, setState] = useState<Team | null>(null);
  const [repo, setRepo] = useState('');
  const [login, setLogin] = useState('');
  const [consent, setConsent] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const load = useCallback(async () => setState(await api<Team>('team_status', { project })), [project]);
  useEffect(() => {
    void load().catch((e) => setError(String(e)));
    const id = window.setInterval(() => void load().catch(() => undefined), 15000);
    return () => window.clearInterval(id);
  }, [load]);
  const run = async (command: string, args: Record<string, unknown>) => {
    setBusy(true); setError('');
    try { await api(command, { project, ...args }); await refresh(); }
    catch (e) { setError(typeof e === 'object' && e !== null && 'message' in e ? String(e.message) : String(e)); }
    finally { await load().catch(() => undefined); setBusy(false); }
  };
  const config = state?.config;
  function resolve(resolution: 'local' | 'remote') {
    if (window.confirm(resolution === 'remote'
      ? t('¿Reemplazar los datos compartidos locales por los de GitHub? Se guardará una copia SQLite antes de aplicar los cambios.', 'Replace shared local data with GitHub data? A SQLite backup will be made first.')
      : t('¿Publicar tus datos locales en el repositorio privado, sustituyendo la versión compartida? La versión anterior quedará en el historial Git.', 'Publish your local data to the private repository, replacing the shared version? The previous version remains in Git history.'))) {
      void run('team_sync_now', { resolution });
    }
  }
  return <div className="module section-space">
    <h2><Users size={16}/> {t('Colaboración de proyecto', 'Project collaboration')}</h2>
    <p className="muted">{t('Sincroniza tareas, columnas, ciclos, hitos, documentos y colaboradores mediante GitHub. Los datos locales funcionan sin conexión.', 'Sync tasks, columns, cycles, milestones, documents and collaborators through GitHub. Local data works offline.')}</p>
    {!state ? <p role="status">{t('Cargando…', 'Loading…')}</p> : !config ? <form onSubmit={(e) => { e.preventDefault(); if (consent) void run('team_configure', { repository: repo }); }}>
      <label>{t('Repositorio privado de colaboración', 'Private collaboration repository')}<input placeholder="owner/project-formyx" value={repo} onChange={(e) => setRepo(e.target.value)} required /></label>
      <p className="muted">{t('Crea un repositorio privado con un commit inicial en GitHub. Si el código es público, usa un repositorio independiente. Instala allí la GitHub App con permiso Contents de lectura y escritura.', 'Create a private repository with an initial commit on GitHub. If code is public, use a separate repository. Install the GitHub App there with read/write Contents permission.')}</p>
      <label className="inline-check"><input type="checkbox" checked={consent} onChange={(e) => setConsent(e.target.checked)} />{t('Autorizo sincronizar los datos de este proyecto con el repositorio privado seleccionado.', 'I authorize syncing this project’s data with the selected private repository.')}</label>
      <button className="primary" disabled={busy || !consent || !repo.trim()} type="submit"><ShieldCheck size={14}/>{t('Activar colaboración', 'Enable collaboration')}</button>
    </form> : <>
      <div className="spread"><span className="path"><GitBranch size={14}/> {config.repository}</span><span className="pill">{config.enabled ? t('Activa', 'Active') : t('Pausada', 'Paused')}</span></div>
      <p className="muted">{t('Estado', 'Status')}: {config.status === 'ok' ? t('Sincronizado', 'Synced') : config.status === 'conflict' ? t('Conflicto', 'Conflict') : config.status === 'error' ? t('Error', 'Error') : t('Pendiente', 'Pending')}{config.synced_at ? ` · ${new Date(config.synced_at).toLocaleString()}` : ''}</p>
      {config.error && <p role="alert">{config.error}</p>}
      <div className="toolbar">
        <button type="button" disabled={busy || !config.enabled} onClick={() => void run('team_sync_now', { resolution: 'auto' })}><RefreshCw size={14}/>{t('Sincronizar ahora', 'Sync now')}</button>
        <button type="button" disabled={busy} onClick={() => void run('team_toggle', { enabled: !config.enabled })}>{config.enabled ? t('Pausar', 'Pause') : t('Reanudar', 'Resume')}</button>
        <button type="button" onClick={() => void run('team_open', { kind: 'access' })}>{t('Gestionar accesos en GitHub', 'Manage access on GitHub')}</button>
        {config.commit && <button type="button" onClick={() => void run('team_open', { kind: 'history' })}>{t('Historial de cambios', 'Change history')}</button>}
      </div>
      {config.status === 'conflict' && <div className="toolbar"><button type="button" disabled={busy || !config.enabled} onClick={() => resolve('remote')}>{t('Conservar versión remota', 'Keep remote version')}</button><button type="button" disabled={busy || !config.enabled} onClick={() => resolve('local')}>{t('Conservar versión local', 'Keep local version')}</button></div>}
    </>}
    <h3>{t('Equipo del proyecto', 'Project team')}</h3>
    <p className="muted">{t('Esta lista identifica al equipo; el propietario debe conceder acceso al repositorio privado en GitHub. Añadir un nombre aquí no concede permisos.', 'This list identifies the team; the owner must grant access to the private repository on GitHub. Adding a name here does not grant access.')}</p>
    <form className="toolbar" onSubmit={(e) => { e.preventDefault(); void run('team_member', { login, remove: false }).then(() => setLogin('')); }}>
      <input aria-label={t('Usuario GitHub', 'GitHub username')} placeholder="usuario-github" value={login} onChange={(e) => setLogin(e.target.value)} required />
      <button type="submit" disabled={busy || !login.trim()}>{t('Añadir colaborador', 'Add collaborator')}</button>
    </form>
    {state?.members.map((m) => <div className="record-row" key={m.id}><span>@{m.login}</span><button type="button" disabled={busy} onClick={() => void run('team_member', { login: m.login, remove: true })}>{t('Quitar de la lista', 'Remove from list')}</button></div>)}
    {error && <p role="alert" className="error-banner">{error}</p>}
  </div>;
}
