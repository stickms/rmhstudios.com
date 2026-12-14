/**
 * "Papers like this one" for a member on a paper page, in two strands:
 *
 * - `related`: the works OpenAlex lists as related to the seed, each checked against it: references in common, a
 *   direct citation either way, the same topic or another field. At most 1 credit cold (one list call for the
 *   related works), none when the gate is shut (up to 12 free single records instead), none warm.
 * - `cocited`: the works most often cited alongside the seed by the 100 most cited papers that cite it. 2 credits
 *   cold (the citers' reference lists, then the top 10 as nodes), and only on the member's request.
 *
 * The rows and signals are cached for everyone for a week (an hour when partial). Whether a row is in the member's
 * library is added per request and never cached. A refusal is never cached: it may be this member's own limit.
 */
import { cached } from '@/lib/cached.server';
import { prisma } from '@/lib/prisma.server';
import { SourceError } from '../scholar/net/http.server';
import { cocitationCounts, foldTwins, labelAll, labelOf, linkSignals, rankRows, topCocited, type GraphNode } from './graph';
import { nodesFor } from './nodes.server';
import { isWorkId, oaPaid } from './openalex.server';
import { COCITED_CITERS, type NeighboursResponse, type Strand } from '../cosci.contract';
import type { ExplainedRow, OrderRule } from './signals';

export const NEIGHBOUR_ROWS = 10;
const WEEK_MS = 7 * 86_400_000;
const HOUR_MS = 3_600_000;

type Shared = Omit<NeighboursResponse, 'rows'> & { rows: Omit<ExplainedRow, 'saved'>[] };

function seedOf(node: GraphNode): NeighboursResponse['seed'] {
  return {
    id: node.row.id,
    label: labelOf(node.row),
    refs: node.refs.length,
    refsKnown: node.refs.length > 0,
    citedBy: node.row.citedBy,
  };
}

function explain(
  seed: GraphNode,
  nodes: readonly { node: GraphNode; strand: ExplainedRow['signals'] }[],
  order: OrderRule,
): Omit<ExplainedRow, 'saved'>[] {
  const folded = foldTwins(
    nodes.filter((n) => n.node.row.id !== seed.row.id),
    (n) => n.node.row,
  );
  const labels = labelAll(folded.map((n) => n.node.row));
  const rows: ExplainedRow[] = folded.map((n, i) => ({
    work: n.node.row,
    label: labels[i]!,
    signals: [...n.strand, ...linkSignals(seed, n.node)],
    saved: false,
  }));
  return rankRows(rows, order).map(({ saved: _saved, ...row }) => row);
}

async function related(seed: GraphNode, who: { userId: string }, readAt: string): Promise<Shared> {
  const base = { seed: seedOf(seed), strand: 'related' as const, order: 'shared-refs' as const, among: null, readAt };
  if (seed.related.length === 0) {
    return { ...base, rows: [], reason: 'none', status: { openalex: 'ok', until: null, asked: 0, resolved: 0 } };
  }
  const { nodes, status } = await nodesFor(seed.related, who, { spend: true });
  if (status.openalex === 'down') throw new SourceError('openalex', 0, 'down', 'OpenAlex did not answer for the related works');
  const list = seed.related.flatMap((id) => {
    const node = nodes.get(id);
    return node ? [{ node, strand: [{ kind: 'related' as const }] }] : [];
  });
  return { ...base, rows: explain(seed, list, 'shared-refs'), reason: null, status };
}

interface RawCiters {
  results?: { id?: string | null; referenced_works?: string[] | null }[] | null;
}

async function cocited(seed: GraphNode, who: { userId: string }, readAt: string): Promise<Shared> {
  const base = { seed: seedOf(seed), strand: 'cocited' as const, order: 'cocited' as const, readAt };
  if (seed.row.citedBy < 3) {
    return {
      ...base,
      among: 0,
      rows: [],
      reason: 'too-few-citers',
      status: { openalex: 'not-asked', until: null, asked: 0, resolved: 0 },
    };
  }
  const res = await oaPaid<RawCiters>(
    '/works',
    {
      filter: `cites:${seed.row.id}`,
      sort: 'cited_by_count:desc',
      'per-page': COCITED_CITERS,
      select: 'id,referenced_works',
    },
    who,
  );
  if (!res.ok) {
    return { ...base, among: null, rows: [], reason: null, status: { openalex: res.reason, until: res.until, asked: 0, resolved: 0 } };
  }
  const citers = (res.value?.results ?? []).map((r) =>
    (r.referenced_works ?? []).map((w) => w.replace(/^https?:\/\/openalex\.org\//i, '')).filter(isWorkId),
  );
  const top = topCocited(cocitationCounts(citers, seed.row.id), NEIGHBOUR_ROWS);
  if (top.length === 0) {
    return { ...base, among: citers.length, rows: [], reason: 'none', status: { openalex: 'ok', until: null, asked: 0, resolved: 0 } };
  }
  const { nodes, status } = await nodesFor(
    top.map((t) => t.id),
    who,
    { spend: true },
  );
  if (status.openalex === 'down') throw new SourceError('openalex', 0, 'down', 'OpenAlex did not answer for the cited works');
  const list = top.flatMap((t) => {
    const node = nodes.get(t.id);
    return node ? [{ node, strand: [{ kind: 'cocited' as const, n: t.n, among: citers.length }] }] : [];
  });
  return { ...base, among: citers.length, rows: explain(seed, list, 'cocited'), reason: null, status };
}

/** What a member sees for one paper and strand. Throws `SourceError` when OpenAlex could answer nothing. */
export async function neighbours(id: string, strand: Strand, who: { userId: string }): Promise<NeighboursResponse> {
  const readAt = new Date().toISOString();
  const seedRead = await nodesFor([id], who);
  const seed = seedRead.nodes.get(id);
  if (!seed) {
    if (seedRead.status.openalex === 'down') throw new SourceError('openalex', 0, 'down', 'OpenAlex did not answer for the paper');
    return {
      seed: { id, label: '', refs: 0, refsKnown: false, citedBy: 0 },
      strand,
      rows: [],
      order: strand === 'related' ? 'shared-refs' : 'cocited',
      reason: 'not-in-graph',
      among: null,
      status: seedRead.status,
      readAt,
    };
  }

  // Refusals and member limits are never stored: only what OpenAlex answered.
  const keep = (v: Shared) => v.status.openalex === 'ok' || v.status.openalex === 'partial';
  const shared = await cached<Shared>(
    `rr:cs:nb:v1:${strand}:${id}`,
    WEEK_MS,
    () => (strand === 'related' ? related(seed, who, readAt) : cocited(seed, who, readAt)),
    {
      shouldCache: (v) => keep(v as Shared),
      ttlFor: (v) => ((v as Shared).status.openalex === 'ok' ? WEEK_MS : HOUR_MS),
    },
  );

  const ids = shared.rows.map((r) => r.work.id).filter(Boolean);
  const saved =
    ids.length > 0
      ? new Set(
          (
            await prisma.researchSavedWork.findMany({
              where: { userId: who.userId, workId: { in: ids } },
              select: { workId: true },
              take: 50,
            })
          ).map((r) => r.workId),
        )
      : new Set<string>();
  return {
    ...shared,
    rows: shared.rows.map((r) => ({ ...r, saved: saved.has(r.work.id) })),
  };
}
