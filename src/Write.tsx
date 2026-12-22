import { EditorContent, useEditor, useEditorState, type Editor } from '@tiptap/react';
import StarterKit from '@tiptap/starter-kit';
import Typography from '@tiptap/extension-typography';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { useCallback, useEffect, useRef, useState, type RefObject } from 'react';
import { api, type Chapter, type ChapterInfo, type Entity, type Info, type Progress, type Status, type Version } from './api';
import { useUi, type Key } from './i18n';
import { diff, paragraphs } from './logic';
import { Button, Dialog, Field, IconButton, Sortable, Text, type IconName } from './parts';

export type Jump = { chapter: number; range?: [number, number] };
export type Flush = RefObject<(() => Promise<void>) | null>;
const STATUSES: Status[] = ['idea', 'draft', 'revision', 'final'];
const reasons = { auto: 'reasonAuto', shrink: 'reasonShrink', restore: 'reasonRestore' } as const satisfies Record<Version['reason'], Key>;

type Props = { info: Info; chapters: ChapterInfo[]; entities: Entity[]; current: number | null; jump: Jump | null; progress: Progress; focus: boolean; flush: Flush; setFocus: (on: boolean) => void; choose: (id: number | null) => void; reload: () => Promise<void>; setProgress: (p: Progress) => void; openEntity: (id: number) => void };

export function Write(p: Props) {
  const { t, run, ask, language } = useUi();
  const [chapter, setChapter] = useState<Chapter | null>(null);
  const [state, setState] = useState<'saved' | 'saving' | 'notSaved'>('saved');
  const [trash, setTrash] = useState<[number, string, string][]>([]);
  const [showTrash, setShowTrash] = useState(false);
  const [present, setPresent] = useState<number[]>([]);
  const [versions, setVersions] = useState<Version[]>([]);
  const [compare, setCompare] = useState<{ version: Version; doc: string } | null>(null);
  const [round, setRound] = useState(0); // a restored text needs a new editor
  const info = p.chapters.find(c => c.id === p.current) ?? null;

  const margin = useCallback(async (id: number) => { const [a, b] = await Promise.all([api.present(id), api.versions(id)]); setPresent(a); setVersions(b); }, []);
  useEffect(() => { void run(async () => setTrash(await api.trash())); }, [p.chapters.length]);
  useEffect(() => {
    let here = true;
    setChapter(null);
    if (p.current !== null) void run(async () => { const c = await api.chapter(p.current!); if (here) { setChapter(c); setState('saved'); await margin(c.id); } });
    return () => { here = false; };
  }, [p.current, round]);

  const add = () => run(async () => { await p.flush.current?.(); const id = await api.addChapter(t('untitled'), p.current); await p.reload(); p.choose(id); });
  const remove = () => run(async () => {
    if (!info || !(await ask(t('deleteChapter'), t('deleteChapterText'), t('remove')))) return;
    await p.flush.current?.();
    const at = p.chapters.indexOf(info);
    await api.deleteChapter(info.id);
    p.choose((p.chapters[at + 1] ?? p.chapters[at - 1])?.id ?? null);
    await p.reload();
  });
  const update = (change: Partial<ChapterInfo>) => run(async () => { if (info) { await api.setChapter({ ...info, ...change }); await p.reload(); } });
  const day = Math.min(1, Math.max(0, p.progress.today) / Math.max(1, p.info.dailyGoal));

  return (
    <div className="write">
      <aside className="outline" aria-label={t('chapters')}>
        <header><h2>{t('chapters')}</h2><IconButton icon="plus" label={t('newChapter')} onClick={add} /></header>
        <Sortable items={p.chapters} className="chapter-list" onOrder={list => run(async () => { await api.orderChapters(list.map(c => c.id)); await p.reload(); })} render={(c, i) => (
          <button type="button" aria-current={c.id === p.current} onClick={() => run(async () => { await p.flush.current?.(); p.choose(c.id); })}>
            <span className="number">{i + 1}</span><span className="name">{c.title || t('untitled')}</span><span className={`dot ${c.status}`} title={t(c.status)} /><small>{c.words.toLocaleString(language)}</small>
          </button>)} />
        {trash.length > 0 && <Button kind="plain" icon="trash" onClick={() => setShowTrash(true)}>{t('trash', { n: trash.length })}</Button>}
      </aside>

      <section className="desk">
        {!info ? <div className="empty"><h2>{t('noChapters')}</h2><Button kind="primary" icon="plus" onClick={add}>{t('newChapter')}</Button></div>
          : chapter?.id === info.id && <Page key={`${chapter.id}-${round}`} chapter={chapter} title={info.title} book={p.info} jump={p.jump?.chapter === chapter.id ? p.jump : null} focus={p.focus} setFocus={p.setFocus} flush={p.flush} state={state} setState={setState} day={day}
            onTitle={title => update({ title })} onSaved={async (progress, words) => { p.setProgress(progress); if (words !== info.words) await p.reload(); await margin(chapter.id); }} />}
      </section>

      {info && (
        <aside className="margin">
          <Field label={t('status')}>{id => <select id={id} value={info.status} onChange={e => update({ status: e.target.value as Status })}>{STATUSES.map(s => <option key={s} value={s}>{t(s)}</option>)}</select>}</Field>
          <Field label={t('synopsis')}>{id => <Text key={info.id} id={id} area={4} value={info.synopsis} placeholder={t('synopsisHint')} maxLength={5000} onCommit={synopsis => update({ synopsis })} />}</Field>
          <h3>{t('appears')}</h3>
          {present.length ? <ul className="names">{present.map(id => p.entities.find(e => e.id === id)).filter(e => !!e).map(e => <li key={e.id}><button type="button" className={e.kind} onClick={() => p.openEntity(e.id!)}>{e.name}</button></li>)}</ul> : <p className="muted">{t('nobody')}</p>}
          <h3>{t('versions')}</h3>
          {versions.length ? <ul className="versions">{versions.slice(0, 30).map(v => <li key={v.id}><button type="button" onClick={() => run(async () => { await p.flush.current?.(); setCompare({ version: v, doc: await api.versionDoc(v.id) }); })}><time>{new Date(v.created).toLocaleString(language, { dateStyle: 'medium', timeStyle: 'short' })}</time><small>{t('wordsShort', { n: v.words })} · {t(reasons[v.reason])}</small></button></li>)}</ul> : <p className="muted">{t('noVersions')}</p>}
          <Button kind="danger" icon="trash" onClick={remove}>{t('remove')}</Button>
        </aside>
      )}

      {compare && <Compare {...compare} chapter={p.current!} onClose={() => setCompare(null)} onRestore={() => run(async () => { await api.restoreVersion(compare.version.id); setCompare(null); setRound(r => r + 1); await p.reload(); })} />}
      {showTrash && <Dialog title={t('trash', { n: trash.length })} onClose={() => setShowTrash(false)}>
        <ul className="rows">{trash.map(([id, title, when]) => <li key={id}><div><strong>{title || t('untitled')}</strong><small>{new Date(when).toLocaleString(language)}</small></div><Button onClick={() => run(async () => { const back = await api.restoreChapter(id); await p.reload(); setShowTrash(false); p.choose(back); })}>{t('restore')}</Button></li>)}</ul>
        <div className="actions end"><Button onClick={() => setShowTrash(false)}>{t('close')}</Button></div>
      </Dialog>}
    </div>
  );
}

