import { open, save } from '@tauri-apps/plugin-dialog';
import { useEffect, useState } from 'react';
import { api, type ChapterInfo, type Format, type Hit, type Info, type Progress, type Settings } from './api';
import { useUi, type Key, type Language } from './i18n';
import { calendar } from './logic';
import { Button, Field, Text } from './parts';
import type { Jump } from './Write';

export function Search({ jump }: { jump: (to: Jump) => void }) {
  const { t, run } = useUi();
  const [query, setQuery] = useState('');
  const [found, setFound] = useState<{ q: string; hits: Hit[] } | null>(null);
  useEffect(() => {
    const q = query.trim();
    if (q.length < 2) { setFound(null); return; }
    const timer = setTimeout(() => void run(async () => setFound({ q, hits: await api.search(q) })), 200);
    return () => clearTimeout(timer);
  }, [query]);
  return (
    <div className="column">
      <h1>{t('search')}</h1>
      <Field label={t('searchBook')} hint={t('searchHint')}>{id => <input id={id} type="search" autoFocus value={query} onChange={e => setQuery(e.target.value)} />}</Field>
      <p role="status" className="muted">{found && (found.hits.length === 0 ? t('noHits', { q: found.q }) : t(found.hits.length === 300 ? 'hitsMax' : 'hits', { n: found.hits.length }))}</p>
      <ul className="hits">{found?.hits.map(h => <li key={`${h.chapter}-${h.index}`}><button type="button" onClick={() => jump({ chapter: h.chapter, range: h.range })}><small>{h.title || t('untitled')}</small><span>{h.before}<mark>{h.hit}</mark>{h.after}</span></button></li>)}</ul>
    </div>
  );
}

const WEEKS = 12;
export function Goals({ progress, info, setInfo }: { progress: Progress; info: Info; setInfo: (i: Info) => void }) {
  const { t, language } = useUi();
  const number = (key: 'dailyGoal' | 'bookGoal', max: number) => (id: string) => <input id={id} type="number" min={1} max={max} defaultValue={info[key]} onBlur={e => { const v = Math.round(Number(e.target.value)); if (v >= 1 && v <= max) { if (v !== info[key]) setInfo({ ...info, [key]: v }); } else e.target.value = String(info[key]); }} />;
  const bar = (n: number, goal: number, label: string) => <div className="goal"><h2>{label}</h2><p><strong>{n.toLocaleString(language)}</strong></p><div className="bar" role="progressbar" aria-label={label} aria-valuemin={0} aria-valuemax={goal} aria-valuenow={Math.max(0, Math.min(n, goal))}><div style={{ width: `${Math.min(100, Math.max(0, n) / goal * 100)}%` }} /></div><p className="muted">{n >= goal ? t('goalReached') : t('ofGoal', { n, goal })}</p></div>;
  const day = (iso: string) => new Date(`${iso}T12:00`).toLocaleDateString(language, { day: 'numeric', month: 'long' });
  return (
    <div className="column">
      <h1>{t('goals')}</h1>
      <div className="goal-row">{bar(progress.today, info.dailyGoal, t('today'))}{bar(progress.total, info.bookGoal, t('wholeBook'))}<div className="goal"><h2>{t('streak')}</h2><p><strong>{progress.streak}</strong></p></div></div>
      <h2>{t('lastWeeks')}</h2>
      <div className="calendar" role="img" aria-label={progress.days.slice(-14).map(([d, n]) => t('dayWords', { day: day(d), n })).join('; ') || t('lastWeeks')}>
        {calendar(progress.days, new Date(), WEEKS).map((week, i) => <div key={i}>{week.map((d, k) => d ? <span key={k} title={t('dayWords', { day: day(d.day), n: d.words })} data-level={d.words <= 0 ? 0 : d.words >= info.dailyGoal ? 3 : d.words * 2 >= info.dailyGoal ? 2 : 1} /> : <span key={k} className="future" />)}</div>)}
      </div>
      <div className="two"><Field label={t('dailyGoal')}>{number('dailyGoal', 100_000)}</Field><Field label={t('bookGoal')}>{number('bookGoal', 10_000_000)}</Field></div>
    </div>
  );
}

