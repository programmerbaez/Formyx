import { useEffect, useRef, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { GitBranch, Pencil } from 'lucide-react';
import { useProduct } from './context';
import { api, text } from './model';
import { McpPanel } from './McpPanel';
import { ProjectGuests } from './ProjectGuests';
import { TeamSync } from './TeamSync';
import { Title } from './viewShared';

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

