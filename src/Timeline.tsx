import { useState } from 'react';
import { api, type ChapterInfo, type Entity, type StoryEvent } from './api';
import { useUi } from './i18n';
import { outOfOrder } from './logic';
import { Button, Dialog, Field, IconButton, Sortable } from './parts';

export function Timeline({ events, chapters, entities, reload, openChapter }: { events: StoryEvent[]; chapters: ChapterInfo[]; entities: Entity[]; reload: () => Promise<void>; openChapter: (id: number) => void }) {
  const { t, run, ask } = useUi();
  const [editing, setEditing] = useState<StoryEvent | null>(null);
  const odd = outOfOrder(events, chapters);
  const number = (id: number) => chapters.findIndex(c => c.id === id) + 1;
  return (
    <div className="timeline">
      <header><div><h1>{t('timeline')}</h1><p className="muted">{t('timelineHint')}</p></div><Button kind="primary" icon="plus" onClick={() => setEditing({ id: null, title: '', moment: '', description: '', chapter: null, entities: [] })}>{t('newEvent')}</Button></header>
      {!events.length && <div className="empty"><h2>{t('timelineEmpty')}</h2></div>}
      <Sortable items={events} className="events" onOrder={list => run(async () => { await api.orderEvents(list.map(e => e.id!)); await reload(); })} render={e => (
        <article tabIndex={0} aria-label={e.title}>
          <div className="moment">{e.moment}</div>
          {e.chapter !== null ? <button type="button" className={`knot ${odd.has(e.id!) ? 'odd' : ''}`} title={`${t('chapter')} ${number(e.chapter)}: ${chapters.find(c => c.id === e.chapter)?.title ?? ''}${odd.has(e.id!) ? `. ${t('flashback')}` : ''}`} onClick={() => openChapter(e.chapter!)}>{number(e.chapter)}</button> : <span className="knot none" title={t('noChapter')} />}
          <div className="what"><h2>{e.title}</h2>{odd.has(e.id!) && <span className="tag">{t('flashback')}</span>}{e.description && <p>{e.description}</p>}<p className="muted">{e.entities.map(id => entities.find(x => x.id === id)?.name).filter(Boolean).join(', ')}</p></div>
          <div className="actions"><IconButton icon="edit" label={`${t('edit')}: ${e.title}`} onClick={() => setEditing(e)} /><IconButton icon="trash" label={`${t('remove')}: ${e.title}`} onClick={() => run(async () => { if (await ask(t('deleteEvent'), e.title, t('remove'))) { await api.deleteEvent(e.id!); await reload(); } })} /></div>
        </article>)} />
      {editing && <EventForm event={editing} chapters={chapters} entities={entities.filter(e => e.kind !== 'note')} onClose={() => setEditing(null)} onSave={e => run(async () => { await api.saveEvent(e); setEditing(null); await reload(); })} />}
    </div>
  );
}

function EventForm({ event, chapters, entities, onClose, onSave }: { event: StoryEvent; chapters: ChapterInfo[]; entities: Entity[]; onClose: () => void; onSave: (e: StoryEvent) => void }) {
  const { t } = useUi();
  const [e, set] = useState(event);
  return (
    <Dialog title={event.id === null ? t('newEvent') : t('edit')} onClose={onClose}>
      <form onSubmit={x => { x.preventDefault(); if (e.title.trim()) onSave({ ...e, title: e.title.trim() }); }}>
        <Field label={t('eventTitle')}>{id => <input id={id} type="text" autoFocus required maxLength={300} value={e.title} onChange={x => set({ ...e, title: x.target.value })} />}</Field>
        <Field label={t('moment')}>{id => <input id={id} type="text" maxLength={200} placeholder={t('momentHint')} value={e.moment} onChange={x => set({ ...e, moment: x.target.value })} />}</Field>
        <Field label={t('chapter')}>{id => <select id={id} value={e.chapter ?? ''} onChange={x => set({ ...e, chapter: x.target.value ? Number(x.target.value) : null })}><option value="">{t('noChapter')}</option>{chapters.map((c, i) => <option key={c.id} value={c.id}>{i + 1}. {c.title}</option>)}</select>}</Field>
        <Field label={t('description')}>{id => <textarea id={id} rows={3} maxLength={5000} value={e.description} onChange={x => set({ ...e, description: x.target.value })} />}</Field>
        {entities.length > 0 && <fieldset className="checks"><legend>{t('whoWhere')}</legend>{entities.map(n => <label key={n.id}><input type="checkbox" checked={e.entities.includes(n.id!)} onChange={x => set({ ...e, entities: x.target.checked ? [...e.entities, n.id!] : e.entities.filter(i => i !== n.id) })} />{n.name}</label>)}</fieldset>}
        <div className="actions end"><Button onClick={onClose}>{t('cancel')}</Button><Button kind="primary" type="submit" disabled={!e.title.trim()}>{t('save')}</Button></div>
      </form>
    </Dialog>
  );
}
