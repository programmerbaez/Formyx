import { useRef } from 'react';
import { ListChecks, Plus, Trash2 } from 'lucide-react';
import { checklistProgress, type ChecklistDraft, type ChecklistEntry, type ChecklistType } from './checklistModel';

type Translate = (es: string, en: string) => string;

export function TaskChecklistProgress({ entries, t, compact = false }: {
  entries: readonly ChecklistEntry[];
  t: Translate;
  compact?: boolean;
}) {
  const { done, total, percent } = checklistProgress(entries);
  if (percent === null) return compact ? null : <p className="muted">{t('Sin ítems ni criterios para calcular el avance.', 'No items or criteria to measure progress.')}</p>;
  const label = t(`${done} de ${total} elementos completados`, `${done} of ${total} items completed`);
  return (
    <div className={`task-checklist-progress ${compact ? 'compact' : ''}`} title={label}>
      <div className="task-checklist-progress-heading">
        <span><ListChecks size={14} aria-hidden="true" />{compact ? `${done}/${total}` : label}</span>
        <strong>{percent}%</strong>
      </div>
      <div className="progress-track" role="progressbar" aria-label={t('Avance de la tarea', 'Task progress')} aria-valuemin={0} aria-valuemax={100} aria-valuenow={percent} aria-valuetext={label}>
        <div style={{ width: `${percent}%` }} />
      </div>
    </div>
  );
}

export function TaskChecklistEditor({ entries, onChange, disabled, t }: {
  entries: ChecklistDraft[];
  onChange: (entries: ChecklistDraft[]) => void;
  disabled: boolean;
  t: Translate;
}) {
  const nextKey = useRef(0);
  const update = (key: string, patch: Partial<ChecklistDraft>) =>
    onChange(entries.map((entry) => entry.clientKey === key ? { ...entry, ...patch } : entry));
  const groups: { type: ChecklistType; title: string; add: string; placeholder: string }[] = [
    { type: 'item', title: t('Ítems de trabajo', 'Work items'), add: t('Añadir ítem', 'Add item'), placeholder: t('Ej. Implementar la funcionalidad', 'E.g. Implement the feature') },
    { type: 'criterion', title: t('Criterios de aceptación', 'Acceptance criteria'), add: t('Añadir criterio', 'Add criterion'), placeholder: t('Ej. Las pruebas deben pasar', 'E.g. Tests must pass') },
  ];
  return <section className="task-checklist-editor" aria-label={t('Ítems y criterios de aceptación', 'Items and acceptance criteria')}>
    <div className="section-heading"><h3>{t('Avance de la tarea', 'Task progress')}</h3></div>
    <TaskChecklistProgress entries={entries} t={t} />
    <p className="muted">{t('Cada ítem y criterio tiene el mismo peso. Los cambios se guardan con la tarea y no mueven la tarjeta automáticamente.', 'Each item and criterion has equal weight. Changes are saved with the task and do not move the card automatically.')}</p>
    {groups.map((group) => {
      const items = entries.filter((entry) => entry.item_type === group.type);
      const stats = checklistProgress(items);
      return <fieldset key={group.type} className="task-checklist-group" disabled={disabled}>
        <legend>{group.title} <span className="muted">{stats.done}/{stats.total}</span></legend>
        {items.map((entry, index) => {
          const fallback = `${group.title} ${index + 1}`;
          const label = entry.title || fallback;
          return <div className={`task-checklist-entry ${entry.completed ? 'checked' : ''}`} key={entry.clientKey}>
            <input type="checkbox" checked={entry.completed} aria-label={t(`Completar: ${label}`, `Complete: ${label}`)} onChange={(event) => update(entry.clientKey, { completed: event.target.checked })} />
            <input type="text" required maxLength={240} aria-label={`${group.title} ${index + 1}`} placeholder={group.placeholder} value={entry.title} onChange={(event) => update(entry.clientKey, { title: event.target.value })} />
            <button type="button" className="icon-button danger" aria-label={t(`Eliminar: ${label}`, `Remove: ${label}`)} onClick={() => onChange(entries.filter((candidate) => candidate.clientKey !== entry.clientKey))}><Trash2 size={14} aria-hidden="true" /></button>
          </div>;
        })}
        <button type="button" className="ghost-btn" disabled={entries.length >= 1000} onClick={() => onChange([...entries, { id: null, clientKey: `new-${nextKey.current++}`, title: '', completed: false, item_type: group.type }])}><Plus size={15} aria-hidden="true" />{group.add}</button>
      </fieldset>;
    })}
  </section>;
}
