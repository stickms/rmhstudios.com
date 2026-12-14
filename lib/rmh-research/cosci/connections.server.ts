/**
 * "Find connections" in a member's library (PR3, F7): how their saved papers connect, worked out on request from
 * OpenAlex and kept a day for that exact set of papers.
 *
 * The cache key is a fingerprint of the sorted W ids read, so the kept value holds only W ids and public metadata,
 * never a user id. What the member has saved elsewhere in the library is removed per request, after the cache, so
 * one kept value serves any library holding the same papers. A refusal is never kept: it may be this member's limit.
 *
 * Cost cold for 200 papers: about 2 credits for the papers themselves, 2 for the papers citing them, 1 for the
 * candidates; nothing warm. When the gate is shut the papers are read as up to 12 free single records, the citing
 * list is skipped, and the answer says so.
 */
import { createHash } from 'node:crypto';
import { cached, cachedMany } from '@/lib/cached.server';
import { prisma } from '@/lib/prisma.server';
import type { WorkSummary } from '../scholar/types';
import { SourceError } from '../scholar/net/http.server';
import { LIBRARY_LIMITS } from '../library.contract';
import type { ConnectionRow, ConnectionsResult } from '../cosci.contract';
import { candidateLists, MAX_SEEDS, LIST_ROWS, topPairs, type Counted, type Pair } from './connections';
import { labelAll, labelOf } from './graph';
import { draftLibraryMap, finishLibraryMap, type MapDraft } from './library-map';
import { nodesFor } from './nodes.server';
import { isWorkId, oaPaid } from './openalex.server';
import type { SourceStatus } from './signals';

const DAY_MS = 86_400_000;
const HOUR_MS = 3_600_000;
/** Candidates kept per list before the member's own papers are removed. */
const KEPT_ROWS = 30;
const CITER_CHUNK = 100;
/** The saved papers named beside a candidate. */
const NAMED_SEEDS = 3;

/** What is kept for one set of papers. */
interface Kept {
  read: number;
  seedLabels: Record<string, string>;
  seedTitles: Record<string, string>;
  foundations: Counted[];
  citing: Counted[] | null;
  citingSkipped: ConnectionsResult['citingSkipped'];
  related: Counted[];
  pairs: Pair[];
  rows: Record<string, WorkSummary>;
  map: MapDraft;
  status: SourceStatus;
  foundAt: string;
}

export function fingerprint(ids: readonly string[]): string {
  return createHash('sha256').update([...ids].sort().join(',')).digest('hex').slice(0, 32);
}

/** v2 keeps the map's draft. */
const keyOf = (fp: string) => `rr:cs:conn:v2:${fp}`;

interface RawCiter {
  id?: string | null;
  referenced_works?: string[] | null;
}

