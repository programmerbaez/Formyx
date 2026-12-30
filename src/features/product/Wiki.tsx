import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import Markdown from 'react-markdown';
import { Link } from 'react-router-dom';
import { BookMarked, Download, FileCode2, FolderOpen, Search, X } from 'lucide-react';
import { api, errorText } from './model';
import { ProjectRequired } from './viewShared';
import { useProduct } from './context';

type WikiSymbol = { name: string; kind: string; line: number };
type WikiFile = { path: string; language: string; symbols: WikiSymbol[] };
type WikiGeneration = {
  id: string;
  revision: string;
  generated_at: string;
  analyzer_version: string;
  files_processed: number;
  markdown: string;
  tree: WikiFile[];
  errors: string[];
  limitations: string[];
};
type WikiState = {
  source: { kind: string; label: string | null; revision: string | null } | null;
  status: string;
  progress: { files_processed: number; files_total: number | null };
  stale: boolean;
  current: WikiGeneration | null;
  error: string | null;
};

export function Wiki() {
  const c = useProduct();
  const projectId = c.project?.id;
  const [state, setState] = useState<WikiState | null>(null);
  const [loadError, setLoadError] = useState('');
  const [busy, setBusy] = useState(false);
  const [query, setQuery] = useState('');
  const [selectedPath, setSelectedPath] = useState('');
  const [selectedLine, setSelectedLine] = useState<number | null>(null);
  const [headings, setHeadings] = useState<{ title: string; depth: number }[]>([]);
  const documentRef = useRef<HTMLDivElement>(null);
  const inspectorRef = useRef<HTMLDivElement>(null);
  const requestId = useRef(0);
  const currentProject = useRef(projectId);
  currentProject.current = projectId;

  const refresh = useCallback(async () => {
    if (!projectId) return;
    const request = ++requestId.current;
    try {
      const value = await api<WikiState>('wiki_get_state', { project: projectId });
      if (request !== requestId.current || currentProject.current !== projectId) return;
      setState(value);
      setLoadError('');
    } catch (error) {
      if (request === requestId.current && currentProject.current === projectId) setLoadError(errorText(error));
    }
  }, [projectId]);

  useEffect(() => {
    setState(null);
    setQuery('');
    setSelectedPath('');
    setSelectedLine(null);
    void refresh();
    const sequence = requestId;
    return () => { sequence.current++; };
  }, [refresh]);

  useEffect(() => {
    const received = () => void refresh();
    window.addEventListener('formyx:team-sync', received);
    return () => window.removeEventListener('formyx:team-sync', received);
  }, [refresh]);

  const analyzing = state?.status === 'running' || state?.status === 'analyzing';
  useEffect(() => {
    if (!projectId || !analyzing) return;
    let active = true;
    let timer: number;
    const poll = async () => {
      await refresh();
      if (active) timer = window.setTimeout(() => void poll(), 900);
    };
    timer = window.setTimeout(() => void poll(), 900);
    return () => { active = false; window.clearTimeout(timer); };
  }, [analyzing, projectId, refresh]);

  const generation = state?.current ?? null;
  const wikiStatus: Record<string, string> = {
    updated: c.t('Actualizada', 'Up to date'),
    outdated: c.t('Desactualizada', 'Outdated'),
    pending: c.t('Pendiente de generar', 'Pending generation'),
    analyzing: c.t('Analizando', 'Analyzing'),
    partial: c.t('Parcial: hay elementos sin analizar', 'Partial: some items were not analyzed'),
    error: c.t('Error de análisis', 'Analysis error'),
    unknown: c.t('Estado remoto desconocido; no se pudo verificar la revisión actual', 'Remote status unknown; current revision could not be verified'),
  };
  const linkedRepo = c.data.github_repositories.find((row) => row.project_id === projectId && Number(row.github_id) > 0);
  const selectSource = (sourceKind: 'local' | 'github') => {
    if (!projectId) return;
    void run(() => api('wiki_set_source', { project: projectId, sourceKind }));
  };
  const tree = useMemo(() => generation?.tree ?? [], [generation?.tree]);
  const matchingFiles = useMemo(() => tree.filter((file) => {
    if (!query.trim()) return true;
    const q = query.toLowerCase();
    return file.path.toLowerCase().includes(q) ||
      file.language.toLowerCase().includes(q) ||
      file.symbols.some((symbol) => `${symbol.name} ${symbol.kind}`.toLowerCase().includes(q));
  }), [query, tree]);
  useEffect(() => {
    const elements = documentRef.current?.querySelectorAll('h1,h2,h3') ?? [];
    setHeadings(Array.from(elements, (element) => ({ title: element.textContent ?? '', depth: Number(element.tagName.slice(1)) })));
  }, [generation?.markdown]);
  const selectReference = (path: string, line: number | null = null) => {
    if (!tree.some(file => file.path === path)) return;
    setSelectedPath(path);
    setSelectedLine(line);
    window.requestAnimationFrame(() => inspectorRef.current?.scrollIntoView({ block: 'nearest' }));
  };

  const run = async (action: () => Promise<unknown>) => {
    setBusy(true);
    try {
      await action();
      await refresh();
    } catch (error) {
      setLoadError(errorText(error));
    } finally {
      setBusy(false);
    }
  };

  const chooseFolder = () => {
    if (!projectId) return;
    void run(async () => {
      const result = await api<{ label: string } | null>('wiki_pick_local', { project: projectId });
      if (result) await api('wiki_set_source', { project: projectId, sourceKind: 'local' });
    });
  };
  const generate = () => {
    if (projectId) void run(() => api<{ run_id: string }>('wiki_generate', { project: projectId }));
  };

  return (
    <ProjectRequired>
      {!projectId ? null : <section className="dashboard analysis-page wiki-page">
        <div className="page-title">
          <div>
            <h1>Wiki · {c.project?.name}</h1>
            <p className="muted">{c.t('Documentación técnica estática del código fuente. Las generaciones guardadas están disponibles sin conexión.', 'Static source-code documentation. Saved generations are available offline.')}</p>
          </div>
          <div className="page-title-actions">
            <button type="button" disabled={busy || analyzing} onClick={chooseFolder}><FolderOpen size={15}/>{c.t('Elegir carpeta', 'Choose folder')}</button>
            <button type="button" className="primary" disabled={busy || analyzing || !state?.source} onClick={generate}>
              <BookMarked size={15}/>{generation ? c.t('Regenerar', 'Regenerate') : c.t('Generar Wiki', 'Generate Wiki')}
            </button>
            {generation && <Link className="analysis-link" to={`/projects/${encodeURIComponent(projectId)}/architecture`}>{c.t('Ver arquitectura', 'View architecture')}</Link>}
            {analyzing && <button type="button" onClick={() => void run(() => api('wiki_cancel', { project: projectId }))}><X size={15}/>{c.t('Cancelar', 'Cancel')}</button>}
          </div>
        </div>

        <div className="module">
          <div className="spread">
            <div>
              <strong>{c.t('Fuente de análisis', 'Analysis source')}</strong>
              <small className="muted" style={{ display: 'block' }}>{state?.source?.kind === 'github' ? (linkedRepo?.full_name || linkedRepo?.name || c.t('Repositorio GitHub no vinculado', 'No linked GitHub repository')) : state?.source?.label || c.t('Selecciona una fuente de código.', 'Select a code source.')}</small>
            </div>
            <small className="muted">{generation ? `${generation.files_processed} ${c.t('archivos', 'files')} · ${generation.analyzer_version}` : ''}</small>
          </div>
          <div className="segmented section-space" role="group" aria-label={c.t('Origen del código', 'Code source')}>
            <button type="button" className={state?.source?.kind === 'local' ? 'active' : ''} aria-pressed={state?.source?.kind === 'local'} disabled={busy || analyzing} onClick={chooseFolder}>
              <FolderOpen size={14} aria-hidden="true" />{c.t('Carpeta local', 'Local folder')}
            </button>
            <button type="button" className={state?.source?.kind === 'github' ? 'active' : ''} aria-pressed={state?.source?.kind === 'github'} disabled={busy || analyzing || !linkedRepo} onClick={() => selectSource('github')} title={!linkedRepo ? c.t('Vincula un repositorio GitHub a este proyecto primero.', 'Link a GitHub repository to this project first.') : undefined}>
              {c.t('GitHub vinculado', 'Linked GitHub')}
            </button>
          </div>
          {analyzing && <div className="section-space" role="status" aria-live="polite">
            <div className="spread"><small>{c.t('Analizando sin ejecutar código del repositorio…', 'Analyzing without executing repository code…')}</small>
              <small>{state?.progress.files_processed ?? 0}{state?.progress.files_total != null ? ` / ${state.progress.files_total}` : ''}</small></div>
            <div className="progress-track" role="progressbar" aria-valuemin={0} aria-valuemax={state?.progress.files_total ?? 0} aria-valuenow={state?.progress.files_processed ?? 0}>
              <div style={{ width: state?.progress.files_total ? `${Math.min(100, state.progress.files_processed / state.progress.files_total * 100)}%` : '4%' }} />
            </div>
          </div>}
          {state?.status && <p className="pill section-space" role="status" aria-live="polite">{wikiStatus[state.status] ?? state.status}</p>}
          {state?.error && <p className="error-banner" role="alert" aria-live="assertive" aria-atomic="true">{state.error}</p>}
          {loadError && <p className="error-banner" role="alert" aria-live="assertive" aria-atomic="true">{loadError}</p>}
        </div>

        {generation ? <>
          <div className="two-col section-space wiki-layout">
            <aside className="module wiki-sidebar" aria-label={c.t('Navegación Wiki', 'Wiki navigation')}>
              <label className="toolbar">
                <Search size={14} aria-hidden="true" />
                <input value={query} onChange={(event) => setQuery(event.target.value)} placeholder={c.t('Buscar archivos y símbolos…', 'Search files and symbols…')} aria-label={c.t('Buscar en la Wiki', 'Search Wiki')} />
              </label>
              <h3>{c.t('Índice', 'Contents')}</h3>
              {headings.map((heading, index) => <button type="button" className="wiki-index-link" key={index} onClick={() => documentRef.current?.querySelectorAll('h1,h2,h3')[index]?.scrollIntoView({ block: 'start' })} style={{ paddingLeft: (heading.depth - 1) * 10 + 4 }}>{heading.title}</button>)}
              <h3>{c.t('Archivos', 'Files')} · {matchingFiles.length}</h3>
              <div className="wiki-file-tree">
                {matchingFiles.map((file) => <div key={file.path}>
                  <button type="button" className="wiki-file-link" aria-current={selectedPath === file.path ? 'true' : undefined} onClick={() => selectReference(file.path)} title={file.path}>
                    <FileCode2 size={13} aria-hidden="true"/><span>{file.path}</span>
                  </button>
                  {file.symbols.map((symbol) => <button type="button" className="wiki-symbol-link" key={`${symbol.line}:${symbol.name}`} onClick={() => selectReference(file.path, symbol.line)} title={`${file.path}:${symbol.line}`}>
                    {symbol.kind} {symbol.name} <small>:{symbol.line}</small>
                  </button>)}
                </div>)}
                {!matchingFiles.length && <small className="muted">{c.t('Sin coincidencias.', 'No matches.')}</small>}
              </div>
            </aside>

            <article className="module wiki-document">
              <div className="spread">
                <h2>{c.t('Documentación', 'Documentation')}</h2>
                <button type="button" onClick={() => {
                  const url = URL.createObjectURL(new Blob([generation.markdown], { type: 'text/markdown;charset=utf-8' }));
                  const link = document.createElement('a');
                  link.href = url;
                  link.download = 'wiki.md';
                  link.click();
                  URL.revokeObjectURL(url);
                }}><Download size={14}/>{c.t('Exportar Markdown', 'Export Markdown')}</button>
              </div>
              {selectedPath && <div className="wiki-file-inspector" ref={inspectorRef}>
                <div className="spread"><strong>{c.t('Archivo seleccionado', 'Selected file')}</strong><button type="button" className="icon-button" onClick={() => { setSelectedPath(''); setSelectedLine(null); }} aria-label={c.t('Cerrar archivo', 'Close file')}><X size={14} /></button></div>
                <code>{selectedPath}{selectedLine !== null ? `:${selectedLine}` : ''}</code>
                <small className="muted">{tree.find(file => file.path === selectedPath)?.language}</small>
                <ul>{tree.find(file => file.path === selectedPath)?.symbols.map(symbol => <li key={`${symbol.line}:${symbol.name}`} className={selectedLine === symbol.line ? 'selected' : ''}>{symbol.kind} {symbol.name} · {c.t('línea', 'line')} {symbol.line}</li>)}</ul>
              </div>}
              <div className="wiki-markdown" ref={documentRef}>
                <Markdown skipHtml components={{
                  a: ({ children }) => <span>{children}</span>,
                  img: ({ alt }) => <span>{alt ?? ''}</span>,
                  code: ({ children, className }) => {
                    const ref = typeof children === 'string' ? children.match(/^(.*):(\d+)$/) : null;
                    return ref && tree.some(file => file.path === ref[1]) ? <button type="button" className="wiki-code-ref" onClick={() => selectReference(ref[1], Number(ref[2]))}>{children}</button> : <code className={className}>{children}</code>;
                  },
                }}>{generation.markdown}</Markdown>
              </div>
              <div className="section-space">
                <small className="muted analysis-revision">{c.t('Revisión', 'Revision')}: {generation.revision} · {generation.generated_at}</small>
                {!!generation.limitations.length && <><h3>{c.t('Limitaciones', 'Limitations')}</h3><ul>{generation.limitations.map((item) => <li key={item}>{item}</li>)}</ul></>}
                {!!generation.errors.length && <><h3>{c.t('Errores', 'Errors')}</h3><ul>{generation.errors.map((item, i) => <li key={`${i}:${item}`}>{item}</li>)}</ul></>}
              </div>
            </article>
          </div>
          <style>{`
            .wiki-layout { grid-template-columns: minmax(230px, 0.32fr) minmax(0, 1fr); align-items: start; }
            .wiki-sidebar { position: sticky; top: 12px; max-height: calc(100vh - 150px); overflow: auto; }
            .wiki-sidebar button.wiki-file-link,.wiki-sidebar button.wiki-symbol-link,.wiki-sidebar button.wiki-index-link { display:flex; justify-content:flex-start; align-items:center; gap:6px; width:100%; min-width:0; border:0; background:transparent; text-align:left; padding:5px 2px; color:hsl(var(--foreground)); cursor:pointer; overflow-wrap:anywhere; }
            .wiki-file-link span { overflow:hidden; text-overflow:ellipsis; white-space:nowrap; }
            .wiki-sidebar button.wiki-symbol-link { padding-left:20px; color:var(--muted); font-size:12px; }
            .wiki-file-link[aria-current=true] { color:var(--accent); }
            .wiki-markdown { overflow-wrap:anywhere; }
            .wiki-markdown pre { overflow:auto; padding:12px; border-radius:8px; background:var(--surface-muted, rgba(127,127,127,.12)); }
            .wiki-code-ref,.wiki-reference { display:inline-flex; align-items:center; gap:5px; color:var(--accent); }
            @media(max-width:760px) { .wiki-layout { grid-template-columns:minmax(0,1fr); } .wiki-sidebar { position:static; max-height:320px; } }
          `}</style>
        </> : <div className="module">
          <p className="muted">{c.t('Elige una carpeta local o el repositorio GitHub vinculado y pulsa Generar Wiki. Se identificarán estructura, tecnologías, símbolos y rutas detectables; no se ejecutará el código. La documentación guardada se consulta sin conexión.', 'Choose a local folder or the linked GitHub repository and select Generate Wiki. The analyzer identifies structure, technologies, symbols and detectable routes without running code. Saved documentation is available offline.')}</p>

        </div>}
      </section>}
    </ProjectRequired>
  );
}
