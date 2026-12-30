import { useMemo, useState } from 'react';
import { FileText, Pencil, Plus } from 'lucide-react';
import { useProduct } from './context';
import { SafeMarkdown } from './MarkdownEditor';
import { text, type Row } from './model';
import { Empty, EntityActions, ProjectRequired, Title } from './viewShared';

export function Documents() {
  const c = useProduct();
  const [selected, setSelected] = useState('');
  const [query, setQuery] = useState('');
  const docs = c.data.documents.filter((d) => d.project_id === c.project?.id);

  const tree = useMemo(() => {
    const seen = new Set<string>();
    const result: { row: Row; depth: number }[] = [];
    function visit(parent: string | null, depth: number) {
      for (const row of docs.filter((d) => (d.parent_id ?? null) === parent)) {
        if (seen.has(row.id)) continue;
        seen.add(row.id);
        result.push({ row, depth });
        visit(row.id, depth + 1);
      }
    }
    visit(null, 0);
    return result;
  }, [docs]);

  const item = docs.find((d) => d.id === selected) ?? tree[0]?.row;
  const parentDoc = item?.parent_id ? docs.find((d) => d.id === item.parent_id) : undefined;
  const wordsCount = item ? text(item, 'body').trim().split(/\s+/).filter(Boolean).length : 0;

  return (
    <section className="dashboard">
      <Title
        title={c.t('Documentación', 'Documentation')}
        description={c.t('Páginas jerárquicas y notas Markdown locales.', 'Hierarchical pages and local Markdown notes.')}
        action={
          c.project
            ? { label: c.t('Nueva página', 'New page'), onClick: () => c.edit({ table: 'documents' }) }
            : undefined
        }
      />
      <ProjectRequired>
        <div className="doc-layout">
          <aside className="module doc-list">
            <div className="spread" style={{ marginBottom: 4 }}>
              <small className="muted" style={{ fontWeight: 650 }}>
                {c.t('PÁGINAS', 'PAGES')} ({docs.length})
              </small>
              <button
                type="button"
                className="icon-button"
                aria-label={c.t('Nueva página', 'New page')}
                onClick={() => c.edit({ table: 'documents' })}
              >
                <Plus size={15} />
              </button>
            </div>
            <input
              placeholder={c.t('Filtrar páginas…', 'Filter pages…')}
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              style={{ marginBottom: 6 }}
            />
            {tree
              .filter(
                ({ row }) =>
                  !query || `${row.title} ${row.body}`.toLowerCase().includes(query.toLowerCase()),
              )
              .map(({ row, depth }) => (
                <button
                  type="button"
                  key={row.id}
                  className={row.id === item?.id ? 'selected' : ''}
                  style={{ paddingLeft: 10 + Math.min(depth, 8) * 14 }}
                  onClick={() => setSelected(row.id)}
                >
                  <FileText size={14} style={{ flexShrink: 0 }} />
                  <span>{row.title}</span>
                </button>
              ))}
            {!docs.length && (
              <p className="muted" style={{ fontSize: 12, padding: '6px 4px' }}>
                {c.t('Sin páginas aún.', 'No pages yet.')}
              </p>
            )}
          </aside>

          <article className="module doc-content">
            {item ? (
              <>
                {parentDoc && (
                  <button
                    type="button"
                    className="ghost-btn"
                    style={{ marginBottom: 6, padding: '2px 6px', minHeight: 24, fontSize: 12 }}
                    onClick={() => setSelected(parentDoc.id)}
                  >
                    ↑ {parentDoc.title}
                  </button>
                )}
                <div className="spread">
                  <h2 style={{ fontSize: 20, margin: 0 }}>{item.title}</h2>
                  <EntityActions table="documents" row={item} />
                </div>
                <div className="toolbar" style={{ marginTop: 10 }}>
                  <button
                    type="button"
                    onClick={() => c.edit({ table: 'documents', defaults: { parent_id: item.id } })}
                  >
                    <Plus size={14} />
                    {c.t('Subpágina', 'Subpage')}
                  </button>
                  <button type="button" onClick={() => c.edit({ table: 'documents', row: item })}>
                    <Pencil size={14} />
                    {c.t('Editar contenido', 'Edit content')}
                  </button>
                  <small className="muted tabular" style={{ marginLeft: 'auto' }}>
                    {wordsCount} {c.t('palabras', 'words')}
                  </small>
                </div>
                <SafeMarkdown>{text(item, 'body') || `*${c.t('Página vacía', 'Empty page')}*`}</SafeMarkdown>
              </>
            ) : (
              <Empty
                message={c.t('Selecciona una página o crea la primera.', 'Select a page or create the first one.')}
                action={{
                  label: c.t('Crear página', 'Create page'),
                  onClick: () => c.edit({ table: 'documents' }),
                }}
              />
            )}
          </article>
        </div>
      </ProjectRequired>
    </section>
  );
}

