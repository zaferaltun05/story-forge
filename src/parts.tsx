import { useEffect, useId, useRef, useState, type ButtonHTMLAttributes, type ReactNode } from 'react';
import { useUi } from './i18n';
import { move } from './logic';

// Line symbols on a 20-unit grid, drawn for this app.
const ICONS = {
  write: 'M4 16l1-4L14 3l3 3-9 9zM12 5l3 3M4 17.500h12', world: 'M7 9a3 3 0 1 0-.01 0M2 17c0-3 2-5 5-5s5 2 5 5M14 9a2.500 2.500 0 1 0-.01-5M14 12c2.500 0 4 2 4 4.500', timeline: 'M6 2v16M6 5h9M6 10h6M6 15h10M4 5h.01M4 10h.01M4 15h.01',
  search: 'M9 3a6 6 0 1 0 .01 0M13.500 13.500L18 18', goals: 'M5 2.500h10v15l-5-4-5 4z', publish: 'M3 4c3-1 5-1 7 1 2-2 4-2 7-1v12c-3-1-5-1-7 1-2-2-4-2-7-1zM10 5v12', settings: 'M3 6h8M15 6h2M3 14h2M9 14h8M13 4v4M7 12v4', back: 'M16 10H4M8.500 5.500L4 10l4.500 4.500',
  plus: 'M10 4v12M4 10h12', trash: 'M4 6h12M8 6V3.500h4V6M5.500 6l1 11h7l1-11', close: 'M5 5l10 10M15 5L5 15', grip: 'M7 5h.01M13 5h.01M7 10h.01M13 10h.01M7 15h.01M13 15h.01',
  bold: 'M6 3.500h5a3 3 0 0 1 0 6H6zM6 9.500h6a3.500 3.500 0 0 1 0 7H6z', italic: 'M9 3.500h6M5 16.500h6M12 3.500l-4 13', underline: 'M5.500 3v6a4.500 4.500 0 0 0 9 0V3M5 17.500h10', strike: 'M3 10h14M14 6c-1-3-8-3-8 .500M6 14c1 3 8.500 3 8.500-.500', heading: 'M5 3.500v13M15 3.500v13M5 10h10',
  quote: 'M4 5v10M8 6h9M8 10h9M8 14h6', list: 'M8 5h9M8 10h9M8 15h9M4 5h.01M4 10h.01M4 15h.01', numbered: 'M8 5h9M8 10h9M8 15h9M3 4l1.500-.500V7M3 13h2l-2 3h2', scene: 'M3 10h2M9 10h2M15 10h2', undo: 'M4 8h8a4 4 0 0 1 0 8H8M7 4.500L3.500 8 7 11.500', redo: 'M16 8H8a4 4 0 0 0 0 8h4M13 4.500L16.500 8 13 11.500', focus: 'M3 7V3h4M17 7V3h-4M3 13v4h4M17 13v4h-4',
  edit: 'M4 16l1-4L14 3l3 3-9 9zM12 5l3 3', open: 'M3 5h5l2 2h7v9H3z', book: 'M5 3h10v14H6.500A1.500 1.500 0 0 1 5 15.500zM5 15.500A1.500 1.500 0 0 1 6.500 14H15',
};
export type IconName = keyof typeof ICONS;
export const Icon = ({ name }: { name: IconName }) => <svg viewBox="0 0 20 20" className="icon" aria-hidden="true"><path d={ICONS[name]} /></svg>;

type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & { icon?: IconName; kind?: 'primary' | 'danger' | 'plain' };
export const Button = ({ icon, kind, children, className = '', ...rest }: ButtonProps) => <button type="button" className={`btn ${kind ?? ''} ${className}`} {...rest}>{icon && <Icon name={icon} />}{children}</button>;
export const IconButton = ({ icon, label, className = '', ...rest }: ButtonProps & { icon: IconName; label: string }) => <button type="button" className={`btn icon-only ${className}`} aria-label={label} title={label} {...rest}><Icon name={icon} /></button>;

/** Label above any control; the control receives the id. */
export function Field({ label, children, hint }: { label: string; children: (id: string) => ReactNode; hint?: string }) {
  const id = useId();
  return <div className="field"><label htmlFor={id}>{label}</label>{children(id)}{hint && <p className="muted">{hint}</p>}</div>;
}

/** Text that is stored when the field is left, so that typing does not write to disk on every key. */
export function Text({ value, onCommit, area, ...rest }: { value: string; onCommit: (v: string) => void; area?: number; id?: string; maxLength?: number; placeholder?: string; 'aria-label'?: string; className?: string }) {
  const [text, setText] = useState(value);
  const latest = useRef({ text, value, onCommit });
  latest.current = { text, value, onCommit };
  useEffect(() => setText(value), [value]);
  const commit = () => { const l = latest.current; if (l.text !== l.value) l.onCommit(l.text); };
  // Leaving the screen by keyboard shortcut removes the field without a blur event.
  useEffect(() => commit, []);
  return area ? <textarea rows={area} value={text} onChange={e => setText(e.target.value)} onBlur={commit} {...rest} />
    : <input type="text" value={text} onChange={e => setText(e.target.value)} onBlur={commit} onKeyDown={e => { if (e.key === 'Enter') e.currentTarget.blur(); }} {...rest} />;
}

export function Dialog({ title, children, onClose, wide }: { title: string; children: ReactNode; onClose: () => void; wide?: boolean }) {
  const box = useRef<HTMLDialogElement>(null);
  const id = useId();
  useEffect(() => { const b = box.current!; if (!b.open) b.showModal(); return () => b.close(); }, []);
  return <dialog ref={box} aria-labelledby={id} className={wide ? 'wide' : ''} onCancel={e => { e.preventDefault(); onClose(); }}><h2 id={id}>{title}</h2>{children}</dialog>;
}

/** A list that is ordered by dragging or with Alt and the arrow keys. */
export function Sortable<T extends { id: number | null }>({ items, onOrder, render, className }: { items: T[]; onOrder: (items: T[]) => void; render: (item: T, index: number) => ReactNode; className?: string }) {
  const { t } = useUi();
  const [from, setFrom] = useState<number | null>(null);
  const [over, setOver] = useState<number | null>(null);
  const list = useRef<HTMLOListElement>(null);
  const drop = (to: number) => { if (from !== null && from !== to) onOrder(move(items, from, to)); setFrom(null); setOver(null); };
  return (
    <ol ref={list} className={className} title={t('reorderHint')}>
      {items.map((item, i) => (
        <li key={item.id} draggable className={`${from === i ? 'dragged' : ''} ${over === i && from !== null && from !== i ? (from < i ? 'drop-after' : 'drop-before') : ''}`}
          onDragStart={e => { setFrom(i); e.dataTransfer.effectAllowed = 'move'; e.dataTransfer.setData('text/plain', ''); }} onDragEnd={() => { setFrom(null); setOver(null); }}
          onDragOver={e => { if (from !== null) { e.preventDefault(); setOver(i); } }} onDrop={e => { e.preventDefault(); drop(i); }}
          onKeyDown={e => {
            const step = e.altKey ? { ArrowUp: -1, ArrowDown: 1 }[e.key] : undefined;
            if (!step || i + step < 0 || i + step >= items.length) return;
            e.preventDefault();
            onOrder(move(items, i, i + step));
          }}>
          {render(item, i)}
        </li>
      ))}
    </ol>
  );
}
