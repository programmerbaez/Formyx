import { TeamInvitations } from './TeamInvitations';
import { useEffect, useRef, useState } from 'react';
import {
  ArrowRight,
  Database,
  Download,
  ExternalLink,
  FolderOpen,
  GitBranch,
  KeyRound,
  Laptop,
  Moon,
  Plus,
  RefreshCw,
  Search,
  ShieldCheck,
  Sun,
  Upload,
  Zap,
} from 'lucide-react';
import { api, text, type Row } from './model';
import { useProduct } from './context';
import { Empty, EntityActions, ProjectRequired, Title } from './Views';
import { AvatarChip, ColorSwatches, PriorityBadge, StatusBadge, formatBytes } from './ui';
import { BrandLogo } from '../../components/BrandLogo';
import type { DatabaseInfo } from '../../lib/database';

type BackupList = { directory: string; files: { name: string; bytes: number }[] };
type Repo = {
  id: number;
  name: string;
  description: string | null;
  private: boolean;
  owner: string;
  html_url: string;
  default_branch: string | null;
  language: string | null;
  visibility: string;
  license: string | null;
  created_at: string;
  updated_at: string;
  imported: boolean;
  project_id: string | null;
};
type RepoPage = { repos: Repo[]; has_more: boolean };
type SyncResult = { count: number; partial: string[]; warnings: string[] };
type RemoteProject = {
  title: string;
  url: string;
  items: { id: string; title: string; url: string | null; status: string | null }[];
  partial: boolean;
};

const GITHUB_KINDS = ['issues', 'pulls', 'commits', 'branches', 'releases', 'milestones', 'runs'];

