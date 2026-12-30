import { describe, expect, it } from 'vitest';
import { dateNow, cycleCloseCounts, cycleCloseTargets, overdue, progress, projectProgress, translate, type Row } from './model';
import { splitMarkdown } from './MarkdownEditor';
import { formatBytes, initials, suggestPrefix } from './ui';

const row = (status: string, more: Record<string, string | number | null> = {}): Row => ({
  id: status,
  status,
  ...more,
});

describe('development metrics', () => {
  it('counts actual non-cancelled tasks only', () =>
    expect(
      progress([
        row('completed'),
        row('pending'),
        row('cancelled'),
        row('completed', { archived_at: '2025-01-01' }),
      ]),
    ).toEqual({ total: 2, done: 1, percent: 50 }));

  it('does not round incomplete projects to 100 percent', () => {
    const tasks = [...Array.from({ length: 199 }, (_, i) => row('completed', { id: String(i) })), row('pending')];
    expect(progress(tasks).percent).toBe(99);
    expect(projectProgress(tasks, []).percent).toBe(99);
  });

  it('uses the saved status for an archived column', () => {
    const tasks = [row('pending', { column_id: 'archived' })];
    expect(projectProgress(tasks, [{ id: 'archived', category: 'completed', archived_at: '2026-12-19' }]).percent).toBe(0);
  });

  it('returns null with no tasks', () => expect(progress([]).percent).toBeNull());

  it('does not flag completed or cancelled tasks', () => {
    expect(overdue(row('completed', { due_date: '2000-01-01' }))).toBe(false);
    expect(overdue(row('pending', { due_date: '2000-01-01' }))).toBe(true);
    expect(overdue(row('pending', { due_date: dateNow() }))).toBe(false);
  });

  it('translates status labels', () => {
    expect(translate('in_progress', 'es')).toBe('En desarrollo');
    expect(translate('in_progress', 'en')).toBe('In progress');
  });
});

describe('cycle close planning', () => {
  it('lists only open destination cycles sorted chronologically', () => {
    const cycles: Row[] = [
      { id: 'done', name: 'Sprint 0', status: 'completed', start_date: '2025-12-01' },
      { id: 'next', name: 'Sprint 3', status: 'planned', start_date: '2026-02-01' },
      { id: 'current', name: 'Sprint 2', status: 'active', start_date: '2026-01-15' },
      { id: 'previous', name: 'Sprint 1', status: 'planned', start_date: '2026-01-01' },
    ];
    expect(cycleCloseTargets(cycles, 'current').map((cycle) => cycle.id)).toEqual(['previous', 'next']);
  });

  it('counts only unfinished tasks as moving and preserves completed or cancelled ones', () => {
    const tasks: Row[] = [
      { id: 'a', cycle_id: 'c', status: 'pending' },
      { id: 'b', cycle_id: 'c', status: 'in_progress' },
      { id: 'c', cycle_id: 'c', status: 'review' },
      { id: 'd', cycle_id: 'c', status: 'testing' },
      { id: 'e', cycle_id: 'c', status: 'backlog', archived_at: '2026-01-01' },
      { id: 'f', cycle_id: 'c', status: 'completed' },
      { id: 'g', cycle_id: 'c', status: 'cancelled' },
      { id: 'h', cycle_id: 'other', status: 'pending' },
      { id: 'i', cycle_id: null, status: 'pending' },
    ];
    expect(cycleCloseCounts(tasks, 'c')).toEqual({ moving: 5, kept: 2 });
  });
});

describe('Markdown blocks', () => {
  it('preserves fenced code and whitespace', () => {
    const s = '## Title\n\n```rust\nfn main() {\n\n}\n```\n\n- Item\n';
    expect(splitMarkdown(s)).toHaveLength(3);
    expect(splitMarkdown(s).join('\n\n')).toBe(s);
  });

  it('round trips empty and extra blank lines', () => {
    for (const s of ['', 'a\n\n\nb', 'a\n\n', '\n\na', 'a\n\nb']) {
      expect(splitMarkdown(s).join('\n\n')).toBe(s);
    }
  });
});

describe('UI formatting helpers', () => {
  it('computes member initials cleanly', () => {
    expect(initials('Andrés Báez')).toBe('AB');
    expect(initials('DevFlow')).toBe('DE');
    expect(initials('  ')).toBe('?');
  });

  it('suggests valid uppercase project prefixes', () => {
    expect(suggestPrefix('DevFlow Desktop')).toBe('DD');
    expect(suggestPrefix('Core API Gateway')).toBe('CAG');
    expect(suggestPrefix('X')).toBe('XX');
    expect(suggestPrefix('')).toBe('DEV');
  });

  it('formats byte sizes', () => {
    expect(formatBytes(512)).toBe('512 B');
    expect(formatBytes(2048)).toBe('2.0 KB');
    expect(formatBytes(1048576)).toBe('1.00 MB');
  });
});
