import { useEffect, useRef, useState, type FormEvent } from 'react';
import { ExternalLink, Link2, Unlink, X } from 'lucide-react';
import { MarkdownEditor } from './MarkdownEditor';
import { TaskChecklistEditor } from './TaskChecklist';
import { checklistForTask, checklistChange, type ChecklistDraft } from './checklistModel';
import { useProduct, type Editor as Spec } from './context';
import {
  PROJECT_TEMPLATES,
  api,
  columnCategories,
  dateNow,
  kinds,
  priorities,
  projectStatuses,
  stageStatuses,
  statuses,
  suggestCommitLinks,
  text,
  type ProjectTemplateId,
  type Row,
  type Scalar,
  type Table,
} from './model';
import { ColorSwatches, IconPicker, suggestPrefix } from './ui';

type Field = {
  key: string;
  es: string;
  en: string;
  type?: 'text' | 'textarea' | 'select' | 'date' | 'number' | 'color' | 'icon';
  options?: readonly string[];
  rows?: Row[];
  optional?: boolean;
  value?: Scalar;
  required?: boolean;
  hintEs?: string;
  hintEn?: string;
};

export function EntityEditor({ spec, close }: { spec: Spec; close: () => void }) {
  if (spec.table === 'projects' && !spec.row) {
    return <NewProjectModal spec={spec} close={close} />;
  }
  return <StandardEntityModal spec={spec} close={close} />;
}

