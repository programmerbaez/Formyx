import { text, type Data, type Row, type Table } from './model';

export type ActivityKind = Table | 'commit' | 'unknown';
export type ActivitySource = 'local' | 'github';
export type ActivityEvent = {
  id: string;
  kind: ActivityKind;
  action: string;
  source: ActivitySource;
  timestamp: number;
  entity?: Row;
  entityId: string;
  project?: Row;
  detail?: string;
  count: number;
};

const legacyTypes = new Map<string, Table>([['workspace', 'workspaces'], ['project', 'projects'], ['task', 'tasks']]);
const tables: readonly Table[] = ['workspaces', 'projects', 'project_columns', 'tasks', 'cycles', 'milestones', 'documents', 'members', 'labels', 'rules'];
const kindFor = (value: string): ActivityKind => legacyTypes.get(value) ?? tables.find((table) => table === value) ?? 'unknown';

const matchingDetails = new Map<string, string[]>([
  ['created', ['created']],
  ['updated', ['updated', 'moved', 'priority_changed', 'commit_linked']],
  ['moved', ['moved', 'completed', 'reopened', 'cycle_changed']],
  ['automation', ['automation']],
  ['imported', ['created']],
  ['synced', ['updated']],
]);

/** Build a workspace-scoped display history from existing persisted records. */
export function workspaceActivity(data: Data, workspaceId: string | undefined): ActivityEvent[] {
  if (!workspaceId) return [];
  const projects = new Map(data.projects.filter((p) => p.workspace_id === workspaceId).map((p) => [p.id, p]));
  const entities = new Map<Table, Map<string, Row>>();
  for (const table of tables) {
    const scoped = data[table].filter((r) =>
      table === 'workspaces' ? r.id === workspaceId :
        table === 'projects' || table === 'members' ? r.workspace_id === workspaceId :
          projects.has(text(r, 'project_id')),
    );
    entities.set(table, new Map(scoped.map((r) => [r.id, r])));
  }
  const events: ActivityEvent[] = [];
  const taskDetails = new Map<string, ActivityEvent[]>();
  for (const row of data.task_activity) {
    const project = projects.get(text(row, 'project_id'));
    const entity = entities.get('tasks')?.get(text(row, 'task_id'));
    const timestamp = Date.parse(text(row, 'created_at'));
    if (!project || !entity || entity.project_id !== project.id || !Number.isFinite(timestamp)) continue;
    const event: ActivityEvent = {
      id: `detail:${row.id}`, kind: 'tasks', action: text(row, 'event_type'), source: 'local',
      timestamp, entity, entityId: entity.id, project, detail: text(row, 'summary'), count: 1,
    };
    events.push(event);
    const list = taskDetails.get(entity.id) ?? [];
    list.push(event);
    taskDetails.set(entity.id, list);
  }
  for (const row of data.activity_logs) {
    if (row.workspace_id !== workspaceId) continue;
    const kind = kindFor(text(row, 'entity_type'));
    const action = text(row, 'action');
    const entityId = text(row, 'entity_id');
    const timestamp = Date.parse(text(row, 'created_at'));
    if (!Number.isFinite(timestamp)) continue;
    // The same database operation often writes both histories. Retain the
    // detailed event instead of its generic counterpart, but never merge
    // different tasks or unrelated actions.
    if (kind === 'tasks' && taskDetails.get(entityId)?.some((event) =>
      matchingDetails.get(action)?.includes(event.action) && Math.abs(event.timestamp - timestamp) <= 1000,
    )) continue;
    const entity = kind !== 'unknown' && kind !== 'commit' ? entities.get(kind)?.get(entityId) : undefined;
    const project = kind === 'projects' ? entity : projects.get(text(entity, 'project_id'));
    events.push({ id: `log:${row.id}`, kind, action, source: 'local', timestamp, entity, entityId, project, count: 1 });
  }
  for (const row of data.github_commits) {
    const project = projects.get(text(row, 'project_id'));
    const timestamp = Date.parse(text(row, 'committed_at'));
    if (!project || !Number.isFinite(timestamp)) continue;
    events.push({
      id: `commit:${row.id}`, kind: 'commit', action: 'commit', source: 'github', timestamp,
      entity: row, entityId: row.id, project, count: 1,
    });
  }
  events.sort((a, b) => b.timestamp - a.timestamp || a.id.localeCompare(b.id));

  // Collapse consecutive generic updates to the same project within a short
  // burst, without deleting the underlying audit records.
  const result: ActivityEvent[] = [];
  let previousTimestamp = 0;
  for (const event of events) {
    const previous = result[result.length - 1];
    if (event.kind === 'projects' && event.action === 'updated' && previous?.kind === event.kind &&
      previous.action === event.action && previous.entityId === event.entityId &&
      previousTimestamp - event.timestamp <= 60_000) {
      previous.count += 1;
    } else {
      result.push(event);
    }
    previousTimestamp = event.timestamp;
  }
  return result;
}

export type ActivityPage = { events: ActivityEvent[]; total: number; limit: number; offset: number; next_offset: number; has_more: boolean };
