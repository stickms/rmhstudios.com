/**
 * Papers on a topic (PR3, F8): the pure half. A member types a few words, OpenAlex's free autocompletes offer
 * keywords and topics, and this module decides which of those are named with the member's words ("exact") and which
 * are only near. A near match is never passed off as the member's: "medieval trade" is an exact match for the keyword
 * OpenAlex now displays as "medieval commerce" only because its slug and its hint are "medieval trade", and the page
 * says so ("also called").
 *
 * It also checks picks, builds the one paid list call's filter (picks ANDed), and counts the personal overlay.
 */
import type { TopicMatch, TopicMatches, TopicPickRef } from '../topics.contract';

export const TOPIC_ID = /^T\d{1,6}$/;
export const KEYWORD_SLUG = /^[a-z0-9-]{2,80}$/;
export const MAX_PICKS = 3;
export const NEAREST_PER_KIND = 5;
/** A hint counts towards an exact match only when it is a name, not a description. */
export const HINT_WORDS = 6;
export const TOPIC_PAGE_ROWS = 25;
export const TOPIC_PAGES = 4;
/** Below this many papers, an AND of two or more picks offers to drop one. */
export const NARROW_BELOW = 5;

/** NFKC, trimmed, one space between words: the query as asked. Null outside 2 to 120 characters. */
export function normaliseQuery(q: string): { text: string; key: string } | null {
  const text = q.normalize('NFKC').trim().replace(/\s+/g, ' ');
  if (text.length < 2 || text.length > 120) return null;
  return { text, key: text.toLowerCase() };
}

/** Words for comparing: lower case, accents folded, anything but letters and digits a break. */
export function words(s: string): string[] {
  return s
    .normalize('NFKD')
    .replace(/\p{M}/gu, '')
    .toLowerCase()
    .split(/[^\p{L}\p{N}]+/u)
    .filter(Boolean);
}

/** True when every query word is among `name`'s words. */
function covers(query: readonly string[], name: string): boolean {
  if (!query.length) return false;
  const have = new Set(words(name));
  return query.every((w) => have.has(w));
}

/** An autocomplete entry as OpenAlex returns it. */
export interface RawAutocomplete {
  id?: string | null;
  display_name?: string | null;
  hint?: string | null;
  works_count?: number | null;
}

function idOf(kind: TopicMatch['kind'], url: string | null | undefined): string | null {
  if (!url) return null;
  if (kind === 'topic') {
    const id = url.replace(/^https?:\/\/openalex\.org\//i, '');
    return TOPIC_ID.test(id) ? id : null;
  }
  const slug = url.replace(/^https?:\/\/openalex\.org\/keywords\//i, '');
  return KEYWORD_SLUG.test(slug) ? slug : null;
}

/** One autocomplete entry against the query: exact or near, and under which other name when it matched by one. */
export function judge(kind: TopicMatch['kind'], raw: RawAutocomplete, query: readonly string[]): TopicMatch | null {
  const id = idOf(kind, raw.id);
  const name = (raw.display_name ?? '').trim();
  if (!id || !name) return null;
  const slugWords = kind === 'keyword' ? id.replace(/-/g, ' ') : null;
  const hint = (raw.hint ?? '').trim();
  const hintIsName = hint !== '' && words(hint).length <= HINT_WORDS;
  const byName = covers(query, name);
  const bySlug = !!slugWords && covers(query, slugWords);
  const byHint = hintIsName && covers(query, hint);
  const exact = byName || bySlug || byHint;
  const alias = exact && !byName ? (bySlug ? slugWords : hint) : null;
  return { kind, id, name, alias, works: Math.max(0, raw.works_count ?? 0), exact };
}

/** Both autocompletes judged: every exact match in OpenAlex's order, then at most five near ones of each kind. */
export function classifyMatches(q: string, keywords: readonly RawAutocomplete[], topics: readonly RawAutocomplete[]): TopicMatches {
  const query = words(q);
  const all = [
    ...keywords.map((r) => judge('keyword', r, query)),
    ...topics.map((r) => judge('topic', r, query)),
  ].filter((m): m is TopicMatch => m != null);
  const nearest = (kind: TopicMatch['kind']) => all.filter((m) => m.kind === kind && !m.exact).slice(0, NEAREST_PER_KIND);
  return { exact: all.filter((m) => m.exact), nearest: [...nearest('keyword'), ...nearest('topic')] };
}

/** `pick=T10682,medieval-trade`: up to three topic ids or keyword slugs. Null when any is neither, or more than three. */
export function parsePicks(raw: string | undefined): TopicPickRef[] | null {
  if (!raw) return [];
  const parts = [...new Set(raw.split(',').map((p) => p.trim()).filter(Boolean))];
  if (parts.length > MAX_PICKS) return null;
  const picks: TopicPickRef[] = [];
  for (const p of parts) {
    if (TOPIC_ID.test(p)) picks.push({ kind: 'topic', id: p });
    else if (KEYWORD_SLUG.test(p)) picks.push({ kind: 'keyword', id: p });
    else return null;
  }
  return picks;
}

/** The list call's filter: every pick (ANDed by OpenAlex's commas), no paratext, and for "newest" nothing dated ahead. */
export function worksFilter(picks: readonly TopicPickRef[], order: 'cited' | 'newest', todayUtc: string): string {
  return [
    ...picks.map((p) => (p.kind === 'topic' ? `topics.id:${p.id}` : `keywords.id:${p.id}`)),
    'is_paratext:false',
    ...(order === 'newest' ? [`to_publication_date:${todayUtc}`] : []),
  ].join(',');
}

export function worksSort(order: 'cited' | 'newest'): string {
  return order === 'cited' ? 'cited_by_count:desc' : 'publication_date:desc';
}

/** A stable cache name for a set of picks, whatever order they were given in. */
export function picksKey(picks: readonly TopicPickRef[]): string {
  return picks
    .map((p) => p.id)
    .sort()
    .join('+');
}

/** When two or more picks leave fewer than five papers, the pick with the most papers, which is the one to drop. */
export function narrowDrop<T extends { works: number }>(picks: readonly T[], total: number): T | null {
  if (picks.length < 2 || total >= NARROW_BELOW) return null;
  return picks.reduce((best, p) => (p.works > best.works ? p : best));
}

/** How many of the member's saved papers a row's references hold. */
export function citesSaved(refs: readonly string[], saved: ReadonlySet<string>): number {
  let n = 0;
  for (const r of new Set(refs)) if (saved.has(r)) n++;
  return n;
}
