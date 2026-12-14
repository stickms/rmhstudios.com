/**
 * The joined list's order, explainable in one sentence: a paper scores on how many of the reader's words its title
 * holds, how high each index ranked it, and its citations per year; errata and retracted papers sink, and records that
 * hold few of the reader's words drop out. Pure.
 *
 *   score = 0.5 match + 0.3 fusion + 0.2 impact - penalty
 */
import { kindFromOpenAlex, paratextTitle, fieldOfArxivCategory } from './candidate';
import { foundOf, stems, type Cluster } from './merge';
import { LIFE_FIELDS } from './plan';
import { fold, stem, words } from './query';
import type { TypeFilter } from '../sources';
import type { WorkSort, WorkSummary } from '../types';

export interface RankContext {
  terms: string[];
  phrases: string[];
  wholeQuery: string;
  /** How many indexes returned rows for this query (fusion's normaliser). */
  sourcesWithRows: number;
  /** The route memo's life-science share, or null when there is no memo yet. */
  lifeShare: number | null;
  now: Date;
  type: TypeFilter;
  /** The highest age-adjusted citation count in the batch; computed by `scoreAll` when absent. */
  citeMax?: number | undefined;
}

export interface Scored {
  row: WorkSummary;
  cluster: Cluster;
  score: number;
  match: number;
  fusion: number;
  impact: number;
  penalty: number;
  coverage: number;
}

const RRF_K = 60;

/** Citations per year of age, the impact's raw measure. */
export function ageAdjusted(row: Pick<WorkSummary, 'citedBy' | 'year'>, now: Date): number {
  const age = Math.max(1, now.getUTCFullYear() - (row.year ?? now.getUTCFullYear()));
  return row.citedBy / Math.sqrt(age);
}

function isParatext(c: Cluster, row: WorkSummary): boolean {
  return c.members.some((m) => m.paratext) || paratextTitle(row.title) || kindFromOpenAlex(row.type).paratext;
}

/** Score one cluster. `ctx.citeMax` should hold the batch maximum (see `scoreAll`). */
export function score(c: Cluster, ctx: RankContext, row: WorkSummary): Scored {
  const terms = ctx.terms.map(stem);
  const title = stems(row.title);
  const subtitle = stems(c.members.find((m) => m.subtitle)?.subtitle ?? null);
  const people = stems([...row.authors.map((a) => a.name), row.venue ?? ''].join(' '));
  const n = terms.length;
  const inTitle = terms.filter((t) => title.has(t));
  const missing = terms.filter((t) => !title.has(t));
  const cov = n ? inTitle.length / n : 1;
  const extraSub = n ? missing.filter((t) => subtitle.has(t)).length / n : 0;
  const extraPeople = n ? missing.filter((t) => people.has(t)).length / n : 0;
  const titleText = words(row.title).join(' ');
  const whole = words(ctx.wholeQuery).join(' ');
  const bonus = ctx.phrases.some((p) => p && titleText.includes(p)) || (whole.length > 0 && titleText.includes(whole)) ? 0.15 : 0;
  const match = Math.min(1, cov + 0.5 * extraSub + 0.3 * extraPeople + bonus);
  const coverage = n ? terms.filter((t) => title.has(t) || subtitle.has(t) || people.has(t)).length / n : 1;

  const found = row.found ?? foundOf(c);
  const rrf = found.reduce((sum, f) => sum + 1 / (RRF_K + f.rank), 0);
  const fusion = ctx.sourcesWithRows > 0 ? Math.min(1, rrf / (ctx.sourcesWithRows / (RRF_K + 1))) : 0;

  const citeMax = ctx.citeMax ?? 0;
  const impact = citeMax > 0 ? Math.log10(1 + ageAdjusted(row, ctx.now)) / Math.log10(1 + citeMax) : 0;

  let penalty = 0;
  if (row.retracted) penalty += 0.5;
  if (isParatext(c, row)) penalty += 0.3;
  if (ctx.type === 'any' && (row.kind === 'dataset' || row.kind === 'software')) penalty += 0.15;

  return { row, cluster: c, score: 0.5 * match + 0.3 * fusion + 0.2 * impact - penalty, match, fusion, impact, penalty, coverage };
}

