import { describe, expect, it } from 'vitest';

const lazyRoutes = {
  Dashboard: () => import('../features/product/Dashboard'),
  Projects: () => import('../features/product/Projects'),
  ProjectOverview: () => import('../features/product/ProjectOverview'),
  Tasks: () => import('../features/product/Tasks'),
  ProjectCommits: () => import('../features/product/ProjectCommits'),
  Stages: () => import('../features/product/Stages'),
  Documents: () => import('../features/product/Documents'),
  ProjectSettings: () => import('../features/product/ProjectSettings'),
  GitHub: () => import('../features/product/GitHub'),
  Analytics: () => import('../features/product/Analytics'),
  Automation: () => import('../features/product/Automation'),
  Settings: () => import('../features/product/Settings'),
  Inbox: () => import('../features/product/Inbox'),
  SearchView: () => import('../features/product/SearchView'),
  EntityEditor: () => import('../features/product/Editor'),
} as const;

describe('lazy route modules', () => {
  for (const [name, load] of Object.entries(lazyRoutes)) {
    it(`loads ${name} on demand`, async () => {
      const module = (await load()) as Record<string, unknown>;
      expect(typeof module[name]).toBe('function');
    });
  }
});
