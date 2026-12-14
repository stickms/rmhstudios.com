/**
 * How a member's saved papers connect (PR3, F7): counts across the library, pure and client-safe so the tests pin it
 * against real OpenAlex records. Like `graph.ts`, everything here counts and nothing scores.
 *
 * - Foundations: works several saved papers cite, that the member has not saved.
 * - Citing several: papers whose reference lists hold several saved papers.
 * - Related to several: works OpenAlex lists as related to several saved papers. This one needs no references, so it
 *   is the list that works where references are thin (the humanities).
 * - Pairs: two saved papers sharing the most references.
 */
import { compareIds, jaccard, sharedRefs, type GraphNode } from './graph';

/** At least this many saved papers must point at a candidate. */
export const MIN_SEEDS = 2;
export const LIST_ROWS = 20;
export const PAIR_ROWS = 10;
/** Saved papers read: the most recently touched. */
export const MAX_SEEDS = 200;

export interface Counted {
  id: string;
  /** The saved papers behind it, in the order the seeds were given (most recently touched first). */
  seeds: string[];
}

/**
 * For each id the seeds' lists name, which seeds name it. An id a seed names twice counts once; the seeds themselves
 * and anything in `exclude` (the rest of the library) are left out.
 */
export function countAcross(
  lists: readonly { seed: string; ids: readonly string[] }[],
  exclude: ReadonlySet<string>,
): Map<string, string[]> {
  const out = new Map<string, string[]>();
  const seeds = new Set(lists.map((l) => l.seed));
  for (const { seed, ids } of lists) {
    for (const id of new Set(ids)) {
      if (seeds.has(id) || exclude.has(id)) continue;
      const at = out.get(id);
      if (at) at.push(seed);
      else out.set(id, [seed]);
    }
  }
  return out;
}

/** The ids named by at least `MIN_SEEDS` seeds: most seeds first, then by id. */
export function topCounted(counts: ReadonlyMap<string, readonly string[]>, k = LIST_ROWS): Counted[] {
  return [...counts]
    .filter(([, seeds]) => seeds.length >= MIN_SEEDS)
    .map(([id, seeds]) => ({ id, seeds: [...seeds] }))
    .sort((a, b) => b.seeds.length - a.seeds.length || compareIds(a.id, b.id))
    .slice(0, k);
}

/**
 * Citing several: each citer's references intersected with the seeds. A citer returned by two chunked requests is
 * counted once, so the count is exact whatever the chunking.
 */
export function citingCounts(
  citers: readonly { id: string; refs: readonly string[] }[],
  seeds: ReadonlySet<string>,
  exclude: ReadonlySet<string>,
): Map<string, string[]> {
  const out = new Map<string, string[]>();
  for (const c of citers) {
    if (out.has(c.id) || seeds.has(c.id) || exclude.has(c.id)) continue;
    const hit = [...new Set(c.refs)].filter((r) => seeds.has(r));
    out.set(c.id, hit);
  }
  return out;
}

export interface Pair {
  a: string;
  b: string;
  /** References they share, and the share of their combined lists that is. */
  shared: number;
  jaccard: number;
}

/** The saved pairs sharing the most references (at least `MIN_SEEDS`): most first, then by ids. */
export function topPairs(nodes: readonly GraphNode[], k = PAIR_ROWS): Pair[] {
  const out: Pair[] = [];
  for (let i = 0; i < nodes.length; i++) {
    for (let j = i + 1; j < nodes.length; j++) {
      const x = nodes[i]!;
      const y = nodes[j]!;
      const shared = sharedRefs(x.refs, y.refs);
      if (shared < MIN_SEEDS) continue;
      const [a, b] = compareIds(x.row.id, y.row.id) <= 0 ? [x.row.id, y.row.id] : [y.row.id, x.row.id];
      out.push({ a, b, shared, jaccard: jaccard(x.refs, y.refs) });
    }
  }
  return out.sort((p, q) => q.shared - p.shared || compareIds(p.a, q.a) || compareIds(p.b, q.b)).slice(0, k);
}

/** The three candidate lists from the seed nodes and the citers read (none when the citers could not be asked). */
export function candidateLists(
  seeds: readonly GraphNode[],
  citers: readonly { id: string; refs: readonly string[] }[] | null,
  library: ReadonlySet<string>,
  k = LIST_ROWS,
): { foundations: Counted[]; citing: Counted[] | null; related: Counted[] } {
  const seedIds = new Set(seeds.map((s) => s.row.id));
  return {
    foundations: topCounted(countAcross(seeds.map((s) => ({ seed: s.row.id, ids: s.refs })), library), k),
    citing: citers ? topCounted(citingCounts(citers, seedIds, library), k) : null,
    related: topCounted(countAcross(seeds.map((s) => ({ seed: s.row.id, ids: s.related })), library), k),
  };
}
