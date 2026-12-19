/**
 * The place at /rmh-research/authors/$authorId/works: one researcher's papers, as sheets, most cited first or newest
 * first. The order is one choice sheet that prints the other order and goes there. Each paper is a leaf that opens
 * the paper (or, for one the site has no address for, its landing page). A longer list is paged through `next` and
 * `prev` and never cut. The way back is the researcher's record, then the researchers, then the lobby. Pure: the
 * page hands in the answer and the words.
 */
import { isWorkAddress } from '@/lib/rmh-research/scholar/ids';
import type { WorkListResponse } from '@/lib/rmh-research/scholar.contract';
import type { WorkSummary } from '@/lib/rmh-research/scholar/types';
import { paperLink } from '../paper-link';
import { byline } from '../silo/silo-data';
import { placeIdOf, rankOf } from '../silo/place';
import type { Place, PlaceLink, PlaceSheet } from '../silo/silo-types';

export type WorksOrder = 'cited' | 'newest';
export const WORKS_MAX_PAGES = 50;

export interface WorksPlaceWords {
  /** "Papers". */
  title: string;
  /** The researcher's name once known, else ''. */
  name: string;
  /** The line under the title: the name, and the count or the note that only the top ten are listed. */
  line(total: number | null, top: boolean): string;
  /** The kind word of the record and of the way back to it. */
  researcher: string;
  researchers: string;
  lobby: string;
  paper: string;
  untitled: string;
  etAl: string;
  /** The kind line of the order sheet. */
  order: string;
  /** "Most cited" and "Newest". */
  cited: string;
  newest: string;
  /** "Papers 21 to 40". */
  range(from: number, to: number): string;
  fieldName(id: number, fallback: string): string;
  failed: string;
  none: string;
}

export interface WorksPlaceInput {
  authorId: string;
  order: WorksOrder;
  page: number;
  data: WorkListResponse | null;
  status: 'pending' | 'error' | 'success';
}

const base = (authorId: string) => `/rmh-research/authors/${encodeURIComponent(authorId)}/works`;

/** The canonical address of a page of a researcher's papers in an order. */
export function worksAddress(authorId: string, order: WorksOrder, page: number): string {
  return placeIdOf(base(authorId), { ...(order === 'newest' ? { sort: 'newest' } : {}), ...(page > 1 ? { page } : {}) }) ?? base(authorId);
}

/** A paper as a sheet, or null when it has nowhere to lead. */
function paperSheet(w: WorkSummary, words: WorksPlaceWords): PlaceSheet | null {
  const title = w.title.trim() || words.untitled;
  const meta = byline(w.authors.map((a) => a.name), w.moreAuthors, w.year, w.venue, words.etAl);
  const note = w.field ? words.fieldName(w.field.id, w.field.name) : '';
  const face = { kind: words.paper, title, meta, ...(note ? { note } : {}), open: 'go' as const };
  if (w.id && isWorkAddress(w.id)) {
    return { role: 'leaf', target: { kind: 'paper', workId: w.id }, record: { ...face, id: `works:paper:${w.id}` } };
  }
  const link = paperLink(w.id, w.locations.landingUrl);
  if (link?.kind !== 'external') return null;
  return { role: 'leaf', target: { kind: 'external', href: link.href }, record: { ...face, id: `works:out:${link.href}` } };
}

export function worksPlace(input: WorksPlaceInput, words: WorksPlaceWords): Place {
  const { authorId, order, page } = input;
  const id = worksAddress(authorId, order, page);
  const data = input.status === 'success' ? input.data : null;
  const recordHref = `/rmh-research/authors/${encodeURIComponent(authorId)}`;
  const door = (p: number, title: string): PlaceLink => ({ href: worksAddress(authorId, order, p), title });

  const perPage = data?.perPage ?? 20;
  const top = data?.mode === 'top';
  const pages = data && !top ? Math.max(1, Math.min(WORKS_MAX_PAGES, Math.ceil(data.total / perPage))) : 1;
  const rangeOf = (p: number) => words.range((p - 1) * perPage + 1, Math.min(p * perPage, data?.total ?? p * perPage));

  const prev: PlaceLink | undefined = page > 1 ? door(page - 1, rangeOf(page - 1)) : undefined;
  const next: PlaceLink | undefined = data && page < pages ? door(page + 1, rangeOf(page + 1)) : undefined;
  const head = {
    id,
    title: words.title,
    back: [
      { href: recordHref, title: words.name || words.researcher },
      { href: '/rmh-research/authors', title: words.researchers },
      { href: '/rmh-research', title: words.lobby },
    ],
    ...(prev ? { prev } : {}),
    ...(next ? { next } : {}),
    rank: rankOf(id),
  };

  if (input.status === 'pending') return { ...head, line: words.line(null, false), sheets: [], state: 'loading' };
  const one = (sheetId: string, title: string, target: PlaceSheet['target']): PlaceSheet[] => [
    { role: 'leaf', target, record: { id: sheetId, kind: words.title, title, meta: '', open: 'go' } },
  ];
  if (input.status === 'error' || !data) {
    return { ...head, line: words.line(null, false), sheets: one('works:failed', words.failed, { kind: 'retry' }), state: 'failed' };
  }
  const papers = data.results.map((w) => paperSheet(w, words)).filter((s): s is PlaceSheet => s !== null);
  if (papers.length === 0) {
    return { ...head, line: words.line(0, false), sheets: one('works:empty', words.none, { kind: 'href', href: recordHref }), state: 'empty' };
  }
  // A two-way choice prints the other state and goes there.
  const other: WorksOrder = order === 'cited' ? 'newest' : 'cited';
  const choice: PlaceSheet = {
    role: 'choice',
    target: { kind: 'href', href: worksAddress(authorId, other, 1) },
    record: { id: `works:order:${other}`, kind: words.order, title: other === 'cited' ? words.cited : words.newest, meta: '', open: 'go' },
  };
  return { ...head, line: words.line(data.total, top), sheets: [choice, ...papers], state: 'ready' };
}
