import { describe, expect, it } from 'vitest';
import { commitPanelKeys, commitPanelWidth } from './commitPanelPreferences';

describe('commit panel preferences', () => {
  it('isolates preferences by project and by kind', () => {
    expect(commitPanelKeys('project-a')).toEqual({ open: 'commits_open_project-a', width: 'commits_width_project-a' });
    expect(commitPanelKeys('project-b').open).not.toBe(commitPanelKeys('project-a').open);
  });
  it('uses a safe default for missing or invalid preferences', () => {
    for (const value of [undefined, '', 'NaN', 'Infinity', 'invalid']) expect(commitPanelWidth(value)).toBe(320);
  });
  it('keeps widths within the same integer limits as Rust', () => {
    expect(commitPanelWidth('400')).toBe(400);
    expect(commitPanelWidth(361.6)).toBe(362);
    expect(commitPanelWidth('1')).toBe(260);
    expect(commitPanelWidth('9999')).toBe(560);
  });
});
