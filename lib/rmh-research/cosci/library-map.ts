/**
 * The library map (PR3, F7): the member's papers and the strongest candidates from the connection lists, with the
 * links between them, grouped by OpenAlex subfield. Pure and client-safe, so the tests pin it against real records.
 *
 * Drawn in two steps, because the draft is kept for a set of papers while what else the member has saved is not:
 * - `draftLibraryMap` picks the nodes and finds every link, when the connections are worked out;
 * - `finishLibraryMap` drops the member's other saved papers, caps, groups and orders, per request.
 *
 * Like the lists, everything here counts. A link is a fact OpenAlex holds (a reference, references in common, a
 * related-works entry), never a score.
 */
import type { LibraryMap, MapEdge, MapEdgeKind, MapNode } from '../cosci.contract';
import type { WorkSummary } from '../scholar/types';
import { labelAll, sharedRefs, type GraphNode } from './graph';

/** The member's papers on the map: the most recently touched. */
export const MAP_SEEDS = 30;
export const MAP_CANDIDATES = 30;
export const MAP_EDGES = 400;
/** References two papers must share to be linked by them. */
export const SHARED_MIN = 3;
/** Candidates drafted past the cap, so the member's other saved papers can be dropped and the map still fill. */
const SPARE_CANDIDATES = 10;
/** Links drafted, before the member's other saved papers are dropped and the cap applies. */
const DRAFT_EDGES = 800;

const KIND_ORDER: Record<MapEdgeKind, number> = { cites: 0, 'shared-refs': 1, related: 2 };

/** A link by work id, as drafted. */
export interface DraftEdge {
  a: string;
  b: string;
  kind: MapEdgeKind;
  n: number;
}

export interface MapDraft {
  seeds: string[];
  /** In the order they were picked: round-robin across foundations, citing and related. */
  candidates: string[];
  edges: DraftEdge[];
  /** Each node's subfield, or null. */
  subfield: Record<string, string | null>;
  rows: Record<string, WorkSummary>;
}

/** Take from each list in turn, skipping repeats and anything `skip` holds, until `k` are taken. */
export function roundRobin(lists: readonly (readonly { id: string }[])[], k: number, skip: ReadonlySet<string>): string[] {
  const out: string[] = [];
  const seen = new Set(skip);
  const at = lists.map(() => 0);
  while (out.length < k) {
    let moved = false;
    lists.forEach((list, i) => {
      while (at[i]! < list.length && out.length < k) {
        const id = list[at[i]!++]!.id;
        if (seen.has(id)) continue;
        seen.add(id);
        out.push(id);
        moved = true;
        break;
      }
    });
    if (!moved) break;
  }
  return out;
}

/** Every link among the nodes, strongest kind first: citations, then shared references by count, then related. */
export function linksAmong(nodes: readonly GraphNode[], seeds: ReadonlySet<string>): DraftEdge[] {
  const cites: DraftEdge[] = [];
  const shared: DraftEdge[] = [];
  const related: DraftEdge[] = [];
  const ids = new Set(nodes.map((n) => n.row.id));
  for (const x of nodes) {
    const refs = new Set(x.refs);
    for (const id of refs) if (id !== x.row.id && ids.has(id)) cites.push({ a: x.row.id, b: id, kind: 'cites', n: 1 });
    if (seeds.has(x.row.id)) {
      for (const id of new Set(x.related)) {
        if (id !== x.row.id && ids.has(id)) related.push({ a: x.row.id, b: id, kind: 'related', n: 1 });
      }
    }
  }
  for (let i = 0; i < nodes.length; i++) {
    for (let j = i + 1; j < nodes.length; j++) {
      const n = sharedRefs(nodes[i]!.refs, nodes[j]!.refs);
      if (n >= SHARED_MIN) shared.push({ a: nodes[i]!.row.id, b: nodes[j]!.row.id, kind: 'shared-refs', n });
    }
  }
  shared.sort((p, q) => q.n - p.n);
  return [...cites, ...shared, ...related];
}

/**
 * The draft: up to `MAP_SEEDS` of the member's papers and `MAP_CANDIDATES` (plus a spare few) candidates taken in turn
 * from the three lists, with every link among them.
 */
