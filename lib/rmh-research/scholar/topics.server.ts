/**
 * Papers on a topic (PR3, F8): the OpenAlex half. Words go to two free autocompletes (keywords and topics), kept a
 * day; picks are named from single records (free, kept a week); the papers carrying every pick are one list call (1
 * credit for the asking member), kept a day for everyone. Nothing personal is kept: whether a row is saved, or cites
 * the member's saved papers, is worked out per request from their library.
 *
 * Only checked topic ids and keyword slugs reach an OpenAlex URL path. The member's words go only into the
 * autocompletes' `q`, which is what those calls are for.
 */
import { cached } from '@/lib/cached.server';
import { prisma } from '@/lib/prisma.server';
import { LIBRARY_LIMITS } from '../library.contract';
import type { TopicList, TopicMatches, TopicPick, TopicPickRef, TopicResponse, TopicRow } from '../topics.contract';
import { NODE_SELECT, toGraphNode } from '../cosci/nodes.server';
import { isWorkId, oaFree, oaPaid, type SpendRefusal } from '../cosci/openalex.server';
import {
  citesSaved,
  classifyMatches,
  narrowDrop,
  normaliseQuery,
  picksKey,
  TOPIC_PAGE_ROWS,
  worksFilter,
  worksSort,
  type RawAutocomplete,
} from '../cosci/topic';
import type { WorkSummary } from './types';

const DAY_MS = 86_400_000;
const WEEK_MS = 7 * DAY_MS;

interface RawList<T> {
  meta?: { count?: number | null } | null;
  results?: T[] | null;
}

/** The free half: OpenAlex's keywords and topics for the member's words, judged exact or near. */
export async function topicMatches(q: string): Promise<{ query: string; matches: TopicMatches } | null> {
  const norm = normaliseQuery(q);
  if (!norm) return null;
  const ask = (kind: 'keywords' | 'topics') =>
    cached<RawAutocomplete[]>(`rr:oa:ac:${kind === 'keywords' ? 'kw' : 'tp'}:v1:${norm.key}`, DAY_MS, async () => {
      const res = await oaFree<RawList<RawAutocomplete>>(`/autocomplete/${kind}`, { q: norm.text }, 'autocomplete');
      return (res?.results ?? []).map((r) => ({ id: r.id, display_name: r.display_name, hint: r.hint, works_count: r.works_count }));
    });
  const [keywords, topics] = await Promise.all([ask('keywords'), ask('topics')]);
  return { query: norm.text, matches: classifyMatches(norm.text, keywords, topics) };
}

/** A pick's name and paper count from its single record; null when OpenAlex does not hold it. */
export async function pickInfo(ref: TopicPickRef): Promise<TopicPick | null> {
  const info = await cached<{ name: string; works: number } | null>(
    `rr:oa:entity:v1:${ref.kind}:${ref.id}`,
    WEEK_MS,
    async () => {
      const raw = await oaFree<{ display_name?: string | null; works_count?: number | null }>(
        ref.kind === 'topic' ? `/topics/${ref.id}` : `/keywords/${ref.id}`,
        { select: 'id,display_name,works_count' },
      );
      return raw?.display_name ? { name: raw.display_name, works: Math.max(0, raw.works_count ?? 0) } : null;
    },
    { shouldCache: (v) => v != null },
  );
  return info ? { ...ref, ...info } : null;
}

/** What is kept of one page: public rows with their references, so the overlay can be worked out per member. */
interface KeptPage {
  total: number;
  rows: { work: WorkSummary; refs: string[] }[];
}

type PageOrRefusal = { ok: true; page: KeptPage } | { ok: false; reason: SpendRefusal; until: string };

async function listPage(picks: readonly TopicPickRef[], order: 'cited' | 'newest', page: number, who: { userId: string }): Promise<PageOrRefusal> {
  const today = new Date().toISOString().slice(0, 10);
  // "Newest" is bounded by today, so it is kept under today's date.
  const key = `rr:cs:topic:v1:${picksKey(picks)}:${order}:${order === 'newest' ? today : 'any'}:${page}`;
  return cached<PageOrRefusal>(
    key,
    DAY_MS,
    async () => {
      const res = await oaPaid<RawList<Parameters<typeof toGraphNode>[0]>>(
        '/works',
        { filter: worksFilter(picks, order, today), sort: worksSort(order), 'per-page': TOPIC_PAGE_ROWS, page, select: NODE_SELECT },
        who,
      );
      if (!res.ok) return res;
      const rows = (res.value?.results ?? []).map(toGraphNode).filter((n) => isWorkId(n.row.id));
      return { ok: true, page: { total: Math.max(0, res.value?.meta?.count ?? rows.length), rows: rows.map((n) => ({ work: n.row, refs: n.refs })) } };
    },
    { shouldCache: (v) => (v as PageOrRefusal).ok },
  );
}

/** The member's saved W ids, for the overlay. Never kept. */
async function savedIds(userId: string): Promise<Set<string>> {
  const rows = await prisma.researchSavedWork.findMany({
    where: { userId, workId: { startsWith: 'W' } },
    select: { workId: true },
    take: LIBRARY_LIMITS.papers,
  });
  return new Set(rows.map((r) => r.workId));
}

/**
 * What a signed-out reader is told about picks: their names and counts (free single records, kept a week) and the ones
 * OpenAlex does not hold. No list: the papers are the member's (they cost a credit), and the page sends the reader to
 * the ordinary search for the name.
 */
export async function topicNames(picks: readonly TopicPickRef[]): Promise<TopicResponse> {
  const named = await Promise.all(picks.map(async (p) => ({ ref: p, info: await pickInfo(p) })));
  return {
    query: null,
    matches: null,
    picks: named.flatMap((n) => (n.info ? [n.info] : [])),
    missing: named.filter((n) => !n.info).map((n) => n.ref.id),
    list: null,
  };
}

export async function topic(
  who: { userId: string },
  input: { q?: string | undefined; picks: readonly TopicPickRef[]; order: 'cited' | 'newest'; page: number },
): Promise<TopicResponse> {
  const [found, named] = await Promise.all([
    input.q ? topicMatches(input.q) : Promise.resolve(null),
    Promise.all(input.picks.map(async (p) => ({ ref: p, info: await pickInfo(p) }))),
  ]);
  const picks = named.flatMap((n) => (n.info ? [n.info] : []));
  const missing = named.filter((n) => !n.info).map((n) => n.ref.id);

  let list: TopicList | null = null;
  if (picks.length && !missing.length) {
    const [res, saved] = await Promise.all([listPage(picks, input.order, input.page, who), savedIds(who.userId)]);
    if (res.ok) {
      const rows: TopicRow[] = res.page.rows.map((r) => ({ work: r.work, saved: saved.has(r.work.id), citesSaved: citesSaved(r.refs, saved) }));
      const drop = narrowDrop(picks, res.page.total);
      list = { order: input.order, page: input.page, total: res.page.total, rows, narrow: drop ? { drop } : null, status: 'ok', until: null };
    } else {
      list = { order: input.order, page: input.page, total: null, rows: [], narrow: null, status: res.reason, until: res.until };
    }
  }
  return { query: found?.query ?? null, matches: found?.matches ?? null, picks, missing, list };
}
