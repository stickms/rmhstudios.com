/**
 * The place at /rmh-research/fields/$fieldId, as data: what the field has cited most (leaves), its busiest topics (each
 * a place, the results of a search inside the field, open to anyone) and the way to its researchers (a place). Pure: the page hands in
 * the field, the feed's state, the papers already made into sheets and the words.
 *
 * The order is the order the sheets hang in (`placeSlot`): the papers first, because they are what the field has to
 * show, then the topics, then the researchers. A feed that has not answered hangs the title and blanks; one that failed
 * or has nothing is one sheet with the sentence the page always had. A field has no choices of its own.
 * At most 12 papers, 10 topics and the one researchers sheet: 23 sheets, which is what a phone's wall holds.
 */
import { placeIdOf, rankOf } from '../silo/place';
import type { SiloEntry } from '../silo/silo-data';
import type { Place, PlaceSheet } from '../silo/silo-types';

export const FIELD_PAPERS_MAX = 12;
export const FIELD_TOPICS_MAX = 10;

export type FieldFeedState =
  /** Not answered yet. */
  | { status: 'loading' }
  | { status: 'failed' }
  /** Answered: the papers as sheets, the topics by name and count. */
  | { status: 'ready'; papers: readonly SiloEntry[]; topics: readonly { name: string; count: number }[] };

export interface FieldPlaceWords {
  /** The field's name, the title sheet. */
  title: string;
  /** The line under it. */
  line: string;
  /** The way back: Fields, then the lobby. */
  fields: string;
  lobby: string;
  /** The kind line of a topic sheet, and of the researchers sheet. */
  topic: string;
  researcher: string;
  /** "Researchers in Chemistry". */
  researchers: string;
  /** "1,204 works". */
  works(count: number): string;
  failed: string;
  none: string;
}

/** The address of the results of a search for a topic inside the field. */
export const topicHref = (name: string, fieldId: number): string =>
  `/rmh-research/search?${new URLSearchParams({ q: name, field: String(fieldId), sort: 'cited' }).toString()}`;

/** The field place. `pathname` is the field's own address (`/rmh-research/fields/<slug>`). */
export function fieldPlace(field: { id: number; slug: string }, feed: FieldFeedState, words: FieldPlaceWords): Place {
  const pathname = `/rmh-research/fields/${field.slug}`;
  const id = placeIdOf(pathname) ?? pathname;
  const base = {
    id,
    title: words.title,
    line: words.line,
    back: [
      { href: '/rmh-research/fields', title: words.fields },
      { href: '/rmh-research', title: words.lobby },
    ],
    rank: rankOf(id),
  };
  const one = (suffix: string, title: string, target: PlaceSheet['target']): PlaceSheet[] => [
    { role: 'leaf', target, record: { id: `field:${field.id}:${suffix}`, kind: '', title, meta: '', open: 'go' } },
  ];
  if (feed.status === 'loading') return { ...base, sheets: [], state: 'loading' };
  if (feed.status === 'failed') return { ...base, sheets: one('failed', words.failed, { kind: 'retry' }), state: 'failed' };

  const seen = new Set<string>();
  const papers: PlaceSheet[] = [];
  for (const e of feed.papers) {
    if (seen.has(e.record.id)) continue;
    seen.add(e.record.id);
    papers.push({ role: 'leaf', target: e.target, record: e.record });
    if (papers.length >= FIELD_PAPERS_MAX) break;
  }
  const names = new Set<string>();
  const topics: PlaceSheet[] = [];
  for (const tp of feed.topics) {
    const name = tp.name.trim();
    if (!name || names.has(name)) continue;
    names.add(name);
    topics.push({
      role: 'place',
      target: { kind: 'href', href: topicHref(name, field.id) },
      record: { id: `field:${field.id}:topic:${name}`, kind: words.topic, title: name, meta: words.works(tp.count), open: 'go' },
    });
    if (topics.length >= FIELD_TOPICS_MAX) break;
  }
  if (papers.length === 0 && topics.length === 0) return { ...base, sheets: one('none', words.none, { kind: 'retry' }), state: 'empty' };
  const people: PlaceSheet = {
    role: 'place',
    target: { kind: 'href', href: `/rmh-research/authors?field=${field.id}` },
    record: { id: `field:${field.id}:researchers`, kind: words.researcher, title: words.researchers, meta: '', open: 'go' },
  };
  return { ...base, sheets: [...papers, ...topics, people], state: 'ready' };
}
