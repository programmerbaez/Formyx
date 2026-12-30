import { useRef, useState, type FormEvent } from 'react';
import { Calendar, CheckCircle2, Plus, X } from 'lucide-react';
import { useProduct } from './context';
import { useDialogFocus } from './focus';
import { api, cycleCloseCounts, cycleCloseTargets, dateNow, errorText, text, type Row } from './model';
import { PriorityBadge, StatusBadge } from './ui';
import { Empty, EntityActions, Progress, ProjectRequired, TaskTitle, Title } from './viewShared';

export function Stages({ table }: { table: 'cycles' | 'milestones' }) {
  const c = useProduct();
  const [selected, setSelected] = useState('');
  const [closing, setClosing] = useState(false);
  const list = c.data[table]
    .filter((r) => r.project_id === c.project?.id)
    .sort((a, b) =>
      text(a, table === 'cycles' ? 'start_date' : 'target_date').localeCompare(
        text(b, table === 'cycles' ? 'start_date' : 'target_date'),
      ),
    );
  const item = list.find((r) => r.id === selected) ?? list[0];
  const field = table === 'cycles' ? 'cycle_id' : 'milestone_id';

  return (
    <section className="dashboard">
      <Title
        title={table === 'cycles' ? c.t('Ciclos y sprints', 'Cycles and sprints') : c.t('Roadmap y versiones', 'Roadmap and versions')}
        description={c.project ? text(c.project, 'name') : undefined}
        action={
          c.project
            ? {
                label: table === 'cycles' ? c.t('Nuevo ciclo', 'New cycle') : c.t('Nuevo hito', 'New milestone'),
                onClick: () => c.edit({ table }),
              }
            : undefined
        }
      />

      <ProjectRequired>
        <div className="module-grid">
          {list.map((r) => {
            const isSelected = item?.id === r.id;
            return (
              <article
                className={`module ${isSelected ? 'project-card-selectable selected' : ''}`}
                key={r.id}
              >
                <div className="spread">
                  <button type="button" className="text-button" onClick={() => setSelected(r.id)}>
                    <strong style={{ fontSize: 15 }}>{r.name}</strong>
                  </button>
                  <div className="actions">
                    <StatusBadge value={text(r, 'status')} />
                    <EntityActions table={table} row={r} />
                  </div>
                </div>
                {r.description && (
                  <p className="muted" style={{ margin: '6px 0 8px' }}>
                    {r.description}
                  </p>
                )}
                <div className="tags" style={{ margin: '8px 0 12px' }}>
                  {table === 'cycles' ? (
                    <span className="pill tabular">
                      <Calendar size={11} />
                      {r.start_date} — {r.end_date}
                    </span>
                  ) : (
                    <>
                      {r.version && <span className="pill">v{r.version}</span>}
                      {r.target_date && (
                        <span className="pill tabular">
                          <Calendar size={11} />
                          {r.target_date}
                        </span>
                      )}
                    </>
                  )}
                </div>
                <Progress
                  rows={c.tasks.filter((t) => t[field] === r.id)}
                  columns={c.data.project_columns.filter((column) => column.project_id === r.project_id)}
                  stats={c.metrics?.[table].find((metric) => metric.id === r.id)}
                />
                <div className="section-space">
                  <button
                    type="button"
                    className={isSelected ? 'primary' : ''}
                    onClick={() => setSelected(r.id)}
                  >
                    {isSelected ? c.t('Planificación abierta', 'Planning open') : c.t('Ver planificación', 'View planning')}
                  </button>
                </div>
              </article>
            );
          })}
        </div>

        {!list.length && (
          <Empty
            message={c.t('Todavía no hay elementos planificados.', 'No planned items yet.')}
            action={{
              label: table === 'cycles' ? c.t('Crear primer ciclo', 'Create first cycle') : c.t('Crear primer hito', 'Create first milestone'),
              onClick: () => c.edit({ table }),
            }}
          />
        )}

        {item && (
          <div className="module section-space">
            <div className="spread" style={{ marginBottom: 8 }}>
              <div style={{ display: 'flex', alignItems: 'center', gap: 10, flexWrap: 'wrap' }}>
                <h2 style={{ margin: 0 }}>{item.name}</h2>
                <StatusBadge value={text(item, 'status')} />
              </div>
              <div className="actions">
                {table === 'cycles' && text(item, 'status') !== 'completed' && (
                  <button type="button" onClick={() => setClosing(true)} disabled={c.busy}>
                    <CheckCircle2 size={15} />
                    {c.t('Cerrar ciclo', 'Close cycle')}
                  </button>
                )}
                <button type="button" className="ghost-btn" onClick={() => setSelected('')}>
                  {c.t('Contraer', 'Collapse')}
                </button>
              </div>
            </div>

            <div className="toolbar">
              <button
                type="button"
                className="primary"
                onClick={() => c.edit({ table: 'tasks', defaults: { [field]: item.id } })}
              >
                <Plus size={15} />
                {c.t('Nueva tarea', 'New task')}
              </button>
              <select
                aria-label={c.t('Añadir tarea existente', 'Add existing task')}
                value=""
                onChange={(e) => {
                  if (e.target.value) {
                    void c.run(() =>
                      api('save_entity', {
                        table: 'tasks',
                        id: e.target.value,
                        scope: null,
                        values: { [field]: item.id },
                      }),
                    );
                  }
                }}
              >
                <option value="">{c.t('Asignar tarea existente…', 'Assign existing task…')}</option>
                {c.tasks
                  .filter((t) => t[field] !== item.id && !t.archived_at)
                  .map((t) => (
                    <option key={t.id} value={t.id}>
                      {c.project?.prefix}-{String(t.number).padStart(3, '0')} · {t.title}
                    </option>
                  ))}
              </select>
            </div>

            {c.tasks
              .filter((t) => t[field] === item.id)
              .map((t) => (
                <div className="record-row" key={t.id}>
                  <button
                    type="button"
                    className="task-title"
                    onClick={() => c.edit({ table: 'tasks', row: t })}
                  >
                    <TaskTitle row={t} />
                  </button>
                  <PriorityBadge value={text(t, 'priority') || 'none'} />
                  <StatusBadge value={text(t, 'status')} />
                  <button
                    type="button"
                    className="ghost-btn"
                    onClick={() =>
                      void c.run(() =>
                        api('save_entity', {
                          table: 'tasks',
                          id: t.id,
                          scope: null,
                          values: { [field]: null },
                        }),
                      )
                    }
                  >
                    {c.t('Quitar', 'Remove')}
                  </button>
                </div>
              ))}

            {!c.tasks.some((t) => t[field] === item.id) && (
              <p className="muted">
                {c.t('Sin tareas asignadas aún. Crea una nueva o asigna una existente.', 'No assigned tasks yet. Create one or assign an existing task.')}
              </p>
            )}

            {table === 'cycles' && <BurnDown cycle={item} />}
          </div>
        )}
      </ProjectRequired>
      {closing && table === 'cycles' && item && (
        <CloseCycleDialog cycle={item} close={() => setClosing(false)} />
      )}
    </section>
  );
}

