/**
 * The citation graph arithmetic behind "Papers like this one" and "Cited together with it". Pure and client-safe, so
 * the tests pin it against real OpenAlex records.
 *
 * Everything here counts. Nothing weighs or scores: a row's place in a list comes from `rankRows`, a stable sort on a
 * tuple the page states in one line.
 */
import type { WorkSummary } from '../scholar/types';
import type { ExplainedRow, OrderRule, Signal } from './signals';

/** One OpenAlex work as the graph tools read it. */
export interface GraphNode {
  row: WorkSummary;
  /** `referenced_works` as short W ids, at most `REFS_CAP`. Empty when OpenAlex holds none. */
  refs: string[];
  refsCapped: boolean;
  /** `related_works`, at most 10. */
  related: string[];
  retracted: boolean;
  /** The primary topic, with its subfield and field names. */
  topic: { id: string; name: string; subfield: string | null; field: string | null } | null;
}

export const REFS_CAP = 600;

/** References two works share. */
export function sharedRefs(a: readonly string[], b: readonly string[]): number {
  if (a.length === 0 || b.length === 0) return 0;
  const set = new Set(a);
  let n = 0;
  for (const id of new Set(b)) if (set.has(id)) n++;
  return n;
}

/** Shared references over the union of both lists, 0 when either is empty. */
export function jaccard(a: readonly string[], b: readonly string[]): number {
  const shared = sharedRefs(a, b);
  if (shared === 0) return 0;
  const union = new Set([...a, ...b]).size;
  return union > 0 ? shared / union : 0;
}

/**
 * How many of the citers cite each work, leaving out `exclude` (the seed). Each citer counts a work once, however
 * often its list repeats it.
 */
export function cocitationCounts(citerRefs: readonly (readonly string[])[], exclude: string): Map<string, number> {
  const counts = new Map<string, number>();
  for (const refs of citerRefs) {
    for (const id of new Set(refs)) {
      if (id === exclude) continue;
      counts.set(id, (counts.get(id) ?? 0) + 1);
    }
  }
  return counts;
}

/** The works cited together with the seed by at least `minN` citers: most citers first, then by id. */
export function topCocited(counts: Map<string, number>, k: number, minN = 2): { id: string; n: number }[] {
  return [...counts]
    .filter(([, n]) => n >= minN)
    .map(([id, n]) => ({ id, n }))
    .sort((a, b) => b.n - a.n || compareIds(a.id, b.id))
    .slice(0, k);
}

/** W ids compare by number, so W99 sorts before W100. */
export function compareIds(a: string, b: string): number {
  const na = Number(a.replace(/^W/, ''));
  const nb = Number(b.replace(/^W/, ''));
  if (Number.isFinite(na) && Number.isFinite(nb) && na !== nb) return na - nb;
  return a < b ? -1 : a > b ? 1 : 0;
}

function twinKey(row: WorkSummary): string | null {
  const title = row.title
    .normalize('NFKD')
    .replace(/\p{M}/gu, '')
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu, '');
  if (title.length < 12) return null;
  return `${title}|${row.year ?? ''}`;
}

/**
 * Fold copies of one paper (the same statement printed in two journals, a record OpenAlex holds twice): rows with the
 * same normalised title and year become the one with more citations, keeping the first one's place in the list.
 */
export function foldTwins<T>(items: readonly T[], rowOf: (item: T) => WorkSummary): T[] {
  const keep = new Map<string, number>();
  const out: T[] = [];
  for (const item of items) {
    const key = twinKey(rowOf(item));
    if (key == null) {
      out.push(item);
      continue;
    }
    const at = keep.get(key);
    if (at == null) {
      keep.set(key, out.length);
      out.push(item);
    } else if (rowOf(item).citedBy > rowOf(out[at]!).citedBy) {
      out[at] = item;
    }
  }
  return out;
}

function familyName(name: string): string {
  const clean = name.replace(/[.,]+$/g, '').trim();
  if (!clean) return '';
  // "Taheri, Shahrad" is family first; "Shahrad Taheri" is family last.
  if (clean.includes(',')) return clean.split(',')[0]!.trim();
  const parts = clean.split(/\s+/);
  return parts[parts.length - 1]!;
}

/** "Taheri 2004": the first author's family name and the year. `Anonymous` when there is no byline. */
export function labelOf(row: WorkSummary): string {
  const name = familyName(row.authors[0]?.name ?? '') || 'Anonymous';
  return row.year != null ? `${name} ${row.year}` : name;
}

/** Labels for a list, with a, b, c added where two rows would read the same. */
export function labelAll(rows: readonly WorkSummary[]): string[] {
  const base = rows.map(labelOf);
  const count = new Map<string, number>();
  for (const b of base) count.set(b, (count.get(b) ?? 0) + 1);
  const used = new Map<string, number>();
  return base.map((b) => {
    if ((count.get(b) ?? 0) < 2) return b;
    const i = used.get(b) ?? 0;
    used.set(b, i + 1);
    return `${b}${String.fromCharCode(97 + Math.min(i, 25))}`;
  });
}

/** The signals a node earns against the seed, other than the strand's own (`related`, `cocited`). */
export function linkSignals(seed: GraphNode, node: GraphNode): Signal[] {
  const out: Signal[] = [];
  const id = node.row.id;
  const n = sharedRefs(seed.refs, node.refs);
  if (n > 0) out.push({ kind: 'shared-refs', n, of: seed.refs.length });
  if (node.refs.includes(seed.row.id)) out.push({ kind: 'cites-seed' });
  if (seed.refs.includes(id)) out.push({ kind: 'cited-by-seed' });
  if (seed.topic && node.topic && seed.topic.id === node.topic.id) out.push({ kind: 'same-topic', topic: node.topic.name });
  const sf = seed.row.field;
  const nf = node.row.field;
  if (sf && nf && sf.id !== nf.id) out.push({ kind: 'other-field', field: nf.name });
  if (node.retracted) out.push({ kind: 'retracted' });
  return out;
}

function countFor(row: ExplainedRow, rule: OrderRule): number {
  for (const s of row.signals) {
    if (rule === 'shared-refs' && s.kind === 'shared-refs') return s.n;
    if (rule === 'cocited' && s.kind === 'cocited') return s.n;
  }
  return 0;
}

const has = (row: ExplainedRow, kind: Signal['kind']) => row.signals.some((s) => s.kind === kind);

/**
 * The stated order, a stable sort on this tuple:
 * 1. the rule's own count, descending;
 * 2. a direct citation either way first;
 * 3. same field as the seed first (a row from another field is never dropped: it goes after its equals);
 * 4. citations, descending;
 * 5. id, ascending.
 */
export function rankRows(rows: readonly ExplainedRow[], rule: OrderRule): ExplainedRow[] {
  const link = (r: ExplainedRow) => Number(has(r, 'cites-seed') || has(r, 'cited-by-seed'));
  return [...rows].sort(
    (a, b) =>
      countFor(b, rule) - countFor(a, rule) ||
      link(b) - link(a) ||
      Number(has(a, 'other-field')) - Number(has(b, 'other-field')) ||
      b.work.citedBy - a.work.citedBy ||
      compareIds(a.work.id, b.work.id),
  );
}
