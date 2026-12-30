import { invoke } from '@tauri-apps/api/core';

export type Scalar = string | number | null;
export type Row = Record<string, Scalar> & { id: string };

export type Table =
  | 'workspaces'
  | 'projects'
  | 'project_columns'
  | 'tasks'
  | 'cycles'
  | 'milestones'
  | 'documents'
  | 'members'
  | 'labels'
  | 'rules';

export type TaskStats = {
  total: number;
  non_cancelled: number;
  pending: number;
  active: number;
  done: number;
  cancelled: number;
  open: number;
  overdue: number;
  percent: number | null;
};

export type ProjectMetrics = TaskStats & { project_id: string; name: string; prefix: string; archived: boolean };
export type GroupMetrics = TaskStats & { id: string; project_id: string };
export type Metrics = {
  today: string;
  week_start: string;
  week_end: string;
  projects: ProjectMetrics[];
  summary: TaskStats;
  status_counts: Record<string, number>;
  priority_counts: Record<string, number>;
  assignees: { member_id: string; total: number; done: number }[];
  daily: { day: string; count: number; points: number }[];
  deadlines: Row[];
  week_tasks: Row[];
  cycles: GroupMetrics[];
  milestones: GroupMetrics[];
};
export type TaskPage = { items: Row[]; total: number; limit: number; offset: number; has_more: boolean };

export type Data = Record<
  | Table
  | 'activity_logs'
  | 'github_cache'
  | 'task_labels'
  | 'task_checklist_items'
  | 'task_activity'
  | 'mcp_trace'
  | 'github_repositories'
  | 'github_commits'
  | 'task_commit_links'
  | 'github_sync_state'
  | 'github_suggestion_dismissals',
  Row[]
> & { settings: Record<string, string> };

export const emptyData = (): Data => ({
  workspaces: [],
  projects: [],
  project_columns: [],
  tasks: [],
  cycles: [],
  milestones: [],
  documents: [],
  members: [],
  labels: [],
  rules: [],
  activity_logs: [],
  github_cache: [],
  task_labels: [],
  task_checklist_items: [],
  task_activity: [],
  mcp_trace: [],
  github_repositories: [],
  github_commits: [],
  task_commit_links: [],
  github_sync_state: [],
  github_suggestion_dismissals: [],
  settings: {},
});

export const api = <T>(command: string, args: Record<string, unknown> = {}) =>
  invoke<T>(command, command === 'save_entity' ? { labels: null, checklist: null, ...args } : args);

export const statuses = [
  'backlog',
  'pending',
  'in_progress',
  'review',
  'testing',
  'completed',
  'cancelled',
];

export const columnCategories = ['pending', 'active', 'completed', 'cancelled', 'custom'] as const;
export type ColumnCategory = (typeof columnCategories)[number];

export const priorities = ['none', 'low', 'medium', 'high', 'urgent'];

export const kinds = [
  'feature',
  'bug',
  'improvement',
  'refactor',
  'documentation',
  'test',
  'security',
  'maintenance',
];

export const projectStatuses = ['planned', 'active', 'paused', 'completed', 'archived'];
export const stageStatuses = ['planned', 'active', 'completed'];

export type ProjectTemplateId = 'software' | 'kanban' | 'release' | 'empty';

export interface ProjectTemplate {
  id: ProjectTemplateId;
  es: string;
  en: string;
  descEs: string;
  descEn: string;
  columns: { name: string; category: ColumnCategory }[];
}

export const PROJECT_TEMPLATES: ProjectTemplate[] = [
  {
    id: 'software',
    es: 'Desarrollo de software',
    en: 'Software development',
    descEs: 'Backlog, Fases pendientes, En desarrollo, En pruebas, Fases terminadas',
    descEn: 'Backlog, Pending phases, In development, Testing, Finished phases',
    columns: [
      { name: 'Backlog', category: 'pending' },
      { name: 'Fases pendientes', category: 'pending' },
      { name: 'En desarrollo', category: 'active' },
      { name: 'En pruebas', category: 'active' },
      { name: 'Fases terminadas', category: 'completed' },
    ],
  },
  {
    id: 'kanban',
    es: 'Kanban básico',
    en: 'Basic Kanban',
    descEs: 'Pendiente, En progreso, Completado',
    descEn: 'Pending, In progress, Completed',
    columns: [
      { name: 'Pendiente', category: 'pending' },
      { name: 'En progreso', category: 'active' },
      { name: 'Completado', category: 'completed' },
    ],
  },
  {
    id: 'release',
    es: 'Publicación de software',
    en: 'Software release',
    descEs: 'Planificación, Desarrollo, Compilación, Pruebas, Publicación',
    descEn: 'Planning, Development, Build, Testing, Release',
    columns: [
      { name: 'Planificación', category: 'pending' },
      { name: 'Desarrollo', category: 'active' },
      { name: 'Compilación', category: 'active' },
      { name: 'Pruebas', category: 'active' },
      { name: 'Publicación', category: 'completed' },
    ],
  },
  {
    id: 'empty',
    es: 'Tablero vacío',
    en: 'Empty board',
    descEs: 'Sin columnas predefinidas; crea las tuyas desde cero',
    descEn: 'No predefined columns; build your own from scratch',
    columns: [],
  },
];

