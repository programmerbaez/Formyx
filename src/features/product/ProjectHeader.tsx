import { GitBranch, GitFork } from 'lucide-react';
import { projectProgress, text, type Row } from './model';
import { ProjectIcon, StatusBadge } from './ui';

type Props = {
  project: Row;
  tasks: Row[];
  columns: Row[];
  t: (es: string, en: string) => string;
};

/** Identity and task completion for the currently selected project. */
export function ProjectHeader({ project, tasks, columns, t }: Props) {
  // Scope both sides here as well, so a workspace snapshot cannot leak other
  // projects' tasks into the progress indicator.
  const stats = projectProgress(
    tasks.filter((task) => task.project_id === project.id),
    columns.filter((column) => column.project_id === project.id),
  );
  const repository = text(project, 'repository_url');
  const description = text(project, 'description');
  const branch = text(project, 'selected_branch');
  const name = text(project, 'name');
  const prefix = text(project, 'prefix');
  const completed = t(
    `${stats.done} de ${stats.nonCancelled} tareas completadas`,
    `${stats.done} of ${stats.nonCancelled} tasks completed`,
  );
  const empty = t('Sin tareas para calcular', 'No tasks to measure');
  return (
    <section className="project-context-heading" aria-label={t('Encabezado del proyecto', 'Project header')}>
      <div className="project-context-identity">
        <ProjectIcon icon={text(project, 'icon')} color={text(project, 'color')} size={26} />
        <div className="project-context-copy">
          <div className="project-context-title">
            <h1 title={name}>{name}</h1>
            {prefix && <span className="prefix-pill">{prefix}</span>}
            <StatusBadge value={text(project, 'status')} />
          </div>
          {description && <p className="muted" title={description}>{description}</p>}
          <div className="project-context-meta">
            <span className="project-context-repo" title={repository || undefined}>
              <GitFork size={13} aria-hidden="true" />
              <span>{repository.replace(/^https?:\/\/github\.com\//i, '').replace(/\.git$/, '') || t('Sin repositorio vinculado', 'No repository linked')}</span>
            </span>
            {repository && branch && <span className="project-context-branch" title={branch}><GitBranch size={13} aria-hidden="true" /><span>{branch}</span></span>}
          </div>
        </div>
      </div>
      <div className="project-context-progress">
        <div className="project-context-progress-heading">
          <span>{t('Progreso del proyecto', 'Project progress')}</span>
          {stats.percent !== null && <strong>{stats.percent}%</strong>}
        </div>
        <div className="project-context-progress-track">
          {stats.percent === null ? (
            <div className="progress-track" aria-hidden="true" />
          ) : (
            <div className="progress-track" role="progressbar" aria-label={t('Tareas completadas', 'Tasks completed')} aria-valuemin={0} aria-valuemax={100} aria-valuenow={stats.percent} aria-valuetext={completed}>
              <div style={{ width: `${stats.percent}%` }} />
            </div>
          )}
        </div>
        <small className="muted">{stats.percent === null ? empty : completed}</small>
      </div>
    </section>
  );
}