function Compare({ version, doc, chapter, onClose, onRestore }: { version: Version; doc: string; chapter: number; onClose: () => void; onRestore: () => void }) {
  const { t, language, run } = useUi();
  const [now, setNow] = useState<string | null>(null);
  useEffect(() => { void run(async () => setNow((await api.chapter(chapter)).doc)); }, []);
  const lines = now === null ? [] : diff(paragraphs(doc), paragraphs(now));
  return (
    <Dialog wide title={t('versionOf', { when: new Date(version.created).toLocaleString(language, { dateStyle: 'long', timeStyle: 'short' }) })} onClose={onClose}>
      <p className="legend"><del>{t('removed')}</del> <ins>{t('added')}</ins></p>
      <div className="compare" tabIndex={0}>{now !== null && !lines.some(l => l.kind !== 'same') && <p className="muted">{t('same')}</p>}{lines.map((l, i) => l.kind === 'old' ? <del key={i}>{l.text}</del> : l.kind === 'new' ? <ins key={i}>{l.text}</ins> : <p key={i}>{l.text}</p>)}</div>
      <p className="muted">{t('restoreNote')}</p>
      <div className="actions end"><Button onClick={onClose}>{t('close')}</Button><Button kind="primary" onClick={onRestore}>{t('restoreVersion')}</Button></div>
    </Dialog>
  );
}

type PageProps = { chapter: Chapter; title: string; book: Info; jump: Jump | null; focus: boolean; setFocus: (on: boolean) => void; flush: Flush; state: 'saved' | 'saving' | 'notSaved'; setState: (s: 'saved' | 'saving' | 'notSaved') => void; day: number; onTitle: (title: string) => void; onSaved: (progress: Progress, words: number) => Promise<void> };

