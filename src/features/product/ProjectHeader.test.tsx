import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { Context, type ProductContext } from './context';
import { emptyData, type Row } from './model';
import { ProjectHeader } from './ProjectHeader';
import { ProjectIcon } from './ui';
import { BrandLogo } from '../../components/BrandLogo';

const project = { id: 'p', name: 'Formyx', prefix: 'FRM', status: 'active', icon: 'rocket', color: '#694185', repository_url: 'https://github.com/programmerbaez/Formyx.git', selected_branch: 'main' };
const columns: Row[] = [
  { id: 'done', project_id: 'p', category: 'completed' },
  { id: 'active', project_id: 'p', category: 'in_progress' },
  { id: 'cancel', project_id: 'p', category: 'cancelled' },
];
const t = (es: string) => es;
function render(tasks: Row[], selected: Row = project) {
  const context: ProductContext = {
    data: emptyData(), workspace: { id: 'w' }, project: selected, projects: [selected], tasks, columns,
    language: 'es', t, word: (value) => value, busy: false,
    run: async () => true, refresh: async () => {}, set: async () => {},
    edit: () => {}, remove: () => {}, selectProject: async () => {}, openTask: () => {},
  };
  return renderToStaticMarkup(<Context.Provider value={context}><ProjectHeader project={selected} tasks={tasks} columns={columns} t={t} /></Context.Provider>);
}

describe('project header', () => {
  it('renders the selected icon and metadata instead of the icon identifier', () => {
    const html = render([]);
    expect(html).toContain('lucide-rocket');
    expect(html).toContain('programmerbaez/Formyx');
    expect(html).toContain('main');
    expect(html).not.toContain('>rocket<');
    expect(render([], { ...project, icon: 'unknown' })).toContain('lucide-folder');
  });

  it('uses a readable icon contrast and safely handles legacy icon identifiers', () => {
    expect(renderToStaticMarkup(<ProjectIcon icon="constructor" color="#ffffff" />)).toContain('lucide-folder');
    expect(renderToStaticMarkup(<ProjectIcon icon="Folder" color="#ffffff" />)).toContain('color:#101010');
    expect(renderToStaticMarkup(<ProjectIcon icon="folder" color="#694185" />)).toContain('color:#ffffff');
    expect(renderToStaticMarkup(<BrandLogo size={48} />)).toContain('128x128.png');
  });

  it('counts only the project’s unarchived, non-cancelled tasks by semantic category', () => {
    const html = render([
      { id: '1', project_id: 'p', status: 'pending', column_id: 'done' },
      { id: '2', project_id: 'p', status: 'completed', column_id: 'active' },
      { id: '3', project_id: 'p', status: 'pending', column_id: 'cancel' },
      { id: '4', project_id: 'p', status: 'completed', archived_at: '2026-12-19' },
      { id: '5', project_id: 'other', status: 'completed' },
    ]);
    expect(html).toContain('aria-valuenow="50"');
    expect(html).toContain('width:50%');
    expect(html).toContain('1 de 2 tareas completadas');
  });

  it('distinguishes no data, zero progress and full completion', () => {
    const empty = render([{ id: '1', project_id: 'p', column_id: 'cancel' }]);
    expect(empty).toContain('Sin tareas para calcular');
    expect(empty).not.toContain('role="progressbar"');
    expect(empty).not.toContain('—%');
    expect(render([{ id: '1', project_id: 'p', column_id: 'active' }])).toContain('aria-valuenow="0"');
    expect(render([{ id: '1', project_id: 'p', column_id: 'done' }])).toContain('aria-valuenow="100"');
  });
});
