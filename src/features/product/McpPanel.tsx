import { useEffect, useState } from 'react';
import { api } from './model';
import { useProduct } from './context';

type Config = { command: string; args: string[] };
type Flags = { enabled: boolean; direct_write: boolean; remote_enabled: boolean; remote_write: boolean };
type Proposal = { id: string; action: string; client: string; status: string; created_at: string; payload: Record<string, unknown>; result_id?: string };
type State = Flags & { config: Config; remote_config: Config; proposals: Proposal[] };
export function McpPanel({ project }: { project: string }) {
  const c = useProduct();
  const [state, setState] = useState<State>();
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const [copied, setCopied] = useState('');
  const [history, setHistory] = useState(false);
  const reload = async () => setState(await api<State>('mcp_state', { project }));
  useEffect(() => {
    let active = true;
    const load = () => {
      void api<State>('mcp_state', { project }).then((value) => { if (active) setState(value); }).catch((e) => { if (active) setError(String(e)); });
    };
    load();
    const timer = window.setInterval(() => { if (!document.hidden) load(); }, 10000);
    return () => { active = false; window.clearInterval(timer); };
  }, [project]);
  const update = async (flags: Flags) => {
    setBusy(true);
    setError('');
    try {
      await api('mcp_set_enabled', { project, enabled: flags.enabled, directWrite: flags.direct_write, remoteEnabled: flags.remote_enabled, remoteWrite: flags.remote_write });
      await reload();
    } catch (e) { setError(String(e)); } finally { setBusy(false); }
  };
  const review = async (proposal: string, approve: boolean) => {
    setBusy(true);
    setError('');
    try {
      await api('mcp_review', { project, proposal, approve });
      await reload();
      await c.refresh();
    } catch (e) { setError(String(e)); } finally { setBusy(false); }
  };
  const copy = async (config: Config, remote: boolean) => {
    try {
      await navigator.clipboard.writeText(JSON.stringify(remote ? config : { mcpServers: { formyx: config } }, null, 2));
      setCopied(remote ? 'remote' : 'local');
    } catch { setError(c.t('No se pudo copiar; selecciona el texto de configuración.', 'Could not copy; select the configuration text.')); }
  };
  const actionName: Record<string, string> = {
    create_task: c.t('Crear tarea de mejora', 'Create improvement task'),
    update_task: c.t('Editar tarea', 'Edit task'),
    add_checklist: c.t('Agregar ítem o criterio', 'Add item or criterion'),
    update_checklist: c.t('Actualizar ítem o criterio', 'Update item or criterion'),
    link_commit: c.t('Vincular commit', 'Link commit'),
    create_cycle: c.t('Crear ciclo o sprint', 'Create cycle or sprint'),
    update_cycle: c.t('Editar ciclo o sprint', 'Edit cycle or sprint'),
    set_task_cycle: c.t('Asignar tarea a ciclo', 'Assign task to cycle'),
  };
  return <div className="module section-space">
    <h2>MCP · {c.t('Asistentes de IA', 'AI assistants')}</h2>
    <p className="muted">{c.t('Autoriza herramientas de IA para este proyecto. Las credenciales de GitHub nunca se comparten. Los datos consultados pueden enviarse al proveedor de IA.', 'Authorize AI tools for this project. GitHub credentials are never shared. Queried data may be sent to the AI provider.')}</p>
    {error && <p role="alert" aria-live="assertive" aria-atomic="true" className="error-banner">{error}</p>}
    <div className="sr-only" role="status" aria-live="polite" aria-atomic="true">
      {copied ? c.t('Configuración copiada al portapapeles.', 'Configuration copied to clipboard.') : ''}
    </div>
    {!state ? <button type="button" onClick={() => void reload().catch((e) => setError(String(e)))}>{c.t('Cargar configuración', 'Load settings')}</button> : <>
      <div className="mcp-permissions">
        <label><input type="checkbox" checked={state.enabled} disabled={busy} onChange={(e) => void update({ ...state, enabled: e.target.checked })} />{c.t('Permitir conexión local y propuestas', 'Allow local connection and proposals')}</label>
        <label><input type="checkbox" checked={state.direct_write} disabled={busy || !state.enabled} onChange={(e) => void update({ ...state, direct_write: e.target.checked })} />{c.t('Permitir escritura directa local', 'Allow direct local writes')}</label>
        <label><input type="checkbox" checked={state.remote_enabled} disabled={busy || !state.enabled} onChange={(e) => void update({ ...state, remote_enabled: e.target.checked })} />{c.t('Permitir acceso remoto autenticado', 'Allow authenticated remote access')}</label>
        <label><input type="checkbox" checked={state.remote_write} disabled={busy || !state.enabled || !state.remote_enabled} onChange={(e) => void update({ ...state, remote_write: e.target.checked })} />{c.t('Permitir escritura directa remota', 'Allow direct remote writes')}</label>
      </div>
      {(state.direct_write || state.remote_write) && <p className="muted">{c.t('La escritura directa aplica cambios sin aprobación individual. Cada cambio queda registrado en la tarea. Desactiva el permiso para revocarlo.', 'Direct writes apply changes without individual approval. Each change is audited on the task. Disable the permission to revoke it.')}</p>}
      {state.enabled && <details className="section-space">
        <summary>{c.t('Configuración de clientes locales (Claude, Gemini CLI, Codex)', 'Local client configuration (Claude, Gemini CLI, Codex)')}</summary>
        <pre className="mcp-config">{JSON.stringify({ mcpServers: { formyx: state.config } }, null, 2)}</pre>
        <button type="button" onClick={() => void copy(state.config, false)}>{copied === 'local' ? c.t('Copiado', 'Copied') : c.t('Copiar JSON', 'Copy JSON')}</button>
      </details>}
      {state.remote_enabled && <details className="section-space">
        <summary>{c.t('Configuración del servicio remoto / túnel seguro', 'Remote service / secure tunnel configuration')}</summary>
        <p className="muted">{c.t('Activar este permiso no publica un servidor. Configura un túnel autenticado o el adaptador HTTPS documentado en el repositorio. No compartas este archivo de configuración con terceros.', 'Enabling this permission does not publish a server. Configure an authenticated tunnel or the HTTPS adapter documented in the repository. Do not share this configuration file with third parties.')}</p>
        <pre className="mcp-config">{JSON.stringify(state.remote_config, null, 2)}</pre>
        <button type="button" onClick={() => void copy(state.remote_config, true)}>{copied === 'remote' ? c.t('Copiado', 'Copied') : c.t('Copiar configuración remota', 'Copy remote configuration')}</button>
      </details>}
      <div className="actions section-space">
        <h3>{c.t('Propuestas pendientes', 'Pending proposals')} ({state.proposals.filter((p) => p.status === 'pending').length})</h3>
        <button type="button" disabled={busy} onClick={() => void reload().catch((e) => setError(String(e)))}>{c.t('Actualizar', 'Refresh')}</button>
        <button type="button" aria-expanded={history} aria-controls="mcp-proposals" onClick={() => setHistory(!history)}>{history ? c.t('Ocultar historial', 'Hide history') : c.t('Ver historial', 'Show history')}</button>
      </div>
      <div id="mcp-proposals">
        {state.proposals.filter((p) => history || p.status === 'pending').map((p) => <article key={p.id} className="mcp-proposal">
          <strong>{actionName[p.action] ?? p.action}</strong>
          <p className="muted">{p.client} · {new Date(p.created_at).toLocaleString()} · {p.status === 'pending' ? c.t('Pendiente', 'Pending') : p.status === 'approved' ? c.t('Aplicada', 'Applied') : c.t('Rechazada', 'Rejected')}</p>
          <pre className="mcp-config">{JSON.stringify(p.payload, null, 2)}</pre>
          {p.status === 'pending' && <div className="actions">
            <button type="button" className="primary" disabled={busy || !state.enabled} onClick={() => void review(p.id, true)}>{c.t('Aprobar', 'Approve')}</button>
            <button type="button" disabled={busy} onClick={() => void review(p.id, false)}>{c.t('Rechazar', 'Reject')}</button>
          </div>}
          {p.result_id && (p.action === 'create_cycle' || p.action === 'update_cycle'
            ? <span className="muted">{c.t('Ciclo', 'Cycle')}: {p.result_id}</span>
            : <button type="button" onClick={() => c.openTask(p.result_id!)}>{c.t('Ver tarea', 'View task')}</button>)}
        </article>)}
        {!state.proposals.some((p) => history || p.status === 'pending') && <p className="muted">{c.t('No hay propuestas.', 'No proposals.')}</p>}
      </div>
    </>}
  </div>;
}
