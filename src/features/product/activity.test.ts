import { describe, expect, it } from 'vitest';
import { emptyData } from './model';
import { workspaceActivity } from './activity';

const date = '2026-12-19T15:00:00Z';
function fixture() {
  const data = emptyData();
  data.projects = [
    { id: 'a', workspace_id: 'w', name: 'Alpha', prefix: 'ALP' },
    { id: 'b', workspace_id: 'w', name: 'Beta', prefix: 'BET' },
    { id: 'secret', workspace_id: 'other', name: 'Private' },
  ];
  data.tasks = [{ id: 't', project_id: 'a', title: 'Build', number: 3 }, { id: 's', project_id: 'secret', title: 'Secret' }];
  return data;
}
describe('workspace activity', () => {
  it('resolves project names and legacy types without crossing workspaces', () => {
    const data = fixture();
    data.activity_logs = [
      { id: '1', workspace_id: 'w', entity_type: 'project', entity_id: 'a', action: 'updated', created_at: date },
      { id: '2', workspace_id: 'other', entity_type: 'projects', entity_id: 'secret', action: 'created', created_at: date },
      { id: '3', workspace_id: 'w', entity_type: 'projects', entity_id: 'secret', action: 'deleted', created_at: date },
    ];
    const rows = workspaceActivity(data, 'w');
    expect(rows).toHaveLength(2);
    expect(rows[0].entity?.name).toBe('Alpha');
    expect(rows[1].entity).toBeUndefined();
    expect(rows[1].project).toBeUndefined();
    expect(workspaceActivity(data, undefined)).toEqual([]);
  });
  it('prefers detailed task events over redundant generic logs and retains independent actions', () => {
    const data = fixture();
    data.task_activity = [
      { id: '1', task_id: 't', project_id: 'a', event_type: 'commit_linked', summary: 'Commit vinculado (abc123)', created_at: date },
      { id: '2', task_id: 's', project_id: 'secret', event_type: 'updated', summary: 'Secret', created_at: date },
    ];
    data.activity_logs = [
      { id: '1', workspace_id: 'w', entity_type: 'tasks', entity_id: 't', action: 'updated', created_at: date },
      { id: '2', workspace_id: 'w', entity_type: 'tasks', entity_id: 't', action: 'created', created_at: date },
    ];
    const rows = workspaceActivity(data, 'w');
    expect(rows.map((r) => r.action)).toEqual(['commit_linked', 'created']);
    expect(rows[0].entity?.title).toBe('Build');
    expect(rows[0].detail).toContain('abc123');
  });
  it('deduplicates generic moved logs for cycle_changed task events', () => {
    const data = fixture();
    data.task_activity = [
      { id: '1', task_id: 't', project_id: 'a', event_type: 'cycle_changed', summary: 'Trasladada al ciclo Beta', created_at: date },
    ];
    data.activity_logs = [
      { id: '1', workspace_id: 'w', entity_type: 'tasks', entity_id: 't', action: 'moved', created_at: date },
    ];
    const rows = workspaceActivity(data, 'w');
    expect(rows).toHaveLength(1);
    expect(rows[0]).toMatchObject({ action: 'cycle_changed', detail: 'Trasladada al ciclo Beta' });
  });
  it('groups only consecutive updates to the same project', () => {
    const data = fixture();
    data.activity_logs = [
      { id: '1', workspace_id: 'w', entity_type: 'projects', entity_id: 'a', action: 'updated', created_at: date },
      { id: '2', workspace_id: 'w', entity_type: 'projects', entity_id: 'a', action: 'updated', created_at: '2026-12-19T14:59:58Z' },
      { id: '3', workspace_id: 'w', entity_type: 'projects', entity_id: 'b', action: 'updated', created_at: '2026-12-19T14:59:57Z' },
      { id: '4', workspace_id: 'w', entity_type: 'projects', entity_id: 'a', action: 'updated', created_at: '2026-12-19T14:59:56Z' },
    ];
    expect(workspaceActivity(data, 'w').map((r) => [r.entityId, r.count])).toEqual([['a', 2], ['b', 1], ['a', 1]]);
  });
  it('includes cached commits by commit date, only within the workspace', () => {
    const data = fixture();
    data.github_commits = [
      { id: 'c', project_id: 'a', message: 'Fix', short_sha: 'deadbee', committed_at: date },
      { id: 's', project_id: 'secret', message: 'Private', committed_at: date },
      { id: 'old', project_id: 'a', message: 'Unknown date', committed_at: '' },
    ];
    const rows = workspaceActivity(data, 'w');
    expect(rows).toHaveLength(1);
    expect(rows[0]).toMatchObject({ source: 'github', kind: 'commit', timestamp: Date.parse(date) });
    expect(rows[0].project?.name).toBe('Alpha');
  });
});
