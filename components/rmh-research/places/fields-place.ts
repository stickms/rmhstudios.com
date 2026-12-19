/**
 * The place at /rmh-research/fields, as data: the 26 fields in domain order, each a sheet that is a place (its own
 * list of papers), then, for a member, Topics. The kind line of a field's sheet is "Field", its meta line the domain and its note the
 * articles published since the pulse window opened, when the pulse has answered. Pure: the page hands in the words.
 * The Topics sheet hangs only for a member.
 *
 * This is the model of a place builder (see the contract in silo/RoomHost.tsx): everything the wall prints comes from
 * the data and the words handed in, an empty or unanswered list gives fewer sheets and never an invented one, the
 * place is always complete enough to hang (the fields are the site's own table, so there is no loading or failed
 * state here), and the sheets stay within `placeCapacity`.
 */
import { DOMAINS, fieldsInDomain } from '@/lib/rmh-research/scholar/fields';
import type { DomainId } from '@/lib/rmh-research/scholar/types';
import type { Place, PlaceSheet } from '../silo/silo-types';

export const FIELDS_PLACE_ID = '/rmh-research/fields';

export interface FieldsPlaceWords {
  /** The place's name, printed on its title sheet. */
  title: string;
  /** The line under it. */
  line: string;
  /** The lobby, the way back. */
  lobby: string;
  /** The next place in the ring. */
  researchers: string;
  /** The kind line of a field's sheet: "Field". The domain is on its typed line, with the count. */
  kind: string;
  /** The Topics sheet's kind line, and its title: null for a reader who is not signed in, who has no list to open there. */
  topic: string;
  topics: string | null;
  domain(id: DomainId): string;
  field(id: number): string;
  /** "12,480 articles". */
  articles(count: number): string;
}

/** The fields place. `counts` is field id to articles (the pulse), or null before it has answered. */
export function fieldsPlace(counts: ReadonlyMap<number, number> | null, words: FieldsPlaceWords): Place {
  const sheets: PlaceSheet[] = DOMAINS.flatMap((d) =>
    fieldsInDomain(d.id).map((f): PlaceSheet => {
      const n = counts?.get(f.id);
      return {
        role: 'place',
        target: { kind: 'field', slug: f.slug },
        record: { id: `fields:field:${f.id}`, kind: words.kind, title: words.field(f.id), meta: words.domain(d.id), ...(n ? { note: words.articles(n) } : {}), open: 'go' },
      };
    }),
  );
  // Topics is a member's own tool: a reader who is signed out is not sent to a sheet that only asks them to sign in.
  if (words.topics) {
    sheets.push({
      role: 'leaf',
      target: { kind: 'page', page: 'topics' },
      record: { id: 'fields:page:topics', kind: words.topic, title: words.topics, meta: '', open: 'go' },
    });
  }
  return {
    id: FIELDS_PLACE_ID,
    title: words.title,
    line: words.line,
    back: [{ href: '/rmh-research', title: words.lobby }],
    prev: { href: '/rmh-research', title: words.lobby },
    next: { href: '/rmh-research/authors', title: words.researchers },
    sheets,
    state: 'ready',
    rank: [1, 0],
  };
}
