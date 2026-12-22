import type { ChapterInfo, StoryEvent } from './api';

/** Moves one entry and returns a new list. */
export function move<T>(list: readonly T[], from: number, to: number): T[] {
  const next = [...list];
  const [item] = next.splice(from, 1);
  if (item !== undefined) next.splice(Math.max(0, Math.min(next.length, to)), 0, item);
  return next;
}

export type DiffLine = { kind: 'same' | 'old' | 'new'; text: string };

/** Paragraph comparison (longest common subsequence). Equal text at both ends is skipped, so long chapters stay fast. */
export function diff(before: string[], after: string[]): DiffLine[] {
  let start = 0;
  while (start < before.length && start < after.length && before[start] === after[start]) start++;
  let end = 0;
  while (end < before.length - start && end < after.length - start && before[before.length - 1 - end] === after[after.length - 1 - end]) end++;
  const a = before.slice(start, before.length - end), b = after.slice(start, after.length - end);
  const same = (text: string): DiffLine => ({ kind: 'same', text });
  const width = b.length + 1;
  const table = new Uint32Array((a.length + 1) * width);
  for (let i = a.length - 1; i >= 0; i--)
    for (let j = b.length - 1; j >= 0; j--) table[i * width + j] = a[i] === b[j] ? table[(i + 1) * width + j + 1]! + 1 : Math.max(table[(i + 1) * width + j]!, table[i * width + j + 1]!);
  const middle: DiffLine[] = [];
  let i = 0, j = 0;
  while (i < a.length || j < b.length) {
    if (i < a.length && j < b.length && a[i] === b[j]) { middle.push(same(a[i]!)); i++; j++; }
    else if (i < a.length && (j === b.length || table[(i + 1) * width + j]! >= table[i * width + j + 1]!)) middle.push({ kind: 'old', text: a[i++]! });
    else middle.push({ kind: 'new', text: b[j++]! });
  }
  return [...before.slice(0, start).map(same), ...middle, ...before.slice(before.length - end).map(same)];
}

type Node = { type: string; text?: string; content?: Node[] };
/** Paragraphs of a chapter as plain text. */
export function paragraphs(doc: string): string[] {
  const out: string[] = [];
  const text = (n: Node): string => n.text ?? (n.type === 'hardBreak' ? '\n' : (n.content ?? []).map(text).join(''));
  const walk = (n: Node) => {
    if (n.type === 'paragraph' || n.type === 'heading') out.push(text(n));
    else if (n.type === 'horizontalRule') out.push('* * *');
    else n.content?.forEach(walk);
  };
  walk(JSON.parse(doc) as Node);
  return out.filter(x => x.trim());
}

/** Events that a chapter tells although a later chapter already told something that happened before them. */
export function outOfOrder(events: readonly StoryEvent[], chapters: readonly ChapterInfo[]): Set<number> {
  const number = new Map(chapters.map((c, i) => [c.id, i]));
  const told = events.map(e => (e.chapter === null ? undefined : number.get(e.chapter)));
  const out = new Set<number>();
  // An event is out of order if some later event of the story is told in an earlier chapter.
  told.forEach((n, i) => { if (n !== undefined && told.slice(i + 1).some(m => m !== undefined && m < n)) out.add(events[i]!.id!); });
  return out;
}

/** The last `weeks` weeks as columns from Monday to Sunday; days in the future are null. */
export function calendar(days: readonly [string, number][], today: Date, weeks: number): ({ day: string; words: number } | null)[][] {
  const words = new Map(days);
  const iso = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
  const monday = new Date(today.getFullYear(), today.getMonth(), today.getDate() - ((today.getDay() + 6) % 7) - (weeks - 1) * 7);
  return Array.from({ length: weeks }, (_, w) => Array.from({ length: 7 }, (_, d) => {
    const date = new Date(monday.getFullYear(), monday.getMonth(), monday.getDate() + w * 7 + d);
    return date > today ? null : { day: iso(date), words: words.get(iso(date)) ?? 0 };
  }));
}
