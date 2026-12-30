import { useCallback, useEffect, useState, type FormEvent } from 'react';
import { RefreshCw, ShieldCheck, Users } from 'lucide-react';
import { useProduct } from './context';
import { api } from './model';

type Repository = { full_name: string; url: string; is_private: boolean };
type Guest = {
  id: string; member_id: string; login: string; permission: string; role: string;
  status: string; source: string; last_synced_at: string | null;
  created_at: string; updated_at: string; member_name: string; member_login: string | null;
};
type HistoryItem = {
  id: string; guest_id: string | null; login: string; action: string;
  previous_permission: string | null; permission: string | null;
  previous_role: string | null; role: string | null;
  actor: string; source: string; created_at: string;
};
type GuestState = { repository: Repository | null; guests: Guest[]; history: HistoryItem[] };

function message(e: unknown) {
  return typeof e === 'object' && e !== null && 'message' in e ? String(e.message) : String(e);
}

export function ProjectGuests({ project }: { project: string }) {
  const { t, word, refresh } = useProduct();
  const [state, setState] = useState<GuestState | null>(null);
  const [login, setLogin] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');

  const load = useCallback(async () => {
    setState(await api<GuestState>('guests_state', { project }));
  }, [project]);

  useEffect(() => {
    let active = true;
    const tick = () => api<GuestState>('guests_state', { project })
      .then((next) => { if (active) setState(next); })
      .catch((e) => { if (active) setError(message(e)); });
    void tick();
    const id = window.setInterval(tick, 15000);
    return () => { active = false; window.clearInterval(id); };
  }, [project]);

  const actionLabel = (action: string) => action === 'added'
    ? t('Agregado', 'Added')
    : action === 'updated'
      ? t('Permiso actualizado', 'Permission updated')
      : action === 'removed'
        ? t('Retirado', 'Removed')
        : action === 'restored'
          ? t('Restaurado', 'Restored')
          : action;

  async function sync() {
    setBusy(true); setError(''); setNotice('');
    try {
      const result = await api<{ added: number; updated: number; restored: number; removed: number; unchanged: number; total: number }>('guests_sync', { project });
      setNotice(t(
        `Sincronizados ${result.total} colaboradores: ${result.added} nuevos, ${result.updated} actualizados, ${result.restored} restaurados, ${result.removed} retirados.`,
        `Synced ${result.total} collaborators: ${result.added} added, ${result.updated} updated, ${result.restored} restored, ${result.removed} removed.`,
      ));
      await refresh();
      await load();
    } catch (e) { setError(message(e)); }
    finally { setBusy(false); }
  }

  async function add(event: FormEvent) {
    event.preventDefault();
    if (!login.trim()) return;
    setBusy(true); setError(''); setNotice('');
    try {
      const result = await api<{ login: string; permission: string; role: string; status: string }>('guests_add', { project, login });
      setNotice(t(
        `@${result.login} está permitido en el repositorio (${result.permission} → ${word(result.role)}).`,
        `@${result.login} is allowed in the repository (${result.permission} → ${word(result.role)}).`,
      ));
      setLogin('');
      await refresh();
      await load();
    } catch (e) { setError(message(e)); }
    finally { setBusy(false); }
  }

  async function remove(guest: Guest) {
    if (!window.confirm(t(
      `¿Quitar a @${guest.login} de los invitados de este proyecto en Formyx? No revoca su acceso en GitHub y conserva sus tareas asignadas.`,
      `Remove @${guest.login} from this project's guests in Formyx? This does not revoke GitHub access and keeps assigned tasks.`,
    ))) return;
    setBusy(true); setError(''); setNotice('');
    try {
      const result = await api<{ login: string; removed: boolean }>('guests_remove', { project, login: guest.login });
      setNotice(result.removed
        ? t(`@${guest.login} retirado de los invitados de Formyx.`, `@${guest.login} removed from Formyx guests.`)
        : t(`@${guest.login} no estaba activo en este proyecto.`, `@${guest.login} was not active in this project.`));
      await refresh();
      await load();
    } catch (e) { setError(message(e)); }
    finally { setBusy(false); }
  }

  function openGitHub(kind: 'access' | 'repo') {
    setError('');
    void api('guests_open', { project, kind }).catch((e) => setError(message(e)));
  }

  return <div className="module section-space">
    <div className="spread">
      <h2><Users size={16}/> {t('Invitados del repositorio', 'Repository guests')}</h2>
      {state?.repository && <span className="pill">{state.repository.full_name}</span>}
    </div>
    <p className="muted">{t(
      'Usuarios permitidos en el repositorio original de GitHub. Formyx consulta sus permisos (solo lectura), los migra a responsables locales asignables a tareas y guarda aquí el historial de modificaciones.',
      'Users allowed in the original GitHub repository. Formyx reads their permissions (read-only), migrates them to local task assignees and keeps the modification history here.',
    )}</p>
    {!state ? <p role="status" aria-live="polite">{t('Cargando…', 'Loading…')}</p> : <>
      {state.repository ? <>
        <div className="toolbar">
          <button type="button" disabled={busy} onClick={() => void sync()}><RefreshCw size={14}/>{t('Sincronizar con GitHub', 'Sync with GitHub')}</button>
          <button type="button" disabled={busy} onClick={() => openGitHub('access')}><ShieldCheck size={14}/>{t('Gestionar accesos en GitHub', 'Manage access on GitHub')}</button>
        </div>
        <form className="toolbar" onSubmit={(e) => { void add(e); }}>
          <input aria-label={t('Usuario GitHub', 'GitHub username')} placeholder="usuario-github" value={login} onChange={(e) => setLogin(e.target.value)} required />
          <button type="submit" disabled={busy || !login.trim()}>{t('Agregar invitado', 'Add guest')}</button>
        </form>
        <p className="muted">{t(
          'Para agregar a alguien, primero debe estar permitido en el repositorio original de GitHub. Formyx no modifica permisos en GitHub.',
          'To add someone, they must first be allowed in the original GitHub repository. Formyx does not change permissions on GitHub.',
        )}</p>
      </> : <p className="muted">{t(
        'Vincula el proyecto a un repositorio de GitHub para consultar y agregar invitados.',
        'Link the project to a GitHub repository to check and add guests.',
      )}</p>}
      <h3>{t('Invitados permitidos', 'Allowed guests')}</h3>
      {state.guests.length === 0 ? <p className="muted">{t(
        'Sin invitados registrados. Sincroniza con GitHub o agrega un usuario permitido.',
        'No guests recorded. Sync with GitHub or add an allowed username.',
      )}</p> : state.guests.map((guest) => <div className="record-row" key={guest.id}>
        <div className="spread">
          <span>@{guest.login}</span>
          <span className="tags">
            <span className="pill">{guest.permission}</span>
            <span className="pill">{word(guest.role)}</span>
            <span className="pill">{guest.status === 'active' ? t('Activo', 'Active') : t('Retirado', 'Removed')}</span>
          </span>
        </div>
        {guest.status === 'active' && <button type="button" disabled={busy} onClick={() => void remove(guest)}>{t('Quitar de Formyx', 'Remove from Formyx')}</button>}
      </div>)}
      <p className="muted">{t(
        'Quitar un invitado en Formyx no revoca su acceso en GitHub ni elimina sus tareas asignadas. Si sigue siendo colaborador, volver a sincronizar o agregarlo lo restaura.',
        'Removing a guest in Formyx does not revoke GitHub access or delete assigned tasks. If they remain a collaborator, syncing or adding them again restores them.',
      )}</p>
      <div className="spread section-space">
        <h3>{t('Historial de modificaciones', 'Modification history')}</h3>
        <button type="button" disabled={busy} onClick={() => { setError(''); void load().catch((e) => setError(message(e))); }}><RefreshCw size={14}/>{t('Actualizar', 'Refresh')}</button>
      </div>
      {state.history.length === 0 ? <p className="muted">{t('Sin modificaciones registradas.', 'No modifications recorded.')}</p> : state.history.map((item) => <div className="record-row" key={item.id}>
        <div className="spread">
          <span><strong>@{item.login}</strong> · {actionLabel(item.action)}</span>
          <small>{new Date(item.created_at).toLocaleString()}</small>
        </div>
        <div className="muted">{t('Permiso', 'Permission')}: {item.previous_permission ?? '—'} → {item.permission ?? '—'} · {t('Rol', 'Role')}: {item.previous_role ? word(item.previous_role) : '—'} → {item.role ? word(item.role) : '—'}</div>
        <small className="muted">{t('Actor', 'Actor')}: @{item.actor} · {item.source === 'sync' ? t('Sincronización', 'Sync') : t('Manual', 'Manual')}</small>
      </div>)}
    </>}
    {notice && <p role="status" aria-live="polite">{notice}</p>}
    {error && <p role="alert" className="error-banner" aria-live="assertive" aria-atomic="true">{error}</p>}
  </div>;
}
