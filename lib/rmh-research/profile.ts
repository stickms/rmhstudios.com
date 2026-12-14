/**
 * Profile facts (PR3 F4): arithmetic over a researcher's OpenAlex record, nothing inferred. Pure and client-safe.
 *
 * The field mix counts topic assignments, not papers: OpenAlex lists each researcher's topics with how many of their
 * works carry each, and a work can carry up to three topics, so the counts add up to more than the works. The page
 * says so beside the mix. None of it is a judgement of the researcher.
 */
import { fieldById } from './scholar/fields';
import type { DomainId, FieldRef, YearCount } from './scholar/types';

export interface MixRow {
  fieldId: number;
  name: string;
  domainId: DomainId | null;
  /** Topic assignments in this field, summed over the researcher's topics. */
  count: number;
  /** count over the total, 0 to 1. */
  share: number;
}

/** Topic counts summed per field, largest first (ties by field id). Topics without a field are left out. */
export function fieldMix(topics: readonly { count: number; field: FieldRef | null }[]): MixRow[] {
  const by = new Map<number, { name: string; count: number }>();
  for (const tp of topics) {
    if (!tp.field || !(tp.count > 0)) continue;
    const had = by.get(tp.field.id);
    by.set(tp.field.id, { name: had?.name ?? tp.field.name, count: (had?.count ?? 0) + tp.count });
  }
  const total = [...by.values()].reduce((s, r) => s + r.count, 0);
  return [...by.entries()]
    .map(([fieldId, r]) => ({ fieldId, name: r.name, domainId: fieldById(fieldId)?.domain ?? null, count: r.count, share: total ? r.count / total : 0 }))
    .sort((a, b) => b.count - a.count || a.fieldId - b.fieldId);
}

/**
 * How evenly the mix is spread: the Shannon entropy of the shares divided by its most (ln of the number of fields),
 * so 0 is all in one field and 1 is an even split, whatever the number of fields.
 */
export function spread(mix: readonly MixRow[]): { fields: number; entropy: number } {
  const fields = mix.length;
  if (fields < 2) return { fields, entropy: 0 };
  let h = 0;
  for (const r of mix) if (r.share > 0) h -= r.share * Math.log(r.share);
  return { fields, entropy: Math.min(1, Math.max(0, h / Math.log(fields))) };
}

/** The first and last year with at least one work, from OpenAlex's counts by year. */
export function careerSpan(worksByYear: readonly YearCount[]): { from: number; to: number } | null {
  const years = worksByYear.filter((y) => y.count > 0).map((y) => y.year);
  if (!years.length) return null;
  return { from: Math.min(...years), to: Math.max(...years) };
}

/** Years collapsed into runs, oldest first: [1989, 1990, 1991, 2030] gives [{1989, 1991}, {2030, 2030}]. */
export function yearRuns(years: readonly number[]): { from: number; to: number }[] {
  const sorted = [...new Set(years.filter((y) => Number.isInteger(y)))].sort((a, b) => a - b);
  const out: { from: number; to: number }[] = [];
  for (const y of sorted) {
    const last = out.at(-1);
    if (last && y === last.to + 1) last.to = y;
    else out.push({ from: y, to: y });
  }
  return out;
}

/** Runs as words: "1989–1991, 2030". The en dash is the range sign, not punctuation. */
export function runsText(runs: readonly { from: number; to: number }[]): string {
  return runs.map((r) => (r.from === r.to ? String(r.from) : `${r.from}–${r.to}`)).join(', ');
}