export function Settings() {
  const c = useProduct();
  const [providers, setProviders] = useState<{ id: string; name: string; capabilities: string[]; available: boolean; version: string | null; configuration: string[]; supportsPrivateRepositories: boolean; limits: string[]; connectionState: string }[]>([]);
  const [defaultProvider, setDefaultProvider] = useState('local_static');
  const [providerState, setProviderState] = useState<Record<string, string>>({});
  useEffect(() => {
    void Promise.all([api<typeof providers>('analysis_providers_list'), api<string>('analysis_provider_get')])
      .then(([items, selected]) => { setProviders(items); setDefaultProvider(selected); })
      .catch((e) => setProviderState({ error: String(e) }));
  }, []);
  const checkProvider = async (id: string) => {
    setProviderState((s) => ({ ...s, [id]: 'checking' }));
    try {
      const state = await api<string>('analysis_provider_check', { providerId: id });
      const items = await api<typeof providers>('analysis_providers_list');
      setProviders(items);
      setProviderState((s) => ({ ...s, [id]: state }));
    }
    catch (e) { setProviderState((s) => ({ ...s, [id]: `error: ${String(e)}` })); }
  };
  const [storage, setStorage] = useState<DatabaseInfo | null>(null);
  const [backups, setBackups] = useState<BackupList | null>(null);
  const [error, setError] = useState('');
  const [restore, setRestore] = useState('');

  const load = async () => {
    try {
      setStorage(await api<DatabaseInfo>('database_info'));
      setBackups(await api<BackupList>('list_backups'));
      setError('');
    } catch (e) {
      setError(typeof e === 'object' && e !== null && 'message' in e ? String(e.message) : String(e));
    }
  };

  useEffect(() => {
    void load();
  }, []);

  const settings = c.data.settings;
  const [systemDark, setSystemDark] = useState(() => window.matchMedia('(prefers-color-scheme: dark)').matches);
  useEffect(() => {
    const media = window.matchMedia('(prefers-color-scheme: dark)');
    const apply = () => setSystemDark(media.matches);
    media.addEventListener('change', apply);
    apply();
    return () => media.removeEventListener('change', apply);
  }, []);
  const darkTheme = settings.theme === 'dark' || ((settings.theme ?? 'system') === 'system' && systemDark);
  const currentTheme = settings.theme ?? 'system';
  const retention = settings.analysis_retention_generations ?? '10';
  const retentionOptions = ['1', '3', '5', '10', '20', '50'];
  const themeOptions = [
    { value: 'system', label: c.t('Sistema', 'System'), icon: Laptop },
    { value: 'light', label: c.t('Claro', 'Light'), icon: Sun },
    { value: 'dark', label: c.t('Oscuro', 'Dark'), icon: Moon },
  ];

  return (
    <section className="dashboard">
      <Title
        title={c.t('Configuración', 'Settings')}
        description={c.t('Tus preferencias y tus datos permanecen en este equipo.', 'Your preferences and data stay on this device.')}
      />

      <div className="module">
        <h2>{c.t('Apariencia y preferencias', 'Appearance and preferences')}</h2>
        <div className="form-grid" style={{ marginTop: 12 }}>
          <div className="wide">
            <span style={{ display: 'block', fontSize: 12.5, fontWeight: 550, color: 'var(--muted-strong)', marginBottom: 6 }}>
              {c.t('Tema', 'Theme')}
            </span>
            <div className="theme-cards">
              {themeOptions.map(({ value, label, icon: Icon }) => (
                <button
                  key={value}
                  type="button"
                  className={`theme-card ${currentTheme === value ? 'active' : ''}`}
                  onClick={() => void c.set('theme', value)}
                  aria-pressed={currentTheme === value}
                >
                  <Icon size={16} aria-hidden="true" />
                  <span>{label}</span>
                </button>
              ))}
            </div>
          </div>

          <label>
            <span>{c.t('Idioma', 'Language')}</span>
            <select value={settings.language ?? 'es'} onChange={(e) => void c.set('language', e.target.value)}>
              <option value="es">Español</option>
              <option value="en">English</option>
            </select>
          </label>

          <label>
            <span>{c.t('Iconos del menú lateral', 'Sidebar icons')}</span>
            <select value={settings.sidebar_icons ?? 'mono'} onChange={(e) => void c.set('sidebar_icons', e.target.value)}>
              <option value="mono">{c.t('Blanco y negro', 'Black and white')}</option>
              <option value="color">{c.t('Multicolor', 'Multicolor')}</option>
              <option value="accent">{c.t('Color de acento', 'Accent color')}</option>
            </select>
          </label>

          <div className="wide">
            <span style={{ display: 'block', fontSize: 12.5, fontWeight: 550, color: 'var(--muted-strong)', marginBottom: 6 }}>
              {c.t('Color de acento', 'Accent color')}
            </span>
            <ColorSwatches
              value={settings.accent ?? (darkTheme ? '#a78bca' : '#694185')}
              onChange={(hex) => void c.set('accent', hex)}
              label={c.t('Color de acento', 'Accent color')}
            />
          </div>

          <label className="inline-check wide">
            <input
              type="checkbox"
              checked={settings.restore_view !== 'false'}
              onChange={(e) => void c.set('restore_view', String(e.target.checked))}
            />
            {c.t('Restaurar la última vista al abrir la aplicación', 'Restore last view on launch')}
          </label>
        </div>
      </div>

      <div className="module section-space">
        <h2>{c.t('Proveedores de análisis', 'Analysis providers')}</h2>
        <p className="muted">{c.t('El proveedor local permanece como opción predeterminada. GitDiagram recibe únicamente el identificador de repositorio público tras autorización explícita.', 'Local analysis remains the default. GitDiagram receives only a public repository identifier after explicit consent.')}</p>
        <label>
          <span>{c.t('Proveedor predeterminado', 'Default provider')}</span>
          <select value={defaultProvider} onChange={(e) => {
            const id = e.target.value;
            void api('analysis_provider_set', { providerId: id }).then(() => setDefaultProvider(id)).catch((err) => setProviderState((s) => ({ ...s, error: String(err) })));
          }}>
            {providers.filter((p) => p.available && p.id !== 'deepwiki').map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}
          </select>
        </label>
        {providers.map((p) => <article className="record-row" key={p.id}>
          <div style={{ flex: 1, minWidth: 0 }}>
            <strong>{p.name}</strong> · <span className="muted">{!p.available
              ? c.t('No disponible', 'Unavailable')
              : providerState[p.id] === 'checking'
                ? c.t('Comprobando…', 'Checking…')
                : providerState[p.id]?.startsWith('error:')
                  ? `${c.t('Error', 'Error')}: ${providerState[p.id].slice(7)}`
                  : providerState[p.id]
                    ? providerState[p.id] === 'connected' ? c.t('Conectado', 'Connected') : c.t('Disponible localmente', 'Available locally')
                    : p.connectionState === 'connected' ? c.t('Conectado', 'Connected')
                      : p.connectionState === 'failed' ? c.t('Falló la conexión', 'Connection failed')
                        : p.connectionState === 'not_checked' ? c.t('Sin comprobar', 'Not checked')
                          : p.connectionState === 'available' ? c.t('Disponible localmente', 'Available locally')
                            : p.connectionState === 'unsupported' ? c.t('No compatible', 'Unsupported') : p.connectionState}</span>
            <p className="muted">{c.t('Versión', 'Version')}: {p.version ?? c.t('no comprobada', 'unknown')}</p>
            <p className="muted">{p.capabilities.join(', ') || c.t('Sin capacidades disponibles', 'No capabilities available')} · {p.supportsPrivateRepositories ? c.t('Admite repositorios privados', 'Private repositories supported') : c.t('Solo repositorios públicos', 'Public repositories only')}</p>
            {p.configuration.length > 0 && <p className="muted">{c.t('Requisitos', 'Requirements')}: {p.configuration.join(', ')}</p>}
            {p.limits.map((limit) => <small className="muted" key={limit}>{limit} </small>)}
          </div>
          {p.available && <button type="button" disabled={providerState[p.id] === 'checking'} onClick={() => void checkProvider(p.id)}>{c.t('Verificar conexión', 'Check connection')}</button>}
          {providerState[p.id]?.startsWith('error:') && <span role="alert" className="danger" aria-live="assertive" aria-atomic="true">{providerState[p.id]}</span>}
        </article>)}
        {providerState.error && <p role="alert" className="danger" aria-live="assertive" aria-atomic="true">{providerState.error}</p>}
      </div>

      <div className="module section-space">
        <div className="spread">
          <h2>{c.t('Espacios de trabajo', 'Workspaces')}</h2>
          <button type="button" className="primary" onClick={() => c.edit({ table: 'workspaces' })}>
            <Plus size={14} />
            {c.t('Nuevo espacio', 'New workspace')}
          </button>
        </div>
        {c.data.workspaces.map((w) => (
          <div className="record-row" key={w.id}>
            <span className="color-dot" style={{ background: text(w, 'color') }} />
            <strong>{w.name}</strong>
            {(w.archived_at || w.id === c.workspace?.id) && (
              <StatusBadge value={w.archived_at ? 'archived' : 'active'} />
            )}
            {!w.archived_at && w.id !== c.workspace?.id && (
              <button type="button" onClick={() => void c.set('workspace', w.id)}>
                {c.t('Seleccionar', 'Select')}
              </button>
            )}
            <EntityActions table="workspaces" row={w} archive />
          </div>
        ))}
      </div>

      <div className="module section-space">
        <div className="spread">
          <h2>{c.t('Miembros locales', 'Local members')}</h2>
          <button type="button" disabled={!c.workspace} onClick={() => c.edit({ table: 'members' })}>
            <Plus size={14} />
            {c.t('Añadir miembro', 'Add member')}
          </button>
        </div>
        <p className="muted" style={{ margin: '6px 0 10px' }}>
          {c.t('Responsables para las tareas. No crean cuentas ni acceso remoto.', 'Task assignees. They do not create accounts or remote access.')}
        </p>
        {c.data.members
          .filter((m) => m.workspace_id === c.workspace?.id)
          .map((m) => (
            <div className="record-row" key={m.id}>
              <AvatarChip name={text(m, 'name')} />
              {text(m, 'github_login') && <span className="muted">@{text(m, 'github_login')}</span>}
              <span className="pill">{c.word(text(m, 'role'))}</span>
              <EntityActions table="members" row={m} />
            </div>
          ))}
        {!c.data.members.some((m) => m.workspace_id === c.workspace?.id) && (
          <p className="muted">{c.t('Sin miembros locales en este espacio.', 'No local members in this workspace.')}</p>
        )}
      </div>

      <div className="module section-space">
        <h2>
          <Database size={16} />
          {c.t('Almacenamiento y copias', 'Storage and backups')}
        </h2>
        <div className="form-grid" style={{ margin: '12px 0' }}>
          <label>
            <span>{c.t('Generaciones Wiki y Arquitectura conservadas', 'Wiki and Architecture generations kept')}</span>
            <select
              value={retention}
              onChange={(e) => void c.set('analysis_retention_generations', e.target.value)}
            >
              {!retentionOptions.includes(retention) && <option value={retention}>{retention}</option>}
              {retentionOptions.map((value) => (
                <option key={value} value={value}>{value}</option>
              ))}
            </select>
          </label>
          <p className="muted wide" style={{ margin: 0 }}>
            {c.t(
              'Por proyecto, incluida la generación activa. Límite predeterminado: 10. Al publicar una Wiki nueva se eliminan las generaciones más antiguas y su caché de Arquitectura.',
              'Per project, including the active generation. Default limit: 10. Publishing a new Wiki removes older generations and their Architecture cache.',
            )}
          </p>
        </div>
        {storage && (
          <>
            <p className="path">{storage.path}</p>
            <div className="tags" style={{ marginBottom: 8 }}>
              <span className="pill">SQLite</span>
              <span className="pill">WAL: {storage.journalMode}</span>
              <span className="pill tabular">Schema v{storage.schemaVersion}</span>
              <span className="pill tabular">{formatBytes(storage.bytes)}</span>
            </div>
            <div className="toolbar">
              <button type="button" onClick={() => void c.run(() => api('open_data_folder', { kind: 'data' }))}>
                <FolderOpen size={14} />
                {c.t('Abrir carpeta de datos', 'Open data folder')}
              </button>
              <button type="button" onClick={() => void c.run(() => api('open_data_folder', { kind: 'backups' }))}>
                <FolderOpen size={14} />
                {c.t('Abrir respaldos', 'Open backups')}
              </button>
            </div>
          </>
        )}

        {backups && (
          <p className="muted path">
            {c.t('Directorio de copias', 'Backup directory')}: {backups.directory}
          </p>
        )}

        <div className="toolbar">
          <button
            type="button"
            className="primary"
            disabled={c.busy}
            onClick={() => void c.run(() => api('create_backup'), c.t('Copia creada', 'Backup created')).then(load)}
          >
            <ShieldCheck size={14} />
            {c.t('Crear copia', 'Create backup')}
          </button>
          <button type="button" onClick={() => void load()}>
            <RefreshCw size={14} />
            {c.t('Actualizar lista', 'Refresh list')}
          </button>
        </div>

        {backups?.files.map((f) => (
          <div className="record-row" key={f.name}>
            <span className="mono" style={{ fontSize: 12.5 }}>{f.name}</span>
            <small className="muted tabular">{formatBytes(f.bytes)}</small>
            <button type="button" onClick={() => setRestore(f.name)}>
              {c.t('Restaurar', 'Restore')}
            </button>
          </div>
        ))}

        {restore && (
          <div className="confirm-inline">
            <p>
              {c.t(
                'Se reemplazarán todos los datos locales. Se creará antes una copia preventiva. ¿Continuar?',
                'All local data will be replaced. A safety backup will be created first. Continue?',
              )}
            </p>
            <button type="button" onClick={() => setRestore('')}>
              {c.t('Cancelar', 'Cancel')}
            </button>
            <button
              type="button"
              className="danger-solid"
              disabled={c.busy}
              onClick={() =>
                void c
                  .run(() => api('restore_backup', { name: restore }), c.t('Copia restaurada', 'Backup restored'))
                  .then((ok) => {
                    if (ok) {
                      setRestore('');
                      void load();
                    }
                  })
              }
            >
              {c.t('Confirmar restauración', 'Confirm restore')}
            </button>
          </div>
        )}

        <p className="muted" style={{ fontSize: 12.5, marginTop: 10 }}>
          {c.t(
            'Para transferir datos entre dispositivos, copia manualmente el archivo de respaldo a este directorio en el otro equipo y restáuralo. La restauración reemplaza, no fusiona. Los archivos no están cifrados.',
            'To transfer data across devices, copy the backup file into this directory on the other device and restore it. Restore replaces data; it does not merge it. Files are not encrypted.',
          )}
        </p>

        {error && (
          <p role="alert" className="error-banner" aria-live="assertive" aria-atomic="true">
            {error}
          </p>
        )}
      </div>

      <Exchange />

      <div className="module section-space">
        <div style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
          <BrandLogo size={48} />
          <h2 style={{ margin: 0 }}>{c.t('Acerca de Formyx', 'About Formyx')}</h2>
        </div>
        <p style={{ fontWeight: 600, margin: '4px 0' }}>Formyx 1.0.0 · Andrés Báez · MIT</p>
        <p className="muted" style={{ margin: '2px 0' }}>Rust · Tauri · React · SQLite</p>
        <p className="muted" style={{ margin: '6px 0 0', fontSize: 12.5 }}>
          {c.t('Versión candidata sin certificación de compilación.', 'Release candidate without verified native compilation.')}
        </p>
      </div>
    </section>
  );
}

