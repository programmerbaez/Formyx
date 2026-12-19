export const COMMIT_PANEL_MIN = 260;
export const COMMIT_PANEL_MAX = 560;
export const COMMIT_PANEL_DEFAULT = 320;

export function commitPanelWidth(value: string | number | undefined): number {
  if (value === undefined || value === '') return COMMIT_PANEL_DEFAULT;
  const width = Number(value);
  if (!Number.isFinite(width)) return COMMIT_PANEL_DEFAULT;
  return Math.max(COMMIT_PANEL_MIN, Math.min(COMMIT_PANEL_MAX, Math.round(width)));
}

export function commitPanelKeys(projectId: string) {
  return { open: `commits_open_${projectId}`, width: `commits_width_${projectId}` };
}