function NewProjectModal({ spec, close }: { spec: Spec; close: () => void }) {
  const c = useProduct();
  const [name, setName] = useState(String(spec.defaults?.name ?? ''));
  const [prefix, setPrefix] = useState(String(spec.defaults?.prefix ?? 'DEV'));
  const [prefixEdited, setPrefixEdited] = useState(!!spec.defaults?.prefix);
  const [description, setDescription] = useState(String(spec.defaults?.description ?? ''));
  const [icon, setIcon] = useState(String(spec.defaults?.icon ?? 'folder'));
  const [color, setColor] = useState(String(spec.defaults?.color ?? '#635bff'));
  const [repoUrl, setRepoUrl] = useState(String(spec.defaults?.repository_url ?? ''));
  const [template, setTemplate] = useState<ProjectTemplateId>('software');
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState('');
  const modalRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    modalRef.current?.querySelector<HTMLElement>('input')?.focus();
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && !saving) close();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [close, saving]);

  async function submit(e: FormEvent) {
    e.preventDefault();
    if (!c.workspace) return;
    setSaving(true);
    setError('');
    try {
      const id = await api<string>('create_project_with_template', {
        workspace: c.workspace.id,
        name: name.trim(),
        prefix: prefix.trim(),
        description: description.trim() || null,
        icon,
        color,
        repositoryUrl: repoUrl.trim() || null,
        template,
      });
      await api('save_setting', { key: 'project', value: id });
      await c.refresh();
      close();
    } catch (err) {
      setError(typeof err === 'object' && err !== null && 'message' in err ? String(err.message) : String(err));
    } finally {
      setSaving(false);
    }
  }

  return (
    <div
      className="modal-backdrop"
      onClick={(e) => {
        if (e.target === e.currentTarget && !saving && !name.trim()) close();
      }}
    >
      <div
        ref={modalRef}
        className="modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="new-project-title"
      >
        <div className="section-heading">
          <h2 id="new-project-title">{c.t('Nuevo proyecto', 'New project')}</h2>
          <button
            className="icon-button"
            type="button"
            onClick={close}
            disabled={saving}
            aria-label={c.t('Cerrar', 'Close')}
          >
            <X size={18} />
          </button>
        </div>

        <form onSubmit={submit}>
          <div className="form-grid">
            <label>
              <span>
                {c.t('Nombre del proyecto', 'Project name')}
                <span className="required-mark">*</span>
              </span>
              <input
                required
                maxLength={120}
                placeholder="AegisLab"
                value={name}
                onChange={(e) => {
                  const next = e.target.value;
                  setName(next);
                  if (!prefixEdited) {
                    setPrefix(next.trim() ? suggestPrefix(next) : 'DEV');
                  }
                }}
              />
            </label>

            <label>
              <span>
                {c.t('Prefijo', 'Prefix')}
                <span className="required-mark">*</span>
              </span>
              <input
                required
                maxLength={12}
                value={prefix}
                onChange={(e) => {
                  setPrefixEdited(true);
                  setPrefix(e.target.value.toUpperCase());
                }}
              />
              <span className="field-hint">{c.t('Identificador de tarjetas (ej. AEG-001)', 'Card prefix (e.g. AEG-001)')}</span>
            </label>

            <label className="wide">
              <span>{c.t('Descripción (opcional)', 'Description (optional)')}</span>
              <textarea
                rows={2}
                placeholder={c.t('Objetivo o alcance del proyecto…', 'Project goal or scope…')}
                value={description}
                onChange={(e) => setDescription(e.target.value)}
              />
            </label>

            <div className="wide">
              <span style={{ display: 'block', fontSize: 12.5, fontWeight: 550, color: 'var(--muted-strong)', marginBottom: 6 }}>
                {c.t('Icono (opcional)', 'Icon (optional)')}
              </span>
              <IconPicker value={icon} color={color} onChange={setIcon} />
            </div>

            <div className="wide">
              <span style={{ display: 'block', fontSize: 12.5, fontWeight: 550, color: 'var(--muted-strong)', marginBottom: 6 }}>
                {c.t('Color (opcional)', 'Color (optional)')}
              </span>
              <ColorSwatches value={color} onChange={setColor} label={c.t('Color del proyecto', 'Project color')} />
            </div>

            <label className="wide">
              <span>{c.t('URL del repositorio de GitHub (opcional)', 'GitHub repository URL (optional)')}</span>
              <input
                placeholder="https://github.com/programmerbaez/AegisLab"
                value={repoUrl}
                onChange={(e) => setRepoUrl(e.target.value)}
              />
            </label>

            <div className="wide">
              <span style={{ display: 'block', fontSize: 12.5, fontWeight: 550, color: 'var(--muted-strong)', marginBottom: 6 }}>
                {c.t('Plantilla de tablero (opcional)', 'Board template (optional)')}
              </span>
              <div className="template-grid">
                {PROJECT_TEMPLATES.map((tpl) => {
                  const active = template === tpl.id;
                  return (
                    <button
                      key={tpl.id}
                      type="button"
                      className={`template-card ${active ? 'active' : ''}`}
                      onClick={() => setTemplate(tpl.id)}
                      aria-pressed={active}
                    >
                      <strong>{c.t(tpl.es, tpl.en)}</strong>
                      <small className="muted">{c.t(tpl.descEs, tpl.descEn)}</small>
                    </button>
                  );
                })}
              </div>
            </div>
          </div>

          {error && (
            <div role="alert" className="error-banner">
              {error}
            </div>
          )}

          <div className="actions">
            <button type="button" onClick={close} disabled={saving}>
              {c.t('Cancelar', 'Cancel')}
            </button>
            <button className="primary" type="submit" disabled={saving}>
              {saving ? c.t('Creando…', 'Creating…') : c.t('Crear proyecto', 'Create project')}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}