export function CloseCycleDialog({ cycle, close }: { cycle: Row; close: () => void }) {
  const c = useProduct();
  const projectCycles = c.data.cycles.filter((row) => row.project_id === cycle.project_id);
  const targets = cycleCloseTargets(projectCycles, cycle.id);
  const [target, setTarget] = useState(
    () => targets.find((row) => text(row, 'start_date') > text(cycle, 'start_date'))?.id ?? '',
  );
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState('');
  const dialogRef = useRef<HTMLDivElement>(null);
  const counts = cycleCloseCounts(c.tasks, cycle.id);
  const titleId = 'close-cycle-title';
  const descriptionId = 'close-cycle-description';

  useDialogFocus(
    true,
    dialogRef,
    () => {
      if (!saving) close();
    },
    'select:not(:disabled)',
  );

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (saving) return;
    setSaving(true);
    setError('');
    try {
      await api<number>('close_cycle', { id: cycle.id, targetCycleId: target || null });
      await c.refresh();
      close();
    } catch (err) {
      setError(errorText(err));
      await c.refresh().catch(() => undefined);
    } finally {
      setSaving(false);
    }
  }

  const movingLabel = c.t(
    `${counts.moving} ${counts.moving === 1 ? 'tarea se trasladará' : 'tareas se trasladarán'}`,
    `${counts.moving} ${counts.moving === 1 ? 'task will move' : 'tasks will move'}`,
  );
  const keptLabel = c.t(
    `${counts.kept} ${counts.kept === 1 ? 'se conservará' : 'se conservarán'}`,
    `${counts.kept} ${counts.kept === 1 ? 'will stay' : 'will stay'}`,
  );

  return (
    <div
      className="modal-backdrop"
      onClick={(event) => {
        if (event.target === event.currentTarget && !saving) close();
      }}
    >
      <div
        ref={dialogRef}
        className="modal small-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        aria-describedby={descriptionId}
      >
        <div className="section-heading">
          <h2 id={titleId}>{c.t('Cerrar ciclo', 'Close cycle')}</h2>
          <button
            type="button"
            className="icon-button"
            disabled={saving}
            onClick={close}
            aria-label={c.t('Cerrar', 'Close')}
          >
            <X size={18} />
          </button>
        </div>
        <form onSubmit={submit}>
          <p id={descriptionId} className="muted">
            {c.t(
              'El ciclo se marcará como completado. Las tareas completadas o canceladas permanecerán en él; las demás se trasladarán al destino elegido.',
              'The cycle will be marked as completed. Completed or cancelled tasks will stay in it; all others will move to the chosen destination.',
            )}
          </p>
          <p style={{ fontWeight: 600, margin: '8px 0 4px' }}>{cycle.name}</p>
          <p className="muted" style={{ marginTop: 4 }}>
            {movingLabel} · {keptLabel}
          </p>
          <label>
            <span>{c.t('Destino de las tareas incompletas', 'Destination for incomplete tasks')}</span>
            <select
              data-autofocus
              value={target}
              disabled={saving}
              onChange={(event) => setTarget(event.target.value)}
            >
              <option value="">{c.t('Backlog (sin ciclo)', 'Backlog (no cycle)')}</option>
              {targets.map((row) => (
                <option key={row.id} value={row.id}>
                  {row.name} · {c.word(text(row, 'status'))}
                </option>
              ))}
            </select>
          </label>
          {error && (
            <p role="alert" className="error-banner" aria-live="assertive" aria-atomic="true">
              {error}
            </p>
          )}
          <div className="actions">
            <button type="button" onClick={close} disabled={saving}>
              {c.t('Cancelar', 'Cancel')}
            </button>
            <button type="submit" className="primary" disabled={saving || c.busy}>
              {saving ? c.t('Cerrando…', 'Closing…') : c.t('Cerrar ciclo', 'Close cycle')}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}