export function Automation() {
  const c = useProduct();
  const rules = c.data.rules.filter((r) => r.project_id === c.project?.id);
  const labels = c.data.labels.filter((r) => r.project_id === c.project?.id);

  return (
    <section className="dashboard">
      <Title
        title={c.t('Automatizaciones y etiquetas', 'Automations and labels')}
        description={c.t('Reglas locales deterministas al cambiar el estado de una tarea.', 'Deterministic local rules triggered by task status changes.')}
      />
      <ProjectRequired>
        <div className="module">
          <div className="spread" style={{ marginBottom: 10 }}>
            <h2 style={{ margin: 0 }}>
              <Zap size={16} />
              {c.t('Reglas', 'Rules')}
            </h2>
            <button type="button" className="primary" onClick={() => c.edit({ table: 'rules' })}>
              <Plus size={14} />
              {c.t('Nueva regla', 'New rule')}
            </button>
          </div>

          {rules.map((r) => (
            <div className="record-row" key={r.id}>
              <div>
                <strong>{r.name}</strong>
                <div className="tags" style={{ marginTop: 6 }}>
                  <StatusBadge value={text(r, 'trigger_status')} />
                  <ArrowRight size={13} className="muted" aria-hidden="true" />
                  <PriorityBadge value={text(r, 'action_priority')} />
                </div>
              </div>
              <label className="inline-check">
                <input
                  type="checkbox"
                  checked={r.enabled === 1}
                  onChange={(e) =>
                    void c.run(() =>
                      api('save_entity', {
                        table: 'rules',
                        id: r.id,
                        scope: null,
                        values: { enabled: e.target.checked ? 1 : 0 },
                      }),
                    )
                  }
                />
                {c.t('Activa', 'Enabled')}
              </label>
              <EntityActions table="rules" row={r} />
            </div>
          ))}

          {!rules.length && (
            <Empty
              message={c.t(
                'Crea una regla que asigne prioridad cuando una tarea entre en un estado.',
                'Create a rule that sets priority when a task enters a status.',
              )}
              action={{ label: c.t('Crear regla', 'Create rule'), onClick: () => c.edit({ table: 'rules' }) }}
            />
          )}

          <p className="muted" style={{ fontSize: 12.5, marginTop: 12 }}>
            {c.t(
              'Si coinciden varias reglas, se aplica una sola de forma determinista. No se ejecutan scripts ni comandos.',
              'If several rules match, only one is applied deterministically. No scripts or commands execute.',
            )}
          </p>
        </div>

        <div className="module section-space">
          <div className="spread" style={{ marginBottom: 10 }}>
            <h2 style={{ margin: 0 }}>{c.t('Etiquetas', 'Labels')}</h2>
            <button type="button" onClick={() => c.edit({ table: 'labels' })}>
              <Plus size={14} />
              {c.t('Nueva etiqueta', 'New label')}
            </button>
          </div>
          {labels.map((l) => (
            <div className="record-row" key={l.id}>
              <span className="pill">
                <span className="color-dot" style={{ background: text(l, 'color') }} />
                <strong>{l.name}</strong>
              </span>
              <EntityActions table="labels" row={l} />
            </div>
          ))}
          {!labels.length && (
            <p className="muted">{c.t('Sin etiquetas en este proyecto.', 'No labels in this project.')}</p>
          )}
        </div>
      </ProjectRequired>
    </section>
  );
}

