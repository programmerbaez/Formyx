import { ArrowRight, Plus, Zap } from 'lucide-react';
import { useProduct } from './context';
import { api, text } from './model';
import { PriorityBadge, StatusBadge } from './ui';
import { Empty, EntityActions, ProjectRequired, Title } from './viewShared';

export function Automation() {
  const c = useProduct();
  const rules = c.data.rules.filter((r) => r.project_id === c.project?.id);
  const labels = c.data.labels.filter((r) => r.project_id === c.project?.id);

  return (
    <section className="dashboard">
      <Title
        title={c.t('Automatizaciones y etiquetas', 'Automations and labels')}
        description={c.t('Reglas locales deterministas al cambiar el estado de una tarea.', 'Deterministic local rules triggered by task status changes.')}
      />
      <ProjectRequired>
        <div className="module">
          <div className="spread" style={{ marginBottom: 10 }}>
            <h2 style={{ margin: 0 }}>
              <Zap size={16} />
              {c.t('Reglas', 'Rules')}
            </h2>
            <button type="button" className="primary" onClick={() => c.edit({ table: 'rules' })}>
              <Plus size={14} />
              {c.t('Nueva regla', 'New rule')}
            </button>
          </div>

          {rules.map((r) => (
            <div className="record-row" key={r.id}>
              <div>
                <strong>{r.name}</strong>
                <div className="tags" style={{ marginTop: 6 }}>
                  <StatusBadge value={text(r, 'trigger_status')} />
                  <ArrowRight size={13} className="muted" aria-hidden="true" />
                  <PriorityBadge value={text(r, 'action_priority')} />
                </div>
              </div>
              <label className="inline-check">
                <input
                  type="checkbox"
                  checked={r.enabled === 1}
                  onChange={(e) =>
                    void c.run(() =>
                      api('save_entity', {
                        table: 'rules',
                        id: r.id,
                        scope: null,
                        values: { enabled: e.target.checked ? 1 : 0 },
                      }),
                    )
                  }
                />
                {c.t('Activa', 'Enabled')}
              </label>
              <EntityActions table="rules" row={r} />
            </div>
          ))}

          {!rules.length && (
            <Empty
              message={c.t(
                'Crea una regla que asigne prioridad cuando una tarea entre en un estado.',
                'Create a rule that sets priority when a task enters a status.',
              )}
              action={{ label: c.t('Crear regla', 'Create rule'), onClick: () => c.edit({ table: 'rules' }) }}
            />
          )}

          <p className="muted" style={{ fontSize: 12.5, marginTop: 12 }}>
            {c.t(
              'Si coinciden varias reglas, se aplica una sola de forma determinista. No se ejecutan scripts ni comandos.',
              'If several rules match, only one is applied deterministically. No scripts or commands execute.',
            )}
          </p>
        </div>

        <div className="module section-space">
          <div className="spread" style={{ marginBottom: 10 }}>
            <h2 style={{ margin: 0 }}>{c.t('Etiquetas', 'Labels')}</h2>
            <button type="button" onClick={() => c.edit({ table: 'labels' })}>
              <Plus size={14} />
              {c.t('Nueva etiqueta', 'New label')}
            </button>
          </div>
          {labels.map((l) => (
            <div className="record-row" key={l.id}>
              <span className="pill">
                <span className="color-dot" style={{ background: text(l, 'color') }} />
                <strong>{l.name}</strong>
              </span>
              <EntityActions table="labels" row={l} />
            </div>
          ))}
          {!labels.length && (
            <p className="muted">{c.t('Sin etiquetas en este proyecto.', 'No labels in this project.')}</p>
          )}
        </div>
      </ProjectRequired>
    </section>
  );
}

