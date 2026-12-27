import { renderToStaticMarkup } from 'react-dom/server';
import { StaticRouter } from 'react-router-dom/server';
import { describe, expect, it } from 'vitest';
import { checklistChange, checklistForTask, checklistProgress, type ChecklistDraft } from './checklistModel';
import { TaskChecklistEditor, TaskChecklistProgress } from './TaskChecklist';
import { Context, type ProductContext } from './context';
import { emptyData, type Row } from './model';
import { Tasks } from './Views';

const t = (es: string) => es;
const task = { id: 'task', project_id: 'p', title: 'Release', number: 1, status: 'pending', column_id: 'lane' };
const rows: Row[] = [
  { id: 'c', task_id: 'task', project_id: 'p', title: 'Tests pass', completed: 0, item_type: 'criterion', position: 1 },
  { id: 'i', task_id: 'task', project_id: 'p', title: 'Implement', completed: 1, item_type: 'item', position: 0 },
  { id: 'other', task_id: 'other', project_id: 'p', title: 'Other', completed: 1 },
  { id: 'foreign', task_id: 'task', project_id: 'q', title: 'Foreign', completed: 1 },
];
const entries = checklistForTask(task, rows);
const drafts: ChecklistDraft[] = entries.map((entry) => ({...entry, clientKey: entry.id!}));

describe('task checklist', () => {
  it('scopes, orders, and distinguishes work items and criteria', () => {
    expect(entries.map((entry) => entry.item_type)).toEqual(['item', 'criterion']);
    expect(checklistProgress(entries)).toEqual({ done: 1, total: 2, percent: 50 });
    expect(checklistForTask(undefined, rows)).toEqual([]);
  });
  it('handles 0%, 100%, no items and never rounds incomplete work to 100%', () => {
    expect(checklistProgress([]).percent).toBeNull();
    expect(checklistProgress([entries[1]]).percent).toBe(0);
    expect(checklistProgress([entries[0]]).percent).toBe(100);
    expect(checklistProgress([...Array(200).fill(entries[0]), entries[1]]).percent).toBe(99);
  });
  it('sends the original snapshot only for a changed draft, including new items and deletions', () => {
    expect(checklistChange(entries, drafts)).toBeNull();
    const newDraft = [{ ...drafts[0], completed: false }, { id: null, clientKey: 'new-1', title: '  New criterion  ', completed: false, item_type: 'criterion' as const }];
    expect(checklistChange(entries, newDraft)).toEqual({ before: entries, after: [
      { ...entries[0], completed: false },
      { id: null, title: 'New criterion', completed: false, item_type: 'criterion' },
    ] });
  });
  it('renders both groups with separate counts and an accessible progress bar', () => {
    const html = renderToStaticMarkup(<TaskChecklistEditor entries={drafts} onChange={() => {}} disabled={false} t={t} />);
    for (const expected of ['Ítems de trabajo', 'Criterios de aceptación', '1/1', '0/1', '50%', 'aria-valuenow="50"', 'Añadir ítem', 'Añadir criterio', 'Tests pass']) expect(html).toContain(expected);
    expect(renderToStaticMarkup(<TaskChecklistProgress entries={[]} t={t} compact />)).toBe('');
  });
  it('displays actual progress in both task list and Kanban', () => {
    const data = emptyData();
    const workspace = { id: 'w', name: 'Workspace' };
    const project = { id: 'p', workspace_id: 'w', name: 'Formyx', prefix: 'FRM' };
    data.workspaces = [workspace]; data.projects = [project]; data.tasks = [task];
    data.project_columns = [{ id: 'lane', project_id: 'p', category: 'pending', name: 'Pending', position: 0 }];
    data.task_checklist_items = rows;
    const context: ProductContext = {
      data, workspace, project, projects: [project], tasks: [task], columns: data.project_columns,
      language: 'es', t, word: (value) => value, busy: false,
      run: async () => true, refresh: async () => {}, set: async () => {}, edit: () => {}, remove: () => {},
      selectProject: async () => {}, openTask: () => {},
    };
    for (const board of [false, true]) {
      const html = renderToStaticMarkup(<Context.Provider value={context}><StaticRouter location="/"><Tasks board={board} /></StaticRouter></Context.Provider>);
      expect(html).toContain('aria-valuenow="50"');
      expect(html).toContain('1/2');
      expect(html).not.toContain('Foreign');
      if (board) {
        expect(html).toContain('aria-haspopup="menu"');
        expect(html).toContain('Opciones de Release');
        expect(html).toContain('title="Ver tarea"');
      }
    }
  });
});
