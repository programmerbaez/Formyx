import { useNavigate } from 'react-router-dom';
import { BookOpen, CalendarRange, FileText, FolderKanban, ListChecks, Map as MapIcon, Search } from 'lucide-react';
import { useProduct } from './context';
import { text } from './model';
import { PriorityBadge, StatusBadge } from './ui';
import { Empty, TaskTitle, Title } from './viewShared';

export function SearchView({ query }: { query: string }) {
  const c = useProduct();
  const navigate = useNavigate();
  const q = query.trim().toLowerCase();

  const projects = q
    ? c.projects.filter((p) => `${p.name} ${p.description} ${p.prefix}`.toLowerCase().includes(q))
    : [];
  const tasks = q
    ? c.data.tasks.filter(
        (t) =>
          c.projects.some((p) => p.id === t.project_id) &&
          `${t.title} ${t.description} ${t.number} ${c.projects.find((p) => p.id === t.project_id)?.prefix}-${String(t.number).padStart(3, '0')}`
            .toLowerCase()
            .includes(q),
      )
    : [];
  const docs = q
    ? c.data.documents.filter(
        (d) =>
          c.projects.some((p) => p.id === d.project_id) &&
          `${d.title} ${d.body}`.toLowerCase().includes(q),
      )
    : [];
  const cycles = q
    ? c.data.cycles.filter(
        (cy) =>
          c.projects.some((p) => p.id === cy.project_id) &&
          `${cy.name} ${cy.description}`.toLowerCase().includes(q),
      )
    : [];
  const milestones = q
    ? c.data.milestones.filter(
        (m) =>
          c.projects.some((p) => p.id === m.project_id) &&
          `${m.name} ${m.description} ${m.version ?? ''}`.toLowerCase().includes(q),
      )
    : [];

  const totalMatches = projects.length + tasks.length + docs.length + cycles.length + milestones.length;

  return (
    <section className="dashboard">
      <Title
        title={c.t('Búsqueda global', 'Global search')}
        description={
          q
            ? `${totalMatches} ${c.t('resultados para', 'results for')} "${query.trim()}"`
            : c.t('Busca proyectos, tareas, documentos, ciclos e hitos.', 'Search projects, tasks, documents, cycles and milestones.')
        }
      />

      {!q ? (
        <Empty message={c.t('Escribe en la barra superior o pulsa ⌘K para buscar.', 'Type in the top bar or press ⌘K to search.')} />
      ) : totalMatches === 0 ? (
        <Empty message={c.t('No se encontraron coincidencias.', 'No matching records found.')} />
      ) : (
        <div className="record-list" style={{ gap: 14 }}>
          {projects.length > 0 && (
            <div className="module">
              <h2>
                <FolderKanban size={16} /> {c.t('Proyectos', 'Projects')} ({projects.length})
              </h2>
              {projects.slice(0, 50).map((p) => (
                <div key={p.id} className="record-row">
                  <Search size={14} className="muted" />
                  <button
                    type="button"
                    className="text-button"
                    onClick={() => void c.selectProject(p.id).then(() => navigate('/project'))}
                  >
                    <strong>{p.name}</strong>
                  </button>
                  <span className="prefix-pill">{p.prefix}</span>
                  <StatusBadge value={text(p, 'status')} />
                </div>
              ))}
            </div>
          )}

          {tasks.length > 0 && (
            <div className="module">
              <h2>
                <ListChecks size={16} /> {c.t('Tareas', 'Tasks')} ({tasks.length})
              </h2>
              {tasks.slice(0, 100).map((t) => (
                <div key={t.id} className="record-row">
                  <button
                    type="button"
                    className="task-title"
                    onClick={() => c.edit({ table: 'tasks', row: t })}
                  >
                    <TaskTitle row={t} />
                  </button>
                  <PriorityBadge value={text(t, 'priority') || 'none'} />
                  <StatusBadge value={text(t, 'status')} />
                </div>
              ))}
            </div>
          )}

          {docs.length > 0 && (
            <div className="module">
              <h2>
                <BookOpen size={16} /> {c.t('Documentación', 'Documentation')} ({docs.length})
              </h2>
              {docs.slice(0, 50).map((d) => (
                <div key={d.id} className="record-row">
                  <FileText size={14} className="muted" />
                  <button
                    type="button"
                    className="text-button"
                    onClick={() =>
                      void c.selectProject(text(d, 'project_id')).then(() => navigate('/documents'))
                    }
                  >
                    <strong>{d.title}</strong>
                  </button>
                </div>
              ))}
            </div>
          )}

          {(cycles.length > 0 || milestones.length > 0) && (
            <div className="module">
              <h2>
                <CalendarRange size={16} /> {c.t('Ciclos e hitos', 'Cycles and milestones')} (
                {cycles.length + milestones.length})
              </h2>
              {cycles.map((cy) => (
                <div key={cy.id} className="record-row">
                  <CalendarRange size={14} className="muted" />
                  <button
                    type="button"
                    className="text-button"
                    onClick={() =>
                      void c.selectProject(text(cy, 'project_id')).then(() => navigate('/cycles'))
                    }
                  >
                    <strong>{cy.name}</strong>
                  </button>
                  <StatusBadge value={text(cy, 'status')} />
                </div>
              ))}
              {milestones.map((m) => (
                <div key={m.id} className="record-row">
                  <MapIcon size={14} className="muted" />
                  <button
                    type="button"
                    className="text-button"
                    onClick={() =>
                      void c.selectProject(text(m, 'project_id')).then(() => navigate('/roadmap'))
                    }
                  >
                    <strong>{m.name}</strong>
                  </button>
                  <StatusBadge value={text(m, 'status')} />
                </div>
              ))}
            </div>
          )}
        </div>
      )}
    </section>
  );
}