const FORMATS: [Format, string, string, Key][] = [['epub', 'EPUB 3', 'epub', 'epubText'], ['markdown', 'Markdown', 'md', 'markdownText'], ['text', 'TXT', 'txt', 'plainText']];
export function Publish({ info, setInfo, chapters, reload }: { info: Info; setInfo: (i: Info) => void; chapters: ChapterInfo[]; reload: () => Promise<void> }) {
  const { t, run, say } = useUi();
  const send = (format: Format, name: string, extension: string) => run(async () => {
    const path = await save({ defaultPath: `${info.title.replace(/[<>:"/\\|?*]/g, ' ').trim()}.${extension}`, filters: [{ name, extensions: [extension] }] });
    if (path) { await api.exportBook(format, path); say(t('exported', { path })); }
  });
  return (
    <div className="column">
      <h1>{t('publish')}</h1>
      <p>{t('publishText', { n: chapters.length, open: chapters.filter(c => c.status !== 'final').length })}</p>
      <ul className="rows">{FORMATS.map(([f, name, extension, about]) => <li key={f}><div><strong>{name}</strong><small>{t(about)}</small></div><Button kind={f === 'epub' ? 'primary' : undefined} disabled={!chapters.length} aria-label={`${t('export')}: ${name}`} onClick={() => send(f, name, extension)}>{t('export')}</Button></li>)}</ul>
      <h2>{t('bookDetails')}</h2>
      <Field label={t('title')}>{id => <Text id={id} value={info.title} maxLength={300} onCommit={title => title.trim() && setInfo({ ...info, title: title.trim() })} />}</Field>
      <Field label={t('author')}>{id => <Text id={id} value={info.author} maxLength={300} onCommit={author => setInfo({ ...info, author: author.trim() })} />}</Field>
      <Field label={t('bookLanguage')}>{id => <select id={id} value={info.language} onChange={e => setInfo({ ...info, language: e.target.value as Info['language'] })}><option value="en">English</option><option value="tr">Türkçe</option></select>}</Field>
      <Field label={t('bookNotes')}>{id => <Text id={id} area={5} value={info.notes} maxLength={100000} onCommit={notes => setInfo({ ...info, notes })} />}</Field>
      <h2>{t('importText')}</h2>
      <p className="muted">{t('importHint')}</p>
      <Button icon="open" onClick={() => run(async () => { const path = await open({ filters: [{ name: 'Markdown, TXT', extensions: ['md', 'markdown', 'txt'] }], multiple: false }); if (path) { const n = await api.importText(path, t('untitled')); await reload(); say(t('imported', { n })); } })}>{t('openBook')}</Button>
    </div>
  );
}

export function SettingsPage({ settings, set, language }: { settings: Settings; set: <K extends keyof Settings>(k: K, v: Settings[K]) => void; language: Language }) {
  const { t } = useUi();
  return (
    <div className="column">
      <h1>{t('settings')}</h1>
      <Field label={t('appLanguage')}>{id => <select id={id} value={language} onChange={e => set('language', e.target.value as Language)}><option value="en">English</option><option value="tr">Türkçe</option></select>}</Field>
      <Field label={t('theme')}>{id => <select id={id} value={settings.theme ?? 'auto'} onChange={e => set('theme', e.target.value as Settings['theme'])}>{(['auto', 'light', 'dark'] as const).map(x => <option key={x} value={x}>{t(x)}</option>)}</select>}</Field>
      <Field label={t('fontSize')}>{id => <input id={id} type="range" min={15} max={26} value={settings.fontSize ?? 19} onChange={e => set('fontSize', Number(e.target.value))} />}</Field>
      <p className="specimen" style={{ fontSize: settings.fontSize ?? 19 }}>Aa Ğğ Iı İi Şş</p>
      <p>{t('local')}</p><p className="muted">{t('version', { v: settings.version })}</p>
    </div>
  );
}
