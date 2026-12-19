/**
 * The place at /rmh-research/topics?pick=…, as data: the papers OpenAlex files under the member's picks (up to three,
 * a paper carries every one), most cited or newest, 25 to a page and four pages at most. Each paper is a leaf sheet.
 * Two choice sheets come first, one for each order, the one in force marked. The next and previous pages are the neighbours through
 * height, titled with the range they hold. The last sheet is the Topics page, the form where words become picks.
 * Pure: the page hands in the data and the words.
 *
 * Signed out, the place is one sheet that leads to sign-in. While the member or the list is not known it hangs blanks,
 * and a list that failed, is empty or is resting is one sheet carrying its sentence. Nothing here is invented: a sheet
 * prints only what OpenAlex's row says.
 */
import { byline } from '../silo/silo-data';
import { isWorkAddress } from '@/lib/rmh-research/scholar/ids';
import { paperLink } from '../paper-link';
import { placeIdOf, rankOf } from '../silo/place';
import type { Place, PlaceSheet } from '../silo/silo-types';
import type { TopicList, TopicPick, TopicResponse } from '@/lib/rmh-research/topics.contract';

export const TOPICS_PATH = '/rmh-research/topics';
/** OpenAlex rows to a page of the list (the API's page size). */
export const TOPIC_PAGE_SIZE = 25;

export interface TopicPlaceWords {
  /** The place's name before the picks are known, and the word on the form's sheet: "Topics". */
  topics: string;
  lobby: string;
  fields: string;
  /** The kind line of the sheet that opens the form: "Topic". */
  page: string;
  paper: string;
  order: string;
  orderCited: string;
  orderNewest: string;
  untitled: string;
  etAl: string;
  /** "12 papers carry every pick." */
  count(n: number): string;
  /** "Papers 26 to 50". */
  range(from: number, to: number): string;
  /** The line of facts under a paper: year, venue, citations, and what the member's library says. */
  facts(row: TopicList['rows'][number]): string;
  /** A member's list that cannot be had now: the sentence naming why and when it lifts. */
  resting(status: TopicList['status'], until: string | null): string;
  none: string;
  failed: string;
  signIn: string;
  missing(ids: string[]): string;
}

/** What the page knows. A signed-out reader has no list at all. */
export type TopicPlaceInput =
  | { state: 'signed-out'; signInHref: string }
  | { state: 'loading' }
  | { state: 'failed' }
  | { state: 'ready'; data: TopicResponse };

export interface TopicRequest {
  pick: string;
  order?: 'newest';
  page?: 2 | 3 | 4;
}

/** The address of a list of the topic place, as `placeIdOf` knows it. */
export function topicAddress(r: TopicRequest): string {
  return placeIdOf(TOPICS_PATH, { pick: r.pick, ...(r.order ? { order: r.order } : {}), ...(r.page ? { page: r.page } : {}) }) ?? TOPICS_PATH;
}

const namesOf = (picks: readonly TopicPick[]) => picks.map((p) => p.name.trim()).filter(Boolean).join(' + ');

/** The pages of a list the site shows: OpenAlex's total in 25s, four at most. */
export const topicPages = (total: number | null): number => (total ? Math.min(4, Math.ceil(total / TOPIC_PAGE_SIZE)) : 0);

function one(id: string, kind: string, title: string, target: PlaceSheet['target']): PlaceSheet[] {
  return [{ role: 'leaf', target, record: { id, kind, title, meta: '', open: 'go' } }];
}

export function topicPlace(request: TopicRequest, input: TopicPlaceInput, words: TopicPlaceWords): Place {
  const id = topicAddress(request);
  const page = request.page ?? 1;
  const base = {
    id,
    title: words.topics,
    line: '',
    back: [
      { href: '/rmh-research/fields', title: words.fields },
      { href: '/rmh-research', title: words.lobby },
    ],
    rank: rankOf(id),
  };

  if (input.state === 'signed-out') {
    return { ...base, sheets: one('topic:sign-in', words.topics, words.signIn, { kind: 'external', href: input.signInHref }), state: 'ready' };
  }
  if (input.state === 'loading') return { ...base, sheets: [], state: 'loading' };
  if (input.state === 'failed') return { ...base, sheets: one('topic:failed', words.topics, words.failed, { kind: 'retry' }), state: 'failed' };

  const { data } = input;
  const title = namesOf(data.picks) || words.topics;
  const list = data.list;
  const empty = (text: string): Place => ({ ...base, title, sheets: one('topic:none', words.topics, text, { kind: 'retry' }), state: 'empty' });
  if (!list) return empty(data.missing.length ? words.missing(data.missing) : words.none);
  if (list.status !== 'ok') return empty(words.resting(list.status, list.until));
  if (list.rows.length === 0) return empty(words.none);

  const seen = new Set<string>();
  const papers: PlaceSheet[] = [];
  for (const r of list.rows) {
    const w = r.work;
    const link = paperLink(w.id, w.locations.landingUrl);
    if (!link) continue;
    const recordId = w.id && isWorkAddress(w.id) && link.kind !== 'external' ? `topic:paper:${w.id}` : link.kind === 'external' ? `topic:out:${link.href}` : null;
    if (!recordId || seen.has(recordId)) continue;
    seen.add(recordId);
    const note = words.facts(r);
    papers.push({
      role: 'leaf',
      target: link.kind === 'external' ? { kind: 'external', href: link.href } : { kind: 'paper', workId: w.id },
      record: {
        id: recordId,
        kind: words.paper,
        title: w.title.trim() || words.untitled,
        meta: byline(w.authors.map((a) => a.name), w.moreAuthors, w.year, w.venue, words.etAl),
        ...(note ? { note } : {}),
        open: 'go',
      },
    });
  }

  const sheets: PlaceSheet[] = [];
  const newest = request.order === 'newest';
  // Both orders hang, the one in force marked.
  for (const o of ['cited', 'newest'] as const) {
    sheets.push({
      role: 'choice',
      current: (o === 'newest') === newest,
      target: { kind: 'href', href: topicAddress({ pick: request.pick, ...(o === 'newest' ? { order: 'newest' as const } : {}) }) },
      record: { id: `topic:order:${o}`, kind: words.order, title: o === 'cited' ? words.orderCited : words.orderNewest, meta: '', open: 'go' },
    });
  }
  sheets.push(...papers);
  sheets.push({ role: 'leaf', target: { kind: 'page', page: 'topics' }, record: { id: 'topic:page:topics', kind: words.page, title: words.topics, meta: '', open: 'go' } });

  const pages = topicPages(list.total);
  const rangeOf = (p: number): string => {
    const from = (p - 1) * TOPIC_PAGE_SIZE + 1;
    return words.range(from, Math.min(list.total ?? from, p * TOPIC_PAGE_SIZE));
  };
  const at = (p: number) => ({ href: topicAddress({ pick: request.pick, ...(newest ? { order: 'newest' as const } : {}), ...(p > 1 ? { page: p as 2 | 3 | 4 } : {}) }), title: rangeOf(p) });
  return {
    ...base,
    title,
    line: words.count(list.total ?? list.rows.length),
    ...(page > 1 ? { prev: at(page - 1) } : {}),
    ...(page < pages ? { next: at(page + 1) } : {}),
    sheets,
    state: 'ready',
  };
}