export const dateNow = () => {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
};

export const text = (r: Row | undefined, k: string) => String(r?.[k] ?? '');

// Rounding must never portray an unfinished project as 100% complete.
export function completionPercent(done: number, total: number): number | null {
  if (total <= 0) return null;
  if (done >= total) return 100;
  return Math.min(99, Math.round(done * 100 / total));
}

export function progress(tasks: Row[]) {
  const valid = tasks.filter((t) => t.status !== 'cancelled' && !t.archived_at);
  const done = valid.filter((t) => t.status === 'completed').length;
  return {
    total: valid.length,
    done,
    percent: completionPercent(done, valid.length),
  };
}

export function projectProgress(tasks: Row[], columns: Row[]) {
  const colMap = new Map(columns.filter((c) => !c.archived_at).map((c) => [c.id, text(c, 'category')]));
  const activeTasks = tasks.filter((t) => !t.archived_at);
  let pending = 0;
  let active = 0;
  let done = 0;
  let cancelled = 0;

  for (const t of activeTasks) {
    const cat = t.column_id ? colMap.get(text(t, 'column_id')) : undefined;
    if (cat === 'completed' || (!cat && t.status === 'completed')) {
      done += 1;
    } else if (cat === 'cancelled' || (!cat && t.status === 'cancelled')) {
      cancelled += 1;
    } else if (cat === 'pending' || (!cat && ['backlog', 'pending'].includes(text(t, 'status')))) {
      pending += 1;
    } else {
      active += 1;
    }
  }
  const nonCancelled = pending + active + done;
  return {
    total: activeTasks.length,
    nonCancelled,
    pending,
    active,
    done,
    cancelled,
    percent: completionPercent(done, nonCancelled),
  };
}

export function cycleCloseTargets(cycles: Row[], sourceId: string): Row[] {
  return cycles
    .filter((cycle) => cycle.id !== sourceId && text(cycle, 'status') !== 'completed')
    .sort(
      (a, b) =>
        text(a, 'start_date').localeCompare(text(b, 'start_date')) ||
        text(a, 'name').localeCompare(text(b, 'name')) ||
        a.id.localeCompare(b.id),
    );
}

export function cycleCloseCounts(tasks: Row[], cycleId: string) {
  let moving = 0;
  let kept = 0;
  for (const task of tasks) {
    if (task.cycle_id !== cycleId) continue;
    if (['completed', 'cancelled'].includes(text(task, 'status'))) kept += 1;
    else moving += 1;
  }
  return { moving, kept };
}

export const overdue = (r: Row) =>
  !!r.due_date &&
  text(r, 'due_date') < dateNow() &&
  !['completed', 'cancelled'].includes(text(r, 'status'));

export const errorText = (e: unknown) =>
  typeof e === 'object' && e !== null && 'message' in e ? String(e.message) : String(e);

export const es: Record<string, string> = {
  backlog: 'Backlog',
  pending: 'Pendiente',
  in_progress: 'En desarrollo',
  review: 'En revisión',
  testing: 'En pruebas',
  completed: 'Completado',
  cancelled: 'Cancelado',
  planned: 'Planificado',
  active: 'Activa',
  paused: 'En pausa',
  archived: 'Archivado',
  custom: 'Personalizada',
  none: 'Sin prioridad',
  low: 'Baja',
  medium: 'Media',
  high: 'Alta',
  urgent: 'Urgente',
  feature: 'Funcionalidad',
  bug: 'Error',
  improvement: 'Mejora',
  refactor: 'Refactorización',
  documentation: 'Documentación',
  test: 'Pruebas',
  security: 'Seguridad',
  maintenance: 'Mantenimiento',
  developer: 'Desarrollador',
  designer: 'Diseñador',
  manager: 'Responsable',
  admin: 'Administrador',
  maintainer: 'Mantenedor',
  tester: 'Tester',
  viewer: 'Observador',
  created: 'Creado',
  updated: 'Actualizado',
  deleted: 'Eliminado',
  moved: 'Movido',
  automation: 'Automatización',
  imported: 'Importado',
  synced: 'Sincronizado',
  issues: 'Incidencias',
  pulls: 'Pull requests',
  commits: 'Commits',
  branches: 'Ramas',
  releases: 'Releases',
  milestones: 'Hitos',
  runs: 'GitHub Actions',
  tasks: 'Tareas',
  projects: 'Proyectos',
  project_columns: 'Columnas',
  workspaces: 'Espacios',
  documents: 'Documentos',
  cycles: 'Ciclos',
  members: 'Miembros',
  rules: 'Reglas',
  labels: 'Etiquetas',
  open: 'Abierto',
  closed: 'Cerrado',
};

export const en: Record<string, string> = {
  in_progress: 'In progress',
  review: 'In review',
  testing: 'Testing',
  none: 'No priority',
  pulls: 'Pull requests',
  runs: 'GitHub Actions',
  project_columns: 'Columns',
};

