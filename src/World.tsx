import { useEffect, useState } from 'react';
import { api, type Entity, type Kind, type Mention } from './api';
import { useUi, type Key } from './i18n';
import { Button, Field, IconButton, Text } from './parts';

const GROUPS: [Kind, Key][] = [['character', 'characters'], ['place', 'places'], ['item', 'items'], ['note', 'notes']];

export function World({ entities, chosen, choose, reload, openChapter }: { entities: Entity[]; chosen: number | null; choose: (id: number | null) => void; reload: () => Promise<void>; openChapter: (id: number) => void }) {
  const { t, run } = useUi();
  const add = (kind: Kind) => run(async () => {
    const names = new Set(entities.map(e => e.name));
    let name = t(kind);
    for (let i = 2; names.has(name); i++) name = `${t(kind)} ${i}`;
    const id = await api.saveEntity({ id: null, kind, name, aliases: [], summary: '', fields: [], notes: '' });
    await reload();
    choose(id);
  });
  const card = entities.find(e => e.id === chosen);
  return (
    <div className="split">
      <aside className="list" aria-label={t('world')}>
        {GROUPS.map(([kind, title]) => (
          <section key={kind} className={kind}><header><h2>{t(title)}</h2><IconButton icon="plus" label={`${t('add')}: ${t(kind)}`} onClick={() => add(kind)} /></header>
            <ul>{entities.filter(e => e.kind === kind).map(e => <li key={e.id}><button type="button" aria-current={e.id === chosen} onClick={() => choose(e.id)}><strong>{e.name}</strong>{e.summary && <small>{e.summary}</small>}</button></li>)}</ul></section>
        ))}
      </aside>
      {card ? <Card key={card.id} card={card} reload={reload} openChapter={openChapter} onDeleted={() => choose(null)} />
        : <div className="empty"><h2>{entities.length ? t('choose') : t('worldEmpty')}</h2><p>{t('worldHint')}</p></div>}
    </div>
  );
}

function Card({ card, reload, openChapter, onDeleted }: { card: Entity; reload: () => Promise<void>; openChapter: (id: number) => void; onDeleted: () => void }) {
  const { t, run, ask } = useUi();
  const [mentions, setMentions] = useState<Mention[] | null>(null);
  const names = [card.name, ...card.aliases].join('\n');
  useEffect(() => { if (card.kind !== 'note') void run(async () => setMentions(await api.mentions(card.id!))); }, [names]);
  const save = (change: Partial<Entity>) => run(async () => { await api.saveEntity({ ...card, ...change }); await reload(); });
  const setField = (i: number, value: [string, string]) => save({ fields: card.fields.map((f, k) => (k === i ? value : f)) });
  return (
    <div className="card-page">
      <article className={`card ${card.kind}`}>
        <Field label={t('name')}>{id => <Text id={id} className="card-name" value={card.name} maxLength={200} onCommit={name => save({ name: name.trim() || card.name })} />}</Field>
        <Field label={t('summary')}>{id => <Text id={id} value={card.summary} maxLength={500} onCommit={summary => save({ summary })} />}</Field>
        {card.kind !== 'note' && <Field label={t('aliases')}>{id => <Text id={id} value={card.aliases.join(', ')} maxLength={500} onCommit={v => save({ aliases: v.split(',').map(x => x.trim()).filter(Boolean) })} />}</Field>}
        <h3>{t('details')}</h3>
        {card.fields.map(([k, v], i) => <div className="pair" key={i}><Text value={k} aria-label={t('detailName')} maxLength={100} onCommit={x => setField(i, [x, v])} /><Text value={v} aria-label={t('detailValue')} maxLength={1000} onCommit={x => setField(i, [k, x])} /><IconButton icon="close" label={`${t('remove')}: ${k}`} onClick={() => save({ fields: card.fields.filter((_, n) => n !== i) })} /></div>)}
        <Button icon="plus" onClick={() => save({ fields: [...card.fields, ['', '']] })}>{t('addDetail')}</Button>
        <Field label={t('notes')}>{id => <Text id={id} area={8} value={card.notes} maxLength={100000} onCommit={notes => save({ notes })} />}</Field>
        <Button kind="danger" icon="trash" onClick={() => run(async () => { if (await ask(t('deleteEntity', { name: card.name }), '', t('remove'))) { await api.deleteEntity(card.id!); onDeleted(); await reload(); } })}>{t('remove')}</Button>
      </article>
      {card.kind !== 'note' && <aside className="occurrences"><h3>{t('occurrences')}</h3>{mentions?.length === 0 ? <p className="muted">{t('nowhere')}</p> : <ul>{mentions?.map(m => <li key={m.chapter}><button type="button" onClick={() => openChapter(m.chapter)}><span>{m.title || t('untitled')}</span><small>{m.count}×</small></button></li>)}</ul>}</aside>}
    </div>
  );
}
