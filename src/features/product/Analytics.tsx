import { BarChart3, CheckCircle2, Clock } from 'lucide-react';
import { useProduct } from './context';
import { priorities, progress, statuses, text } from './model';
import { PriorityBadge, STATUS_DOT_COLOR, StatusBadge } from './ui';
import { Progress, Title } from './viewShared';

export function Analytics() {
  const c = useProduct();
  const list = c.projects.filter((p) => !p.archived_at);
  const all = c.data.tasks.filter(
    (t) => list.some((p) => p.id === t.project_id) && !t.archived_at && t.status !== 'cancelled',
  );
  const weeks = Array.from({ length: 8 }, (_, i) => {
    const end = new Date();
    end.setDate(end.getDate() - (7 - i) * 7);
    const start = new Date(end);
    start.setDate(start.getDate() - 6);
    const a = start.toISOString().slice(0, 10);
    const b = end.toISOString().slice(0, 10);
    if (c.metrics) {
      const days = c.metrics.daily.filter((d) => d.day >= a && d.day <= b);
      return {
        label: a,
        count: days.reduce((s, d) => s + d.count, 0),
        points: days.reduce((s, d) => s + d.points, 0),
      };
    }
    const completed = all.filter(
      (t) => t.completed_at && text(t, 'completed_at').slice(0, 10) >= a && text(t, 'completed_at').slice(0, 10) <= b,
    );
    return {
      label: a,
      count: completed.length,
      points: completed.reduce((s, t) => s + Number(t.estimate ?? 1), 0),
    };
  });

  const max = Math.max(1, ...weeks.map((w) => w.points));
  const totalPoints = weeks.reduce((s, w) => s + w.points, 0);
  const avgPoints = (totalPoints / 8).toFixed(1);
  const overallProgress = c.metrics
    ? { total: c.metrics.summary.non_cancelled, done: c.metrics.summary.done, percent: c.metrics.summary.percent }
    : progress(all);
  const statusTotal = c.metrics
    ? Object.values(c.metrics.status_counts).reduce((s, n) => s + n, 0)
    : c.data.tasks.filter((t) => list.some((p) => p.id === t.project_id) && !t.archived_at).length;
  const priorityTotal = c.metrics
    ? Object.values(c.metrics.priority_counts).reduce((s, n) => s + n, 0)
    : all.length;

  return (
    <section className="dashboard">
      <Title
        title={c.t('Estadísticas de desarrollo', 'Development analytics')}
        description={c.t('Métricas locales del espacio de trabajo activo.', 'Local metrics for the active workspace.')}
      />

      <div className="metric-grid">
        <div className="metric">
          <div className="metric-copy">
            <small>{c.t('Puntos (8 semanas)', 'Points (8 weeks)')}</small>
            <strong>{totalPoints}</strong>
          </div>
          <div className="metric-icon accent">
            <BarChart3 size={18} />
          </div>
        </div>
        <div className="metric">
          <div className="metric-copy">
            <small>{c.t('Media semanal', 'Weekly average')}</small>
            <strong>{avgPoints} pt</strong>
          </div>
          <div className="metric-icon info">
            <Clock size={18} />
          </div>
        </div>
        <div className="metric">
          <div className="metric-copy">
            <small>{c.t('Tasa de finalización', 'Completion rate')}</small>
            <strong>{overallProgress.percent === null ? '—' : `${overallProgress.percent}%`}</strong>
          </div>
          <div className="metric-icon success">
            <CheckCircle2 size={18} />
          </div>
        </div>
      </div>

      <div className="module">
        <div className="spread">
          <h2>
            <BarChart3 size={17} /> {c.t('Velocidad: últimas 8 semanas', 'Velocity: last 8 weeks')}
          </h2>
          <small className="muted">{c.t('1 punto por defecto si no hay estimación', '1 pt default when unestimated')}</small>
        </div>
        <div className="bar-chart">
          {weeks.map((w) => (
            <div key={w.label} title={`${w.label}: ${w.points} pt (${w.count} ${c.t('tareas', 'tasks')})`}>
              <strong className="tabular">{w.points}</strong>
              <div className="bar-column" style={{ height: `${Math.max(4, (w.points / max) * 140)}px` }} />
              <small className="tabular">{w.label.slice(5)}</small>
              <small className="muted tabular">
                {w.count} {c.t('t.', 't.')}
              </small>
            </div>
          ))}
        </div>
      </div>

      <div className="module section-space">
        <h2>{c.t('Progreso por proyecto', 'Progress by project')}</h2>
        {list.map((p) => (
          <div key={p.id} className="section-space">
            <div className="spread" style={{ marginBottom: 4 }}>
              <strong style={{ display: 'inline-flex', alignItems: 'center' }}>
                <span className="color-dot" style={{ background: text(p, 'color') }} />
                {p.name}
              </strong>
              <StatusBadge value={text(p, 'status')} />
            </div>
            <Progress
              rows={all.filter((t) => t.project_id === p.id)}
              columns={c.data.project_columns.filter((column) => column.project_id === p.id)}
              stats={c.metrics?.projects.find((m) => m.project_id === p.id)}
            />
          </div>
        ))}
        {!list.length && <p className="muted">{c.t('No hay proyectos activos.', 'No active projects.')}</p>}
      </div>

      <div className="two-col section-space">
        <div className="module">
          <h2>{c.t('Distribución de estados', 'Status distribution')}</h2>
          {statuses.map((s) => {
            const count = c.metrics
              ? (c.metrics.status_counts[s] ?? 0)
              : c.data.tasks.filter(
                  (t) => list.some((p) => p.id === t.project_id) && !t.archived_at && t.status === s,
                ).length;
            const totalTasks = Math.max(1, statusTotal);
            return (
              <div key={s} style={{ marginTop: 10 }}>
                <div className="spread" style={{ marginBottom: 4 }}>
                  <StatusBadge value={s} />
                  <strong className="tabular">{count}</strong>
                </div>
                <div className="progress-track">
                  <div
                    style={{
                      width: `${(count / totalTasks) * 100}%`,
                      background: STATUS_DOT_COLOR[s],
                    }}
                  />
                </div>
              </div>
            );
          })}
        </div>

        <div className="module">
          <h2>{c.t('Distribución por prioridad', 'Priority distribution')}</h2>
          {priorities.map((pr) => {
            const count = c.metrics ? (c.metrics.priority_counts[pr] ?? 0) : all.filter((t) => t.priority === pr).length;
            const totalTasks = Math.max(1, priorityTotal);
            return (
              <div key={pr} style={{ marginTop: 10 }}>
                <div className="spread" style={{ marginBottom: 4 }}>
                  <PriorityBadge value={pr} />
                  <strong className="tabular">{count}</strong>
                </div>
                <div className="progress-track">
                  <div style={{ width: `${(count / totalTasks) * 100}%` }} />
                </div>
              </div>
            );
          })}
        </div>
      </div>
    </section>
  );
}