/** Score a batch: the impact is normalised by the batch's highest age-adjusted citation count. */
export function scoreAll(items: readonly { cluster: Cluster; row: WorkSummary }[], ctx: RankContext): Scored[] {
  const citeMax = Math.max(0, ...items.map((i) => ageAdjusted(i.row, ctx.now)));
  return items.map((i) => score(i.cluster, { ...ctx, citeMax }, i.row));
}

/** The any-word matchers, whose rows must hold enough of the reader's words. */
const ANY_WORD = new Set(['crossref', 'datacite']);

/**
 * Whether a row stays. With two or more terms, a row found only by the any-word matchers (Crossref, DataCite) must
 * hold half the terms (two thirds when sorted by date) in its title, subtitle, authors or venue. PubMed's engine
 * matches abstracts and MeSH, so its rows are exempt, unless the query's results are mostly outside the life sciences.
 * OpenAlex titles and arXiv matched every term already. Sorted by citations, every row faces the floor.
 */
export function passesFloor(s: Scored, c: Cluster, ctx: RankContext, sort: WorkSort): boolean {
  if (ctx.terms.length < 2) return true;
  // Two thirds for newest (the plan's 0.67, which as a decimal would turn away exactly 2 of 3 terms).
  const floor = sort === 'newest' ? 2 / 3 : 0.5;
  if (sort === 'cited') return s.coverage >= floor;
  const facing = new Set(ANY_WORD);
  if (ctx.lifeShare != null && ctx.lifeShare < 0.2) facing.add('pubmed');
  const onlyFacing = c.members.every((m) => facing.has(m.source));
  return !onlyFacing || s.coverage >= floor;
}

function dateKey(row: WorkSummary): string {
  return row.date ?? (row.year ? `${row.year}-00-00` : '0000');
}

function tiebreak(a: Scored, b: Scored): number {
  return (
    (b.row.found?.length ?? 0) - (a.row.found?.length ?? 0) ||
    b.row.citedBy - a.row.citedBy ||
    (b.row.year ?? 0) - (a.row.year ?? 0) ||
    (a.row.id < b.row.id ? -1 : a.row.id > b.row.id ? 1 : 0)
  );
}

export function order(list: readonly Scored[], sort: WorkSort): Scored[] {
  const out = [...list];
  if (sort === 'cited') out.sort((a, b) => b.row.citedBy - a.row.citedBy || b.score - a.score || tiebreak(a, b));
  else if (sort === 'newest') out.sort((a, b) => dateKey(b.row).localeCompare(dateKey(a.row)) || b.score - a.score || tiebreak(a, b));
  else out.sort((a, b) => b.score - a.score || tiebreak(a, b));
  return out;
}

export interface PostFilter {
  from: number | null;
  to: number | null;
  type: TypeFilter;
  oa: boolean;
  field: number | null;
}

/** Every filter made exact on the final list (the indexes' native filters only keep the pool full). */
export function postFilter(row: WorkSummary, c: Cluster, f: PostFilter): boolean {
  if ((f.from || f.to) && row.year == null) return false;
  if (f.from && row.year != null && row.year < f.from) return false;
  if (f.to && row.year != null && row.year > f.to) return false;
  if (f.type !== 'any' && row.kind !== f.type) return false;
  if (f.oa && !row.locations.isOpenAccess) return false;
  if (f.field != null) {
    if (row.field) return row.field.id === f.field;
    const byCategory = c.members.some((m) => fieldOfArxivCategory(m.arxivCategory) === f.field);
    const byPubmed = LIFE_FIELDS.has(f.field) && c.members.some((m) => m.source === 'pubmed');
    return byCategory || byPubmed;
  }
  return true;
}

/** A query folded the way titles are, for the whole-query bonus. */
export function wholeQueryOf(q: string): string {
  return fold(q).replace(/"/g, ' ');
}
