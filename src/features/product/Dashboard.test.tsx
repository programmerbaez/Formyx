import { renderToStaticMarkup } from 'react-dom/server';
import { StaticRouter } from 'react-router-dom/server';
import { describe, expect, it } from 'vitest';
import { Context, type ProductContext } from './context';
import { emptyData } from './model';
import { Dashboard } from './Views';

describe('dashboard', () => {
  it('renders scoped project names, meaningful activity, deadline empty state and source filters', () => {
    const data = emptyData();
    const workspace = { id: 'w', name: 'Workspace' };
    const project = { id: 'p', workspace_id: 'w', name: 'Formyx', prefix: 'FRM', description: 'Workspace manager', status: 'active' };
    data.workspaces = [workspace];
    data.projects = [project, { id: 'other', workspace_id: 'private', name: 'Hidden project' }];
    data.tasks = [{ id: 't', project_id: 'p', title: 'Make dashboard compact', number: 1, status: 'pending' }];
    data.task_activity = [{ id: 'a', task_id: 't', project_id: 'p', event_type: 'moved', summary: 'Movida de Pendiente a Desarrollo', created_at: '2026-12-19T14:00:00Z' }];
    data.github_commits = [{ id: 'c', project_id: 'p', message: 'Fix layout', short_sha: 'abcdef1', branch: 'main', author_name: 'Developer', committed_at: '2026-12-19T15:00:00Z' }];
    const context: ProductContext = {
      data, workspace, project, projects: [project], tasks: data.tasks, columns: [],
      language: 'es', t: (es) => es, word: (value) => value, busy: false,
      run: async () => true, refresh: async () => {}, set: async () => {},
      edit: () => {}, remove: () => {}, selectProject: async () => {}, openTask: () => {},
    };
    const html = renderToStaticMarkup(
      <Context.Provider value={context}><StaticRouter location="/"><Dashboard /></StaticRouter></Context.Provider>,
    );
    for (const expected of ['home-layout', 'Formyx', 'Make dashboard compact', 'FRM-001', 'Movida de Pendiente a Desarrollo', 'Fix layout', 'abcdef1', 'Developer', 'Sin fechas límite pendientes', 'Ver historial', 'GitHub']) {
      expect(html).toContain(expected);
    }
    expect(html).not.toContain('Hidden project');
    expect(html).toContain('Tareas completadas');

    data.settings = { ...data.settings, dashboard: 'v2' };
    const v2 = renderToStaticMarkup(
      <Context.Provider value={context}><StaticRouter location="/"><Dashboard /></StaticRouter></Context.Provider>,
    );
    expect(v2).toContain('Tareas por proyecto');
    expect(v2.indexOf('home-activity')).toBeLessThan(v2.indexOf('Esta semana'));
    expect(v2).not.toContain('Hidden project');
  });
});