export function translate(value: string, language: string) {
  return language === 'es'
    ? (es[value] ?? value)
    : (en[value] ?? value.replace(/_/g, ' ').replace(/^./, (c) => c.toUpperCase()));
}

const STOP_WORDS = new Set([
  'para',
  'con',
  'sin',
  'desde',
  'sobre',
  'entre',
  'como',
  'this',
  'that',
  'with',
  'from',
  'into',
  'feat',
  'fix',
  'chore',
  'docs',
  'refactor',
  'test',
  'build',
  'merge',
  'update',
  'actualizar',
  'preparar',
  'corregir',
  'agregar',
  'añadir',
  'completar',
  'fase',
  'phase',
  'task',
  'tarea',
]);

function normalizeWords(input: string): string[] {
  return input
    .toLowerCase()
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .split(/[^a-z0-9]+/)
    .filter((w) => w.length >= 4 && !STOP_WORDS.has(w));
}

export interface CommitSuggestion {
  commitId: string;
  taskId: string;
  score: number;
  confidence: 'high' | 'medium';
  reason: 'explicit_id' | 'phase_match' | 'keyword_match';
}

export function suggestCommitLinks(
  commits: Row[],
  tasks: Row[],
  projectPrefix: string,
  existingLinks: Row[],
  dismissals: Row[],
): CommitSuggestion[] {
  const activeTasks = tasks.filter((t) => !t.archived_at);
  if (!commits.length || !activeTasks.length) return [];

  const linkedSet = new Set(existingLinks.map((l) => `${l.task_id}:${l.commit_id}`));
  const dismissedSet = new Set(dismissals.map((d) => `${d.task_id}:${d.commit_id}`));
  const prefixUpper = projectPrefix.trim().toUpperCase();
  const suggestions: CommitSuggestion[] = [];

  for (const commit of commits) {
    // Skip commits already linked to at least one task to avoid noise.
    if (existingLinks.some((l) => l.commit_id === commit.id)) continue;

    const rawMsg = `${text(commit, 'message')} ${text(commit, 'description')}`.trim();
    const msgLower = rawMsg.toLowerCase();
    const msgWords = new Set(normalizeWords(rawMsg));

    const explicitKeys = new Set<string>();
    if (prefixUpper) {
      const re = new RegExp(`\\b${prefixUpper}-0*(\\d+)\\b`, 'gi');
      let m: RegExpExecArray | null;
      while ((m = re.exec(rawMsg)) !== null) {
        explicitKeys.add(m[1]);
      }
    }

    const phaseNums = new Set<string>();
    const phaseRe = /\b(?:fase|phase)\s*[-#:]?\s*0*(\d+)\b/gi;
    let pm: RegExpExecArray | null;
    while ((pm = phaseRe.exec(rawMsg)) !== null) {
      phaseNums.add(pm[1]);
    }

    const candidates: { taskId: string; score: number; reason: CommitSuggestion['reason'] }[] = [];

    for (const task of activeTasks) {
      const pairKey = `${task.id}:${commit.id}`;
      if (linkedSet.has(pairKey) || dismissedSet.has(pairKey)) continue;

      const numStr = String(task.number);
      const title = text(task, 'title');

      if (explicitKeys.has(numStr)) {
        candidates.push({ taskId: task.id, score: 100, reason: 'explicit_id' });
        continue;
      }

      const titlePhase = title.match(/\b(?:fase|phase)\s*[-#:]?\s*0*(\d+)\b/i)?.[1];
      if (titlePhase && phaseNums.has(titlePhase)) {
        candidates.push({ taskId: task.id, score: 88, reason: 'phase_match' });
        continue;
      }

      if (msgLower.includes(title.toLowerCase()) && title.trim().length >= 8) {
        candidates.push({ taskId: task.id, score: 80, reason: 'keyword_match' });
        continue;
      }

      const taskWords = normalizeWords(title);
      if (taskWords.length) {
        const overlap = taskWords.filter((w) => msgWords.has(w));
        const ratio = overlap.length / taskWords.length;
        if (overlap.length >= 2 || (overlap.length === 1 && overlap[0].length >= 7 && ratio >= 0.5)) {
          const score = Math.min(75, 35 + overlap.length * 16 + Math.round(ratio * 20));
          candidates.push({ taskId: task.id, score, reason: 'keyword_match' });
        }
      }
    }

    if (!candidates.length) continue;
    candidates.sort((a, b) => b.score - a.score);
    const best = candidates[0];
    const second = candidates[1];

    // Never auto-suggest ambiguous keyword matches when multiple tasks tie closely.
    if (best.reason !== 'explicit_id' && second && best.score - second.score < 10) {
      continue;
    }

    suggestions.push({
      commitId: commit.id,
      taskId: best.taskId,
      score: best.score,
      confidence: best.score >= 85 ? 'high' : 'medium',
      reason: best.reason,
    });
  }

  return suggestions.sort((a, b) => b.score - a.score);
}