export function draftLibraryMap(
  seedNodes: readonly GraphNode[],
  lists: { foundations: readonly { id: string }[]; citing: readonly { id: string }[] | null; related: readonly { id: string }[] },
  candidates: ReadonlyMap<string, GraphNode>,
): MapDraft {
  const seeds = seedNodes.slice(0, MAP_SEEDS);
  const seedIds = new Set(seeds.map((n) => n.row.id));
  const resolved = (list: readonly { id: string }[] | null) => (list ?? []).filter((c) => candidates.has(c.id));
  const picked = roundRobin(
    [resolved(lists.foundations), resolved(lists.citing), resolved(lists.related)],
    MAP_CANDIDATES + SPARE_CANDIDATES,
    new Set(seedNodes.map((n) => n.row.id)),
  );
  const nodes = [...seeds, ...picked.map((id) => candidates.get(id)!)];
  const subfield: Record<string, string | null> = {};
  const rows: Record<string, WorkSummary> = {};
  for (const n of nodes) {
    subfield[n.row.id] = n.topic?.subfield ?? null;
    rows[n.row.id] = n.row;
  }
  return {
    seeds: seeds.map((n) => n.row.id),
    candidates: picked,
    edges: linksAmong(nodes, seedIds).slice(0, DRAFT_EDGES),
    subfield,
    rows,
  };
}

/**
 * The map for one member: the draft without their other saved papers, capped, grouped by subfield (largest group
 * first, papers with no topic last) and ordered within a group as the member's papers, then the candidates in turn.
 */
export function finishLibraryMap(draft: MapDraft, saved: ReadonlySet<string>, seedLabels: Readonly<Record<string, string>>): LibraryMap {
  const seeds = draft.seeds.filter((id) => draft.rows[id]);
  const seedSet = new Set(seeds);
  const candidates = draft.candidates.filter((id) => draft.rows[id] && !saved.has(id) && !seedSet.has(id)).slice(0, MAP_CANDIDATES);
  const ids = [...seeds, ...candidates];

  const sizes = new Map<string | null, number>();
  for (const id of ids) sizes.set(draft.subfield[id] ?? null, (sizes.get(draft.subfield[id] ?? null) ?? 0) + 1);
  const groups = [...sizes.entries()]
    .map(([name, size]) => ({ name, size }))
    .sort((p, q) => (p.name === null ? 1 : 0) - (q.name === null ? 1 : 0) || q.size - p.size || (p.name ?? '').localeCompare(q.name ?? ''));
  const groupOf = new Map(groups.map((g, i) => [g.name, i]));
  const rank = new Map(ids.map((id, i) => [id, i]));
  const ordered = [...ids].sort((p, q) => groupOf.get(draft.subfield[p] ?? null)! - groupOf.get(draft.subfield[q] ?? null)! || rank.get(p)! - rank.get(q)!);

  const labels = labelAll(ordered.map((id) => draft.rows[id]!));
  const nodes: MapNode[] = ordered.map((id, i) => ({
    id,
    label: seedLabels[id] ?? labels[i]!,
    title: draft.rows[id]!.title,
    year: draft.rows[id]!.year,
    mine: seedSet.has(id),
    group: groupOf.get(draft.subfield[id] ?? null)!,
  }));
  const at = new Map(ordered.map((id, i) => [id, i]));
  const kept = draft.edges.filter((e) => at.has(e.a) && at.has(e.b));
  kept.sort((p, q) => KIND_ORDER[p.kind] - KIND_ORDER[q.kind] || (p.kind === 'shared-refs' ? q.n - p.n : 0));
  const edges: MapEdge[] = kept.slice(0, MAP_EDGES).map((e) => ({ a: at.get(e.a)!, b: at.get(e.b)!, kind: e.kind, n: e.n }));
  const citing = edges.filter((e) => e.kind !== 'related').length;
  return {
    nodes,
    edges,
    groups,
    citationShare: edges.length ? citing / edges.length : 0,
    edgesCapped: kept.length > MAP_EDGES || draft.edges.length >= DRAFT_EDGES,
  };
}
