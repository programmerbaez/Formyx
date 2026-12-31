import { useEffect, useState } from 'react';
import { Database, Download, FolderOpen, Laptop, Moon, Plus, RefreshCw, ShieldCheck, Sun, Upload } from 'lucide-react';
import { useProduct } from './context';
import { api, text } from './model';
import { AvatarChip, ColorSwatches, StatusBadge, formatBytes } from './ui';
import { BrandLogo } from '../../components/BrandLogo';
import type { DatabaseInfo } from '../../lib/database';
import { UpdatePanel } from './UpdatePanel';
import { EntityActions, Title } from './viewShared';

type BackupList = { directory: string; files: { name: string; bytes: number }[] };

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

      <UpdatePanel />

      <div className="module section-space">
        <div style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
          <BrandLogo size={48} />
          <h2 style={{ margin: 0 }}>{c.t('Acerca de Formyx', 'About Formyx')}</h2>
        </div>
        <p style={{ fontWeight: 600, margin: '4px 0' }}>Formyx 1.1.0 · Andrés Báez · MIT</p>
        <p className="muted" style={{ margin: '2px 0' }}>Rust · Tauri · React · SQLite</p>
        <p className="muted" style={{ margin: '6px 0 0', fontSize: 12.5 }}>
          {c.t('Versión candidata sin certificación de compilación multiplataforma.', 'Release candidate without verified cross-platform compilation.')}
        </p>
      </div>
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