export function GitHub({
  login,
  setLogin,
  sessionStatus,
  setSessionStatus,
}: {
  login: string;
  setLogin: (s: string) => void;
  sessionStatus: 'saved-unvalidated' | 'valid' | 'renewing' | 'offline' | 'expired' | 'disconnected' | 'secure-store-error' | 'error';
  setSessionStatus: (status: 'saved-unvalidated' | 'valid' | 'renewing' | 'offline' | 'expired' | 'disconnected' | 'secure-store-error' | 'error') => void;
}) {
  const c = useProduct();
  const [oauthEnabled, setOauthEnabled] = useState(false);
  const [device, setDevice] = useState<{ userCode: string; verificationUri: string; expiresIn: number; interval: number } | null>(null);
  const [remember, setRemember] = useState(true);
  const [authError, setAuthError] = useState('');
  const [remaining, setRemaining] = useState(0);
  const polling = useRef(false);
  const timer = useRef<number | null>(null);
  const nextInterval = useRef(5);
  const rememberRef = useRef(remember);
  const [repos, setRepos] = useState<Repo[]>([]);
  const [repoPage, setRepoPage] = useState(0);
  const [repoHasMore, setRepoHasMore] = useState(false);
  const [repoSearch, setRepoSearch] = useState('');
  const [repoOwner, setRepoOwner] = useState('');
  const [repoLanguage, setRepoLanguage] = useState('');
  const [repoVisibility, setRepoVisibility] = useState('');
  const [selectedRepos, setSelectedRepos] = useState<number[]>([]);
  const [importing, setImporting] = useState<number[]>([]);
  const [importBatch, setImportBatch] = useState(false);
  const [importHistory, setImportHistory] = useState(false);
  const batchLock = useRef(false);
  const importInFlight = useRef(new Set<number>());
  const [, setImportCancelled] = useState(false);
  const importCancelledRef = useRef(false);
  const [importResults, setImportResults] = useState<Record<string, { message: string; syncPending: boolean }>>({});
  const [query, setQuery] = useState('');
  const [kind, setKind] = useState('issues');
  const [result, setResult] = useState<SyncResult | null>(null);
  const [selected, setSelected] = useState<Row | null>(null);
  const [repo, setRepo] = useState('');
  const [refreshKey, setRefreshKey] = useState('');
  const [commitQuery, setCommitQuery] = useState('');
  const [commitPage, setCommitPage] = useState(1);
  const [commitHasMore, setCommitHasMore] = useState(false);
  const [selectedCommit, setSelectedCommit] = useState<Record<string, unknown> | null>(null);
  const [selectedBranch, setSelectedBranch] = useState(text(c.project ?? { id: '' }, 'selected_branch'));
  const [syncOperations, setSyncOperations] = useState(0);
  const refreshInFlight = useRef(false);
  const p = c.project;
  const refresh = c.refresh;
  const runSync = async <T,>(command: string, args: Record<string, unknown> = {}): Promise<T> => {
    setSyncOperations((count) => count + 1);
    try {
      const result = await api<T>(command, args);
      await refresh();
      return result;
    } finally {
      setSyncOperations((count) => Math.max(0, count - 1));
    }
  };
  useEffect(() => {
    if (!syncOperations) return;
    const poll = window.setInterval(() => {
      if (refreshInFlight.current) return;
      refreshInFlight.current = true;
      void refresh().catch(() => undefined).finally(() => { refreshInFlight.current = false; });
    }, 1200);
    return () => window.clearInterval(poll);
  }, [syncOperations, refresh]);
  const loadRepoPage = async (page: number, reset = false) => {
    const data = await api<RepoPage>('github_repos_page', { page });
    setRepos((existing) => Array.from(new Map([...(reset ? [] : existing), ...data.repos].map((r) => [r.id, r])).values()));
    setRepoPage(page);
    setRepoHasMore(data.has_more);
  };
  const importRepos = async (ids: number[]) => {
    if (batchLock.current || !c.workspace) return;
    batchLock.current = true;
    setImportBatch(true);
    importCancelledRef.current = false;
    setImportCancelled(false);
    const workspaceId = c.workspace.id;
    const items = new Map(repos.map((r) => [r.id, r]));
    const pending: { id: number; projectId: string }[] = [];
    try {
      // Local projects first: do not block import behind commit, issue or branch downloads.
      for (const id of new Set(ids)) {
        if (importCancelledRef.current) break;
        const item = items.get(id);
        if (!item) continue;
        if (item.imported && item.project_id && importResults[id]?.syncPending) {
          pending.push({ id, projectId: item.project_id });
          continue;
        }
        if (item.imported) continue;
        importInFlight.current.add(id);
        setImporting([id]);
        try {
          const imported = await api<{ project_id: string; created: boolean }>('github_import_repo', { repository: item, workspaceId });
          setRepos((current) => current.map((r) => r.id === id ? { ...r, imported: true, project_id: imported.project_id } : r));
          setSelectedRepos((current) => current.filter((key) => key !== id));
          pending.push({ id, projectId: imported.project_id });
          setImportResults((current) => ({ ...current, [id]: { message: c.t('Proyecto creado; historial pendiente', 'Project created; history pending'), syncPending: true } }));
        } catch (e) {
          setImportResults((current) => ({ ...current, [id]: { message: String(e), syncPending: false } }));
        } finally {
          importInFlight.current.delete(id);
        }
      }
      await refresh();
      // Existing projects provide an explicit retry even when initial history download is disabled.
      for (const item of pending) {
        if (importCancelledRef.current) break;
        if (!importHistory && !items.get(item.id)?.imported) continue;
        setImporting([item.id]);
        try {
          await api('github_sync_project', { project: item.projectId });
          setImportResults((current) => ({ ...current, [item.id]: { message: c.t('Importado y sincronizado', 'Imported and synced'), syncPending: false } }));
        } catch (e) {
          setImportResults((current) => ({ ...current, [item.id]: { message: `${c.t('Historial pendiente', 'History pending')}: ${String(e)}`, syncPending: true } }));
        }
      }
      if (pending.length) await refresh();
    } finally {
      setImporting([]);
      setImportBatch(false);
      batchLock.current = false;
    }
  };
  const filteredRepos = repos.filter((r) =>
    (!repoSearch || `${r.name} ${r.description ?? ''}`.toLowerCase().includes(repoSearch.toLowerCase())) &&
    (!repoOwner || r.owner === repoOwner) &&
    (!repoLanguage || r.language === repoLanguage) &&
    (!repoVisibility || r.visibility === repoVisibility),
  );
  useEffect(() => { rememberRef.current = remember; }, [remember]);

  useEffect(() => {
    void api<boolean>('github_oauth_enabled').then(setOauthEnabled);
  }, []);

  useEffect(() => {
    if (!device) return;
    const timer = window.setInterval(() => setRemaining((n) => Math.max(0, n - 1)), 1000);
    return () => window.clearInterval(timer);
  }, [device]);

  useEffect(() => {
    if (!device || remaining > 0) return;
    polling.current = false;
    if (timer.current !== null) window.clearTimeout(timer.current);
    void api('github_oauth_cancel');
    setDevice(null);
    setAuthError(c.t('El código de autorización ha caducado.', 'Authorization code expired.'));
  }, [c, device, remaining]);

  useEffect(() => {
    if (!device || !polling.current) return;
    let cancelled = false;
    nextInterval.current = device.interval;
    const poll = async () => {
      try {
        const status = await api<{ pending?: boolean; login?: string; interval?: number }>('github_oauth_poll', {
          interval: nextInterval.current,
          expiresIn: device.expiresIn,
          remember: rememberRef.current,
        });
        if (cancelled) return;
        if (status.pending) {
          nextInterval.current = status.interval ?? nextInterval.current;
          timer.current = window.setTimeout(() => void poll(), nextInterval.current * 1000);
        } else if (status.login) {
          setLogin(status.login); setSessionStatus('valid'); setDevice(null); polling.current = false;
        }
      } catch (e) {
        if (!cancelled) { setAuthError(String(e)); setDevice(null); polling.current = false; }
      }
    };
    timer.current = window.setTimeout(() => void poll(), device.interval * 1000);
    return () => { cancelled = true; if (timer.current !== null) window.clearTimeout(timer.current); };
  }, [device, setLogin, setSessionStatus]);

  const projectCache = c.data.github_cache.filter((r) => r.project_id === p?.id);
  const repoRecord = c.data.github_repositories.find((r) => r.project_id === p?.id);
  const branches = projectCache.filter((r) => r.kind === 'branches');
  const commits = c.data.github_commits
    .filter(
      (r) =>
        r.project_id === p?.id &&
        (!commitQuery ||
          `${text(r, 'message')} ${text(r, 'sha')} ${text(r, 'author_name')}`
            .toLowerCase()
            .includes(commitQuery.toLowerCase())),
    )
    .sort((a, b) => text(b, 'committed_at').localeCompare(text(a, 'committed_at')));
  const items = projectCache.filter(
    (r) =>
      r.kind === kind &&
      `${r.title} ${r.state}`.toLowerCase().includes(query.toLowerCase()),
  );

  return (
    <section className="dashboard">
      <Title
        title="GitHub"
        description={c.t('Conexión de solo lectura, caché SQLite local e importación de incidencias.', 'Read-only connection, local SQLite cache and issue import.')}
      />

      <div className="module">
        <div className="spread" style={{ marginBottom: 8 }}>
          <h2 style={{ margin: 0 }}>
            <KeyRound size={16} />
            {c.t('Cuenta y sesión', 'Account and session')}
          </h2>
          {login && (
            <span className="pill status-completed">
              <span className="pill-dot" style={{ background: 'var(--success)' }} />
              @{login}
            </span>
          )}
        </div>
        <p className="muted" role="status" aria-live="polite">
          {sessionStatus === 'saved-unvalidated' ? c.t('Sesión guardada; comprobando en segundo plano…', 'Saved session; validating in background…')
            : sessionStatus === 'valid' ? c.t('Sesión válida.', 'Session valid.')
              : sessionStatus === 'renewing' ? c.t('Renovando sesión…', 'Refreshing session…')
                : sessionStatus === 'offline' ? c.t('Sin conexión con GitHub. La sesión guardada no se ha eliminado; los datos locales siguen disponibles.', 'GitHub is offline. The saved session was kept; local data remains available.')
                  : sessionStatus === 'expired' ? c.t('La sesión expiró. Vuelve a autorizar GitHub.', 'Session expired. Re-authorize GitHub.')
                    : sessionStatus === 'secure-store-error' ? c.t('No se pudo acceder al almacén seguro del sistema. La credencial no se eliminó.', 'Could not access system secure storage. The credential was not deleted.')
                      : sessionStatus === 'error' ? c.t('No se pudo validar la sesión. La credencial guardada se conserva.', 'Could not validate the session. The saved credential was kept.')
                        : c.t('Sesión desconectada.', 'Disconnected.')}
        </p>

        {login ? (
          <div className="spread" style={{ marginTop: 10 }}>
            <span className="muted">{c.t('Sesión activa en memoria.', 'Active session in memory.')}</span>
            <button
              type="button"
              onClick={() =>
                void c.run(async () => {
                  await api('github_disconnect');
                  setLogin('');
                  setSessionStatus('disconnected');
                  setRepos([]);
                })
              }
            >
              {c.t('Desconectar', 'Disconnect')}
            </button>
          </div>
        ) : !oauthEnabled ? (
          <p role="status" aria-live="polite">{c.t('La autorización de GitHub no está disponible en esta compilación.', 'GitHub authorization is unavailable in this build.')}</p>
        ) : device ? (
          <div role="status" aria-live="polite">
            <p>{c.t('Introduce este código en GitHub:', 'Enter this code on GitHub:')}</p>
            <strong style={{ fontSize: 24, letterSpacing: 2 }}>{device.userCode}</strong>
            <div className="toolbar">
              <button type="button" onClick={() => void navigator.clipboard.writeText(device.userCode)}>{c.t('Copiar código', 'Copy code')}</button>
              <button type="button" onClick={() => void api('github_oauth_open_verification', { url: device.verificationUri })}><ExternalLink size={14}/>{c.t('Abrir GitHub', 'Open GitHub')}</button>
              <span>{Math.floor(remaining / 60)}:{String(remaining % 60).padStart(2, '0')}</span>
              <button type="button" onClick={() => {
                polling.current = false;
                void api('github_oauth_cancel');
                setDevice(null);
                setAuthError(c.t('Autorización cancelada.', 'Authorization cancelled.'));
              }}>{c.t('Cancelar', 'Cancel')}</button>
            </div>
            <label><input type="checkbox" checked={remember} onChange={(e) => setRemember(e.target.checked)} />{c.t('Recordar sesión en el almacén seguro del sistema', 'Remember session in the system secure storage')}</label>
            <p>{c.t('Esperando confirmación…', 'Waiting for confirmation…')}</p>
            {authError && <p role="alert" aria-live="assertive" aria-atomic="true">{authError}</p>}
          </div>
        ) : (
          <div>
            <button type="button" className="primary" disabled={c.busy} onClick={() => {
              setAuthError('');
              void c.run(async () => {
                const d = await api<{ userCode: string; verificationUri: string; expiresIn: number; interval: number }>('github_oauth_start');
                if (!d) throw new Error('Respuesta OAuth vacía.');
                setDevice(d); setRemaining(d.expiresIn);
                nextInterval.current = d.interval;
                polling.current = true;
              }).catch((e) => setAuthError(String(e)));
            }}>{c.t('Continuar con GitHub', 'Continue with GitHub')}</button>
            {authError && <p role="alert" aria-live="assertive" aria-atomic="true">{authError}</p>}
          </div>
        )}

        <p className="muted" style={{ fontSize: 12.5, marginTop: 10 }}>
          {c.t(
            'La autorización de cuenta no instala la GitHub App ni concede acceso automático a repositorios. La sesión guardada solo se conserva en Keychain/Credential Manager; los datos locales siguen disponibles sin conexión.',
            'Account authorization does not install the GitHub App or automatically grant repository access. Remembered sessions are stored only in Keychain/Credential Manager; local data remains available offline.',
          )}
        </p>
      </div>

      {login && <TeamInvitations key={login} />}
      {login && (
        <div className="module section-space">
          <div className="spread">
            <h2>{c.t('Mis repositorios', 'My repositories')}</h2>
            <button
              type="button"
              disabled={c.busy}
              onClick={() => void c.run(async () => { await loadRepoPage(1, true); })}
            >
              <RefreshCw size={14} />
              {c.t('Consultar', 'Fetch')}
            </button>
          </div>
          <div className="toolbar">
            <label style={{ flex: 1 }}><Search size={14} aria-hidden="true" /><input value={repoSearch} onChange={(e) => setRepoSearch(e.target.value)} placeholder={c.t('Buscar repositorios…', 'Search repositories…')} aria-label={c.t('Buscar repositorios', 'Search repositories')} /></label>
            <select aria-label={c.t('Propietario', 'Owner')} value={repoOwner} onChange={(e) => setRepoOwner(e.target.value)}><option value="">{c.t('Todos los propietarios', 'All owners')}</option>{Array.from(new Set(repos.map((r) => r.owner))).map((owner) => <option key={owner}>{owner}</option>)}</select>
            <select aria-label={c.t('Lenguaje', 'Language')} value={repoLanguage} onChange={(e) => setRepoLanguage(e.target.value)}><option value="">{c.t('Todos los lenguajes', 'All languages')}</option>{Array.from(new Set(repos.map((r) => r.language).filter(Boolean))).map((language) => <option key={language!}>{language}</option>)}</select>
            <select aria-label={c.t('Visibilidad', 'Visibility')} value={repoVisibility} onChange={(e) => setRepoVisibility(e.target.value)}><option value="">{c.t('Toda visibilidad', 'All visibility')}</option><option value="public">{c.t('Público', 'Public')}</option><option value="private">{c.t('Privado', 'Private')}</option><option value="internal">{c.t('Interno', 'Internal')}</option></select>
          </div>
          {filteredRepos.some((r) => !r.imported) && <label className="inline-check"><input type="checkbox" checked={filteredRepos.filter((r) => !r.imported).every((r) => selectedRepos.includes(r.id))} onChange={(e) => setSelectedRepos((ids) => e.target.checked ? Array.from(new Set([...ids, ...filteredRepos.filter((r) => !r.imported).map((r) => r.id)])) : ids.filter((id) => !filteredRepos.some((r) => r.id === id)))} />{c.t('Seleccionar/deseleccionar todos los visibles', 'Select/deselect all visible')}</label>}
          <p className="muted">{selectedRepos.length} {c.t('seleccionados', 'selected')} · {importing.length} {c.t('en progreso', 'in progress')}</p>
          <button className="primary" type="button" disabled={!selectedRepos.some((id) => repos.some((r) => r.id === id && !r.imported)) || !c.workspace || importBatch} onClick={() => void importRepos(selectedRepos)}>{c.t('Importar seleccionados', 'Import selected')}</button>
          <label className="inline-check"><input type="checkbox" checked={importHistory} disabled={importBatch} onChange={(e) => setImportHistory(e.target.checked)} />{c.t('Descargar historial después de importar', 'Download history after importing')}</label>
          {importBatch && <button type="button" onClick={() => { importCancelledRef.current = true; setImportCancelled(true); }}>{c.t('Cancelar importación', 'Cancel import')}</button>}
          {Object.entries(importResults).map(([id, result]) => {
            const repoId = Number(id);
            const item = repos.find((r) => r.id === repoId);
            return item && <div className="record-row" key={`result-${id}`} role="status" aria-live="polite"><span>{item.name}: {result.message}</span>{!item.imported ? <button type="button" disabled={importBatch} onClick={() => void importRepos([repoId])}>{c.t('Reintentar', 'Retry')}</button> : result.syncPending && <button type="button" disabled={importBatch} onClick={() => void importRepos([repoId])}>{c.t('Reintentar sincronización', 'Retry sync')}</button>}</div>;
          })}
          {filteredRepos.map((r) => (
            <div className="record-row" key={r.id}>
              <label className="inline-check"><input type="checkbox" checked={selectedRepos.includes(r.id)} disabled={r.imported || importBatch} onChange={(e) => setSelectedRepos((ids) => e.target.checked ? Array.from(new Set([...ids, r.id])) : ids.filter((id) => id !== r.id))} />{r.name}</label>
              <span className="pill">{r.visibility || (r.private ? 'private' : 'public')}</span>
              {r.language && <span className="pill">{r.language}</span>}
              {r.imported && <StatusBadge value="completed" />}
              {importing.includes(r.id) && <span role="status" aria-live="polite">{c.t('Importando…', 'Importing…')}</span>}
              {r.description && <p className="muted">{r.description}</p>}
              {p && <button type="button" onClick={() => void c.run(() => api('save_entity', {
                table: 'projects',
                id: p.id,
                scope: null,
                values: { repository_url: r.html_url },
              }))}>{c.t('Vincular al proyecto actual', 'Link to current project')}</button>}
            </div>
          ))}
          {repoHasMore && <button type="button" disabled={c.busy} onClick={() => void c.run(() => loadRepoPage(repoPage + 1))}>{c.t('Cargar más repositorios', 'Load more repositories')}</button>}
        </div>
      )}

      <div className="module section-space">
        <h2>
          <GitBranch size={16} />
          {c.t('Repositorio vinculado', 'Linked repository')}
        </h2>
        <ProjectRequired>
          <div className="spread" style={{ marginTop: 8 }}>
            <span className="path" style={{ flex: 1 }}>
              {p?.repository_url || c.t('Sin repositorio vinculado', 'No linked repository')}
            </span>
            {p?.repository_url && (
              <button type="button" onClick={() => void c.run(() => api('open_repository', { id: p.id }))}>
                {c.t('Abrir en navegador', 'Open in browser')}
              </button>
            )}
          </div>

          <form
            className="toolbar"
            onSubmit={(e) => {
              e.preventDefault();
              if (p) {
                void c
                  .run(() =>
                    api('save_entity', {
                      table: 'projects',
                      id: p.id,
                      scope: null,
                      values: { repository_url: repo },
                    }),
                  )
                  .then((ok) => {
                    if (ok) setRepo('');
                  });
              }
            }}
          >
            <input
              aria-label={c.t('Repositorio', 'Repository')}
              value={repo}
              placeholder="owner/repository"
              onChange={(e) => setRepo(e.target.value)}
              required
            />
            <button type="submit">{c.t('Vincular', 'Link')}</button>
            <button
              type="button"
              className="primary"
              disabled={!p?.repository_url || c.busy}
                onClick={() => {
                  setResult(null);
                  setSelected(null);
                  void runSync<{ categories: SyncResult }>('github_sync_project', { project: p?.id })
                    .then((response) => setResult(response.categories));
                }}
            >
              <RefreshCw size={14} />
              {c.busy ? c.t('Sincronizando…', 'Syncing…') : c.t('Sincronizar datos', 'Sync data')}
            </button>
          </form>
          {(() => {
            const states = c.data.github_sync_state.filter((state) => state.project_id === p?.id);
            const priorities = ['syncing', 'auth_required', 'error', 'offline', 'partial', 'changes_available', 'ok', 'not_modified'];
            const status = priorities.find((candidate) => states.some((row) => text(row, 'last_status') === candidate)) ?? '';
            const labels: Record<string, string> = {
              syncing: c.t('Sincronizando', 'Syncing'),
              partial: c.t('Sincronización parcial', 'Partial sync'),
              changes_available: c.t('Hay cambios disponibles', 'Changes available'),
              offline: c.t('Sin conexión', 'Offline'),
              auth_required: c.t('Autenticación requerida', 'Authentication required'),
              error: c.t('Error de sincronización', 'Sync error'),
            };
            const successfulTimes = states.map((row) => text(row, 'last_synced_at')).filter(Boolean).sort();
            const successful = successfulTimes[successfulTimes.length - 1];
            return <div aria-live="polite" role="status">
              <strong>{labels[status] ?? (status === 'ok' || status === 'not_modified' ? c.t('Sincronizado', 'Synced') : c.t('Aún no sincronizado', 'Not synced yet'))}</strong>
              {successful && <span> · {c.t('Último éxito', 'Last success')}: {successful}</span>}
              {states.map((row) => text(row, 'last_error')).filter(Boolean).map((message) => <span className="danger" key={message}> · {message}</span>)}
              <span> · {c.t('Los datos en caché siguen disponibles sin conexión.', 'Cached data remains available offline.')}</span>
            </div>;
          })()}
          <div className="toolbar">
            <button type="button" disabled={!p?.repository_url} onClick={() => p && void runSync('github_sync_project', { project: p.id })}>{c.t('Sincronizar proyecto', 'Sync project')}</button>
            <button type="button" disabled={!p?.repository_url} onClick={() => p && void api('github_cancel_sync', { project: p.id })}>{c.t('Cancelar sincronización', 'Cancel sync')}</button>
            <button type="button" onClick={() => void runSync('github_sync_all')}>{c.t('Sincronizar todo', 'Sync all')}</button>
            <button type="button" onClick={() => void api('github_cancel_sync', { all: true })}>{c.t('Cancelar todo', 'Cancel all')}</button>
            <label>{c.t('Modo de sincronización', 'Sync mode')}<select value={c.data.settings.github_auto_sync ?? 'manual'} onChange={(e) => void c.set('github_auto_sync', e.target.value)}><option value="manual">Manual</option><option value="on_open">{c.t('Al abrir', 'On open')}</option><option value="periodic">{c.t('Periódica', 'Periodic')}</option></select></label>
            <label>{c.t('Intervalo (minutos)', 'Interval (minutes)')}<select value={c.data.settings.github_sync_interval_minutes ?? '60'} onChange={(e) => void c.set('github_sync_interval_minutes', e.target.value)}>{['15', '30', '60', '180', '360'].map((minutes) => <option key={minutes} value={minutes}>{minutes}</option>)}</select></label>
          </div>

          {result && (
            <div className="sync-result">
              <strong className="tabular">
                {result.count} {c.t('registros descargados', 'records downloaded')}
              </strong>
              {result.partial.length > 0 && (
                <p className="muted" style={{ margin: '4px 0 0' }}>
                  {c.t('Límite de 10 000 registros alcanzado en', '10,000-record limit reached in')}:{' '}
                  {result.partial.join(', ')}
                </p>
              )}
              {result.warnings.map((w) => (
                <p key={w} className="danger" style={{ margin: '4px 0 0' }}>
                  {w}
                </p>
              ))}
            </div>
          )}

          <p className="muted" style={{ fontSize: 12.5 }}>
            {c.t(
              'Sincronización de solo lectura, hasta 10 000 registros por categoría. No modifica GitHub. Los cambios locales no se envían y la importación no sobrescribe tareas existentes.',
              'Read-only sync, up to 10,000 records per category. Does not change GitHub. Local changes are not pushed, and imports do not overwrite existing tasks.',
            )}
          </p>
        </ProjectRequired>
      </div>

      <div className="module section-space">
        <div className="spread">
          <h2>{c.t('Historial de commits', 'Commit history')}</h2>
          <span className="muted">
            {repoRecord?.last_synced_at
              ? `${c.t('Última sincronización', 'Last synced')}: ${text(repoRecord, 'last_synced_at')}`
              : c.t('Aún no sincronizado', 'Not synced yet')}
          </span>
        </div>
        <ProjectRequired>
          <div className="toolbar">
            <select
              aria-label={c.t('Rama consultada', 'Branch')}
              value={selectedBranch || text(repoRecord ?? { id: '' }, 'selected_branch')}
              onChange={(event) => {
                const branch = event.target.value;
                setSelectedBranch(branch);
                if (p) {
                  void c.run(async () => {
                    await api('github_select_branch', { project: p.id, branch });
                    const result = await api<{ hasMore?: boolean }>('github_sync_project_repo', {
                      project: p.id,
                      branch,
                      page: 1,
                    });
                    setCommitPage(1);
                    setCommitHasMore(!!result.hasMore);
                  });
                }
              }}
              disabled={!p?.repository_url || !branches.length}
            >
              {branches.map((branch) => (
                <option key={branch.id} value={text(branch, 'title')}>{text(branch, 'title')}</option>
              ))}
              {!branches.length && <option value="">{c.t('Sin ramas en caché', 'No cached branches')}</option>}
            </select>
            <input
              value={commitQuery}
              onChange={(event) => setCommitQuery(event.target.value)}
              placeholder={c.t('Buscar mensaje, SHA o autor…', 'Search message, SHA or author…')}
              aria-label={c.t('Buscar commits', 'Search commits')}
            />
            <button
              type="button"
              className="primary"
              disabled={!p?.repository_url || c.busy}
              onClick={() =>
                void c.run(async () => {
                  const result = await api<{ hasMore?: boolean }>('github_sync_project_repo', {
                    project: p?.id,
                    branch: selectedBranch || null,
                    page: 1,
                    force: true,
                  });
                  setCommitPage(1);
                  setCommitHasMore(!!result.hasMore);
                }, c.t('Commits actualizados', 'Commits refreshed'))
              }
            >
              <RefreshCw size={14} />
              {c.t('Sincronizar commits', 'Sync commits')}
            </button>
          </div>
          {commits.slice(0, 100).map((commit) => {
            const day = text(commit, 'committed_at').slice(0, 10);
            const linked = c.data.task_commit_links.filter((link) => link.commit_id === commit.id);
            return (
              <article className="record-row" key={commit.id}>
                <div style={{ minWidth: 0, flex: 1 }}>
                  <strong>{text(commit, 'message').split('\n')[0]}</strong>
                  <small className="muted" style={{ display: 'block' }}>
                    <code>{text(commit, 'short_sha')}</code> · {text(commit, 'author_name')} · {day} · {text(commit, 'branch')}
                  </small>
                  {linked.length > 0 && (
                    <small className="muted">
                      {c.t('Vinculado a', 'Linked to')}: {linked.map((link) => c.tasks.find((task) => task.id === link.task_id)?.title).filter(Boolean).join(', ')}
                    </small>
                  )}
                </div>
                <select
                  aria-label={c.t('Vincular commit a tarea', 'Link commit to task')}
                  defaultValue=""
                  disabled={c.busy || !c.tasks.length}
                  onChange={(event) => {
                    const taskId = event.target.value;
                    if (taskId) {
                      void c.run(() =>
                        api('link_task_commit', { taskId, commitId: commit.id }),
                      );
                      event.target.value = '';
                    }
                  }}
                >
                  <option value="">{c.t('Vincular a tarea…', 'Link to task…')}</option>
                  {c.tasks.filter((task) => !task.archived_at).map((task) => (
                    <option key={task.id} value={task.id}>{task.title}</option>
                  ))}
                </select>
                <button
                  type="button"
                  onClick={() =>
                    void c.run(async () =>
                      setSelectedCommit(await api<Record<string, unknown>>('github_fetch_commit_detail', {
                        project: p?.id,
                        commitId: commit.id,
                      })),
                    )
                  }
                >
                  {c.t('Detalles', 'Details')}
                </button>
                <a
                  className="icon-button"
                  href={text(commit, 'url')}
                  target="_blank"
                  rel="noreferrer"
                  aria-label={c.t('Abrir en GitHub', 'Open on GitHub')}
                >
                  <ExternalLink size={15} />
                </a>
              </article>
            );
          })}
          {!commits.length && (
            <Empty message={c.t('No hay commits almacenados para este proyecto. Sincroniza el repositorio para consultarlos sin conexión.', 'No commits cached for this project. Sync the repository to make them available offline.')} />
          )}
          {commitHasMore && (
            <button
              type="button"
              disabled={c.busy}
              onClick={() =>
                void c.run(async () => {
                  const nextPage = commitPage + 1;
                  const result = await api<{ hasMore?: boolean }>('github_sync_project_repo', {
                    project: p?.id,
                    branch: selectedBranch || null,
                    page: nextPage,
                  });
                  setCommitPage(nextPage);
                  setCommitHasMore(!!result.hasMore);
                })
              }
            >
              {c.t('Cargar más', 'Load more')}
            </button>
          )}
          {selectedCommit && (
            <div className="module section-space">
              <div className="spread">
                <h3>{String(selectedCommit.message ?? '')}</h3>
                <button type="button" onClick={() => setSelectedCommit(null)}>{c.t('Cerrar', 'Close')}</button>
              </div>
              <p className="muted">
                {String(selectedCommit.sha ?? '')} · {String(selectedCommit.author_name ?? '')}
              </p>
              <p>{String(selectedCommit.description ?? '')}</p>
              <p>{c.t('Cambios', 'Changes')}: +{String(selectedCommit.additions ?? 0)} / −{String(selectedCommit.deletions ?? 0)}</p>
              <a href={String(selectedCommit.url ?? '#')} target="_blank" rel="noreferrer">
                {c.t('Ver en GitHub', 'View on GitHub')}
              </a>
            </div>
          )}
        </ProjectRequired>
      </div>

      <div className="module section-space">
        <h2>{c.t('Datos del repositorio', 'Repository data')}</h2>

        <div className="toolbar">
          <div className="segmented" role="tablist" aria-label={c.t('Tipo de registro', 'Record type')} style={{ flexWrap: 'wrap' }}>
            {GITHUB_KINDS.map((k) => {
              const count = projectCache.filter((r) => r.kind === k).length;
              return (
                <button
                  key={k}
                  type="button"
                  role="tab"
                  aria-selected={kind === k}
                  className={kind === k ? 'active' : ''}
                  onClick={() => {
                    setKind(k);
                    setSelected(null);
                  }}
                >
                  <span>{c.word(k)}</span>
                  {count > 0 && <span className="tabular" style={{ opacity: 0.7 }}>({count})</span>}
                </button>
              );
            })}
          </div>
          <input
            value={query}
            placeholder={c.t('Filtrar en caché…', 'Filter cached…')}
            onChange={(e) => setQuery(e.target.value)}
          />
        </div>

        {items.slice(0, 300).map((r) => {
          const linked = c.data.tasks.some(
            (t) => t.project_id === p?.id && t.external_id === `github:${r.remote_key}`,
          );
          return (
            <div className="record-row" key={r.id}>
              <button type="button" className="text-button" onClick={() => setSelected(r)}>
                <strong>{r.title || r.remote_key}</strong>
              </button>
              <StatusBadge value={text(r, 'state') === 'closed' ? 'completed' : text(r, 'state')} />
              {kind === 'issues' &&
                (linked ? (
                  <button type="button" disabled={c.busy || !p} onClick={() => setRefreshKey(String(r.remote_key))}>
                    {c.t('Actualizar tarea', 'Refresh task')}
                  </button>
                ) : (
                  <button
                    type="button"
                    disabled={c.busy || !p}
                    onClick={() =>
                      void c.run(
                        () => api('import_issue', { project: p?.id, key: r.remote_key }),
                        c.t('Incidencia importada como tarea', 'Issue imported as task'),
                      )
                    }
                  >
                    {c.t('Importar tarea', 'Import task')}
                  </button>
                ))}
            </div>
          );
        })}

        {!items.length && <Empty message={c.t('No hay datos en caché para esta categoría.', 'No cached data for this category.')} />}

        {refreshKey && (
          <div className="confirm-inline">
            <p>
              {c.t(
                'Se reemplazarán título y descripción por los datos de GitHub. El estado de cierre también se actualizará; las demás asignaciones locales se conservan.',
                'Title and description will be replaced with GitHub data. Completion status is also updated; other local assignments are kept.',
              )}
            </p>
            <button type="button" onClick={() => setRefreshKey('')}>
              {c.t('Cancelar', 'Cancel')}
            </button>
            <button
              type="button"
              className="primary"
              disabled={c.busy}
              onClick={() =>
                void c
                  .run(() => api('refresh_issue', { project: p?.id, key: refreshKey }), c.t('Tarea actualizada', 'Task refreshed'))
                  .then((ok) => {
                    if (ok) setRefreshKey('');
                  })
              }
            >
              {c.t('Confirmar', 'Confirm')}
            </button>
          </div>
        )}

        {selected && items.some((r) => r.id === selected.id) && (
          <div className="module section-space" style={{ background: 'var(--panel-subtle)' }}>
            <div className="spread">
              <h2 style={{ margin: 0 }}>{selected.title}</h2>
              <button type="button" onClick={() => setSelected(null)}>
                {c.t('Cerrar', 'Close')}
              </button>
            </div>
            <p className="path" style={{ marginTop: 10 }}>
              {selected.url}
            </p>
            <pre className="plain-content">{selected.body || c.t('Sin descripción', 'No description')}</pre>
          </div>
        )}
      </div>

      {login && <RemoteProjects />}
    </section>
  );
}

