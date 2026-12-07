/**
 * The academy's history, read from the archive rather than written beside it.
 *
 * Every number on /rmh-research/academy comes from here: the year each author
 * joined, the year each field published its first paper, how many papers each
 * year added, how many of that year's citations crossed a field, and the
 * year's most resonant paper. The catalogue is curated fiction (types.ts); this
 * module only counts it, so the chronicle can never disagree with the archive.
 */
import { AUTHORS, PAPERS, byResonance, referencesOf } from './catalog';
import { FIELDS } from './fields';
import type { FieldId, Paper } from './types';

export interface ChronicleYear {
  year: number;
  /** Papers published that year. */
  papers: number;
  /** Papers published up to and including that year. */
  total: number;
  /** Authors whose `since` is that year. */
  joined: number;
  /** Fields whose first paper appeared that year, in display order. */
  opened: FieldId[];
  /** References made that year by a paper to a paper in another field. */
  crossings: number;
  /** References made that year in all. */
  references: number;
  /** The year's most resonant paper, if it published any. */
  lead: Paper | null;
}

/** First year of the chronicle: the earlier of the first appointment and the first paper. */
function firstYear(): number {
  const years = [...AUTHORS.map((a) => a.since), ...PAPERS.map((p) => p.year)];
  return years.length ? Math.min(...years) : new Date().getFullYear();
}

function lastYear(): number {
  const years = PAPERS.map((p) => p.year);
  return years.length ? Math.max(...years) : firstYear();
}

/** One row per year from the first appointment to the latest paper, with no gaps. */
export function chronicle(): ChronicleYear[] {
  const from = firstYear();
  const to = lastYear();
  const opened = new Map<FieldId, number>();
  for (const f of FIELDS) {
    const years = PAPERS.filter((p) => p.field === f.id).map((p) => p.year);
    if (years.length) opened.set(f.id, Math.min(...years));
  }
  let total = 0;
  return Array.from({ length: to - from + 1 }, (_, i) => {
    const year = from + i;
    const ofYear = PAPERS.filter((p) => p.year === year);
    total += ofYear.length;
    let crossings = 0;
    let references = 0;
    for (const p of ofYear) {
      for (const r of referencesOf(p)) {
        references++;
        if (r.field !== p.field) crossings++;
      }
    }
    return {
      year,
      papers: ofYear.length,
      total,
      joined: AUTHORS.filter((a) => a.since === year).length,
      opened: FIELDS.filter((f) => opened.get(f.id) === year).map((f) => f.id),
      crossings,
      references,
      lead: ofYear.length ? [...ofYear].sort(byResonance)[0]! : null,
    };
  });
}

/** The chronicle grouped by decade-ish eras for the hall of plates: first appointments, the archive, the present. */
export function eras(rows: readonly ChronicleYear[] = chronicle()): { from: number; to: number; rows: ChronicleYear[] }[] {
  const firstPaper = rows.find((r) => r.papers > 0)?.year;
  if (firstPaper === undefined) return rows.length ? [{ from: rows[0]!.year, to: rows[rows.length - 1]!.year, rows: [...rows] }] : [];
  const out: { from: number; to: number; rows: ChronicleYear[] }[] = [];
  const before = rows.filter((r) => r.year < firstPaper);
  if (before.length) out.push({ from: before[0]!.year, to: before[before.length - 1]!.year, rows: before });
  const after = rows.filter((r) => r.year >= firstPaper);
  for (let i = 0; i < after.length; i += 4) {
    const chunk = after.slice(i, i + 4);
    out.push({ from: chunk[0]!.year, to: chunk[chunk.length - 1]!.year, rows: chunk });
  }
  return out;
}
