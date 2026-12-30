import { lazy, Suspense, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { Link, NavLink, Route, Routes, useLocation, useNavigate } from 'react-router-dom';
import {
  AlertCircle,
  AlertTriangle,
  CheckCircle2,
  ChevronRight,
  Keyboard,
  Laptop,
  Moon,
  PanelLeftClose,
  PanelLeftOpen,
  Plus,
  Search,
  Sun,
  X,
} from 'lucide-react';
import { BrandLogo } from '../components/BrandLogo';
import { navigation, type NavGroup } from './navigation';
import {
  api,
  dateNow,
  emptyData,
  errorText,
  text,
  translate,
  type Data,
  type Metrics,
  type Row,
  type Table,
} from '../features/product/model';
import { Context, useProduct, type Editor, type ProductContext } from '../features/product/context';
import { ProjectIcon, suggestPrefix } from '../features/product/ui';
import { useDialogFocus } from '../features/product/focus';
import { ProjectHeader } from '../features/product/ProjectHeader';
import { AnalysisRoute, analysisRoutes, analysisSidebarTarget } from './analysisRoutes';

const Dashboard = lazy(() => import('../features/product/Dashboard').then((module) => ({ default: module.Dashboard })));
const Projects = lazy(() => import('../features/product/Projects').then((module) => ({ default: module.Projects })));
const ProjectOverview = lazy(() => import('../features/product/ProjectOverview').then((module) => ({ default: module.ProjectOverview })));
const Tasks = lazy(() => import('../features/product/Tasks').then((module) => ({ default: module.Tasks })));
const ProjectCommits = lazy(() => import('../features/product/ProjectCommits').then((module) => ({ default: module.ProjectCommits })));
const Stages = lazy(() => import('../features/product/Stages').then((module) => ({ default: module.Stages })));
const Documents = lazy(() => import('../features/product/Documents').then((module) => ({ default: module.Documents })));
const ProjectSettings = lazy(() => import('../features/product/ProjectSettings').then((module) => ({ default: module.ProjectSettings })));
const GitHub = lazy(() => import('../features/product/GitHub').then((module) => ({ default: module.GitHub })));
const Analytics = lazy(() => import('../features/product/Analytics').then((module) => ({ default: module.Analytics })));
const Automation = lazy(() => import('../features/product/Automation').then((module) => ({ default: module.Automation })));
const Settings = lazy(() => import('../features/product/Settings').then((module) => ({ default: module.Settings })));
const Inbox = lazy(() => import('../features/product/Inbox').then((module) => ({ default: module.Inbox })));
const SearchView = lazy(() => import('../features/product/SearchView').then((module) => ({ default: module.SearchView })));
const EntityEditor = lazy(() => import('../features/product/Editor').then((module) => ({ default: module.EntityEditor })));

function accentTokens(hex: string) {
  const match = hex.match(/^#?([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i);
  const [r, g, b] = match
    ? [parseInt(match[1], 16), parseInt(match[2], 16), parseInt(match[3], 16)]
    : [105, 65, 133];
  const linear = [r, g, b].map((c) => {
    const s = c / 255;
    return s <= 0.04045 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
  });
  const luminance = 0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2];
  return {
    fg: luminance > 0.179 ? '#141414' : '#ffffff',
    soft: `rgba(${r}, ${g}, ${b}, 0.11)`,
    border: `rgba(${r}, ${g}, ${b}, 0.3)`,
    ring: `rgba(${r}, ${g}, ${b}, 0.22)`,
  };
}

export function App() {
  const [data, setData] = useState<Data>(emptyData);
  const [metrics, setMetrics] = useState<Metrics | null>(null);
  const [loaded, setLoaded] = useState(false);
  const [initialError, setInitialError] = useState('');
  const [busy, setBusy] = useState(false);
  const operation = useRef(false);
  const [notice, setNotice] = useState('');
  const [failure, setFailure] = useState('');
  const [editor, setEditor] = useState<Editor | null>(null);
  const [confirm, setConfirm] = useState<{ table: Table; row: Row } | null>(null);
  const [shortcutsOpen, setShortcutsOpen] = useState(false);
  const [query, setQuery] = useState('');
  const [login, setLogin] = useState('');
  const [githubSessionStatus, setGithubSessionStatus] = useState<
    'saved-unvalidated' | 'valid' | 'renewing' | 'offline' | 'expired' | 'disconnected' | 'secure-store-error' | 'error'
  >('saved-unvalidated');
  const [quick, setQuick] = useState(false);

  const searchRef = useRef<HTMLInputElement>(null);
  const quickRef = useRef<HTMLDivElement>(null);
  const quickTriggerRef = useRef<HTMLButtonElement>(null);
  const quickOpenWithKeyboard = useRef<'first' | 'last' | null>(null);
  const confirmRef = useRef<HTMLDivElement>(null);
  const shortcutsRef = useRef<HTMLDivElement>(null);
  useDialogFocus(!!confirm, confirmRef, () => { if (!busy) setConfirm(null); });
  useDialogFocus(shortcutsOpen, shortcutsRef, () => setShortcutsOpen(false));
  const restored = useRef(false);
  const autoSyncRunning = useRef(false);
  const navigate = useNavigate();
  const location = useLocation();

  const language = data.settings.language ?? 'es';
  const t = useCallback((es: string, en: string) => (language === 'es' ? es : en), [language]);
  const word = useCallback((v: string) => translate(v, language), [language]);

  const workspace =
    data.workspaces.find((w) => w.id === data.settings.workspace && !w.archived_at) ??
    data.workspaces.find((w) => !w.archived_at);
  const projects = useMemo(
    () => data.projects.filter((p) => p.workspace_id === workspace?.id),
    [data.projects, workspace?.id],
  );
  const activeProjects = useMemo(
    () => projects.filter((p) => !p.archived_at && p.status !== 'archived'),
    [projects],
  );
  const savedProjectRoute = data.settings.last_view?.match(/^\/projects\/([^/]+)\/(overview|board|commits|cycles|roadmap|documents|wiki|architecture|settings)$/);
  const selectedProject =
    activeProjects.find((p) => p.id === data.settings.project) ?? activeProjects[0];
  const projectRoute = location.pathname.match(/^\/projects\/([^/]+)\/(overview|board|commits|cycles|roadmap|documents|wiki|architecture|settings)$/);
  const projectRoutePath = projectRoute?.[0];
  const savedProjectRoutePath = savedProjectRoute?.[0];
  const savedProjectRouteId = savedProjectRoute?.[1];
  const projectRouteActive = !!projectRoutePath;
  let routeProjectId: string | undefined;
  try {
    routeProjectId = projectRoute ? decodeURIComponent(projectRoute[1]) : undefined;
  } catch {
    routeProjectId = undefined;
  }
  const routeProject = projectRoute
    ? activeProjects.find((p) => p.id === routeProjectId)
    : undefined;
  const routeProjectIdResolved = routeProject?.id;
  const project = projectRoute ? routeProject : selectedProject;
  const tasks = useMemo(
    () => data.tasks.filter((x) => x.project_id === project?.id),
    [data.tasks, project?.id],
  );
  const collapsed = data.settings.collapsed === 'true';
  const design = data.settings.dashboard === 'v2' ? 'v2' : 'v1';
  // V1: la barra contraída se despliega al pasar el cursor o enfocarla.
  const [peek, setPeek] = useState(false);
  const peeking = collapsed && peek && design === 'v1';
  const compact = collapsed && !peeking;

  const inboxCount = useMemo(() => {
    const d = new Date();
    d.setDate(d.getDate() + 7);
    const limit = d.toISOString().slice(0, 10);
    return data.tasks.filter(
      (task) =>
        activeProjects.some((p) => p.id === task.project_id) &&
        !task.archived_at &&
        !!task.due_date &&
        !['completed', 'cancelled'].includes(text(task, 'status')) &&
        text(task, 'due_date') <= limit,
    ).length;
  }, [activeProjects, data.tasks]);

  const refresh = useCallback(async () => {
    const result = await api<Data>('snapshot');
    setData(result);
    const activeWorkspace =
      result.workspaces.find((w) => w.id === result.settings.workspace && !w.archived_at) ??
      result.workspaces.find((w) => !w.archived_at);
    const today = dateNow();
    const monday = new Date(
      Date.parse(`${today}T00:00:00Z`) -
        ((new Date(`${today}T00:00:00Z`).getUTCDay() + 6) % 7) * 86400000,
    ).toISOString().slice(0, 10);
    const sunday = new Date(Date.parse(`${monday}T00:00:00Z`) + 6 * 86400000).toISOString().slice(0, 10);
    setMetrics(activeWorkspace
      ? await api<Metrics>('metrics_cmd', {
          workspaceId: activeWorkspace.id,
          today,
          weekStart: monday,
          weekEnd: sunday,
        }).catch(() => null)
      : null);
  }, []);

  const syncAllInBackground = useCallback(async () => {
    if (autoSyncRunning.current) return;
    autoSyncRunning.current = true;
    let refreshing = false;
    const poll = window.setInterval(() => {
      if (refreshing) return;
      refreshing = true;
      void refresh().catch(() => undefined).finally(() => { refreshing = false; });
    }, 1200);
    try {
      await api('github_sync_all');
      await refresh();
    } catch {
      // Sync errors are persisted per project; local data remains available.
    } finally {
      window.clearInterval(poll);
      autoSyncRunning.current = false;
    }
  }, [refresh]);

  const initialize = useCallback(async () => {
    setInitialError('');
    setGithubSessionStatus('saved-unvalidated');
    void api<{ login: string } | null>('github_oauth_restore').then((account) => {
      if (account) {
        setLogin(account.login);
        setGithubSessionStatus('valid');
      } else {
        setGithubSessionStatus('disconnected');
      }
    }).catch((e: unknown) => {
      const code = typeof e === 'object' && e !== null && 'code' in e ? String(e.code) : '';
      setGithubSessionStatus(code === 'offline' ? 'offline' : code === 'auth_required' ? 'expired' : code === 'secure_store' ? 'secure-store-error' : 'error');
    });
    try {
      await refresh();
      setLoaded(true);
    } catch (e) {
      setInitialError(errorText(e));
    }
  }, [refresh]);

  useEffect(() => {
    void initialize();
  }, [initialize]);

  // MCP and other external processes share SQLite. Refresh when another
  // connection commits (PRAGMA data_version) or the MCP trace advances, without
  // polling the entire workspace.
  useEffect(() => {
    if (!loaded) return;
    let alive = true;
    let last: string | undefined;
    let running = false;
    const poll = async () => {
      if (document.hidden || running) return;
      running = true;
      try {
        const revision = await api<string>('mcp_revision');
        if (alive && last !== revision) {
          await refresh();
          last = revision;
        }
      } catch { /* A busy database is retried on the next poll. */ }
      finally { running = false; }
    };
    const onVisible = () => { if (!document.hidden) void poll(); };
    void poll();
    window.addEventListener('focus', onVisible);
    document.addEventListener('visibilitychange', onVisible);
    const timer = window.setInterval(() => void poll(), 1000);
    return () => {
      alive = false;
      window.removeEventListener('focus', onVisible);
      document.removeEventListener('visibilitychange', onVisible);
      window.clearInterval(timer);
    };
  }, [loaded, refresh]);

  const syncMode = data.settings.github_auto_sync ?? 'manual';
  const syncInterval = Number(data.settings.github_sync_interval_minutes) || 30;
  useEffect(() => {
    if (!loaded || !login || syncMode === 'manual') return;
    void syncAllInBackground();
  }, [loaded, login, syncMode, syncAllInBackground]);

  useEffect(() => {
    if (!loaded || !login || syncMode !== 'periodic') return;
    const timer = window.setInterval(
      () => void syncAllInBackground(),
      Math.max(15, syncInterval) * 60_000,
    );
    return () => window.clearInterval(timer);
  }, [loaded, login, syncMode, syncInterval, syncAllInBackground]);

  useEffect(() => {
    if (!loaded || !login || githubSessionStatus !== 'valid') return;
    let running = false;
    const sync = async () => {
      if (running) return;
      running = true;
      try {
        const changed = await api<number>('team_sync_all');
        if (changed) { await refresh(); window.dispatchEvent(new Event('formyx:team-sync')); }
      } catch { /* local data remains available; project status records errors */ }
      finally { running = false; }
    };
    void sync();
    const timer = window.setInterval(() => void sync(), 120_000);
    return () => window.clearInterval(timer);
  }, [loaded, login, githubSessionStatus, refresh]);

  useEffect(() => {
    const theme = data.settings.theme ?? 'system';
    const media = window.matchMedia('(prefers-color-scheme: dark)');
    const apply = () =>
      document.documentElement.classList.toggle(
        'dark',
        theme === 'dark' || (theme === 'system' && media.matches),
      );
    apply();
    media.addEventListener('change', apply);
    return () => media.removeEventListener('change', apply);
  }, [data.settings.theme]);

  useEffect(() => {
    const accent = data.settings.accent;
    const style = document.documentElement.style;
    if (accent) {
      const tokens = accentTokens(accent);
      style.setProperty('--accent', accent);
      style.setProperty('--accent-foreground', tokens.fg);
      style.setProperty('--accent-soft', tokens.soft);
      style.setProperty('--accent-border', tokens.border);
      style.setProperty('--accent-ring', tokens.ring);
    } else {
      // Use the theme-specific Formyx defaults without overwriting saved preferences.
      for (const token of ['--accent', '--accent-foreground', '--accent-soft', '--accent-border', '--accent-ring']) {
        style.removeProperty(token);
      }
    }
    document.documentElement.lang = language;
  }, [data.settings.accent, language]);

  useEffect(() => {
    if (!loaded || restored.current) return;
    restored.current = true;
    const view = data.settings.last_view;
      const contextualView = savedProjectRoutePath && activeProjects.some((candidate) => candidate.id === savedProjectRouteId);
    if (
      data.settings.restore_view !== 'false' &&
      view &&
      (navigation.some((n) => n.path === view) || contextualView) &&
      location.pathname === '/'
    ) {
      navigate(view, { replace: true });
    }
  }, [loaded, data.settings.last_view, data.settings.restore_view, location.pathname, navigate, savedProjectRoutePath, savedProjectRouteId, activeProjects]);

  useEffect(() => {
    if (!loaded || !projectRouteActive) return;
    if (!routeProject) {
      navigate('/projects', { replace: true });
      return;
    }
    if (data.settings.project !== routeProjectIdResolved) {
      void api('save_setting', { key: 'project', value: routeProjectIdResolved }).then(refresh).catch(() => undefined);
    }
  }, [loaded, projectRouteActive, routeProject, routeProjectIdResolved, data.settings.project, navigate, refresh]);

  useEffect(() => {
    if (
      loaded &&
      data.settings.onboarded === 'true' &&
      (navigation.some((n) => n.path === location.pathname) || projectRouteActive)
    ) {
      void api('save_setting', { key: 'last_view', value: location.pathname }).catch(() => undefined);
    }
  }, [loaded, data.settings.onboarded, location.pathname, projectRouteActive]);

  useEffect(() => {
    if (!notice) return;
    const timer = window.setTimeout(() => setNotice(''), 3500);
    return () => window.clearTimeout(timer);
  }, [notice]);

  useEffect(() => {
    if (!quick) return;
    const onPointerDown = (e: MouseEvent) => {
      if (quickRef.current && !quickRef.current.contains(e.target as Node)) {
        setQuick(false);
      }
    };
    window.addEventListener('mousedown', onPointerDown);
    return () => window.removeEventListener('mousedown', onPointerDown);
  }, [quick]);

  useEffect(() => {
    if (quick) {
      const items = quickRef.current?.querySelectorAll<HTMLButtonElement>('[role="menuitem"]');
      if (items && quickOpenWithKeyboard.current === 'last') items.item(items.length - 1)?.focus();
      else if (items && quickOpenWithKeyboard.current === 'first') items.item(0)?.focus();
      quickOpenWithKeyboard.current = null;
    }
  }, [quick]);

  const run = useCallback(
    async (fn: () => Promise<unknown>, message?: string) => {
      if (operation.current) return false;
      operation.current = true;
      setBusy(true);
      setFailure('');
      try {
        await fn();
        await refresh();
        setNotice(message ?? t('Cambios guardados', 'Changes saved'));
        return true;
      } catch (e) {
        setFailure(errorText(e));
        await refresh().catch(() => undefined);
        return false;
      } finally {
        operation.current = false;
        setBusy(false);
      }
    },
    [refresh, t],
  );

  const set = useCallback(
    async (key: string, value: string) => {
      await run(async () => {
        await api('save_setting', { key, value });
        if (key === 'workspace') {
          await api('save_setting', { key: 'project', value: '' });
        }
      });
    },
    [run],
  );

  const selectProject = useCallback(
    async (id: string) => {
      await set('project', id);
    },
    [set],
  );

  const edit = useCallback(
    (e: Editor) => {
      setQuick(false);
      if (e.table !== 'workspaces' && !workspace) {
        setFailure(t('Crea un espacio primero.', 'Create a workspace first.'));
        return;
      }
      if (!e.row && !['workspaces', 'projects', 'members'].includes(e.table) && !project) {
        setFailure(t('Crea un proyecto primero.', 'Create a project first.'));
        return;
      }
      setEditor(e);
    },
    [project, t, workspace],
  );

  const remove = useCallback((table: Table, row: Row) => setConfirm({ table, row }), []);

  const context: ProductContext = {
    data,
    metrics,
    workspace,
    project,
    projects,
    tasks,
    columns: data.project_columns.filter((column) => column.project_id === project?.id && !column.archived_at),
    language,
    t,
    word,
    busy,
    run,
    refresh,
    set,
    edit,
    remove,
    selectProject,
    openTask: (taskId) => {
      const task = tasks.find((candidate) => candidate.id === taskId);
      if (task) edit({ table: 'tasks', row: task });
    },
  };

  useEffect(() => {
    function keys(e: KeyboardEvent) {
      if (!loaded) return;
      if (e.key === 'Escape') {
        if (shortcutsOpen) {
          setShortcutsOpen(false);
          return;
        }
        if (confirm && !busy) {
          setConfirm(null);
          return;
        }
        setQuick(false);
        searchRef.current?.blur();
        return;
      }
      if (editor || confirm || shortcutsOpen) return;
      const target = e.target as HTMLElement | null;
      const inField = target?.matches('input,textarea,select,[contenteditable=true]');
      if (e.key === '?' && !inField) {
        e.preventDefault();
        setShortcutsOpen(true);
        return;
      }
      if (!(e.metaKey || e.ctrlKey) || inField) return;
      const key = e.key.toLowerCase();
      if (key === 'k') {
        e.preventDefault();
        searchRef.current?.focus();
      } else if (key === 'n') {
        e.preventDefault();
        edit({ table: e.shiftKey ? 'projects' : 'tasks' });
      } else if (key === 'b') {
        e.preventDefault();
        void set('collapsed', String(!collapsed));
      }
    }
    window.addEventListener('keydown', keys);
    return () => window.removeEventListener('keydown', keys);
  }, [busy, collapsed, confirm, edit, editor, loaded, set, shortcutsOpen]);

  if (!loaded) {
    return (
      <div className="startup">
        <BrandLogo size={56} />
        <h1>Formyx</h1>
        {initialError ? (
          <>
            <p role="alert" aria-live="assertive" aria-atomic="true" className="error-banner">
              {initialError}
            </p>
            <p className="muted">
              Inicia la aplicación con <code>npm run dev</code>. La vista web no tiene acceso a SQLite. / Use the native desktop application.
            </p>
            <button className="primary" onClick={() => void initialize()}>
              Reintentar / Retry
            </button>
          </>
        ) : (
          <p className="muted">Abriendo almacenamiento local…</p>
        )}
      </div>
    );
  }

  if (data.settings.onboarded !== 'true') {
    return (
      <Context.Provider value={context}>
        <Onboarding />
      </Context.Provider>
    );
  }

  const contextualTab = projectRoute?.[2];
  const currentNav = navigation.find((n) => n.path === location.pathname) ??
    (contextualTab ? navigation.find((n) => ({
      overview: '/project', board: '/boards', commits: '/integrations',
      cycles: '/cycles', roadmap: '/roadmap', documents: '/documents', wiki: '/wiki', architecture: '/architecture', settings: '/settings',
    }[contextualTab]) === n.path) : undefined);
  const pageTitle = currentNav
    ? language === 'es'
      ? currentNav.label
      : currentNav.en
    : t('Búsqueda', 'Search');

  const groups: { id: NavGroup; title: string; projectMeta?: Row }[] = [
    { id: 'workspace', title: t('Espacio', 'Workspace') },
    { id: 'project', title: t('Proyecto', 'Project'), projectMeta: project },
    { id: 'system', title: t('Sistema', 'System') },
  ];

  const isProjectRoute = projectRouteActive || currentNav?.group === 'project';
  const showProjectHeader = projectRouteActive || ['/project', '/tasks', '/boards', '/cycles', '/roadmap', '/documents'].includes(location.pathname);

  return (
    <Context.Provider value={context}>
      <div className="shell" data-design={design} data-icons={data.settings.sidebar_icons ?? 'mono'}>
        <aside
          className={`sidebar ${compact ? 'collapsed' : ''} ${peeking ? 'peek' : ''}`}
          onMouseEnter={() => setPeek(true)}
          onMouseLeave={() => setPeek(false)}
          onFocus={(e) => { if (e.target.matches(':focus-visible')) setPeek(true); }}
          onBlur={(e) => { if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setPeek(false); }}
        >
          <div className="brand">
            <BrandLogo />
            {!compact && (
              <div>
                <strong>Formyx</strong>
                <small>{t('Local-first · v1.0', 'Local-first · v1.0')}</small>
              </div>
            )}
          </div>

          {!compact && (
            <div className="scope">
              <label>
                {t('ESPACIO', 'WORKSPACE')}
                <select
                  value={workspace?.id ?? ''}
                  onChange={(e) => void set('workspace', e.target.value)}
                >
                  <option value="" disabled>
                    {t('Sin espacio', 'No workspace')}
                  </option>
                  {data.workspaces
                    .filter((w) => !w.archived_at)
                    .map((w) => (
                      <option key={w.id} value={w.id}>
                        {w.name}
                      </option>
                    ))}
                </select>
              </label>
              <label>
                {t('PROYECTO ACTIVO', 'ACTIVE PROJECT')}
                <select
                  value={project?.id ?? ''}
                  onChange={(e) => {
                    const id = e.target.value;
                    if (!activeProjects.some(candidate => candidate.id === id)) return;
                    // In contextual views the URL owns the project selection.
                    // Switch the route as well, rather than saving a setting
                    // that the current route would immediately override.
                    if (projectRoute) navigate(`/projects/${encodeURIComponent(id)}/${projectRoute[2]}`);
                    else void selectProject(id);
                  }}
                >
                  <option value="" disabled>
                    {t('Sin proyecto', 'No project')}
                  </option>
                  {activeProjects.map((p) => (
                    <option key={p.id} value={p.id}>
                      {p.prefix ? `[${p.prefix}] ` : ''}
                      {p.name}
                    </option>
                  ))}
                </select>
              </label>
            </div>
          )}

          <nav aria-label={t('Navegación principal', 'Main navigation')}>
            {groups.map((group) => {
              const items = navigation.filter((n) => n.group === group.id);
              return (
                <div className="nav-group" key={group.id}>
                  {!compact && (
                    <div className="nav-group-label">
                      <span>{group.title}</span>
                      {group.projectMeta && (
                        <span className="nav-group-project" title={text(group.projectMeta, 'name')}>
                          <span
                            className="color-dot"
                            style={{ background: text(group.projectMeta, 'color'), marginRight: 0 }}
                          />
                          {group.projectMeta.prefix}
                        </span>
                      )}
                    </div>
                  )}
                  {items.map(({ path, label, en: enLabel, icon: Icon }) => {
                    const textLabel = language === 'es' ? label : enLabel;
                    return (
                      <NavLink
                        key={path}
                        to={analysisSidebarTarget(path, project?.id)}
                        end
                        title={textLabel}
                        aria-label={textLabel}
                        className={({ isActive }) => `nav-link ${isActive ? 'active' : ''}`}
                      >
                        <span className="nav-icon" data-group={group.id} data-path={path}><Icon size={15} strokeWidth={2.2} aria-hidden="true" /></span>
                        {!compact && <span>{textLabel}</span>}
                        {!compact && path === '/inbox' && inboxCount > 0 && (
                          <span className="nav-badge" aria-label={t(`${inboxCount} pendientes`, `${inboxCount} due`)}>
                            {inboxCount}
                          </span>
                        )}
                      </NavLink>
                    );
                  })}
                </div>
              );
            })}
          </nav>

          <div className="sidebar-bottom">
            <button
              type="button"
              onClick={() => void set('collapsed', String(!compact))}
              title={t('Alternar barra lateral (⌘B)', 'Toggle sidebar (⌘B)')}
              aria-label={t('Alternar barra lateral', 'Toggle sidebar')}
            >
              {collapsed ? (
                <PanelLeftOpen size={16} />
              ) : (
                <>
                  <PanelLeftClose size={16} />
                  <span>{t('Contraer', 'Collapse')}</span>
                </>
              )}
            </button>
            {!compact && (
              <div className="sidebar-footer-meta">
                <small>SQLite · {dateNow()}</small>
                <button
                  type="button"
                  className="icon-button"
                  style={{ minWidth: 24, minHeight: 24, padding: 2 }}
                  onClick={() => setShortcutsOpen(true)}
                  title={t('Atajos de teclado (?)', 'Keyboard shortcuts (?)')}
                  aria-label={t('Atajos de teclado', 'Keyboard shortcuts')}
                >
                  <Keyboard size={14} />
                </button>
              </div>
            )}
          </div>
        </aside>

        <div className="main">
          <header className="topbar">
            <div className="breadcrumb">
              <span className="breadcrumb-root">{workspace ? workspace.name : 'Formyx'}</span>
              {isProjectRoute && project && (
                <>
                  <ChevronRight size={14} className="breadcrumb-sep" aria-hidden="true" />
                  <span className="breadcrumb-project" title={text(project, 'name')}>
                    <ProjectIcon icon={text(project, 'icon')} color={text(project, 'color')} size={12} />
                    <span>{project.name}</span>
                  </span>
                </>
              )}
              <ChevronRight size={14} className="breadcrumb-sep" aria-hidden="true" />
              <span className="breadcrumb-current">{pageTitle}</span>
            </div>

            <span className="top-spacer" />

            <div className="global-search">
              <Search size={14} aria-hidden="true" />
              <input
                ref={searchRef}
                value={query}
                placeholder={t('Buscar tareas, docs, hitos…', 'Search tasks, docs, milestones…')}
                onChange={(e) => {
                  setQuery(e.target.value);
                  if (location.pathname !== '/search') navigate('/search');
                }}
                aria-label={t('Búsqueda global', 'Global search')}
              />
              {query ? (
                <button
                  type="button"
                  className="search-clear"
                  aria-label={t('Limpiar búsqueda', 'Clear search')}
                  onClick={() => {
                    setQuery('');
                    searchRef.current?.focus();
                  }}
                >
                  <X size={13} />
                </button>
              ) : (
                <kbd>⌘K</kbd>
              )}
            </div>

            <div className="quick" ref={quickRef}>
              <button
                ref={quickTriggerRef}
                type="button"
                className="primary"
                aria-label={t('Creación rápida', 'Quick create')}
                aria-expanded={quick}
                aria-haspopup="menu"
                aria-controls={quick ? 'quick-create-menu' : undefined}
                onClick={() => {
                  quickOpenWithKeyboard.current = null;
                  setQuick((v) => !v);
                }}
                onKeyDown={(e) => {
                  if (!['ArrowDown', 'ArrowUp', 'Enter', ' '].includes(e.key)) return;
                  e.preventDefault();
                  if (quick) {
                    const items = Array.from(
                      quickRef.current?.querySelectorAll<HTMLButtonElement>('[role="menuitem"]') ?? [],
                    );
                    (e.key === 'ArrowUp' ? items[items.length - 1] : items[0])?.focus();
                    return;
                  }
                  quickOpenWithKeyboard.current = e.key === 'ArrowUp' ? 'last' : 'first';
                  setQuick(true);
                }}
              >
                <Plus size={16} />
              </button>
              {quick && (
                <div
                  id="quick-create-menu"
                  className="quick-menu"
                  role="menu"
                  aria-label={t('Crear rápido', 'Quick create')}
                  onBlur={(e) => {
                    if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setQuick(false);
                  }}
                >
                  <div className="quick-menu-label" aria-hidden="true">{t('Crear rápido', 'Quick create')}</div>
                  {(['tasks', 'projects', 'cycles', 'milestones', 'documents', 'workspaces'] as Table[]).map(
                    (table) => (
                      <button
                        key={table}
                        role="menuitem"
                        type="button"
                        onClick={() => {
                          quickTriggerRef.current?.focus();
                          setQuick(false);
                          edit({ table });
                        }}
                        onKeyDown={(e) => {
                          const items = Array.from(
                            quickRef.current?.querySelectorAll<HTMLButtonElement>('[role="menuitem"]') ?? [],
                          );
                          const index = items.indexOf(e.currentTarget);
                          let next = -1;
                          if (e.key === 'ArrowDown') next = (index + 1) % items.length;
                          else if (e.key === 'ArrowUp') next = (index - 1 + items.length) % items.length;
                          else if (e.key === 'Home') next = 0;
                          else if (e.key === 'End') next = items.length - 1;
                          else if (e.key === 'Escape') {
                            e.preventDefault();
                            setQuick(false);
                            quickTriggerRef.current?.focus();
                          }
                          if (next >= 0) {
                            e.preventDefault();
                            items[next]?.focus();
                          }
                        }}
                      >
                        <Plus size={14} aria-hidden="true" />
                        <span>{word(table)}</span>
                        {(table === 'tasks' || table === 'projects') && (
                          <kbd style={{ marginLeft: 'auto', fontSize: 10, color: 'var(--muted)' }}>
                            {table === 'tasks' ? '⌘N' : '⌘⇧N'}
                          </kbd>
                        )}
                      </button>
                    ),
                  )}
                </div>
              )}
            </div>
          </header>

          {busy && <div className="busy-line" role="status" aria-live="polite" aria-label={t('Procesando', 'Working')} />}

          {failure && (
            <div className="error-banner top-notice" role="alert" aria-live="assertive" aria-atomic="true">
              <AlertCircle size={16} aria-hidden="true" />
              <span>{failure}</span>
              <button type="button" onClick={() => setFailure('')} aria-label={t('Cerrar alerta', 'Dismiss alert')}>
                <X size={14} />
              </button>
            </div>
          )}

          <main id="main-content">
            {showProjectHeader && project && <ProjectHeader project={project} tasks={tasks} columns={data.project_columns} t={t} />}
            {projectRoute && project && (
              <>
                <nav className="project-context-tabs" aria-label={t('Secciones del proyecto', 'Project sections')}>
                  {([
                    ['overview', t('Resumen', 'Overview')],
                    ['board', t('Tablero', 'Board')],
                    ['commits', t('Commits', 'Commits')],
                    ['cycles', t('Sprints', 'Cycles')],
                    ['roadmap', t('Roadmap', 'Roadmap')],
                    ['documents', t('Documentación', 'Documents')],
                    ['wiki', 'Wiki'],
                    ['architecture', t('Arquitectura', 'Architecture')],
                    ['settings', t('Configuración', 'Settings')],
                  ] as const).map(([tab, label]) => (
                    <NavLink key={tab} to={`/projects/${project.id}/${tab}`} className={({ isActive }) => `project-context-tab ${isActive ? 'active' : ''}`}>
                      {label}
                    </NavLink>
                  ))}
                  <span className="top-spacer" />
                  <button type="button" onClick={() => edit({ table: 'tasks' })}><Plus size={14} />{t('Nueva tarjeta', 'New card')}</button>
                  <button type="button" onClick={() => edit({ table: 'project_columns', defaults: { project_id: project.id } })}><Plus size={14} />{t('Nueva columna', 'New column')}</button>
                </nav>
              </>
            )}
            <Suspense fallback={<section className="dashboard" role="status" aria-live="polite"><p className="muted">{t('Cargando vista…', 'Loading view…')}</p></section>}>
            <Routes>
              <Route path="/" element={<Dashboard />} />
              <Route path="/projects" element={<Projects />} />
              <Route path="/project" element={<ProjectOverview />} />
              <Route path="/projects/:projectId/overview" element={<ProjectOverview />} />
              <Route path="/tasks" element={<Tasks key={`tasks-${project?.id}`} />} />
              <Route path="/boards" element={<Tasks board key={`boards-${project?.id}`} />} />
              <Route path="/projects/:projectId/board" element={<Tasks board key={`board-${project?.id}`} />} />
              <Route path="/projects/:projectId/commits" element={<ProjectCommits key={project?.id} />} />
              <Route path="/cycles" element={<Stages key={`cycles-${project?.id}`} table="cycles" />} />
              <Route path="/projects/:projectId/cycles" element={<Stages key={`cycles-${project?.id}`} table="cycles" />} />
              <Route path="/roadmap" element={<Stages key={`milestones-${project?.id}`} table="milestones" />} />
              <Route path="/projects/:projectId/roadmap" element={<Stages key={`milestones-${project?.id}`} table="milestones" />} />
              <Route path="/documents" element={<Documents key={project?.id} />} />
              <Route path="/projects/:projectId/documents" element={<Documents key={project?.id} />} />
              {analysisRoutes.map(({ path, section, legacy }) => <Route key={path} path={path} element={<AnalysisRoute section={section} legacy={legacy} />} />)}
              <Route path="/projects/:projectId/settings" element={<ProjectSettings />} />
              <Route path="/integrations" element={<GitHub key={project?.id} login={login} setLogin={setLogin} sessionStatus={githubSessionStatus} setSessionStatus={setGithubSessionStatus} />} />
              <Route path="/analytics" element={<Analytics />} />
              <Route path="/automation" element={<Automation />} />
              <Route path="/settings" element={<Settings />} />
              <Route path="/inbox" element={<Inbox />} />
              <Route path="/search" element={<SearchView query={query} />} />
              <Route path="*" element={<section className="dashboard"><h1>{t('Sección no encontrada', 'Section not found')}</h1><p className="muted">{t('La ruta no corresponde a una sección de Formyx.', 'This route does not match a Formyx section.')}</p><Link className="analysis-link" to="/">{t('Volver a Inicio', 'Return home')}</Link></section>} />
            </Routes>
            </Suspense>
          </main>
        </div>
      </div>

      {notice && (
        <div className="toast-floating" role="status" aria-live="polite" aria-atomic="true">
          <CheckCircle2 size={16} aria-hidden="true" />
          <span>{notice}</span>
        </div>
      )}

      {editor && (
        <Suspense fallback={<div className="modal-backdrop"><div className="modal small-modal" role="status" aria-live="polite"><p className="muted">{t('Cargando editor…', 'Loading editor…')}</p></div></div>}>
          <EntityEditor
            key={`${editor.table}-${editor.row?.id ?? 'new'}`}
            spec={editor}
            close={() => setEditor(null)}
          />
        </Suspense>
      )}

      {confirm && (
        <div
          className="modal-backdrop"
          onClick={(e) => {
            if (e.target === e.currentTarget && !busy) setConfirm(null);
          }}
        >
          <div
            ref={confirmRef}
            className="modal small-modal"
            role="alertdialog"
            aria-modal="true"
            aria-labelledby="confirm-title"
            aria-describedby="confirm-description"
          >
            <div className="spread" style={{ marginBottom: 8 }}>
              <h2 id="confirm-title" style={{ display: 'flex', alignItems: 'center', gap: 8, margin: 0 }}>
                <AlertTriangle size={18} className="danger" aria-hidden="true" />
                {t('Eliminar permanentemente', 'Delete permanently')}
              </h2>
              <button
                type="button"
                className="icon-button"
                disabled={busy}
                onClick={() => setConfirm(null)}
                aria-label={t('Cerrar', 'Close')}
              >
                <X size={17} />
              </button>
            </div>
            <p style={{ fontWeight: 600, margin: '8px 0 4px' }}>
              {confirm.row.name ?? confirm.row.title}
            </p>
            <p className="muted" id="confirm-description" style={{ marginTop: 4 }}>
              {t(
                'Esta acción es irreversible. Los datos dependientes pueden eliminarse y las asignaciones relacionadas pueden desvincularse. Crea una copia antes si necesitas conservarlos.',
                'This action is irreversible. Dependent records may be deleted and related assignments may be unlinked. Create a backup if you need to retain them.',
              )}
            </p>
            <div className="actions" style={{ marginTop: 18 }}>
              <button type="button" data-autofocus disabled={busy} onClick={() => setConfirm(null)}>
                {t('Cancelar', 'Cancel')}
              </button>
              <button
                type="button"
                className="danger-solid"
                disabled={busy}
                onClick={() =>
                  void run(() => api('delete_entity', { table: confirm.table, id: confirm.row.id })).then(
                    (ok) => {
                      if (ok) setConfirm(null);
                    },
                  )
                }
              >
                {busy ? t('Eliminando…', 'Deleting…') : t('Eliminar', 'Delete')}
              </button>
            </div>
          </div>
        </div>
      )}

      {shortcutsOpen && (
        <div
          className="modal-backdrop"
          onClick={(e) => {
            if (e.target === e.currentTarget) setShortcutsOpen(false);
          }}
        >
          <div ref={shortcutsRef} className="modal small-modal" role="dialog" aria-modal="true" aria-labelledby="shortcuts-title">
            <div className="section-heading">
              <h2 id="shortcuts-title" style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                <Keyboard size={17} />
                {t('Atajos de teclado', 'Keyboard shortcuts')}
              </h2>
              <button
                type="button"
                className="icon-button"
                data-autofocus
                onClick={() => setShortcutsOpen(false)}
                aria-label={t('Cerrar', 'Close')}
              >
                <X size={17} />
              </button>
            </div>
            <div>
              <div className="shortcut-row">
                <span>{t('Búsqueda global', 'Global search')}</span>
                <kbd>⌘ / Ctrl + K</kbd>
              </div>
              <div className="shortcut-row">
                <span>{t('Nueva tarea', 'New task')}</span>
                <kbd>⌘ / Ctrl + N</kbd>
              </div>
              <div className="shortcut-row">
                <span>{t('Nuevo proyecto', 'New project')}</span>
                <kbd>⌘ / Ctrl + ⇧ + N</kbd>
              </div>
              <div className="shortcut-row">
                <span>{t('Contraer / expandir barra lateral', 'Toggle sidebar')}</span>
                <kbd>⌘ / Ctrl + B</kbd>
              </div>
              <div className="shortcut-row">
                <span>{t('Ver atajos', 'Show shortcuts')}</span>
                <kbd>?</kbd>
              </div>
              <div className="shortcut-row">
                <span>{t('Cerrar diálogo o menú', 'Close dialog or menu')}</span>
                <kbd>Esc</kbd>
              </div>
            </div>
          </div>
        </div>
      )}
    </Context.Provider>
  );
}

function Onboarding() {
  const c = useProduct();
  const existingWorkspace = c.data.workspaces.find((r) => !r.archived_at);
  const [name, setName] = useState('');
  const [project, setProject] = useState('');
  const [prefix, setPrefix] = useState('DEV');
  const [prefixEdited, setPrefixEdited] = useState(false);
  const [language, setLanguage] = useState(c.language);
  const [theme, setTheme] = useState(c.data.settings.theme ?? 'system');
  const [error, setError] = useState('');
  const [working, setWorking] = useState(false);
  const t = (es: string, en: string) => (language === 'es' ? es : en);

  useEffect(() => {
    const media = window.matchMedia('(prefers-color-scheme: dark)');
    const apply = () =>
      document.documentElement.classList.toggle(
        'dark',
        theme === 'dark' || (theme === 'system' && media.matches),
      );
    apply();
    media.addEventListener('change', apply);
    return () => media.removeEventListener('change', apply);
  }, [theme]);

  const themeOptions = [
    { value: 'system', label: t('Sistema', 'System'), icon: Laptop },
    { value: 'light', label: t('Claro', 'Light'), icon: Sun },
    { value: 'dark', label: t('Oscuro', 'Dark'), icon: Moon },
  ];

  return (
    <div className="startup">
      <div className="onboarding module">
        <div className="onboarding-header">
          <BrandLogo size={48} />
          <div>
            <h1 style={{ fontSize: 22, margin: 0 }}>{t('Bienvenido a Formyx', 'Welcome to Formyx')}</h1>
            <p className="muted" style={{ margin: '2px 0 0', fontSize: 13 }}>
              {t(
                'Tu centro local de desarrollo. Sin cuentas, sin nube obligatoria.',
                'Your local development hub. No accounts, no required cloud.',
              )}
            </p>
          </div>
        </div>

        <form
          onSubmit={async (e) => {
            e.preventDefault();
            setWorking(true);
            setError('');
            try {
              await api('save_setting', { key: 'language', value: language });
              await api('save_setting', { key: 'theme', value: theme });
              const w =
                existingWorkspace?.id ??
                (await api<string>('save_entity', {
                  table: 'workspaces',
                  id: null,
                  scope: null,
                  values: { name: name.trim() },
                }));
              await api('save_setting', { key: 'workspace', value: w });
              if (project.trim()) {
                const p = await api<string>('save_entity', {
                  table: 'projects',
                  id: null,
                  scope: w,
                  values: { name: project.trim(), prefix: prefix.trim() },
                });
                await api('save_setting', { key: 'project', value: p });
              }
              await api('save_setting', { key: 'onboarded', value: 'true' });
              await c.refresh();
            } catch (err) {
              setError(errorText(err));
              await c.refresh().catch(() => undefined);
            } finally {
              setWorking(false);
            }
          }}
        >
          <div className="form-grid">
            <label className="wide">
              <span>{t('Idioma', 'Language')}</span>
              <select value={language} onChange={(e) => setLanguage(e.target.value)}>
                <option value="es">Español</option>
                <option value="en">English</option>
              </select>
            </label>

            <div className="wide">
              <span style={{ display: 'block', fontSize: 12.5, fontWeight: 550, color: 'var(--muted-strong)', marginBottom: 6 }}>
                {t('Apariencia', 'Appearance')}
              </span>
              <div className="theme-cards">
                {themeOptions.map(({ value, label, icon: Icon }) => (
                  <button
                    key={value}
                    type="button"
                    className={`theme-card ${theme === value ? 'active' : ''}`}
                    onClick={() => setTheme(value)}
                    aria-pressed={theme === value}
                  >
                    <Icon size={16} aria-hidden="true" />
                    <span>{label}</span>
                  </button>
                ))}
              </div>
            </div>

            <label className="wide">
              <span>
                {t('Espacio de trabajo', 'Workspace')}
                <span className="required-mark">*</span>
              </span>
              <input
                autoFocus
                value={existingWorkspace?.name ?? name}
                disabled={!!existingWorkspace}
                required
                maxLength={120}
                placeholder="Baez Development"
                onChange={(e) => setName(e.target.value)}
              />
            </label>

            <label>
              <span>{t('Primer proyecto (opcional)', 'First project (optional)')}</span>
              <input
                value={project}
                maxLength={120}
                placeholder={t('Ej. App móvil', 'e.g. Core API')}
                onChange={(e) => {
                  const val = e.target.value;
                  setProject(val);
                  if (!prefixEdited) {
                    setPrefix(val.trim() ? suggestPrefix(val) : 'DEV');
                  }
                }}
              />
            </label>

            <label>
              <span>{t('Prefijo', 'Prefix')}</span>
              <input
                value={prefix}
                maxLength={12}
                onChange={(e) => {
                  setPrefixEdited(true);
                  setPrefix(e.target.value.toUpperCase());
                }}
              />
              <span className="field-hint">{t('Para códigos como DEV-001', 'For keys like DEV-001')}</span>
            </label>
          </div>

          {error && (
            <p role="alert" aria-live="assertive" aria-atomic="true" className="error-banner">
              {error}
            </p>
          )}

          <button type="submit" className="primary section-space" disabled={working}>
            {working ? t('Preparando entorno…', 'Preparing workspace…') : t('Comenzar en Formyx', 'Get started')}
          </button>
        </form>

        <div className="spread">
          <small className="muted">Formyx 1.0.0 · MIT</small>
          <small className="muted">{t('100% local en SQLite', '100% local SQLite')}</small>
        </div>
      </div>
    </div>
  );
}
