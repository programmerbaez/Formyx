import { describe, expect, it } from 'vitest';
import { structuralLayout } from './architectureLayout';

describe('structural diagram layout', () => {
  it('places containers before children and includes deep nodes in the canvas', () => {
    const nodes = Array.from({ length: 9 }, (_, i) => ({ id: String(i) }));
    const edges = nodes.slice(1).map((node, i) => ({ from: node.id, to: String(i) }));
    const layout = structuralLayout(nodes, edges);
    expect(layout.placements.find(p => p.node.id === '0')?.x).toBe(24);
    expect(layout.width).toBeGreaterThan(2000);
    for (const p of layout.placements) {
      expect(p.x + 200).toBeLessThan(layout.width);
      expect(p.y + 56).toBeLessThan(layout.height);
    }
  });
  it('adapts to filtered or empty graphs without invalid dimensions', () => {
    expect(structuralLayout([], []).width).toBe(680);
    const layout = structuralLayout([{ id: 'file' }], [{ from: 'file', to: 'project' }]);
    expect(layout.placements[0].x).toBe(24);
    expect(layout.height).toBe(360);
  });
});
