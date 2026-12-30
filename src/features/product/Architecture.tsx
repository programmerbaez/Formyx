import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { api, errorText } from './model';
import { Link } from 'react-router-dom';
import { structuralLayout } from './architectureLayout';
import { useProduct } from './context';
import { MermaidPreview } from './MermaidPreview';

type Graph = {
  project: string;
  revision: string;
  engine: string;
  providers: { id: string; available: boolean; metadata: unknown }[];
  nodes: { id: string; label: string; kind: string; file?: string; line?: number; evidence?: string }[];
  edges: { from: string; to: string; relation: string; evidence?: string }[];
  unavailable_relations: string[];
};
type Result = { graph: Graph; mermaid: string };

export function Architecture() {
  const { project, t, data } = useProduct();
  const projectId = project?.id;
  const wikiPath = projectId ? `/projects/${encodeURIComponent(projectId)}/wiki` : '/wiki';
  type External = { provider: string; project: string; revision: string | null; fetchedAt: string; formatVersion: number; source: string; repository: string; diagramUrl: string | null; githubUrl: string | null; limitations: string[]; summary: string; components: string[]; relationships: string[]; explanations: string[]; mermaid: string | null };
  const [external, setExternal] = useState<External | null>(null);
  const [consent, setConsent] = useState(false);
  const [provider, setProvider] = useState('local_static');
  const [externalError, setExternalError] = useState('');
  const [repo, setRepo] = useState('');
  const [externalBusy, setExternalBusy] = useState(false);
  const linkedRepo = project ? data.github_repositories.find((row) => row.project_id === project.id) : undefined;
  const repositoryUrl = linkedRepo && !linkedRepo.is_private ? String(linkedRepo.full_name ?? '') : '';
  const currentProjectId = useRef(project?.id);
  currentProjectId.current = project?.id;
  const currentRepository = useRef(repositoryUrl);
  currentRepository.current = repositoryUrl;
  useEffect(() => {
    if (!projectId) { setExternal(null); setProvider('local_static'); setRepo(''); return; }
    let active = true;
    setExternal(null); setConsent(false); setExternalError(''); setExternalBusy(false);
    void Promise.all([
      api<string>('analysis_provider_get', { project: projectId }),
      api<External | null>('analysis_external_result_get', { project: projectId, providerId: 'gitdiagram' }),
    ]).then(([selected, cached]) => {
      if (!active) return;
      setProvider(selected); setExternal(cached?.repository.toLowerCase() === repositoryUrl.toLowerCase() ? cached : null);
    }).catch((e) => { if (active) setExternalError(errorText(e)); });
    return () => { active = false; };
  }, [projectId, repositoryUrl]);
  useEffect(() => {
    setRepo(/^[A-Za-z0-9-]+\/[A-Za-z0-9._-]+$/.test(repositoryUrl) ? repositoryUrl : '');
    setConsent(false);
  }, [repositoryUrl]);
  const [result, setResult] = useState<Result | null>(null);
  const [error, setError] = useState('');
  const [needsWiki, setNeedsWiki] = useState(false);
  const [query, setQuery] = useState('');
  const [kind, setKind] = useState('all');
  const [selected, setSelected] = useState('');
  const [scale, setScale] = useState(1);
  const [position, setPosition] = useState({ x: 0, y: 0 });
  const [busy, setBusy] = useState(false);
  const [drag, setDrag] = useState<{ x: number; y: number; originX: number; originY: number } | null>(null);
  const svgRef = useRef<SVGSVGElement>(null);
  const requestId = useRef(0);

  const load = useCallback(async (generate = false) => {
    if (!projectId) { setResult(null); return; }
    const request = ++requestId.current;
    setBusy(true);
    setError('');
    setNeedsWiki(false);
    try {
      const value = await api<Result>(generate ? 'architecture_generate' : 'architecture_get', { project: projectId });
      if (request === requestId.current) setResult(value);
    } catch (e) {
      if (request === requestId.current) {
        const message = errorText(e);
        if (message.includes('Primero genera la Wiki del proyecto.')) {
          setResult(null);
          setNeedsWiki(true);
        } else setError(message);
      }
    }
    finally { if (request === requestId.current) setBusy(false); }
  }, [projectId]);
  useEffect(() => {
    requestId.current++;
    const sequence = requestId;
    setResult(null);
    setSelected('');
    void load();
    return () => { sequence.current++; };
  }, [load]);
  useEffect(() => {
    const received = () => void load();
    window.addEventListener('formyx:team-sync', received);
    return () => window.removeEventListener('formyx:team-sync', received);
  }, [load]);
  const graph = result?.graph;
  const nodes = useMemo(() => (graph?.nodes ?? []).filter((n) =>
    (kind === 'all' || n.kind === kind) && `${n.kind === 'project' ? project?.name : n.label} ${n.id}`.toLowerCase().includes(query.toLowerCase())), [graph, kind, query, project?.name]);
  const visibleNodes = useMemo(() => nodes.slice(0, 300), [nodes]);
  const { width, height, placements } = useMemo(() => structuralLayout(visibleNodes, graph?.edges ?? []), [visibleNodes, graph]);
  const nodeLabel = (node: Graph['nodes'][number]) => node.kind === 'project' ? String(project?.name ?? node.label) : node.label;
  const graphNodesById = useMemo(() => new Map((graph?.nodes ?? []).map(node => [node.id, node])), [graph]);
  const relationLabel = (relation: string) => ({
    'directory-in-project': t('Directorio contenido en', 'Directory contained in'),
    'file-in-directory': t('Archivo contenido en', 'File contained in'),
    'language-of-file': t('Lenguaje del archivo', 'File language'),
    'symbol-in-file': t('Símbolo del archivo', 'File symbol'),
  }[relation] ?? relation);
  const relatedLabel = (id: string) => { const node = graphNodesById.get(id); return node ? nodeLabel(node) : id; };
  const byId = new Map(placements.map((p) => [p.node.id, p]));
  const download = (name: string, type: string, data: string | Blob) => {
    const url = URL.createObjectURL(data instanceof Blob ? data : new Blob([data], { type }));
    const a = document.createElement('a'); a.href = url; a.download = name; a.click();
    window.setTimeout(() => URL.revokeObjectURL(url), 0);
  };
  const exportPng = async () => {
    const svg = svgRef.current;
    if (!svg) return;
    const clone = svg.cloneNode(true) as SVGSVGElement;
    clone.setAttribute('xmlns', 'http://www.w3.org/2000/svg');
    clone.setAttribute('width', String(width));
    clone.setAttribute('height', String(height));
    clone.setAttribute('viewBox', `0 0 ${width} ${height}`);
    clone.querySelector('g')?.removeAttribute('transform');
    clone.querySelectorAll('[fill], [stroke]').forEach((element) => {
      if (element.getAttribute('fill')?.startsWith('var(')) element.setAttribute('fill', element.tagName.toLowerCase() === 'text' ? '#172b4d' : '#ffffff');
      if (element.getAttribute('stroke')?.startsWith('var(')) element.setAttribute('stroke', '#667085');
    });
    clone.querySelectorAll('text').forEach((element) => {
      if (element.getAttribute('fill')?.startsWith('var(')) element.setAttribute('fill', '#172b4d');
    });
    clone.setAttribute('viewBox', `0 0 ${width} ${height}`);
    const serialized = new XMLSerializer().serializeToString(clone);
    const imageUrl = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(serialized);
    try {
      const image = new Image();
      image.src = imageUrl;
      await image.decode();
      const canvas = document.createElement('canvas');
      const ratio = Math.min(2, 4096 / Math.max(width, height), Math.sqrt(16_000_000 / (width * height)));
      canvas.width = Math.max(1, Math.floor(width * ratio));
      canvas.height = Math.max(1, Math.floor(height * ratio));
      const context = canvas.getContext('2d');
      if (!context) throw new Error('Canvas is unavailable');
      context.scale(ratio, ratio);
      context.fillStyle = '#ffffff';
      context.fillRect(0, 0, width, height);
      context.drawImage(image, 0, 0);
      download('architecture.png', 'image/png', await new Promise<Blob>((resolve, reject) =>
        canvas.toBlob((value) => value ? resolve(value) : reject(new Error('PNG export failed')), 'image/png')));
    } catch (e) {
      setError(errorText(e));
    }
  };
  return <section className="dashboard analysis-page architecture-page">
    <div className="page-title">
      <div>
        <h1>{t('Arquitectura', 'Architecture')} · {project?.name}</h1>
        <p className="muted">{t('Mapa visual de la estructura del código, derivado de la Wiki guardada de este proyecto.', 'Visual code structure derived from this project’s saved Wiki.')}</p>
      </div>
      <div className="page-title-actions">
        <Link className="analysis-link" to={wikiPath}>{t('Abrir Wiki', 'Open Wiki')}</Link>
        <button type="button" className="primary" disabled={busy || needsWiki || !projectId} onClick={() => void load(true)}>{busy ? t('Cargando…', 'Loading…') : t('Regenerar diagrama', 'Regenerate diagram')}</button>
      </div>
    </div>
    <section className="module architecture-local">
      <h2>{t('Grafo estructural local', 'Local structural graph')}</h2>
      <p className="muted">{t('Proyecto, directorios, archivos, lenguajes y símbolos. Las relaciones representan pertenencia estructural, no llamadas, importaciones ni flujo de datos.', 'Project, directories, files, languages and symbols. Relationships show structural membership, not calls, imports or data flow.')}</p>
      {busy && !graph && <p role="status" aria-live="polite">{t('Cargando la arquitectura guardada…', 'Loading saved architecture…')}</p>}
      {needsWiki && <div className="architecture-empty"><strong>{t('Primero genera la Wiki del proyecto', 'Generate the project Wiki first')}</strong><p className="muted">{t('Selecciona el código fuente en Wiki y genera su documentación. Después podrás visualizar su estructura aquí.', 'Select the source code in Wiki and generate its documentation. You can then visualize its structure here.')}</p><Link className="analysis-link" to={wikiPath}>{t('Ir a Wiki', 'Go to Wiki')}</Link></div>}
      {error && <p role="alert" className="error-banner" aria-live="assertive" aria-atomic="true">{error}</p>}
      {!graph && !busy && !needsWiki && error && <button type="button" onClick={() => void load()}>{t('Reintentar', 'Retry')}</button>}
    {graph && <>
      <div className="tags architecture-meta"><span className="pill">{graph.nodes.length} {t('nodos', 'nodes')}</span><span className="pill">{graph.edges.length} {t('relaciones estructurales', 'structural relationships')}</span><span className="pill">{graph.engine}</span></div>
      <p className="muted analysis-revision">{t('Revisión de Wiki', 'Wiki revision')}: {graph.revision}</p>
      <div className="toolbar architecture-tools">
        <input aria-label={t('Buscar nodos', 'Search nodes')} placeholder={t('Buscar nodos…', 'Search nodes…')} value={query} onChange={e => setQuery(e.target.value)} />
        <select aria-label={t('Filtrar tipo', 'Filter kind')} value={kind} onChange={e => setKind(e.target.value)}><option value="all">{t('Todos los tipos', 'All kinds')}</option>{[...new Set(graph.nodes.map(n => n.kind))].map(k => <option key={k}>{k}</option>)}</select>
        <button type="button" aria-label={t('Acercar', 'Zoom in')} onClick={() => setScale(v => Math.min(2, v + .1))}>+</button><button type="button" aria-label={t('Alejar', 'Zoom out')} onClick={() => setScale(v => Math.max(.5, v - .1))}>−</button>
        <button type="button" onClick={() => { setScale(1); setPosition({x:0,y:0}); }}>{t('Restablecer', 'Reset')}</button>
        <button type="button" onClick={() => download('architecture.mmd','text/plain;charset=utf-8',result.mermaid)}>{t('Exportar Mermaid', 'Export Mermaid')}</button>
        <button type="button" onClick={() => {
           const svg = svgRef.current;
           if (!svg) return;
           const clone = svg.cloneNode(true) as SVGSVGElement;
           clone.setAttribute('xmlns', 'http://www.w3.org/2000/svg');
           clone.setAttribute('width', String(width));
           clone.setAttribute('height', String(height));
           clone.setAttribute('viewBox', `0 0 ${width} ${height}`);
           clone.querySelector('g')?.removeAttribute('transform');
           clone.querySelectorAll('[fill], [stroke]').forEach(element => {
             if (element.getAttribute('fill')?.startsWith('var(')) element.setAttribute('fill', element.tagName.toLowerCase() === 'text' ? '#172b4d' : '#ffffff');
             if (element.getAttribute('stroke')?.startsWith('var(')) element.setAttribute('stroke', '#667085');
           });
           clone.querySelectorAll('text').forEach(element => {
             if (element.getAttribute('fill')?.startsWith('var(')) element.setAttribute('fill', '#172b4d');
           });
           download('architecture.svg', 'image/svg+xml;charset=utf-8', new XMLSerializer().serializeToString(clone));
         }}>{t('Exportar SVG', 'Export SVG')}</button>
        <button type="button" onClick={() => void exportPng()}>{t('Exportar PNG', 'Export PNG')}</button>
        <button type="button" onClick={() => { const panel = svgRef.current?.parentElement; if (panel?.requestFullscreen) void panel.requestFullscreen().catch(e => setError(errorText(e))); else setError(t('Pantalla completa no disponible en este sistema.', 'Fullscreen is unavailable on this system.')); }}>{t('Pantalla completa', 'Fullscreen')}</button>
      </div>
      {!nodes.length && <p className="muted">{t('No hay nodos para estos filtros.', 'No nodes match these filters.')}</p>}
      {nodes.length > visibleNodes.length && <p className="muted">{t(`Mostrando ${visibleNodes.length} de ${nodes.length} nodos; refine la búsqueda.`, `Showing ${visibleNodes.length} of ${nodes.length} nodes; refine your search.`)}</p>}
      <div className="architecture-canvas" onWheel={e => { if (e.ctrlKey) { e.preventDefault(); setScale(v => Math.max(.5, Math.min(2, v - e.deltaY * .001))); } }} onPointerMove={e => { if (drag) setPosition({x:drag.originX+e.clientX-drag.x,y:drag.originY+e.clientY-drag.y}); }} onPointerUp={e => { if (drag) { if (svgRef.current?.hasPointerCapture(e.pointerId)) svgRef.current.releasePointerCapture(e.pointerId); setDrag(null); } }} onPointerCancel={() => setDrag(null)}>
        <svg ref={svgRef} id="architecture-graph" role="img" aria-label={t('Grafo de arquitectura; use la lista accesible para seleccionar nodos.', 'Architecture graph; use the accessible list to select nodes.')} width={width} height={height} onPointerDown={e => { if (e.target === e.currentTarget) { e.currentTarget.setPointerCapture(e.pointerId); setDrag({x:e.clientX,y:e.clientY,originX:position.x,originY:position.y}); } }}>
          <g transform={`translate(${position.x} ${position.y}) scale(${scale})`}>
             {graph.edges.map((edge,i) => { const a=byId.get(edge.from),b=byId.get(edge.to); return a&&b?<g key={`${edge.from}:${edge.to}:${edge.relation}:${i}`}><line x1={a.x+100} y1={a.y+28} x2={b.x+100} y2={b.y+28} stroke="#7b8794" /><text x={(a.x+b.x)/2+100} y={(a.y+b.y)/2+24} fill="#566273" fontSize="9">{edge.relation}</text></g>:null; })}
            {placements.map(({node,x,y}) => <g key={node.id} onClick={() => setSelected(node.id)} style={{cursor:'pointer'}}><rect x={x} y={y} width="200" height="56" rx="8" fill={selected===node.id?'var(--accent-soft)':'var(--panel)'} stroke={selected===node.id?'var(--accent)':'var(--border-strong)'} /><text x={x+10} y={y+23} fill="var(--muted-strong)" fontSize="12">{nodeLabel(node).slice(0,28)}</text><text x={x+10} y={y+43} fill="var(--muted)" fontSize="10">{node.kind}</text></g>)}
          </g>
        </svg>
      </div>
      {selected && <div className="wiki-file-inspector" aria-live="polite">{(() => {
        const node = graphNodesById.get(selected);
        const relationships = graph.edges.filter(edge => edge.from === selected || edge.to === selected);
        return <>
          <strong>{node && nodeLabel(node)} · {node?.kind}</strong>
          <ul>{relationships.map((edge, i) => <li key={i}>{relatedLabel(edge.from)} → {relationLabel(edge.relation)} → {relatedLabel(edge.to)}{edge.evidence && <small className="muted"> · {edge.evidence}</small>}</li>)}</ul>
          {!relationships.length && <small className="muted">{t('Sin relaciones estructurales registradas.', 'No recorded structural relationships.')}</small>}
        </>;
      })()}<Link className="analysis-link" to={wikiPath}>{t('Abrir Wiki del proyecto', 'Open project Wiki')}</Link></div>}
      <ul className="architecture-node-list" aria-label={t('Nodos del diagrama', 'Diagram nodes')}>{visibleNodes.map(n=><li key={n.id}><button type="button" aria-pressed={selected===n.id} onClick={()=>setSelected(n.id)}>{nodeLabel(n)} · {n.kind}</button></li>)}</ul>
    </>}
    </section>
    <details className="module section-space architecture-external">
      <summary>{t('Proveedor externo · GitDiagram', 'External provider · GitDiagram')}</summary>
      <p className="muted">{t('Vista segura de flowcharts; el código original sigue disponible. La revisión no está verificada.', 'Safe flowchart preview; the original source remains available. The revision is unverified.')}</p>
      {external && <div>
        <p>{t('Obtenido', 'Fetched')}: {external.fetchedAt} · {t('Revisión', 'Revision')}: {external.revision ?? t('no verificada', 'unverified')} · {t('Formato', 'Format')} v{external.formatVersion}</p>
        <p>{t('Repositorio', 'Repository')}: {external.repository} · {t('Fuente', 'Source')}: {external.source}</p>
        <h4>{t('Resumen', 'Summary')}</h4><pre style={{ whiteSpace: 'pre-wrap' }}>{external.summary}</pre>
        {[...external.components, ...external.relationships, ...external.explanations].map((line, i) => <p key={i}>{line}</p>)}
        {external.mermaid && <><MermaidPreview key={external.repository + external.fetchedAt} source={external.mermaid} /><details><summary>{t('Código Mermaid original', 'Original Mermaid source')}</summary><pre style={{ whiteSpace: 'pre-wrap', overflowWrap: 'anywhere' }}>{external.mermaid}</pre></details></>}
        {external.limitations.map((line) => <p className="muted" key={line}>{line}</p>)}
      </div>}
      {!external && <p className="muted">{t('No hay resultado externo guardado. El grafo local es independiente.', 'No saved external result. The local graph is independent.')}</p>}
      {!repo && <p className="muted">{t('GitDiagram requiere un repositorio público de GitHub vinculado. No se admiten repositorios privados.', 'GitDiagram requires a linked public GitHub repository. Private repositories are not supported.')}</p>}
      {repo && provider !== 'gitdiagram' && <p className="muted">{t('Activa GitDiagram en la configuración de este proyecto para consultar un diagrama público existente.', 'Enable GitDiagram in project settings to query an existing public diagram.')} <Link className="analysis-link" to={`/projects/${encodeURIComponent(projectId ?? '')}/settings`}>{t('Configurar proveedor', 'Configure provider')}</Link></p>}
      {provider === 'gitdiagram' && repo && <>
        <label className="inline-check"><input type="checkbox" checked={consent} onChange={(e) => setConsent(e.target.checked)} />
          {t(`Autorizo enviar ${repo} a GitDiagram, servicio público. No se envían código fuente ni token de GitHub.`, `I authorize sending ${repo} to public GitDiagram. No source code or GitHub token is sent.`)}
        </label>
        <button type="button" disabled={!consent || externalBusy} onClick={() => {
          setExternalError(''); setExternalBusy(true);
          const projectId = project?.id;
          if (!projectId) return;
          void api<External>('analysis_gitdiagram_query', { project: projectId, consent: true, confirmedRepository: repo })
            .then((value) => { if (currentProjectId.current === projectId && currentRepository.current === repo) setExternal(value); })
            .catch((e) => { if (currentProjectId.current === projectId && currentRepository.current === repo) setExternalError(errorText(e)); })
            .finally(() => { if (currentProjectId.current === projectId && currentRepository.current === repo) setExternalBusy(false); });
        }}>{externalBusy ? t('Consultando…', 'Querying…') : t('Consultar GitDiagram', 'Query GitDiagram')}</button>
      </>}
      {externalError && <p role="alert" className="error-banner" aria-live="assertive" aria-atomic="true">{externalError}</p>}
    </details>
  </section>;
}
