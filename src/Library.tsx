import { open, save } from '@tauri-apps/plugin-dialog';
import { useState } from 'react';
import { api, type Info, type Opened, type Settings } from './api';
import { useUi } from './i18n';
import { Button, Dialog, Field, IconButton } from './parts';

const FILTER = [{ name: 'StoryForge', extensions: ['storyforge'] }];
const fileName = (title: string) => title.replace(/[<>:"/\\|?*\u0000-\u001f]/g, ' ').trim().replace(/[. ]+$/, '') || 'book';
/** The same title always gets the same cloth. */
const cloth = (title: string) => [...title].reduce((h, c) => (h * 31 + c.codePointAt(0)!) >>> 0, 7) % 6;

export function Library({ settings, onOpen, onForget }: { settings: Settings; onOpen: (work: () => Promise<Opened>) => void; onForget: (path: string) => void }) {
  const { t, language } = useUi();
  const [creating, setCreating] = useState(false);
  const choose = async () => { const path = await open({ filters: FILTER, multiple: false }); if (path) onOpen(() => api.open(path)); };
  const sample = async () => { const path = await save({ filters: FILTER, defaultPath: language === 'tr' ? 'Deniz Feneri Defteri.storyforge' : 'The Lighthouse Ledger.storyforge' }); if (path) onOpen(() => api.sample(path, language === 'tr')); };
  return (
    <main className="library">
      <header><h1>{t('library')}</h1><div className="actions"><Button onClick={sample}>{t('sample')}</Button><Button icon="open" onClick={choose}>{t('openBook')}</Button><Button icon="plus" kind="primary" onClick={() => setCreating(true)}>{t('newBook')}</Button></div></header>
      {settings.recent.length === 0 ? <div className="empty"><h2>{t('shelfEmpty')}</h2><p>{t('shelfHint')}</p></div> : (
        <ul className="shelf">
          {settings.recent.map(b => (
            <li key={b.path} style={{ '--rise': `${Math.min(70, Math.sqrt(b.words) / 5)}px`, '--thick': `${Math.min(50, Math.sqrt(b.words) / 8)}px` } as React.CSSProperties}>
              <button type="button" className={`spine cloth-${cloth(b.title)}`} disabled={b.missing} onClick={() => onOpen(() => api.open(b.path))} title={b.path}><span>{b.title}</span></button>
              <p>{b.missing ? t('missing') : t('wordsShort', { n: b.words })}</p>
              <IconButton icon="close" label={`${t('forget')}: ${b.title}`} onClick={() => onForget(b.path)} />
            </li>
          ))}
        </ul>
      )}
      {creating && <NewBook onClose={() => setCreating(false)} onCreate={async info => {
        const path = await save({ filters: FILTER, defaultPath: `${fileName(info.title)}.storyforge` });
        if (path) { setCreating(false); onOpen(() => api.create(path, info)); }
      }} />}
    </main>
  );
}

function NewBook({ onClose, onCreate }: { onClose: () => void; onCreate: (info: Info) => void }) {
  const { t, language } = useUi();
  const [info, setInfo] = useState<Info>({ title: '', author: '', language, bookGoal: 80000, dailyGoal: 500, notes: '' });
  return (
    <Dialog title={t('newBook')} onClose={onClose}>
      <form onSubmit={e => { e.preventDefault(); if (info.title.trim()) onCreate({ ...info, title: info.title.trim() }); }}>
        <Field label={t('title')}>{id => <input id={id} type="text" autoFocus required maxLength={300} value={info.title} onChange={e => setInfo({ ...info, title: e.target.value })} />}</Field>
        <Field label={t('author')}>{id => <input id={id} type="text" maxLength={300} value={info.author} onChange={e => setInfo({ ...info, author: e.target.value })} />}</Field>
        <Field label={t('bookLanguage')}>{id => <select id={id} value={info.language} onChange={e => setInfo({ ...info, language: e.target.value as Info['language'] })}><option value="en">English</option><option value="tr">Türkçe</option></select>}</Field>
        <div className="actions end"><Button onClick={onClose}>{t('cancel')}</Button><Button kind="primary" type="submit" disabled={!info.title.trim()}>{t('create')}</Button></div>
      </form>
    </Dialog>
  );
}