function Exchange() {
  const c = useProduct();
  const [path, setPath] = useState('');
  const [file, setFile] = useState<File | null>(null);

  return (
    <div className="module section-space">
      <h2>{c.t('Intercambio de espacios de trabajo', 'Workspace exchange')}</h2>
      <p className="muted">
        {c.t(
          'Exporta un espacio completo y compártelo con otro dispositivo. La importación crea una copia independiente con identificadores nuevos; no modifica ni fusiona los espacios actuales. No incluye caché de GitHub ni credenciales. Los proyectos, las tareas y las notas pueden contener información privada.',
          'Export a workspace and share it with another device. Import creates an independent copy with new IDs; it does not modify or merge existing workspaces. GitHub cache and credentials are excluded. Projects, tasks and notes may contain private information.',
        )}
      </p>

      <div className="toolbar">
        <button
          type="button"
          className="primary"
          disabled={!c.workspace || c.busy}
          onClick={() =>
            void c.run(
              async () => setPath(await api<string>('export_workspace', { id: c.workspace?.id })),
              c.t('Espacio exportado', 'Workspace exported'),
            )
          }
        >
          <Download size={14} />
          {c.t('Exportar espacio activo', 'Export current workspace')}
        </button>
        <button type="button" onClick={() => void c.run(() => api('open_data_folder', { kind: 'exports' }))}>
          <FolderOpen size={14} />
          {c.t('Abrir exportaciones', 'Open exports')}
        </button>
      </div>

      {path && <p className="path">{path}</p>}

      <label style={{ marginTop: 10 }}>
        <span>{c.t('Importar paquete Formyx / DevFlow (máximo 10 MB)', 'Import Formyx / DevFlow package (maximum 10 MB)')}</span>
        <input
          type="file"
          accept=".json,application/json"
          onChange={(e) => setFile(e.target.files?.[0] ?? null)}
        />
      </label>

      {file && (
        <div className="tags" style={{ marginTop: 8 }}>
          <span className="pill">{file.name}</span>
          <span className="pill tabular">{formatBytes(file.size)}</span>
        </div>
      )}

      <button
        type="button"
        className="primary section-space"
        disabled={!file || file.size > 10_000_000 || c.busy}
        onClick={() => {
          if (file) {
            void c.run(async () => {
              const id = await api<string>('import_workspace', { content: await file.text() });
              await api('save_setting', { key: 'workspace', value: id });
              await api('save_setting', { key: 'project', value: '' });
              setFile(null);
            }, c.t('Espacio importado como copia', 'Workspace imported as a copy'));
          }
        }}
      >
        <Upload size={14} />
        {c.t('Importar como copia', 'Import as a copy')}
      </button>

      {file && file.size > 10_000_000 && (
        <p className="danger">{c.t('Archivo demasiado grande.', 'File is too large.')}</p>
      )}
    </div>
  );
}

