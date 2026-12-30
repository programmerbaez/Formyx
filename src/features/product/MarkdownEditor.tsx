import { useRef, useState, type KeyboardEvent, type ReactNode } from 'react';
import Markdown from 'react-markdown';
import remarkGfm from 'remark-gfm';
import { ArrowDown, ArrowUp, Plus, Trash2 } from 'lucide-react';
import { useProduct } from './context';

export function SafeMarkdown({ children }: { children: string }) {
  return (
    <div className="markdown">
      <Markdown
        skipHtml
        remarkPlugins={[remarkGfm]}
        components={{
          a: ({ children: linkText }) => <span>{linkText}</span>,
          img: ({ alt }) => <span>{alt ?? ''}</span>,
          input: ({ checked }) => <input type="checkbox" disabled checked={!!checked} />,
        }}
      >
        {children}
      </Markdown>
    </div>
  );
}

// Preserve fenced blocks and blank lines; the source is still plain Markdown.
export function splitMarkdown(source: string): string[] {
  const lines = source.split('\n');
  const blocks: string[] = [];
  let buffer: string[] = [];
  let fence = '';
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    const mark = line.match(/^\s*(`{3,}|~{3,})/);
    if (mark) {
      if (!fence) fence = mark[1];
      else if (mark[1][0] === fence[0] && mark[1].length >= fence.length) fence = '';
    }
    if (!fence && line === '' && buffer.length && i < lines.length - 1) {
      blocks.push(buffer.join('\n'));
      buffer = [];
    } else {
      buffer.push(line);
    }
  }
  if (buffer.length || !blocks.length) blocks.push(buffer.join('\n'));
  return blocks;
}

type EditorMode = 'source' | 'split' | 'blocks' | 'preview';

export function MarkdownEditor({
  value,
  onChange,
}: {
  value: string;
  onChange: (s: string) => void;
}) {
  const c = useProduct();
  const [mode, setMode] = useState<EditorMode>('source');
  const [blocks, setBlocks] = useState<string[]>([]);
  const tabRefs = useRef<(HTMLButtonElement | null)[]>([]);

  const choose = (next: EditorMode) => {
    if (next === 'blocks') setBlocks(splitMarkdown(value));
    setMode(next);
  };

  const update = (next: string[]) => {
    setBlocks(next);
    onChange(next.join('\n\n'));
  };

  const appendSnippet = (snippet: string) => {
    const prefix = value && !value.endsWith('\n') ? '\n\n' : value && !value.endsWith('\n\n') ? '\n' : '';
    onChange(`${value}${prefix}${snippet}`);
  };

  const templates: { label: string; body: string; icon?: ReactNode }[] = [
    { label: c.t('Texto', 'Text'), body: '' },
    { label: c.t('Título', 'Heading'), body: `## ${c.t('Título', 'Heading')}` },
    { label: c.t('Lista', 'List'), body: `- ${c.t('Elemento', 'Item')}` },
    { label: c.t('Tareas', 'Checklist'), body: `- [ ] ${c.t('Pendiente', 'Task')}` },
    { label: c.t('Código', 'Code'), body: '```\n\n```' },
    { label: c.t('Cita', 'Quote'), body: `> ${c.t('Cita', 'Quote')}` },
    { label: c.t('Tabla', 'Table'), body: '| A | B |\n| --- | --- |\n|  |  |' },
  ];

  function move(i: number, offset: number) {
    const n = [...blocks];
    [n[i], n[i + offset]] = [n[i + offset], n[i]];
    update(n);
  }

  const modes: [EditorMode, string][] = [
    ['source', c.t('Markdown', 'Markdown')],
    ['split', c.t('Dividido', 'Split')],
    ['blocks', c.t('Bloques', 'Blocks')],
    ['preview', c.t('Vista previa', 'Preview')],
  ];

  const onTabKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const current = modes.findIndex(([m]) => m === mode);
    let next: number;
    if (event.key === 'ArrowRight') next = (current + 1) % modes.length;
    else if (event.key === 'ArrowLeft') next = (current - 1 + modes.length) % modes.length;
    else if (event.key === 'Home') next = 0;
    else if (event.key === 'End') next = modes.length - 1;
    else return;
    event.preventDefault();
    choose(modes[next][0]);
    tabRefs.current[next]?.focus();
  };

  return (
    <div className="markdown-editor">
      <div className="markdown-editor-bar">
        <div className="segmented" role="tablist" aria-label={c.t('Modo de editor', 'Editor mode')} onKeyDown={onTabKeyDown}>
          {modes.map(([m, label], index) => (
            <button
              type="button"
              role="tab"
              id={`md-tab-${m}`}
              aria-controls={`md-panel-${m}`}
              aria-selected={m === mode}
              tabIndex={m === mode ? 0 : -1}
              ref={(element) => { tabRefs.current[index] = element; }}
              className={m === mode ? 'active' : ''}
              key={m}
              onClick={() => choose(m)}
            >
              {label}
            </button>
          ))}
        </div>

        {(mode === 'source' || mode === 'split') && (
          <div className="tags">
            {templates.slice(1).map((tpl) => (
              <button
                key={tpl.label}
                type="button"
                className="ghost-btn"
                style={{ padding: '3px 7px', minHeight: 26, fontSize: 11.5 }}
                onClick={() => appendSnippet(tpl.body)}
              >
                <Plus size={12} />
                {tpl.label}
              </button>
            ))}
          </div>
        )}
      </div>

      <div
        role="tabpanel"
        id={`md-panel-${mode}`}
        aria-labelledby={`md-tab-${mode}`}
        tabIndex={0}
        className="markdown-editor-panel"
      >
      {mode === 'source' && (
        <textarea
          aria-label={c.t('Contenido Markdown', 'Markdown content')}
          rows={13}
          value={value}
          onChange={(e) => onChange(e.target.value)}
        />
      )}

      {mode === 'split' && (
        <div className="markdown-split">
          <textarea
            aria-label={c.t('Contenido Markdown', 'Markdown content')}
            rows={14}
            value={value}
            onChange={(e) => onChange(e.target.value)}
          />
          <div className="module">
            <SafeMarkdown>{value || `*${c.t('Vista previa vacía', 'Empty preview')}*`}</SafeMarkdown>
          </div>
        </div>
      )}

      {mode === 'preview' && (
        <div className="module">
          <SafeMarkdown>{value || `*${c.t('Sin contenido', 'No content')}*`}</SafeMarkdown>
        </div>
      )}

      {mode === 'blocks' && (
        <>
          <p className="muted" style={{ fontSize: 12.5, margin: '4px 0 10px' }}>
            {c.t(
              'Edita, ordena y añade bloques. El contenido se conserva como Markdown.',
              'Edit, reorder and add blocks. Content is saved as plain Markdown.',
            )}
          </p>
          {blocks.map((b, i) => (
            <div className="block-item" key={i}>
              <div className="spread">
                <small className="muted" style={{ fontWeight: 600 }}>
                  {c.t('Bloque', 'Block')} {i + 1}
                </small>
                <div className="actions compact">
                  <button
                    type="button"
                    title={c.t('Subir', 'Move up')}
                    aria-label={c.t('Subir', 'Move up')}
                    disabled={i === 0}
                    onClick={() => move(i, -1)}
                  >
                    <ArrowUp size={13} />
                  </button>
                  <button
                    type="button"
                    title={c.t('Bajar', 'Move down')}
                    aria-label={c.t('Bajar', 'Move down')}
                    disabled={i === blocks.length - 1}
                    onClick={() => move(i, 1)}
                  >
                    <ArrowDown size={13} />
                  </button>
                  <button
                    type="button"
                    className="danger"
                    title={c.t('Eliminar bloque', 'Delete block')}
                    aria-label={c.t('Eliminar bloque', 'Delete block')}
                    onClick={() => update(blocks.filter((_, j) => j !== i))}
                  >
                    <Trash2 size={13} />
                  </button>
                </div>
              </div>
              <textarea
                aria-label={`${c.t('Bloque', 'Block')} ${i + 1}`}
                rows={Math.min(10, Math.max(2, b.split('\n').length + 1))}
                value={b}
                onChange={(e) => update(blocks.map((v, j) => (j === i ? e.target.value : v)))}
              />
            </div>
          ))}
          <div className="toolbar">
            {templates.map((tpl) => (
              <button key={tpl.label} type="button" onClick={() => update([...blocks, tpl.body])}>
                <Plus size={13} />
                {tpl.label}
              </button>
            ))}
          </div>
        </>
      )}
      </div>
    </div>
  );
}