function BurnDown({ cycle }: { cycle: Row }) {
  const c = useProduct();
  const tasks = c.tasks.filter(
    (t) => t.cycle_id === cycle.id && t.status !== 'cancelled' && !t.archived_at,
  );
  const start = Date.parse(`${cycle.start_date}T00:00:00Z`);
  const end = Date.parse(`${cycle.end_date}T00:00:00Z`);
  const days = Math.max(1, Math.min(366, Math.round((end - start) / 86400000) + 1));
  const total = tasks.reduce((s, t) => s + Number(t.estimate ?? 1), 0);
  const series = Array.from({ length: days }, (_, i) => {
    const day = new Date(start + i * 86400000).toISOString().slice(0, 10);
    const done = tasks
      .filter((t) => t.completed_at && text(t, 'completed_at').slice(0, 10) <= day)
      .reduce((s, t) => s + Number(t.estimate ?? 1), 0);
    return { day, remaining: total - done };
  });

  const max = Math.max(total, 1);
  const x = (i: number) => 42 + (i * 556) / Math.max(1, days - 1);
  const y = (n: number) => 145 - (n * 118) / max;
  const actual = series.filter((s) => s.day <= dateNow());

  return (
    <div className="section-space">
      <div className="spread">
        <h3 style={{ margin: 0 }}>Burndown</h3>
        <div className="status-legend" style={{ fontSize: 11.5 }}>
          <span className="status-legend-item">
            <span className="pill-dot" style={{ background: 'var(--muted)' }} />
            {c.t('Ideal', 'Ideal')}
          </span>
          <span className="status-legend-item">
            <span className="pill-dot" style={{ background: 'var(--accent)' }} />
            {c.t('Restante real', 'Actual remaining')}
          </span>
        </div>
      </div>
      <p className="muted" style={{ fontSize: 12, marginTop: 4 }}>
        {c.t(
          'Estimación retrospectiva basada en el alcance actual y fechas de cierre; no conserva cambios históricos de alcance.',
          'Retrospective estimate based on current scope and completion dates; historical scope changes are not retained.',
        )}
      </p>
      <svg className="chart" viewBox="0 0 630 185" role="img" aria-label="Burndown">
        {[0, 0.25, 0.5, 0.75, 1].map((ratio) => {
          const val = Math.round(max * ratio);
          const py = y(val);
          return (
            <g key={ratio}>
              <line x1={42} y1={py} x2={598} y2={py} stroke="currentColor" opacity={0.1} />
              <text x={34} y={py + 4} fontSize="10.5" fill="currentColor" opacity={0.65} textAnchor="end">
                {val}
              </text>
            </g>
          );
        })}
        <path d="M42 18V145H598" fill="none" stroke="currentColor" opacity={0.35} />
        <line
          x1={42}
          y1={y(total)}
          x2={598}
          y2={145}
          stroke="currentColor"
          opacity={0.45}
          strokeDasharray="5 5"
        />
        {actual.length > 0 && (
          <polyline
            points={actual.map((s, i) => `${x(i)},${y(s.remaining)}`).join(' ')}
            fill="none"
            stroke="var(--accent)"
            strokeWidth="2.8"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        )}
        {actual.map((s, i) => (
          <circle key={s.day} cx={x(i)} cy={y(s.remaining)} r="3.5" fill="var(--accent)">
            <title>{`${s.day}: ${s.remaining} pt`}</title>
          </circle>
        ))}
        <text x={42} y={168} fontSize="11" fill="currentColor" opacity={0.7}>
          {series[0]?.day}
        </text>
        <text x={598} y={168} fontSize="11" fill="currentColor" opacity={0.7} textAnchor="end">
          {series[series.length - 1]?.day}
        </text>
      </svg>
    </div>
  );
}

