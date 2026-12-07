/**
 * Pure functions behind the bibliography's year strip, topic filter and search, and the "cited on" backlinks. All of it
 * is computed from `CITATIONS` and the pages' own citation lists: nothing here is written by hand.
 */
import type { Citation, CitationId, Topic } from './citations';

export type YearRange = readonly [number, number];

/** The first and last year of a set of works. */
export function yearSpan(works: readonly Pick<Citation, 'year'>[]): YearRange {
  let lo = Infinity;
  let hi = -Infinity;
  for (const w of works) {
    if (w.year < lo) lo = w.year;
    if (w.year > hi) hi = w.year;
  }
  return [lo, hi];
}

/** Works per year across `span`, years without works included as zero. `topic` restricts the count to one topic. */
export function yearCounts(works: readonly Pick<Citation, 'year' | 'topic'>[], span: YearRange, topic?: Topic | null): { year: number; n: number }[] {
  const out: { year: number; n: number }[] = [];
  for (let year = span[0]; year <= span[1]; year++) {
    out.push({ year, n: works.filter((w) => w.year === year && (!topic || w.topic === topic)).length });
  }
  return out;
}

export interface Filter {
  topic: Topic | null;
  range: YearRange | null;
  query: string;
}

const fold = (s: string) => s.normalize('NFD').replace(/[̀-ͯ]/g, '').toLowerCase();

/** Works that pass the topic, the year range and the text search (authors, title, venue or the annotation). */
export function filterWorks<T extends Citation>(works: readonly T[], f: Filter, note?: (id: string) => string | undefined): T[] {
  const q = fold(f.query.trim());
  return works.filter((w) => {
    if (f.topic && w.topic !== f.topic) return false;
    if (f.range && (w.year < f.range[0] || w.year > f.range[1])) return false;
    if (!q) return true;
    return fold(`${w.authors} ${w.title} ${w.venue} ${note?.(w.id) ?? ''}`).includes(q);
  });
}

/** Where a work is cited: the pages that list it, by id and label, in the order given. */
export function citedOn<L extends { id: string; cites: readonly CitationId[] }>(lists: readonly L[]): Map<string, L[]> {
  const out = new Map<string, L[]>();
  for (const item of lists) {
    for (const id of item.cites) {
      const at = out.get(id) ?? [];
      at.push(item);
      out.set(id, at);
    }
  }
  return out;
}

/** The decades a span touches: 1940, 1950, … */
export function decades(span: YearRange): number[] {
  const out: number[] = [];
  for (let d = Math.floor(span[0] / 10) * 10; d <= span[1]; d += 10) out.push(d);
  return out;
}