function RemoteProjects() {
  const c = useProduct();
  const [owner, setOwner] = useState('');
  const [number, setNumber] = useState('1');
  const [organization, setOrganization] = useState(false);
  const [project, setProject] = useState<RemoteProject | null>(null);

  return (
    <div className="module section-space">
      <h2>GitHub Projects v2</h2>
      <p className="muted">
        {c.t(
          'Consulta tableros por propietario y número de proyecto. Requiere permisos de lectura de Projects. No modifica el tablero remoto.',
          'Read boards by owner and project number. Requires Projects read access. Does not change the remote board.',
        )}
      </p>
      <form
        className="toolbar"
        onSubmit={(e) => {
          e.preventDefault();
          setProject(null);
          void c.run(
            async () =>
              setProject(
                await api<RemoteProject>('github_project', {
                  owner,
                  number: Number(number),
                  organization,
                }),
              ),
            c.t('Tablero consultado', 'Board fetched'),
          );
        }}
      >
        <input
          placeholder={c.t('Propietario', 'Owner')}
          value={owner}
          required
          onChange={(e) => setOwner(e.target.value)}
        />
        <input
          type="number"
          aria-label={c.t('Número del proyecto', 'Project number')}
          min={1}
          max={2147483647}
          value={number}
          required
          onChange={(e) => setNumber(e.target.value)}
        />
        <label className="inline-check">
          <input
            type="checkbox"
            checked={organization}
            onChange={(e) => setOrganization(e.target.checked)}
          />
          {c.t('Organización', 'Organization')}
        </label>
        <button type="submit" className="primary" disabled={c.busy}>
          {c.t('Consultar tablero', 'Fetch board')}
        </button>
      </form>

      {project && (
        <>
          <h3>{project.title}</h3>
          <p className="path">{project.url}</p>
          {project.partial && (
            <p className="muted">{c.t('Se alcanzó el límite de 300 elementos.', '300-item limit reached.')}</p>
          )}
          <div className="kanban">
            {Array.from(
              new Set(project.items.map((r) => r.status ?? c.t('Sin estado', 'No status'))),
            ).map((status) => {
              const laneItems = project.items.filter(
                (r) => (r.status ?? c.t('Sin estado', 'No status')) === status,
              );
              return (
                <div className="kanban-lane" key={status}>
                  <div className="kanban-lane-header">
                    <span className="kanban-lane-title">{status}</span>
                    <span className="kanban-count">{laneItems.length}</span>
                  </div>
                  {laneItems.map((r) => (
                    <div key={r.id} className="kanban-card">
                      <strong>{r.title}</strong>
                      {r.url && <small className="muted path">{r.url}</small>}
                    </div>
                  ))}
                </div>
              );
            })}
          </div>
        </>
      )}
    </div>
  );
}
