import { renderToStaticMarkup } from 'react-dom/server';
import { StaticRouter } from 'react-router-dom';
import { describe, expect, it } from 'vitest';
import { Context, type ProductContext } from './context';
import { emptyData, translate } from './model';
import { CloseCycleDialog, Stages } from './Views';

function cycleContext(language: 'es' | 'en'): ProductContext {
  const data = emptyData();
  const workspace = { id: 'w', name: 'Workspace' };
  const project = { id: 'p', workspace_id: 'w', name: 'Formyx', prefix: 'FRM', status: 'active' };
  data.workspaces = [workspace];
  data.projects = [project];
  data.cycles = [
    { id: 'current', project_id: 'p', name: 'Sprint 2', status: 'active', start_date: '2026-01-15', end_date: '2026-01-28' },
    { id: 'next', project_id: 'p', name: 'Sprint 3', status: 'planned', start_date: '2026-01-29', end_date: '2026-02-11' },
    { id: 'previous', project_id: 'p', name: 'Sprint 1', status: 'completed', start_date: '2025-12-01', end_date: '2025-12-14' },
  ];
  data.tasks = [
    { id: 't1', project_id: 'p', title: 'Open task', number: 1, status: 'pending', cycle_id: 'current', estimate: 2 },
    { id: 't2', project_id: 'p', title: 'Done task', number: 2, status: 'completed', cycle_id: 'current', completed_at: '2026-01-20T10:00:00Z' },
    { id: 't3', project_id: 'p', title: 'Cancelled task', number: 3, status: 'cancelled', cycle_id: 'current' },
  ];
  return {
    data,
    workspace,
    project,
    projects: [project],
    tasks: data.tasks,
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

const render = (context: ProductContext, element: React.ReactNode) =>
  renderToStaticMarkup(
    <Context.Provider value={context}>
      <StaticRouter location="/">{element}</StaticRouter>
    </Context.Provider>,
  );

describe('cycle closing dialog', () => {
  it('renders destination options, backlog and counts in Spanish', () => {
    const context = cycleContext('es');
    const html = render(context, <CloseCycleDialog cycle={context.data.cycles[0]} close={() => {}} />);
    expect(html).toContain('Cerrar ciclo');
    expect(html).toContain('Destino de las tareas incompletas');
    expect(html).toContain('Backlog (sin ciclo)');
    expect(html).toContain('Sprint 3 · Planificado');
    expect(html).not.toContain('value="previous"');
    expect(html).not.toContain('Sprint 1 · Completado');
    expect(html).toContain('1 tarea se trasladará');
    expect(html).toContain('2 se conservarán');
  });

  it('renders destination options, backlog and counts in English', () => {
    const context = cycleContext('en');
    const html = render(context, <CloseCycleDialog cycle={context.data.cycles[0]} close={() => {}} />);
    expect(html).toContain('Close cycle');
    expect(html).toContain('Destination for incomplete tasks');
    expect(html).toContain('Backlog (no cycle)');
    expect(html).toContain('Sprint 3 · Planned');
    expect(html).not.toContain('value="previous"');
    expect(html).not.toContain('Sprint 1 · Completed');
    expect(html).toContain('1 task will move');
    expect(html).toContain('2 will stay');
  });

  it('offers the close action only for unfinished cycles', () => {
    const active = cycleContext('es');
    active.data.cycles = active.data.cycles.filter((cycle) => cycle.id === 'current');
    expect(render(active, <Stages table="cycles" />)).toContain('Cerrar ciclo');

    const completed = cycleContext('en');
    completed.data.cycles = completed.data.cycles.filter((cycle) => cycle.id === 'previous');
    expect(render(completed, <Stages table="cycles" />)).not.toContain('Close cycle');
  });
});
