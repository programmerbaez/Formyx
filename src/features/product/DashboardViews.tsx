import { useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { useProduct } from './context';
import { completionPercent, dateNow, overdue, statuses, text, type Row } from './model';
import { STATUS_DOT_COLOR } from './ui';

const DAY = 86_400_000;
const ranges = [[7, '7 días', '7 days'], [30, '30 días', '30 days'], [90, 'Trimestre', 'Quarter'], [365, '12 meses', '12 months']] as const;
const open = (t: Row) => !['completed', 'cancelled'].includes(text(t, 'status'));
const addDays = (day: string, n: number) => new Date(Date.parse(`${day}T00:00:00Z`) + n * DAY).toISOString().slice(0, 10);

/** V1: gráfico principal, flujo por estado y equipo. */
export function DashboardV1({ tasks }: { tasks: Row[] }) {
  const c = useProduct();
  const navigate = useNavigate();
  const [days, setDays] = useState<number>(90);
  const now = Date.now();
  const metrics = c.metrics;
  const dailyCounts = new Map<string, number>();
  if (metrics) for (const d of metrics.daily) dailyCounts.set(d.day, d.count);
  const series = (end: number) => {
    const out = Array<number>(12).fill(0);
    if (metrics) {
      const start = end - days * DAY;
      for (const [day, count] of dailyCounts) {
        const at = Date.parse(`${day}T12:00:00Z`);
        const i = Math.floor((at - start) / ((days * DAY) / 12));
        if (at <= end && i >= 0) out[Math.min(i, 11)]! += count;
      }
      return out;
    }
    for (const t of tasks) {
      const at = Date.parse(text(t, 'completed_at'));
      const i = Math.floor((at - (end - days * DAY)) / ((days * DAY) / 12));
      if (at <= end && i >= 0) out[Math.min(i, 11)]! += 1;
    }
    return out;
  };
  const current = series(now);
  const previous = series(now - days * DAY);
  const total = current.reduce((a, b) => a + b, 0);
  const before = previous.reduce((a, b) => a + b, 0);
  const max = Math.max(1, ...current, ...previous);
  const path = (v: number[]) => v.map((n, i) => `${i ? 'L' : 'M'}${(i * 1000) / 11},${190 - (n / max) * 175}`).join(' ');
  const flow = statuses.filter((s) => s !== 'cancelled' && s !== 'completed').map((s) => [s, metrics ? metrics.status_counts[s] ?? 0 : tasks.filter((t) => t.status === s).length] as const);
  const top = Math.max(1, ...flow.map(([, n]) => n));
  const team = metrics
    ? metrics.assignees.map((a) => ({ id: a.member_id, name: text(c.data.members.find((m) => m.id === a.member_id) ?? { id: a.member_id }, 'name') || a.member_id, total: a.total, done: a.done })).sort((a, b) => b.done - a.done).slice(0, 5)
    : c.data.members.map((m) => {
      const mine = tasks.filter((t) => t.assignee_id === m.id && t.status !== 'cancelled');
      return { id: String(m.id), name: text(m, 'name'), total: mine.length, done: mine.filter((t) => t.status === 'completed').length };
    }).filter((m) => m.total).sort((a, b) => b.done - a.done).slice(0, 5);
  const most = Math.max(1, ...team.map((m) => m.total));

  return (
    <div className="dash-grid">
      <div className="dash-ranges dash-wide" role="group" aria-label={c.t('Periodo', 'Period')}>
        {ranges.map(([d, es, en]) => (
          <button type="button" key={d} aria-pressed={days === d} onClick={() => setDays(d)}>{c.t(es, en)}</button>
        ))}
      </div>
      <section className="dash-hero dash-wide">
        <h2>{c.t('Tareas completadas', 'Completed tasks')}</h2>
        <p><strong>{total}</strong> {c.t(`${before} en el periodo anterior`, `${before} in the previous period`)}</p>
        <svg viewBox="0 0 1000 200" preserveAspectRatio="none" role="img" aria-label={c.t(`${total} completadas en el periodo, ${before} en el anterior`, `${total} completed this period, ${before} in the previous one`)}>
          <path d={`${path(current)} L1000,200 L0,200 Z`} fill="currentColor" opacity=".14" />
          <path d={path(previous)} fill="none" stroke="currentColor" opacity=".55" strokeDasharray="2 8" strokeWidth="3" vectorEffect="non-scaling-stroke" />
          <path d={path(current)} fill="none" stroke="currentColor" strokeWidth="3" vectorEffect="non-scaling-stroke" />
        </svg>
        <small>{c.t('Línea continua: periodo actual. Punteada: anterior.', 'Solid line: current period. Dotted: previous.')}</small>
      </section>
      <section className="dash-card dash-info">
        <button type="button" className="ghost-btn" onClick={() => navigate('/boards')}>{c.t('Flujo de trabajo', 'Pipeline')} ›</button>
        <p><strong>{metrics ? metrics.summary.open : tasks.filter(open).length}</strong> {c.t('tareas abiertas', 'open tasks')}, {metrics ? metrics.summary.overdue : tasks.filter(overdue).length} {c.t('vencidas', 'overdue')}</p>
        {flow.map(([s, n]) => (
          <div key={s} className="dash-bar">
            <span>{c.word(s)}</span><b>{n}</b>
            <i><i style={{ width: `${(n / top) * 100}%`, background: STATUS_DOT_COLOR[s] }} /></i>
          </div>
        ))}
      </section>
      <section className="dash-card dash-success">
        <h2>{c.t('Equipo', 'Team')}</h2>
        {team.length ? (
          <div className="dash-team">
            {team.map((m) => (
              <div key={m.id} title={`${m.name}: ${m.done}/${m.total}`}>
                <span className="dash-column" style={{ height: `${(m.total / most) * 100}%` }}><i style={{ height: `${(m.done / m.total) * 100}%` }} /></span>
                <b>{m.done}/{m.total}</b>
                <small>{m.name}</small>
              </div>
            ))}
          </div>
        ) : <p className="muted">{c.t('Asigna tareas a miembros para ver su avance.', 'Assign tasks to members to see their progress.')}</p>}
      </section>
    </div>
  );
}

/** V2: tarjeta compacta de avance. */
export function DashboardV2Summary({ tasks }: { tasks: Row[] }) {
  const c = useProduct();
  const navigate = useNavigate();
  const today = dateNow();
  const monday = addDays(today, -((new Date(`${today}T00:00:00Z`).getUTCDay() + 6) % 7));
  const week = Array.from({ length: 7 }, (_, i) => addDays(monday, i));
  const metrics = c.metrics;
  const due = (d: string) => metrics ? metrics.week_tasks.filter((t) => open(t) && text(t, 'due_date').slice(0, 10) === d) : tasks.filter((t) => open(t) && text(t, 'due_date').slice(0, 10) === d);
  const valid = tasks.filter((t) => t.status !== 'cancelled');
  const percent = metrics ? metrics.summary.percent : completionPercent(valid.filter((t) => t.status === 'completed').length, valid.length);
  const stats = [
    [c.projects.filter((p) => p.status === 'active' && !p.archived_at).length, c.t('proyectos activos', 'active projects'), '/projects'],
    [week.reduce((s, d) => s + due(d).length, 0), c.t('vencen esta semana', 'due this week'), '/inbox'],
    [metrics ? metrics.summary.overdue : tasks.filter(overdue).length, c.t('vencidas', 'overdue'), '/inbox'],
    [c.data.cycles.filter((x) => x.status === 'active' && c.projects.some((p) => p.id === x.project_id)).length, c.t('ciclos activos', 'active cycles'), '/cycles'],
  ] as const;

  return (
    <section className="dash-card dash-summary">
      <h2>{percent === null ? c.t('Aún no hay tareas que medir', 'No tasks to measure yet') : c.t(`${percent}% del trabajo está completado`, `${percent}% of the work is done`)}</h2>
      <div className="dash-meter" aria-hidden="true"><i style={{ width: `${percent ?? 0}%` }} /></div>
      <div className="dash-stats">
        {stats.map(([value, label, to]) => (
          <button type="button" key={label} onClick={() => navigate(to)}><strong>{value}</strong>{label}</button>
        ))}
      </div>
    </section>
  );
}

/** V2: semana de vencimientos y reparto por proyecto. */
export function DashboardV2({ tasks }: { tasks: Row[] }) {
  const c = useProduct();
  const today = dateNow();
  const [day, setDay] = useState(today);
  const monday = addDays(today, -((new Date(`${today}T00:00:00Z`).getUTCDay() + 6) % 7));
  const week = Array.from({ length: 7 }, (_, i) => addDays(monday, i));
  const metrics = c.metrics;
  const due = (d: string) => (metrics ? metrics.week_tasks : tasks).filter((t) => open(t) && text(t, 'due_date').slice(0, 10) === d);
  const valid = tasks.filter((t) => t.status !== 'cancelled');
  const validCount = metrics ? metrics.summary.non_cancelled : valid.length;
  const slices = metrics
    ? metrics.projects.filter((p) => !p.archived).map((p) => ({ id: p.project_id, name: p.name, color: text(c.projects.find((x) => x.id === p.project_id) ?? { id: p.project_id }, 'color') || 'var(--accent)', n: p.non_cancelled })).filter((s) => s.n)
    : c.projects.filter((p) => !p.archived_at).map((p) => ({ id: String(p.id), name: text(p, 'name'), color: text(p, 'color') || 'var(--accent)', n: valid.filter((t) => t.project_id === p.id).length })).filter((s) => s.n);
  let offset = 0;

  return (
    <div className="dash-grid">
      <section className="dash-card">
        <h2>{c.t('Esta semana', 'This week')}</h2>
        <div className="dash-week">
          {week.map((d) => (
            <button type="button" key={d} aria-pressed={d === day} aria-label={`${d}: ${due(d).length}`} onClick={() => setDay(d)}>
              <small>{new Date(`${d}T12:00:00Z`).toLocaleDateString(c.language, { weekday: 'narrow', timeZone: 'UTC' })}</small>
              <b>{Number(d.slice(8))}</b>
              <i data-on={due(d).length > 0} />
            </button>
          ))}
        </div>
        {due(day).map((t) => (
          <button type="button" className="ghost-btn" key={t.id} onClick={() => c.edit({ table: 'tasks', row: t })}>{t.title}</button>
        ))}
        {!due(day).length && <p className="muted">{c.t('Nada vence este día.', 'Nothing is due this day.')}</p>}
      </section>
      <section className="dash-card">
        <h2>{c.t('Tareas por proyecto', 'Tasks by project')}</h2>
        <div className="dash-donut">
          <svg viewBox="0 0 120 120" aria-hidden="true">
            <circle cx="60" cy="60" r="48" fill="none" stroke="var(--panel-subtle)" strokeWidth="16" />
            {slices.map((s) => {
              const size = (s.n / Math.max(1, validCount)) * 100;
              const start = offset;
              offset += size;
              return <circle key={s.id} cx="60" cy="60" r="48" fill="none" stroke={s.color} strokeWidth="16" pathLength="100" strokeDasharray={`${size} 100`} strokeDashoffset={-start} transform="rotate(-90 60 60)" />;
            })}
            <text x="60" y="67" textAnchor="middle" fill="currentColor" fontSize="22" fontWeight="700">{validCount}</text>
          </svg>
          <ul>
            {slices.map((s) => <li key={s.id}><span className="color-dot" style={{ background: s.color }} />{s.name} <b>{s.n}</b></li>)}
          </ul>
        </div>
      </section>
    </div>
  );
}