function StandardEntityModal({ spec, close }: { spec: Spec; close: () => void }) {
  const c = useProduct();
  const { table, row, defaults } = spec;
  const p = c.project;
  const projectId = row?.project_id ?? defaults?.project_id ?? p?.id;
  const projectRows = (key: 'project_columns' | 'cycles' | 'milestones' | 'documents' | 'labels') =>
    c.data[key].filter((r) => r.project_id === projectId);

  const field = (key: string, es: string, en: string, extra: Partial<Field> = {}): Field => ({
    key,
    es,
    en,
    ...extra,
  });

  const name = field('name', 'Nombre', 'Name', { required: true });
  const description = field('description', 'Descripción', 'Description', {
    type: 'textarea',
    value: '',
  });
  const color = field('color', 'Color', 'Color', { type: 'color', value: '#635bff' });
  const priority = field('priority', 'Prioridad', 'Priority', {
    type: 'select',
    options: priorities,
    value: 'none',
  });
  const status = (options: readonly string[], value: string) =>
    field('status', 'Estado', 'Status', { type: 'select', options, value });
  const optionalDate = (key: string, es: string, en: string) =>
    field(key, es, en, { type: 'date', optional: true });

  const projectCols = projectRows('project_columns').filter((col) => !col.archived_at);

  const schema: Record<Table, Field[]> = {
    workspaces: [name, description, color],
    projects: [
      name,
      field('prefix', 'Prefijo', 'Prefix', {
        required: true,
        hintEs: '2–12 caracteres alfanuméricos (ej. DEV)',
        hintEn: '2–12 alphanumeric characters (e.g. DEV)',
      }),
      description,
      field('icon', 'Icono', 'Icon', { type: 'icon', value: 'folder' }),
      color,
      status(projectStatuses, 'active'),
      priority,
      field('version', 'Versión actual', 'Current version', { optional: true }),
      optionalDate('start_date', 'Inicio', 'Start'),
      optionalDate('target_date', 'Fecha objetivo', 'Target date'),
      field('repository_url', 'Repositorio GitHub', 'GitHub repository', {
        optional: true,
        hintEs: 'owner/repository o URL HTTPS/SSH',
        hintEn: 'owner/repository or HTTPS/SSH URL',
      }),
    ],
    project_columns: [
      name,
      description,
      color,
      field('category', 'Categoría semántica', 'Semantic category', {
        type: 'select',
        options: columnCategories,
        value: 'custom',
        hintEs: 'Solo afecta progreso, fechas de cierre y automatizaciones.',
        hintEn: 'Only drives progress, completion dates and automations.',
      }),
    ],
    tasks: [
      field('title', 'Título', 'Title', { required: true }),
      description,
      ...(projectCols.length
        ? [
            field('column_id', 'Columna', 'Column', {
              type: 'select',
              rows: projectCols,
              value: String(defaults?.column_id ?? projectCols[0].id),
            }),
          ]
        : [status(statuses, 'backlog')]),
      priority,
      field('kind', 'Tipo', 'Type', { type: 'select', options: kinds, value: 'feature' }),
      field('estimate', 'Estimación (puntos)', 'Estimate (points)', {
        type: 'number',
        optional: true,
      }),
      optionalDate('due_date', 'Fecha límite', 'Due date'),
      field('cycle_id', 'Ciclo', 'Cycle', {
        type: 'select',
        rows: projectRows('cycles'),
        optional: true,
      }),
      field('milestone_id', 'Hito', 'Milestone', {
        type: 'select',
        rows: projectRows('milestones'),
        optional: true,
      }),
      field('assignee_id', 'Responsable', 'Assignee', {
        type: 'select',
        rows: c.data.members.filter((r) => r.workspace_id === c.workspace?.id),
        optional: true,
      }),
    ],
    cycles: [
      name,
      description,
      field('start_date', 'Inicio', 'Start', {
        type: 'date',
        required: true,
        value: dateNow(),
      }),
      field('end_date', 'Fin', 'End', { type: 'date', required: true, value: dateNow() }),
      status(stageStatuses, 'planned'),
    ],
    milestones: [
      name,
      description,
      field('version', 'Versión prevista', 'Target version', { optional: true }),
      optionalDate('target_date', 'Fecha objetivo', 'Target date'),
      status(stageStatuses, 'planned'),
    ],
    documents: [
      field('title', 'Título', 'Title', { required: true }),
      field('parent_id', 'Página superior', 'Parent page', {
        type: 'select',
        rows: projectRows('documents').filter((r) => r.id !== row?.id),
        optional: true,
      }),
      field('body', 'Contenido Markdown', 'Markdown content', {
        type: 'textarea',
        value: '',
      }),
    ],
    members: [
      name,
      field('role', 'Rol', 'Role', {
        type: 'select',
        options: ['developer', 'designer', 'manager', 'admin', 'maintainer', 'tester', 'viewer'],
        value: 'developer',
      }),
    ],
    labels: [name, color],
    rules: [
      name,
      field('trigger_status', 'Al entrar al estado', 'When entering status', {
        type: 'select',
        options: statuses,
        value: 'review',
      }),
      field('action_priority', 'Asignar prioridad', 'Set priority', {
        type: 'select',
        options: priorities,
        value: 'high',
      }),
      field('enabled', 'Activada', 'Enabled', {
        type: 'select',
        options: ['1', '0'],
        value: 1,
      }),
    ],
  };

  const fields = schema[table];
  const [values, setValues] = useState<Record<string, Scalar>>(() => {
    const initial: Record<string, Scalar> = {};
    for (const f of fields) {
      initial[f.key] = defaults?.[f.key] ?? row?.[f.key] ?? f.value ?? (f.optional ? null : '');
    }
    return initial;
  });
  const [checklistBefore] = useState(() => table === 'tasks' ? checklistForTask(row, c.data.task_checklist_items) : []);
  const [checklistDraft, setChecklistDraft] = useState<ChecklistDraft[]>(() =>
    checklistBefore.map((entry) => ({ ...entry, clientKey: entry.id! })),
  );
  const [chosen, setChosen] = useState<string[]>(() =>
    c.data.task_labels.filter((l) => l.task_id === row?.id).map((l) => text(l, 'label_id')),
  );
  const [dirty, setDirty] = useState(false);
  const [error, setError] = useState('');
  const [saving, setSaving] = useState(false);
  const first = useRef<HTMLDivElement>(null);
  const [commitSearch, setCommitSearch] = useState('');
  const [commitUrl, setCommitUrl] = useState('');

  const projectCommits = c.data.github_commits.filter((commit) => commit.project_id === projectId);
  const linkedCommitIds = new Set(
    c.data.task_commit_links.filter((link) => link.task_id === row?.id).map((link) => link.commit_id),
  );
  const linkedCommits = projectCommits.filter((commit) => linkedCommitIds.has(commit.id));
  const matchingCommits = projectCommits.filter(
    (commit) =>
      !linkedCommitIds.has(commit.id) &&
      `${text(commit, 'sha')} ${text(commit, 'message')}`.toLowerCase().includes(commitSearch.toLowerCase()),
  );
  const suggestions = row
    ? suggestCommitLinks(
        projectCommits,
        c.tasks,
        text(c.project ?? { id: '' }, 'prefix'),
        c.data.task_commit_links,
        c.data.github_suggestion_dismissals,
      ).filter((suggestion) => suggestion.taskId === row.id)
    : [];

  useEffect(() => {
    const node = first.current?.querySelector<HTMLElement>('input,textarea,select');
    node?.focus();
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && !saving) close();
      if (e.key === 'Tab') {
        const items = Array.from(
          first.current?.querySelectorAll<HTMLElement>(
            'button:not(:disabled), input:not(:disabled), textarea:not(:disabled), select:not(:disabled)',
          ) ?? [],
        );
        if (!items.length) return;
        const a = items[0];
        const b = items[items.length - 1];
        if (e.shiftKey && document.activeElement === a) {
          e.preventDefault();
          b.focus();
        } else if (!e.shiftKey && document.activeElement === b) {
          e.preventDefault();
          a.focus();
        }
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [close, saving]);

  async function submit(e: FormEvent) {
    e.preventDefault();
    setError('');
    setSaving(true);
    try {
      const scope =
        table === 'workspaces'
          ? null
          : table === 'projects' || table === 'members'
            ? c.workspace?.id
            : projectId;
      const payload: Record<string, Scalar> = {};
      for (const f of fields) {
        const v = values[f.key];
        payload[f.key] =
          f.optional && (v === '' || v == null)
            ? null
            : f.type === 'number' || f.key === 'enabled'
              ? Number(v)
              : v ?? '';
      }
      await api<string>('save_entity', {
        table,
        id: row?.id ?? null,
        scope: scope ?? null,
        values: payload,
        labels: table === 'tasks' ? chosen : null,
        checklist: table === 'tasks' ? checklistChange(checklistBefore, checklistDraft) : null,
      });
      await c.refresh();
      close();
    } catch (err) {
      setError(typeof err === 'object' && err !== null && 'message' in err ? String(err.message) : String(err));
      await c.refresh().catch(() => undefined);
    } finally {
      setSaving(false);
    }
  }

  const updateField = (key: string, value: Scalar) => {
    setDirty(true);
    setValues((prev) => ({ ...prev, [key]: value }));
  };

  const taskLabels = projectRows('labels');

  return (
    <div
      className="modal-backdrop"
      onClick={(e) => {
        if (e.target === e.currentTarget && !saving && !dirty) close();
      }}
    >
      <div
        ref={first}
        className={`modal ${table === 'documents' ? 'wide-modal' : ''}`}
        role="dialog"
        aria-modal="true"
        aria-labelledby="editor-title"
      >
        <div className="section-heading">
          <h2 id="editor-title">
            {row ? c.t('Editar', 'Edit') : c.t('Crear', 'Create')} · {c.word(table)}
          </h2>
          <button
            className="icon-button"
            type="button"
            onClick={close}
            disabled={saving}
            aria-label={c.t('Cerrar', 'Close')}
          >
            <X size={18} />
          </button>
        </div>

        <form onSubmit={submit}>
          <div className="form-grid">
            {fields.map((f) => {
              const isWide =
                f.type === 'textarea' ||
                f.type === 'color' ||
                f.type === 'icon' ||
                f.key === 'title';
              return (
                <label key={f.key} className={isWide ? 'wide' : ''}>
                  <span>
                    {c.t(f.es, f.en)}
                    {f.required && <span className="required-mark">*</span>}
                  </span>

                  {f.key === 'body' ? (
                    <MarkdownEditor
                      value={String(values[f.key] ?? '')}
                      onChange={(val) => updateField(f.key, val)}
                    />
                  ) : f.type === 'icon' ? (
                    <IconPicker
                      value={String(values[f.key] ?? 'folder')}
                      color={String(values.color ?? '#635bff')}
                      onChange={(val) => updateField(f.key, val)}
                    />
                  ) : f.type === 'color' ? (
                    <ColorSwatches
                      value={String(values[f.key] ?? '#635bff')}
                      onChange={(val) => updateField(f.key, val)}
                      label={c.t(f.es, f.en)}
                    />
                  ) : f.type === 'textarea' ? (
                    <textarea
                      rows={3}
                      value={values[f.key] ?? ''}
                      onChange={(e) => updateField(f.key, e.target.value)}
                    />
                  ) : f.type === 'select' ? (
                    <select
                      required={f.required}
                      value={values[f.key] ?? ''}
                      onChange={(e) => updateField(f.key, e.target.value)}
                    >
                      {f.optional && <option value="">{c.t('Ninguno', 'None')}</option>}
                      {f.options?.map((o) => (
                        <option key={o} value={o}>
                          {f.key === 'enabled' ? (o === '1' ? c.t('Sí', 'Yes') : c.t('No', 'No')) : c.word(o)}
                        </option>
                      ))}
                      {f.rows?.map((r) => (
                        <option key={r.id} value={r.id}>
                          {r.name ?? r.title}
                        </option>
                      ))}
                    </select>
                  ) : (
                    <input
                      type={f.type ?? 'text'}
                      min={f.type === 'number' ? 0 : undefined}
                      max={f.type === 'number' ? 100000 : undefined}
                      required={f.required}
                      value={values[f.key] ?? ''}
                      onChange={(e) => updateField(f.key, e.target.value)}
                    />
                  )}

                  {(f.hintEs || f.hintEn) && (
                    <span className="field-hint">{c.t(f.hintEs ?? '', f.hintEn ?? '')}</span>
                  )}
                </label>
              );
            })}
          </div>

          {table === 'tasks' && (
            <TaskChecklistEditor entries={checklistDraft} disabled={saving || c.busy} t={c.t}
              onChange={(entries) => { setDirty(true); setChecklistDraft(entries); }} />
          )}

          {table === 'tasks' && (
            <fieldset className="label-picker">
              <legend>{c.t('Etiquetas', 'Labels')}</legend>
              {taskLabels.map((l) => {
                const isChecked = chosen.includes(l.id);
                return (
                  <label key={l.id} className={`pill-check ${isChecked ? 'checked' : ''}`}>
                    <input
                      type="checkbox"
                      checked={isChecked}
                      onChange={(e) => {
                        setDirty(true);
                        setChosen((v) =>
                          e.target.checked ? [...v, l.id] : v.filter((x) => x !== l.id),
                        );
                      }}
                    />
                    <span className="color-dot" style={{ background: text(l, 'color'), marginRight: 0 }} />
                    <span>{l.name}</span>
                  </label>
                );
              })}
              {!taskLabels.length && (
                <small className="muted">
                  {c.t('Sin etiquetas en este proyecto.', 'No labels in this project.')}
                </small>
              )}
            </fieldset>
          )}

          {table === 'tasks' && row && c.data.mcp_trace.some((entry) => entry.task_id === row.id && entry.project_id === projectId) && (
            <section className="module section-space">
              <h3>{c.t('Trazabilidad MCP', 'MCP traceability')}</h3>
              {c.data.mcp_trace.filter((entry) => entry.task_id === row.id && entry.project_id === projectId)
                .sort((a, b) => text(b, 'created_at').localeCompare(text(a, 'created_at'))).map((entry) => (
                  <div className="record-row" key={entry.id}>
                    <div style={{ minWidth: 0, flex: 1 }}>
                      <strong>{({ create_task: c.t('Tarea creada', 'Task created'), update_task: c.t('Tarea editada', 'Task edited'), update_checklist: c.t('Ítem actualizado', 'Item updated'), add_checklist: c.t('Ítem añadido', 'Item added'), link_commit: c.t('Commit vinculado', 'Commit linked') } as Record<string, string>)[text(entry, 'action')]}</strong>
                      <small className="muted" style={{ display: 'block' }}>{entry.mode === 'direct' ? c.t('Escritura directa', 'Direct write') : c.t('Revisión local', 'Local review')} · {new Date(text(entry, 'created_at')).toLocaleString()}</small>
                      {entry.sha && <p className="mcp-config">{text(entry, 'repo')} · <code>{text(entry, 'sha')}</code></p>}
                    </div>
                  </div>
                ))}
            </section>
          )}
          {table === 'tasks' && row && (
            <section className="module section-space" aria-labelledby="linked-development-title">
              <div className="spread">
                <h3 id="linked-development-title">{c.t('Desarrollo vinculado', 'Linked development')}</h3>
                <span className="pill">{linkedCommits.length}</span>
              </div>
              {linkedCommits.map((commit) => (
                <div className="record-row" key={commit.id}>
                  <div style={{ minWidth: 0, flex: 1 }}>
                    <a href={text(commit, 'url')} target="_blank" rel="noreferrer">
                      <code>{text(commit, 'short_sha')}</code>
                    </a>{' '}
                    <strong>{text(commit, 'message').split('\n')[0]}</strong>
                    <small className="muted" style={{ display: 'block' }}>
                      {text(commit, 'author_name')} · {text(commit, 'committed_at').slice(0, 10)}
                    </small>
                  </div>
                  <button
                    type="button"
                    className="icon-button"
                    aria-label={c.t('Desvincular commit', 'Unlink commit')}
                    disabled={c.busy}
                    onClick={() =>
                      void c.run(() => api('unlink_task_commit', { taskId: row.id, commitId: commit.id }))
                    }
                  >
                    <Unlink size={15} />
                  </button>
                  <a
                    className="icon-button"
                    href={text(commit, 'url')}
                    target="_blank"
                    rel="noreferrer"
                    aria-label={c.t('Abrir commit en GitHub', 'Open commit on GitHub')}
                  >
                    <ExternalLink size={15} />
                  </a>
                </div>
              ))}
              {suggestions.map((suggestion) => {
                const commit = projectCommits.find((item) => item.id === suggestion.commitId);
                if (!commit) return null;
                return (
                  <div className="record-row" key={`suggestion-${commit.id}`}>
                    <span className="muted">{c.t('Sugerencia', 'Suggestion')}</span>
                    <strong style={{ flex: 1 }}>{text(commit, 'message').split('\n')[0]}</strong>
                    <button
                      type="button"
                      disabled={c.busy}
                      onClick={() =>
                        void c.run(() => api('link_task_commit', { taskId: row.id, commitId: commit.id }))
                      }
                    >
                      <Link2 size={14} />
                      {c.t('Vincular', 'Link')}
                    </button>
                    <button
                      type="button"
                      disabled={c.busy}
                      onClick={() =>
                        void c.run(() =>
                          api('dismiss_commit_suggestion', { taskId: row.id, commitId: commit.id }),
                        )
                      }
                    >
                      {c.t('Ignorar', 'Dismiss')}
                    </button>
                  </div>
                );
              })}
              <label>
                <span>{c.t('Buscar commits almacenados', 'Search cached commits')}</span>
                <input
                  value={commitSearch}
                  onChange={(event) => setCommitSearch(event.target.value)}
                  placeholder={c.t('Mensaje o SHA', 'Message or SHA')}
                />
              </label>
              {matchingCommits.slice(0, 8).map((commit) => (
                <div className="record-row" key={commit.id}>
                  <span className="muted"><code>{text(commit, 'short_sha')}</code></span>
                  <strong style={{ flex: 1 }}>{text(commit, 'message').split('\n')[0]}</strong>
                  <button
                    type="button"
                    disabled={c.busy}
                    onClick={() =>
                      void c.run(() => api('link_task_commit', { taskId: row.id, commitId: commit.id }))
                    }
                  >
                    <Link2 size={14} />
                    {c.t('Vincular', 'Link')}
                  </button>
                </div>
              ))}
              {c.project?.repository_url && (
                <div className="toolbar">
                  <input
                    type="url"
                    value={commitUrl}
                    onChange={(event) => setCommitUrl(event.target.value)}
                    placeholder="https://github.com/owner/repo/commit/SHA"
                    aria-label={c.t('URL del commit', 'Commit URL')}
                  />
                  <button
                    type="button"
                    disabled={c.busy || !commitUrl.trim()}
                    onClick={() =>
                    void c.run(async () => {
                      const commit = await api<Row>('github_import_commit_url', {
                        project: projectId,
                        url: commitUrl.trim(),
                      });
                      await api('link_task_commit', { taskId: row.id, commitId: commit.id });
                      setCommitUrl('');
                    })
                    }
                  >
                    <Link2 size={14} />
                    {c.t('Importar y vincular', 'Import and link')}
                  </button>
                </div>
              )}
              {!projectCommits.length && (
                <small className="muted">
                  {c.t('Sin commits en caché. Sincroniza el repositorio desde GitHub.', 'No cached commits. Sync the repository from GitHub.')}
                </small>
              )}
            </section>
          )}

          {error && (
            <div role="alert" className="error-banner">
              {error}
            </div>
          )}

          <div className="actions">
            <button type="button" onClick={close} disabled={saving}>
              {c.t('Cancelar', 'Cancel')}
            </button>
            <button className="primary" type="submit" disabled={saving}>
              {saving ? c.t('Guardando…', 'Saving…') : c.t('Guardar', 'Save')}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