const short = (id: string | null | undefined) => (id ?? '').replace(/^https?:\/\/openalex\.org\//i, '');

/** The papers citing the seeds, a chunk of 100 seeds per list call. Null with the reason when OpenAlex refused. */
async function citersOf(
  seeds: readonly string[],
  who: { userId: string },
): Promise<{ citers: { id: string; refs: string[] }[] | null; skipped: ConnectionsResult['citingSkipped'] }> {
  const citers: { id: string; refs: string[] }[] = [];
  for (let i = 0; i < seeds.length; i += CITER_CHUNK) {
    const chunk = seeds.slice(i, i + CITER_CHUNK);
    const res = await oaPaid<{ results?: RawCiter[] | null }>(
      '/works',
      { filter: `cites:${chunk.join('|')}`, sort: 'cited_by_count:desc', 'per-page': 100, select: 'id,referenced_works' },
      who,
    );
    if (!res.ok) return { citers: null, skipped: res.reason };
    for (const r of res.value?.results ?? []) {
      const id = short(r.id);
      if (isWorkId(id)) citers.push({ id, refs: (r.referenced_works ?? []).map(short).filter(isWorkId) });
    }
  }
  return { citers, skipped: null };
}

async function compute(seeds: readonly string[], who: { userId: string }): Promise<Kept> {
  const foundAt = new Date().toISOString();
  const seedRead = await nodesFor(seeds, who, { spend: true });
  if (seedRead.status.openalex === 'down') throw new SourceError('openalex', 0, 'down', 'OpenAlex did not answer for the saved papers');
  const nodes = seeds.flatMap((id) => {
    const n = seedRead.nodes.get(id);
    return n ? [n] : [];
  });
  const labels = labelAll(nodes.map((n) => n.row));
  const seedLabels: Record<string, string> = {};
  const seedTitles: Record<string, string> = {};
  nodes.forEach((n, i) => {
    seedLabels[n.row.id] = labels[i]!;
    seedTitles[n.row.id] = n.row.title;
  });

  const { citers, skipped } =
    nodes.length >= 2 ? await citersOf(nodes.map((n) => n.row.id), who) : { citers: [], skipped: null };
  const lists = candidateLists(nodes, citers, new Set(), KEPT_ROWS);
  const wanted = [...new Set([...lists.foundations, ...(lists.citing ?? []), ...lists.related].map((c) => c.id))];
  const candRead = await nodesFor(wanted, who, { spend: true });
  const rows: Record<string, WorkSummary> = {};
  for (const [id, node] of candRead.nodes) rows[id] = node.row;

  const refused = [seedRead.status, candRead.status].find((s) => s.openalex !== 'ok' && s.openalex !== 'partial' && s.openalex !== 'down');
  const partial = seedRead.status.openalex === 'partial' || candRead.status.openalex !== 'ok';
  const status: SourceStatus = refused
    ? { ...refused, asked: seedRead.status.asked, resolved: seedRead.status.resolved }
    : { openalex: partial ? 'partial' : 'ok', until: null, asked: seedRead.status.asked, resolved: seedRead.status.resolved };
  return {
    read: nodes.length,
    seedLabels,
    seedTitles,
    foundations: lists.foundations,
    citing: lists.citing,
    citingSkipped: skipped,
    related: lists.related,
    pairs: topPairs(nodes),
    rows,
    map: draftLibraryMap(nodes, lists, candRead.nodes),
    status,
    foundAt,
  };
}

function assemble(kept: Kept, library: ReadonlySet<string>, basis: Omit<ConnectionsResult['basis'], 'read'>): ConnectionsResult {
  const toRows = (list: readonly Counted[] | null): ConnectionRow[] => {
    const picked = (list ?? []).filter((c) => !library.has(c.id) && kept.rows[c.id]).slice(0, LIST_ROWS);
    const named = labelAll(picked.map((c) => kept.rows[c.id]!));
    return picked.map((c, i) => ({
      work: kept.rows[c.id]!,
      label: named[i] ?? labelOf(kept.rows[c.id]!),
      n: c.seeds.length,
      seeds: c.seeds.slice(0, NAMED_SEEDS).map((s) => kept.seedLabels[s] ?? s),
    }));
  };
  const side = (id: string) => ({ id, label: kept.seedLabels[id] ?? id, title: kept.seedTitles[id] ?? '' });
  return {
    basis: { ...basis, read: kept.read },
    reason: null,
    foundations: toRows(kept.foundations),
    citing: toRows(kept.citing),
    citingSkipped: kept.citingSkipped,
    related: toRows(kept.related),
    pairs: kept.pairs.map((p) => ({ a: side(p.a), b: side(p.b), shared: p.shared, jaccard: p.jaccard })),
    map: finishLibraryMap(kept.map, library, kept.seedLabels),
    status: kept.status,
    foundAt: kept.foundAt,
  };
}

/** The member's connections, or with `peek` only what is kept (null when nothing is). */
export async function connections(
  who: { userId: string },
  opts: { tag?: string | undefined; peek?: boolean },
): Promise<ConnectionsResult | null> {
  const tag = opts.tag ?? null;
  const scope = { userId: who.userId, ...(tag ? { tags: { has: tag } } : {}) };
  const [rows, inScope, outside, all] = await Promise.all([
    prisma.researchSavedWork.findMany({
      where: { ...scope, workId: { startsWith: 'W' } },
      orderBy: { updatedAt: 'desc' },
      select: { workId: true },
      take: MAX_SEEDS,
    }),
    prisma.researchSavedWork.count({ where: { ...scope, workId: { startsWith: 'W' } } }),
    prisma.researchSavedWork.count({ where: { ...scope, workId: { startsWith: 'pmid:' } } }),
    prisma.researchSavedWork.findMany({ where: { userId: who.userId }, select: { workId: true }, take: LIBRARY_LIMITS.papers }),
  ]);
  const seeds = rows.map((r) => r.workId).filter(isWorkId);
  const basis = { tag, seeds: inScope, outside, capped: inScope > seeds.length };
  if (seeds.length < 2) {
    return {
      basis: { ...basis, read: 0 },
      reason: 'need-two',
      foundations: [],
      citing: [],
      citingSkipped: null,
      related: [],
      pairs: [],
      map: null,
      status: { openalex: 'not-asked', until: null, asked: 0, resolved: 0 },
      foundAt: new Date().toISOString(),
    };
  }
  const library = new Set(all.map((r) => r.workId));
  const key = keyOf(fingerprint(seeds));

  if (opts.peek) {
    const hit = (await cachedMany<Kept>([key], DAY_MS, async () => new Map(), { absentIsUnknown: true })).get(key);
    return hit ? assemble(hit, library, basis) : null;
  }
  const kept = await cached<Kept>(key, DAY_MS, () => compute(seeds, who), {
    shouldCache: (v) => {
      const k = v as Kept;
      return k.citingSkipped == null && (k.status.openalex === 'ok' || k.status.openalex === 'partial');
    },
    ttlFor: (v) => ((v as Kept).status.openalex === 'ok' ? DAY_MS : HOUR_MS),
  });
  return assemble(kept, library, basis);
}
