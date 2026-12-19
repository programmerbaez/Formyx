import { completionPercent, type Row } from './model';

export type ChecklistType = 'item' | 'criterion';
export type ChecklistEntry = {
  id: string | null;
  title: string;
  completed: boolean;
  item_type: ChecklistType;
};

export type ChecklistDraft = ChecklistEntry & { clientKey: string };

export function checklistForTask(task: Row | undefined, rows: Row[]): ChecklistEntry[] {
  if (!task) return [];
  return rows.filter((row) => row.task_id === task.id && row.project_id === task.project_id)
    .sort((a, b) => Number(a.position ?? 0) - Number(b.position ?? 0)
      || String(a.created_at ?? '').localeCompare(String(b.created_at ?? ''))
      || (a.id < b.id ? -1 : a.id > b.id ? 1 : 0))
    .map((row) => ({
      id: row.id,
      title: String(row.title ?? ''),
      completed: row.completed === 1,
      item_type: row.item_type === 'criterion' ? 'criterion' : 'item',
    }));
}

export function checklistProgress(entries: readonly ChecklistEntry[]) {
  const done = entries.filter((entry) => entry.completed).length;
  return { done, total: entries.length, percent: completionPercent(done, entries.length) };
}

export function checklistPayload(draft: ChecklistDraft[]): ChecklistEntry[] {
  return draft.map(({ id, title, completed, item_type }) => ({ id, title: title.trim(), completed, item_type }));
}

export function checklistChange(before: ChecklistEntry[], draft: ChecklistDraft[]) {
  const after = checklistPayload(draft);
  return JSON.stringify(before) === JSON.stringify(after) ? null : { before, after };
}
