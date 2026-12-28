import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { Context, type ProductContext } from './context';
import { emptyData } from './model';
import { TeamInvitations } from './TeamInvitations';
import { TeamSync } from './TeamSync';
import { ProjectGuests } from './ProjectGuests';

const workspace = { id: 'w', name: 'Workspace' };
const project = { id: 'p', name: 'Project', workspace_id: 'w' };
const context: ProductContext = {
  data: emptyData(), workspace, project, projects: [project], tasks: [], columns: [],
  language: 'es', t: (es) => es, word: (v) => v, busy: false,
  run: async () => true, refresh: async () => {}, set: async () => {},
  edit: () => {}, remove: () => {}, selectProject: async () => {}, openTask: () => {},
};
describe('team collaboration entry points', () => {
  it('renders an on-demand private invitation inbox without opening GitHub', () => {
    const html = renderToStaticMarkup(<Context.Provider value={context}><TeamInvitations /></Context.Provider>);
    expect(html).toContain('Consultar invitaciones');
    expect(html).toContain('Invitaciones de colaboración');
  });
  it('renders the author filter and cached history separately from the team roster', () => {
    const html = renderToStaticMarkup(<Context.Provider value={context}><TeamSync project="p" /></Context.Provider>);
    expect(html).toContain('Historial compartido');
    expect(html).toContain('Filtrar por usuario o cambio');
    expect(html).toContain('Enviar invitación');
  });
  it('renders repository guests independently from private sync setup', () => {
    const html = renderToStaticMarkup(<Context.Provider value={context}><ProjectGuests project="p" /></Context.Provider>);
    expect(html).toContain('Invitados del repositorio');
    expect(html).toContain('Usuarios permitidos en el repositorio original de GitHub');
    expect(html).toContain('Cargando…');
  });
});
