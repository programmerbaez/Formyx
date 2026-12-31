import { renderToStaticMarkup } from 'react-dom/server';
import { StaticRouter } from 'react-router-dom';
import { describe, expect, it } from 'vitest';
import { Context, type ProductContext } from './context';
import { emptyData, translate } from './model';
import { UpdatePanel, platformLabel } from './UpdatePanel';

function updateContext(language: 'es' | 'en'): ProductContext {
  const data = emptyData();
  const workspace = { id: 'w', name: 'Workspace' };
  const project = { id: 'p', workspace_id: 'w', name: 'Formyx', prefix: 'FRM', status: 'active' };
  data.workspaces = [workspace];
  data.projects = [project];
  return {
    data,
    workspace,
    project,
    projects: [project],
    tasks: [],
    columns: [],
    language,
    t: (es, en) => (language === 'es' ? es : en),
    word: (value) => translate(value, language),
    busy: false,
    run: async () => true,
    refresh: async () => {},
    set: async () => {},
    edit: () => {},
    remove: () => {},
    selectProject: async () => {},
    openTask: () => {},
  };
}

describe('updates panel', () => {
  it('renders manual update controls and SHA-256 notice in Spanish', () => {
    const html = renderToStaticMarkup(
      <Context.Provider value={updateContext('es')}>
        <StaticRouter location="/settings">
          <UpdatePanel />
        </StaticRouter>
      </Context.Provider>,
    );
    expect(html).toContain('Actualizaciones');
    expect(html).toContain('Buscar actualizaciones');
    expect(html).toContain('Abrir carpeta de actualizaciones');
    expect(html).toContain('SHA-256');
    expect(html).toContain('Versión instalada');
    expect(html).toContain('la instalación es manual');
  });

  it('renders manual update controls and SHA-256 notice in English', () => {
    const html = renderToStaticMarkup(
      <Context.Provider value={updateContext('en')}>
        <StaticRouter location="/settings">
          <UpdatePanel />
        </StaticRouter>
      </Context.Provider>,
    );
    expect(html).toContain('Updates');
    expect(html).toContain('Check for updates');
    expect(html).toContain('Open updates folder');
    expect(html).toContain('SHA-256');
    expect(html).toContain('Installed version');
    expect(html).toContain('installation is manual');
  });

  it('formats platform labels for published assets', () => {
    expect(platformLabel('macos', 'x86_64')).toBe('macOS x64');
    expect(platformLabel('macos', 'aarch64')).toBe('macOS ARM64');
    expect(platformLabel('windows', 'x86_64')).toBe('Windows x64');
    expect(platformLabel('linux', 'x86_64')).toBe('Linux x64');
  });
});
