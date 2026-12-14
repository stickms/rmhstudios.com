/**
 * Graph nodes: a work's list row with its references, its related works and its primary topic, cached for a week.
 * v2 added the topic's subfield, which the library map groups by.
 *
 * Misses are read one of two ways:
 * - with `spend` and four or more missing, one OpenAlex list call per 100 ids through `oaPaid` (1 credit each);
 * - otherwise, or when that is refused, at most `SINGLES_CAP` single records through `oaFree` (no credit).
 * Whatever is left comes back in `unresolved`, with a status that says why. Ids that could not be asked are never
 * cached; a work OpenAlex does not hold is remembered for a minute.
 */
import { cachedMany } from '@/lib/cached.server';
import { shortId } from '../scholar/ids';
import { toWorkSummary, WORK_ROW_SELECT, type RawWork } from '../scholar/openalex.server';
import { SourceError } from '../scholar/net/http.server';
import { REFS_CAP, type GraphNode } from './graph';
import { isWorkId, oaFree, oaPaid, type SpendRefusal } from './openalex.server';
import type { OpenAlexStatus, SourceStatus } from './signals';

export type { GraphNode } from './graph';

export const NODE_SELECT = `${WORK_ROW_SELECT},referenced_works,related_works`;
export const SINGLES_CAP = 12;
const BATCH = 100;
const NODE_TTL_MS = 7 * 86_400_000;
const MISS_TTL_MS = 60_000;

type RawNode = RawWork & { referenced_works?: string[] | null };

const nodeKey = (id: string) => `rr:cs:node:v2:${id}`;
const idOfKey = (key: string) => key.slice('rr:cs:node:v2:'.length);

export function toGraphNode(raw: RawNode): GraphNode {
  const allRefs = (raw.referenced_works ?? []).map((r) => shortId(r)).filter((r): r is string => !!r && isWorkId(r));
  const topic = raw.primary_topic;
  const topicId = shortId(topic?.id);
  return {
    row: toWorkSummary(raw),
    refs: allRefs.slice(0, REFS_CAP),
    refsCapped: allRefs.length > REFS_CAP,
    related: (raw.related_works ?? [])
      .map((r) => shortId(r))
      .filter((r): r is string => !!r && isWorkId(r))
      .slice(0, 10),
    retracted: raw.is_retracted ?? false,
    topic: topicId
      ? {
          id: topicId,
          name: topic?.display_name ?? '',
          subfield: topic?.subfield?.display_name ?? null,
          field: topic?.field?.display_name ?? null,
        }
      : null,
  };
}

interface RawList {
  results?: RawNode[] | null;
}

export interface NodesResult {
  nodes: Map<string, GraphNode>;
  unresolved: string[];
  status: SourceStatus;
}

/** Read nodes for W ids. Anything that is not a W id is refused before any request. */
export async function nodesFor(
  ids: readonly string[],
  who: { userId: string },
  opts: { spend?: boolean } = {},
): Promise<NodesResult> {
  const wanted = [...new Set(ids.filter(isWorkId))];
  // Set inside the loader; an object so the reads after it are not narrowed away.
  const seen: { refusal: { reason: SpendRefusal; until: string } | null; failed: boolean; capped: boolean } = {
    refusal: null,
    failed: false,
    capped: false,
  };

  const found = await cachedMany<GraphNode>(
    wanted.map(nodeKey),
    NODE_TTL_MS,
    async (missingKeys) => {
      const out = new Map<string, GraphNode | null>();
      let left = missingKeys.map(idOfKey);

      if (opts.spend && left.length >= 4) {
        for (let i = 0; i < left.length; i += BATCH) {
          const chunk = left.slice(i, i + BATCH);
          const res = await oaPaid<RawList>(
            '/works',
            { filter: `openalex_id:${chunk.join('|')}`, 'per-page': BATCH, select: NODE_SELECT },
            who,
          );
          if (!res.ok) {
            seen.refusal = { reason: res.reason, until: res.until };
            break;
          }
          for (const raw of res.value?.results ?? []) {
            const node = toGraphNode(raw);
            if (node.row.id) out.set(nodeKey(node.row.id), node);
          }
          // An id a list did not return may be a merged record; leave it to a single read.
        }
        left = left.filter((id) => !out.has(nodeKey(id)));
      }

      let singles = 0;
      for (const id of left) {
        if (seen.failed) break;
        if (singles >= SINGLES_CAP) {
          seen.capped = true;
          break;
        }
        singles++;
        try {
          const raw = await oaFree<RawNode>(`/works/${id}`, { select: NODE_SELECT });
          // OpenAlex does not hold it: remembered as a miss for a minute.
          out.set(nodeKey(id), raw ? toGraphNode(raw) : null);
        } catch (err) {
          if (!(err instanceof SourceError)) throw err;
          seen.failed = true;
        }
      }
      return out;
    },
    { negativeTtlMs: MISS_TTL_MS, absentIsUnknown: true },
  );

  const nodes = new Map<string, GraphNode>();
  for (const id of wanted) {
    const node = found.get(nodeKey(id));
    if (node) nodes.set(id, node);
  }
  const unresolved = wanted.filter((id) => !nodes.has(id));
  let openalex: OpenAlexStatus = 'ok';
  let until: string | null = null;
  if (unresolved.length > 0) {
    if (seen.failed && nodes.size === 0) openalex = 'down';
    else if (seen.refusal && seen.capped) {
      openalex = seen.refusal.reason;
      until = seen.refusal.until;
    } else if (seen.failed || seen.capped) openalex = 'partial';
  }
  return { nodes, unresolved, status: { openalex, until, asked: wanted.length, resolved: nodes.size } };
}
