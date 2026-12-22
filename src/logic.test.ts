import { describe, expect, it } from 'vitest';
import type { ChapterInfo, StoryEvent } from './api';
import { texts } from './i18n';
import { calendar, diff, move, outOfOrder, paragraphs } from './logic';

describe('order', () => {
  it('moves entries and keeps the rest', () => {
    expect(move([1, 2, 3, 4], 0, 2)).toEqual([2, 3, 1, 4]);
    expect(move([1, 2, 3], 2, -5)).toEqual([3, 1, 2]);
    expect(move([1, 2, 3], 9, 0)).toEqual([1, 2, 3]);
  });
  it('marks events that are told out of order', () => {
    const chapters = [{ id: 10 }, { id: 20 }, { id: 30 }] as ChapterInfo[];
    const event = (id: number, chapter: number | null) => ({ id, chapter }) as StoryEvent;
    expect([...outOfOrder([event(1, 20), event(2, 10), event(3, null), event(4, 30)], chapters)]).toEqual([1]);
    expect(outOfOrder([event(1, 10), event(2, 10), event(3, 30)], chapters).size).toBe(0);
  });
});

describe('comparison', () => {
  it('shows moved, removed and added paragraphs', () => {
    expect(diff(['a', 'b', 'c', 'd'], ['a', 'x', 'c', 'd', 'e'])).toEqual([
      { kind: 'same', text: 'a' }, { kind: 'old', text: 'b' }, { kind: 'new', text: 'x' }, { kind: 'same', text: 'c' }, { kind: 'same', text: 'd' }, { kind: 'new', text: 'e' }]);
    expect(diff([], ['a'])).toEqual([{ kind: 'new', text: 'a' }]);
  });
  it('can always be put back together', () => {
    const pick = (n: number) => Array.from({ length: n }, (_, i) => 'abc'[(i * 7 + n) % 3]!);
    for (const [x, y] of [[9, 5], [4, 11], [0, 3], [6, 6]] as const) {
      const lines = diff(pick(x), pick(y));
      expect(lines.filter(l => l.kind !== 'new').map(l => l.text)).toEqual(pick(x));
      expect(lines.filter(l => l.kind !== 'old').map(l => l.text)).toEqual(pick(y));
    }
  });
  it('reads paragraphs inside quotes and lists', () => {
    const p = (text: string) => ({ type: 'paragraph', content: [{ type: 'text', text }] });
    expect(paragraphs(JSON.stringify({ type: 'doc', content: [p('a'), { type: 'horizontalRule' }, { type: 'blockquote', content: [p('b')] }, { type: 'paragraph' }] }))).toEqual(['a', '* * *', 'b']);
  });
});

it('calendar starts on Monday and ends today', () => {
  const weeks = calendar([['2026-12-23', 5]], new Date(2026, 11, 23), 2);
  expect(weeks[0]![0]!.day).toBe('2026-12-14');
  expect(weeks[1]!.map(d => d?.words)).toEqual([0, 0, 5, undefined, undefined, undefined, undefined]);
});

it('both languages use the same placeholders and have no empty text', () => {
  for (const key of Object.keys(texts.en) as (keyof typeof texts.en)[]) {
    const names = (s: string) => [...s.matchAll(/\{\w+\}/g)].map(m => m[0]).sort();
    expect(names(texts.tr[key]), key).toEqual(names(texts.en[key]));
    expect(texts.tr[key].trim() && texts.en[key].trim(), key).toBeTruthy();
  }
});
