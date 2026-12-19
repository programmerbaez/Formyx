type Node = { id: string };
type Edge = { from: string; to: string };

export function structuralLayout<T extends Node>(nodes: T[], edges: Edge[]) {
  const visible = new Set(nodes.map(node => node.id));
  const incoming = new Map(nodes.map(node => [node.id, 0]));
  const children = new Map(nodes.map(node => [node.id, [] as string[]]));
  // The stored edges point from child to container. Lay out containers first.
  for (const edge of edges) {
    if (!visible.has(edge.from) || !visible.has(edge.to)) continue;
    children.get(edge.to)?.push(edge.from);
    incoming.set(edge.from, (incoming.get(edge.from) ?? 0) + 1);
  }
  const levels = new Map<string, number>();
  const queue = nodes.filter(node => !incoming.get(node.id)).map(node => node.id);
  queue.forEach(id => levels.set(id, 0));
  for (let i = 0; i < queue.length; i++) {
    const id = queue[i];
    for (const child of children.get(id) ?? []) {
      levels.set(child, Math.max(levels.get(child) ?? 0, (levels.get(id) ?? 0) + 1));
      const degree = (incoming.get(child) ?? 0) - 1;
      incoming.set(child, degree);
      if (!degree) queue.push(child);
    }
  }
  const groups = new Map<number, T[]>();
  for (const node of nodes) {
    const depth = levels.get(node.id) ?? 0;
    const group = groups.get(depth) ?? [];
    group.push(node);
    groups.set(depth, group);
  }
  const placements = [...groups.entries()].flatMap(([depth, group]) => group.map((node, i) => ({
    node, x: 24 + depth * 270, y: 24 + i * 76,
  })));
  return {
    placements,
    width: Math.max(680, ...placements.map(p => p.x + 224)),
    height: Math.max(360, ...placements.map(p => p.y + 80)),
  };
}
