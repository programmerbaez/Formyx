import { renderToStaticMarkup } from 'react-dom/server';
import { matchRoutes } from 'react-router-dom';
import { StaticRouter } from 'react-router-dom/server';
import { describe, expect, it } from 'vitest';
import { AnalysisRoute, analysisRoutes, analysisSidebarTarget } from './analysisRoutes';
import { navigation } from './navigation';
import { Context, type ProductContext } from '../features/product/context';
import { emptyData } from '../features/product/model';
import { Wiki } from '../features/product/Wiki';
import { Architecture } from '../features/product/Architecture';

const workspace = { id: 'workspace', name: 'Team' };
const project = { id: 'project-a', name: 'Formyx', workspace_id: workspace.id };
function context(selected = true): ProductContext {
  return {
    data: emptyData(), workspace, project: selected ? project : undefined,
    projects: selected ? [project] : [], tasks: [], columns: [],
    language: 'es', t: (es) => es, word: (v) => v, busy: false,
    run: async () => true, refresh: async () => {}, set: async () => {},
    edit: () => {}, remove: () => {}, selectProject: async () => {}, openTask: () => {},
  };
}

describe('project analysis navigation', () => {
  it('registers each sidebar path and corresponding contextual route instead of the dashboard fallback', () => {
    const paths = [...analysisRoutes, { path: '*' }];
    for (const section of ['wiki', 'architecture'] as const) {
      const nav = navigation.find(entry => entry.path === '/' + section);
      expect(nav).toBeDefined();
      const legacy = matchRoutes(paths, nav!.path)?.at(-1)?.route;
      expect(legacy).toMatchObject({ section, legacy: true });
      const target = analysisSidebarTarget(nav!.path, project.id);
      const match = matchRoutes(paths, target)?.at(-1);
      expect(match?.route).toMatchObject({ section, legacy: false });
      expect(match?.params.projectId).toBe(project.id);
      expect(analysisSidebarTarget(nav!.path)).toBe(nav!.path);
    }
  });
  it('keeps unrelated navigation unchanged', () => {
    expect(analysisSidebarTarget('/boards', project.id)).toBe('/boards');
    expect(analysisSidebarTarget('/settings', project.id)).toBe('/settings');
  });
  it('shows a project selection state when the sidebar is opened without a project', () => {
    const html = renderToStaticMarkup(<Context.Provider value={context(false)}><StaticRouter location="/wiki"><AnalysisRoute section="wiki" legacy /></StaticRouter></Context.Provider>);
    expect(html).toContain('Selecciona o crea un proyecto');
    expect(html).not.toContain('Centro de desarrollo');
  });
  it('renders distinct technical modules with a route-correct link to Wiki', () => {
    const wiki = renderToStaticMarkup(<Context.Provider value={context()}><StaticRouter location="/projects/project-a/wiki"><Wiki /></StaticRouter></Context.Provider>);
    const architecture = renderToStaticMarkup(<Context.Provider value={context()}><StaticRouter location="/projects/project-a/architecture"><Architecture /></StaticRouter></Context.Provider>);
    expect(wiki).toContain('Generar Wiki');
    expect(wiki).toContain('GitHub vinculado');
    expect(architecture).toContain('Grafo estructural local');
    expect(architecture).toContain('href="/projects/project-a/wiki"');
    expect(architecture).toContain('Proveedor externo');
    expect(wiki + architecture).not.toContain('Centro de desarrollo');
  });
});
