import { useState } from 'react';
import { api } from './model';
import { useProduct } from './context';

type Invitation = { id: number; repository: string; inviter: string; permissions: string };
export function TeamInvitations() {
  const { t } = useProduct();
  const [items, setItems] = useState<Invitation[]>([]);
  const [loaded, setLoaded] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const load = async () => {
    setBusy(true); setError('');
    try { setItems(await api<Invitation[]>('team_invitations')); setLoaded(true); }
    catch (e) { setError(String(typeof e === 'object' && e !== null && 'message' in e ? e.message : e)); }
    finally { setBusy(false); }
  };
  const respond = async (item: Invitation, accept: boolean) => {
    if (!window.confirm(t(`¿${accept ? 'Aceptar' : 'Rechazar'} invitación a ${item.repository}?`, `${accept ? 'Accept' : 'Decline'} invitation to ${item.repository}?`))) return;
    setBusy(true); setError(''); setNotice('');
    try {
      await api('team_invitation_respond', { invitation: item.id, accept });
      setItems((old) => old.filter((i) => i.id !== item.id));
      setNotice(accept ? t('Invitación aceptada. Importa el repositorio de código y configura el destino privado compartido.', 'Invitation accepted. Import the code repository and configure the shared private destination.') : t('Invitación rechazada.', 'Invitation declined.'));
    } catch (e) { setError(String(typeof e === 'object' && e !== null && 'message' in e ? e.message : e)); }
    finally { setBusy(false); }
  };
  return <div className="module section-space">
    <div className="spread"><h3>{t('Invitaciones de colaboración', 'Collaboration invitations')}</h3><button type="button" disabled={busy} onClick={() => void load()}>{t('Consultar invitaciones', 'Check invitations')}</button></div>
    <p className="muted">{t('Invitaciones privadas de la cuenta GitHub conectada. Requiere Administration de lectura/escritura en la GitHub App.', 'Private invitations for the connected GitHub account. Requires Administration read/write in the GitHub App.')}</p>
    {loaded && items.length === 0 && <p>{t('No hay invitaciones pendientes.', 'No pending invitations.')}</p>}
    {items.map((item) => <div className="record-row" key={item.id}><span>{item.repository} · @{item.inviter} · {item.permissions}</span><div className="toolbar"><button type="button" className="primary" disabled={busy} onClick={() => void respond(item, true)}>{t('Aceptar', 'Accept')}</button><button type="button" disabled={busy} onClick={() => void respond(item, false)}>{t('Rechazar', 'Decline')}</button></div></div>)}
    {notice && <p role="status" aria-live="polite">{notice}</p>}
    {error && <p role="alert" className="error-banner" aria-live="assertive" aria-atomic="true">{error}</p>}
  </div>;
}
