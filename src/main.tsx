import { getCurrentWindow } from '@tauri-apps/api/window';
import { StrictMode, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { api, type ChapterInfo, type Entity, type Info, type Opened, type Progress, type Settings, type StoryEvent } from './api';
import { explain, translate, UiContext, useUi, type Key, type Language, type Ui } from './i18n';
import { Library } from './Library';
import { Goals, Publish, Search, SettingsPage } from './Pages';
import { Button, Dialog, Icon, IconButton, type IconName } from './parts';
import { Timeline } from './Timeline';
import { World } from './World';
import { setFullscreen, Write, type Jump } from './Write';
import './style.css';

type View = 'write' | 'world' | 'timeline' | 'search' | 'goals' | 'publish' | 'settings';
const VIEWS: View[] = ['write', 'world', 'timeline', 'search', 'goals', 'publish', 'settings'];
type Question = { title: string; text: string; yes: string; answer: (yes: boolean) => void };

function App({ first }: { first: Settings }) {
  const [settings, setSettings] = useState(first);
  const [book, setBook] = useState<Opened | null>(null);
  const [showSettings, setShowSettings] = useState(false);
  const [notes, setNotes] = useState<{ id: number; text: string; bad: boolean }[]>([]);
  const [question, setQuestion] = useState<Question | null>(null);
  const [guide, setGuide] = useState(first.guideDone ? 0 : 1);
  const flush = useRef<(() => Promise<void>) | null>(null);
  const language: Language = settings.language ?? (navigator.language.startsWith('tr') ? 'tr' : 'en');
  const t = useMemo(() => translate(language), [language]);

  const ui = useMemo<Ui>(() => {
    let id = 0;
    const say = (text: string, bad = false) => { const note = { id: Date.now() + id++, text, bad }; setNotes(n => [...n.slice(-3), note]); setTimeout(() => setNotes(n => n.filter(x => x !== note)), bad ? 12000 : 5000); };
    return {
      t, language, say,
      run: async work => { try { return await work(); } catch (e) { say(explain(t, e), true); if (e instanceof Error) console.error(e); return undefined; } },
      ask: (title, text, yes) => new Promise(answer => setQuestion({ title, text, yes, answer })),
    };
  }, [t, language]);

  useEffect(() => {
    const dark = matchMedia('(prefers-color-scheme: dark)');
    const apply = () => { const theme = settings.theme === 'light' || settings.theme === 'dark' ? settings.theme : dark.matches ? 'dark' : 'light'; document.documentElement.dataset.theme = theme; getCurrentWindow().setTheme(settings.theme === theme ? theme : null).catch(() => {}); };
    apply();
    dark.addEventListener('change', apply);
    return () => dark.removeEventListener('change', apply);
  }, [settings.theme]);
  useEffect(() => { document.documentElement.lang = language; document.documentElement.style.setProperty('--text-size', `${settings.fontSize ?? 19}px`); }, [language, settings.fontSize]);
  useEffect(() => { getCurrentWindow().setTitle(book ? `${book.info.title} — StoryForge` : 'StoryForge').catch(() => {}); }, [book]);
  // Closing waits for the last words. If they cannot be saved, the writer decides.
  useEffect(() => {
    const off = getCurrentWindow().onCloseRequested(async e => {
      try { (document.activeElement as HTMLElement | null)?.blur(); await flush.current?.(); }
      catch (error) { e.preventDefault(); ui.say(explain(t, error), true); if (await ui.ask(t('notSaved'), explain(t, error), t('close'))) await getCurrentWindow().destroy(); }
    });
    return () => { void off.then(f => f()); };
  }, [ui]);

  const set = useCallback(<K extends keyof Settings>(key: K, value: Settings[K]) => { setSettings(s => ({ ...s, [key]: value })); void ui.run(() => api.setSetting(key, value)); }, [ui]);
  const remember = useCallback((path: string, title: string, words: number) => setSettings(s => {
    const recent = [{ path, title, words }, ...s.recent.filter(r => r.path !== path)].slice(0, 24);
    void api.setSetting('recent', recent);
    return { ...s, recent };
  }), []);

  const openBook = (work: () => Promise<Opened>) => ui.run(async () => { const opened = await work(); if (opened.backupError) ui.say(t('backupFailed'), true); setBook(opened); });
  const finishGuide = () => { setGuide(0); set('guideDone', true); };

  return (
    <UiContext.Provider value={ui}>
      {book ? <Workspace key={book.path} book={book} settings={settings} set={set} flush={flush} remember={remember} onClose={() => ui.run(async () => { await flush.current?.(); await api.close(); setBook(null); })} />
        : showSettings ? <main className="alone"><Button icon="back" onClick={() => setShowSettings(false)}>{t('library')}</Button><SettingsPage settings={settings} set={set} language={language} /></main>
          : <><Library settings={settings} onOpen={openBook} onForget={path => set('recent', settings.recent.filter(r => r.path !== path))} /><IconButton className="corner" icon="settings" label={t('settings')} onClick={() => setShowSettings(true)} /></>}
      {question && <Dialog title={question.title} onClose={() => { question.answer(false); setQuestion(null); }}><p>{question.text}</p><div className="actions end"><Button onClick={() => { question.answer(false); setQuestion(null); }}>{t('cancel')}</Button><Button kind="danger" onClick={() => { question.answer(true); setQuestion(null); }}>{question.yes}</Button></div></Dialog>}
      {guide > 0 && <Dialog title={t(`guide${guide}` as Key)} onClose={finishGuide}><p>{t(`guide${guide}Text` as Key)}</p><div className="actions end"><span className="muted">{guide} / 3</span>{guide < 3 && <Button onClick={finishGuide}>{t('close')}</Button>}<Button kind="primary" onClick={() => (guide === 3 ? finishGuide() : setGuide(guide + 1))}>{t(guide === 3 ? 'start' : 'next')}</Button></div></Dialog>}
      <div className="notes" role="status">{notes.map(n => <div key={n.id} className={n.bad ? 'bad' : ''}><span>{n.text}</span><IconButton icon="close" label={t('close')} onClick={() => setNotes(x => x.filter(y => y !== n))} /></div>)}</div>
    </UiContext.Provider>
  );
}

type WorkspaceProps = { book: Opened; settings: Settings; set: <K extends keyof Settings>(k: K, v: Settings[K]) => void; flush: React.RefObject<(() => Promise<void>) | null>; remember: (path: string, title: string, words: number) => void; onClose: () => void };

function Workspace({ book, settings, set, flush, remember, onClose }: WorkspaceProps) {
  const ui = useUi();
  const { t, run, language } = ui;
  const [view, setView] = useState<View>('write');
  const [info, setInfoState] = useState<Info>(book.info);
  const [data, setData] = useState<{ chapters: ChapterInfo[]; entities: Entity[]; events: StoryEvent[] } | null>(null);
  const [progress, setProgress] = useState<Progress | null>(null);
  const [current, setCurrent] = useState<number | null>(null);
  const [entity, setEntity] = useState<number | null>(null);
  const [jump, setJump] = useState<Jump | null>(null);
  const [focus, setFocusState] = useState(false);

  const reload = useCallback(async () => {
    const [chapters, entities, events, now] = await Promise.all([api.chapters(), api.entities(), api.events(), api.progress()]);
    setData({ chapters, entities, events });
    setProgress(now);
    setCurrent(c => (chapters.some(x => x.id === c) ? c : chapters[0]?.id ?? null));
  }, []);
  useEffect(() => { void run(reload); }, []);
  useEffect(() => { if (progress) remember(book.path, info.title, progress.total); }, [info.title, progress?.total]);

  const setFocus = useCallback((on: boolean) => { setFocusState(on); void setFullscreen(on); }, []);
  const show = useCallback((v: View) => run(async () => { await flush.current?.(); if (v !== 'write') setJump(null); setView(v); }), [run]);
  const setInfo = (next: Info) => run(async () => { await api.setInfo(next); setInfoState(next); setProgress(await api.progress()); });
  const openChapter = (id: number) => { setJump(null); setCurrent(id); setView('write'); };
  const jumpTo = (to: Jump) => { setCurrent(to.chapter); setJump(to); setView('write'); };

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (document.querySelector('dialog[open]')) return;
      if (e.key === 'F11' && view === 'write') setFocus(!focus);
      else if (e.key === 'Escape' && focus) setFocus(false);
      else if (e.ctrlKey && !e.altKey && !e.shiftKey && e.key >= '1' && e.key <= '7') void show(VIEWS[Number(e.key) - 1]!);
      else if (e.ctrlKey && e.shiftKey && e.key.toLowerCase() === 'f') void show('search');
      else if (e.ctrlKey && e.key.toLowerCase() === 's') void run(async () => flush.current?.());
      else return;
      e.preventDefault();
    };
    document.addEventListener('keydown', key);
    return () => document.removeEventListener('keydown', key);
  }, [focus, view, show, setFocus]);

  if (!data || !progress) return null;
  return (
    <div className={`workspace ${focus ? 'focus' : ''}`}>
      <nav className="rail">
        <IconButton icon="book" label={t('back')} onClick={onClose} />
        {VIEWS.map((v, i) => <button key={v} type="button" aria-current={v === view ? 'page' : undefined} title={`Ctrl+${i + 1}`} onClick={() => show(v)}><Icon name={v as IconName} /><span>{t(v)}</span></button>)}
      </nav>
      <main>
        {view === 'write' && <Write info={info} chapters={data.chapters} entities={data.entities} current={current} jump={jump} progress={progress} focus={focus} flush={flush} setFocus={setFocus} choose={id => { setJump(null); setCurrent(id); }} reload={reload} setProgress={setProgress} openEntity={id => { setEntity(id); void show('world'); }} />}
        {view === 'world' && <World entities={data.entities} chosen={entity} choose={setEntity} reload={reload} openChapter={openChapter} />}
        {view === 'timeline' && <Timeline events={data.events} chapters={data.chapters} entities={data.entities} reload={reload} openChapter={openChapter} />}
        {view === 'search' && <Search jump={jumpTo} />}
        {view === 'goals' && <Goals progress={progress} info={info} setInfo={setInfo} />}
        {view === 'publish' && <Publish info={info} setInfo={setInfo} chapters={data.chapters} reload={reload} />}
        {view === 'settings' && <SettingsPage settings={settings} set={set} language={language} />}
      </main>
    </div>
  );
}

const root = createRoot(document.getElementById('root')!);
void api.settings().then(s => root.render(<StrictMode><App first={{ ...s, recent: s.recent ?? [] }} /></StrictMode>));
