/**
 * The place at /rmh-research/authors: the researchers whose r-index has been measured here, highest first, one page of
 * the list at a time. Each is a leaf sheet that opens the researcher's record. When a field narrows the list, one
 * choice sheet names it and clearing it is a click on it (it carries the ruled box). A longer list is paged through
 * `next` and `prev`, titled with the real range, and never cut. Pure: the page hands in the answer and the words.
 *
 * What the list does not offer here, because the wall has no chrome: the field picker (a field's researchers are
 * reached from that field's place, or by this page's flat document) and the pager (the doors do it).
 */
import { placeIdOf, rankOf } from '../silo/place';
import type { Place, PlaceLink, PlaceSheet } from '../silo/silo-types';
import type { RegisterPage } from '@/lib/rmh-research/scholar/types';

export const RESEARCHERS_PATH = '/rmh-research/authors';
/** The list keeps no more than this many pages. */
export const RESEARCHERS_MAX_PAGES = 50;

export interface ResearchersPlaceWords {
  title: string;
  /** "412 measured", or '' while the count is unknown. */
  line(total: number | null): string;
  lobby: string;
  fields: string;
  reports: string;
  /** The kind line of the field choice. */
  fieldKind: string;
  /** The kind line of a researcher's sheet: "Researcher". */
  researcher: string;
  /** "r 42". */
  r(r: number): string;
  /** "h 30 · 120 works", the second line of a sheet. */
  counts(h: number | null, works: number): string;
  /** The name of a field of science. */
  field(id: number): string;
  /** "Researchers 26 to 50". */
  range(from: number, to: number): string;
  failed: string;
  /** Nobody measured yet (in the field, when one is named). */
  empty(fieldName: string | null): string;
}

export interface ResearchersPlaceInput {
  /** Field id 11 to 36, or undefined for every field. */
  field?: number;
  /** 1 or more. */
  page?: number;
  /** The answer of the list, or null before it has come. */
  data: RegisterPage | null;
  status: 'pending' | 'error' | 'success';
}

/** The canonical address of a page of the list. */
export function researchersAddress(field: number | undefined, page: number): string {
  return placeIdOf(RESEARCHERS_PATH, { ...(field ? { field } : {}), ...(page > 1 ? { page } : {}) }) ?? RESEARCHERS_PATH;
}

export function researchersPlace(input: ResearchersPlaceInput, words: ResearchersPlaceWords): Place {
  const field = input.field;
  const page = input.page ?? 1;
  const id = researchersAddress(field, page);
  const data = input.status === 'success' ? input.data : null;
  const door = (title: string, p: number): PlaceLink => ({ href: researchersAddress(field, p), title });
  const all: PlaceLink = { href: RESEARCHERS_PATH, title: words.title };
  const lobby: PlaceLink = { href: '/rmh-research', title: words.lobby };

  const perPage = data?.perPage ?? 25;
  const pages = data ? Math.max(1, Math.min(RESEARCHERS_MAX_PAGES, Math.ceil(data.total / perPage))) : 1;
  const rangeOf = (p: number) => words.range((p - 1) * perPage + 1, Math.min(p * perPage, data?.total ?? p * perPage));

  const prev: PlaceLink | undefined = page > 1 ? door(rangeOf(page - 1), page - 1) : field ? undefined : { href: '/rmh-research/fields', title: words.fields };
  const next: PlaceLink | undefined =
    data && page < pages ? door(rangeOf(page + 1), page + 1) : field ? undefined : { href: '/rmh-research/reports', title: words.reports };

  const head = {
    id,
    title: words.title,
    back: field ? [all, lobby] : [lobby],
    ...(prev ? { prev } : {}),
    ...(next ? { next } : {}),
    rank: rankOf(id),
  };

  if (input.status === 'pending') return { ...head, line: words.line(null), sheets: [], state: 'loading' };
  const one = (sheetId: string, title: string, target: PlaceSheet['target']): PlaceSheet[] => [
    { role: 'leaf', target, record: { id: sheetId, kind: words.researcher, title, meta: '', open: 'go' } },
  ];
  if (input.status === 'error' || !data) {
    return { ...head, line: words.line(null), sheets: one('register:failed', words.failed, { kind: 'retry' }), state: 'failed' };
  }
  if (data.entries.length === 0) {
    return {
      ...head,
      line: words.line(0),
      sheets: one('register:empty', words.empty(field ? words.field(field) : null), { kind: 'retry' }),
      state: 'empty',
    };
  }

  const sheets: PlaceSheet[] = [];
  if (field) {
    sheets.push({
      role: 'choice',
      current: true,
      target: { kind: 'href', href: RESEARCHERS_PATH },
      record: { id: `register:field:${field}`, kind: words.fieldKind, title: words.field(field), meta: '', open: 'go' },
    });
  }
  for (const e of data.entries) {
    const note = e.field ? words.field(e.field.id) : '';
    sheets.push({
      role: 'leaf',
      target: { kind: 'researcher', id: e.id },
      record: {
        id: `register:researcher:${e.id}`,
        kind: words.researcher,
        title: e.name,
        meta: e.institution ?? '',
        note: [words.r(e.r), words.counts(e.h, e.works), note].filter(Boolean).join(' · '),
        open: 'go',
      },
    });
  }
  return { ...head, line: words.line(data.total), sheets, state: 'ready' };
}