function Page(p: PageProps) {
  const { t, run } = useUi();
  const timer = useRef(0);
  const dirty = useRef(false);
  const busy = useRef<Promise<void>>(Promise.resolve());
  const scroller = useRef<HTMLDivElement>(null);
  const focus = useRef(p.focus);
  focus.current = p.focus;

  const editor = useEditor({
    extensions: [
      StarterKit.configure({ heading: { levels: [2, 3] }, code: false, codeBlock: false, link: false }),
      // Turkish dialogue starts with a dash, so "--" becomes one in both languages. Quotes follow the book.
      Typography.configure({ oneHalf: false, oneQuarter: false, threeQuarters: false, copyright: false, trademark: false, servicemark: false, registeredTrademark: false, laquo: false, raquo: false, multiplication: false, superscriptTwo: false, superscriptThree: false, notEqual: false, leftArrow: false, rightArrow: false, plusMinus: false }),
    ],
    content: JSON.parse(p.chapter.doc),
    autofocus: p.jump ? false : 'end',
    editorProps: { attributes: { 'aria-label': t('textOf'), lang: p.book.language, spellcheck: 'true', class: 'manuscript', 'data-placeholder': t('placeholder') } },
    onUpdate: () => { dirty.current = true; p.setState('saving'); clearTimeout(timer.current); timer.current = window.setTimeout(() => void run(save), 700); },
    onSelectionUpdate: ({ editor: e }) => { if (focus.current) center(e); },
  });

  const center = (e: Editor) => {
    const box = scroller.current;
    if (box) box.scrollTop += e.view.coordsAtPos(e.state.selection.head).top - box.getBoundingClientRect().top - box.clientHeight * 0.45;
  };
  /** Saves run one after the other; an older text can never overwrite a newer one. */
  const save = () => (busy.current = busy.current.catch(() => {}).then(async () => {
    clearTimeout(timer.current);
    if (!dirty.current) return;
    dirty.current = false;
    try {
      const r = await api.saveText(p.chapter.id, JSON.stringify(editor.getJSON()));
      if (!dirty.current) p.setState('saved');
      await p.onSaved(r.progress, r.words);
    } catch (e) { dirty.current = true; p.setState('notSaved'); throw e; }
  }));
  useEffect(() => { p.flush.current = save; });
  // Only when the page goes away: clearing the timer on every render would cancel a save that is still waiting.
  useEffect(() => () => { p.flush.current = null; clearTimeout(timer.current); }, []);

  useEffect(() => {
    if (!p.jump?.range) return;
    // The program counts in the plain text, where every block ends with one line break.
    const [from, to] = p.jump.range;
    let offset = 0;
    editor.state.doc.descendants((node, pos) => {
      if (!node.isTextblock) return true;
      if (from >= offset && from <= offset + node.content.size) { editor.chain().setTextSelection({ from: pos + 1 + from - offset, to: pos + 1 + to - offset }).focus().run(); center(editor); }
      offset += node.content.size + 1;
      return false;
    });
  }, [p.jump]);

  return (
    <>
      <Toolbar editor={editor} state={p.state} onFocus={() => p.setFocus(true)} />
      <div className="scroller" ref={scroller}>
        <article className="page">
          <div className="ribbon" aria-hidden="true"><div style={{ height: `${p.day * 100}%` }} /></div>
          <Text className="chapter-title" value={p.title} aria-label={t('chapterTitle')} maxLength={300} onCommit={p.onTitle} />
          <EditorContent editor={editor} />
        </article>
      </div>
      {p.focus && <Button className="leave-focus" onClick={() => p.setFocus(false)}>{t('leaveFocus')}</Button>}
    </>
  );
}

function Toolbar({ editor, state, onFocus }: { editor: Editor; state: 'saved' | 'saving' | 'notSaved'; onFocus: () => void }) {
  const { t } = useUi();
  const on = useEditorState({ editor, selector: ({ editor: e }) => ({ bold: e.isActive('bold'), italic: e.isActive('italic'), underline: e.isActive('underline'), strike: e.isActive('strike'), heading: e.isActive('heading'), quote: e.isActive('blockquote'), list: e.isActive('bulletList'), numbered: e.isActive('orderedList'), undo: e.can().undo(), redo: e.can().redo() }) });
  const chain = () => editor.chain().focus();
  const toggles: [IconName & Key, () => void][] = [
    ['bold', () => chain().toggleBold().run()], ['italic', () => chain().toggleItalic().run()], ['underline', () => chain().toggleUnderline().run()], ['strike', () => chain().toggleStrike().run()],
    ['heading', () => chain().toggleHeading({ level: 2 }).run()], ['quote', () => chain().toggleBlockquote().run()], ['list', () => chain().toggleBulletList().run()], ['numbered', () => chain().toggleOrderedList().run()],
  ];
  return (
    <div className="toolbar" role="toolbar" aria-label={t('format')}>
      {toggles.map(([name, act]) => <IconButton key={name} icon={name} label={t(name)} aria-pressed={on[name as keyof typeof on]} onClick={act} />)}
      <IconButton icon="scene" label={t('scene')} onClick={() => chain().setHorizontalRule().run()} />
      <span className="gap" />
      <IconButton icon="undo" label={t('undo')} disabled={!on.undo} onClick={() => chain().undo().run()} /><IconButton icon="redo" label={t('redo')} disabled={!on.redo} onClick={() => chain().redo().run()} />
      <span className={`save-state ${state}`} role="status">{t(state)}</span>
      <Button icon="focus" title="F11" onClick={onFocus}>{t('focus')}</Button>
    </div>
  );
}

export const setFullscreen = (on: boolean) => getCurrentWindow().setFullscreen(on).catch(() => {});
