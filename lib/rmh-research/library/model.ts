/**
 * The pure half of the saved library: tag tidying, the byline and snapshot cut from a paper, the list cursor and the
 * mapping from a stored row to what the page shows. No database client and no I/O (the database names here are types
 * only), so it is tested without a database and the schemas can share it.
 */
import type { Db } from '@/lib/db';
import { initials, splitName } from '../cite';
import { toCiteRecord, type CiteRecord } from '../cite-record';
import { LIBRARY_LIMITS, type LibrarySort, type SavedWorkView } from '../library.contract';
import type { Work } from '../scholar/types';

type ResearchSavedWork = Db.Row<'researchSavedWork'>;

// ── paper addresses ──────────────────────────────────────────────────────

/**
 * The two addresses a saved paper is kept under: an OpenAlex work id or a PubMed id. Saving turns any other address
 * (a DOI, a PMCID) into one of these, so the item routes take nothing else.
 */
const SAVED_ID = /^(?:w\d{2,12}|pmid:\d{1,9})$/i;

export function isSavedWorkId(id: string): boolean {
  return SAVED_ID.test(id.trim());
}

/** `w123` and `W123` are the same paper, as are `PMID:9` and `pmid:9`; the stored form is `W123` and `pmid:9`. */
export function normaliseWorkId(id: string): string {
  const t = id.trim();
  return /^w/i.test(t) ? t.toUpperCase() : t.toLowerCase();
}

/**
 * A comma list of saved-paper addresses, normalised and without repeats. Null when any entry is malformed or there
 * are more than the export takes, so a typo is refused rather than silently dropped from the file.
 */
export function parseIdList(raw: string): string[] | null {
  const parts = raw
    .split(',')
    .map((p) => p.trim())
    .filter(Boolean);
  if (!parts.length || parts.length > LIBRARY_LIMITS.exportIds) return null;
  if (!parts.every(isSavedWorkId)) return null;
  return [...new Set(parts.map(normaliseWorkId))];
}

// ── tags ─────────────────────────────────────────────────────────────────

/** One tag as stored: Unicode-normalised, trimmed, inner runs of whitespace closed to one space. */
export function normaliseTag(raw: string): string {
  return raw.normalize('NFC').replace(/\s+/g, ' ').trim();
}

/** The key two tags are compared by: `Machine learning` and `machine LEARNING` are one tag. */
export function tagKey(tag: string): string {
  return tag.toLowerCase();
}

/** Repeats dropped ignoring case; the first spelling the member wrote is the one kept. */
export function dedupeTags(tags: readonly string[]): string[] {
  const seen = new Set<string>();
  const out: string[] = [];
  for (const tag of tags) {
    const key = tagKey(tag);
    if (seen.has(key)) continue;
    seen.add(key);
    out.push(tag);
  }
  return out;
}

/**
 * Each tag in the spelling the rest of the library already uses, so `ML` on one paper and `ml` on the next stay one
 * entry in the tag list and one filter. `existing` maps a tag's key to its spelling elsewhere in the library.
 */
export function adoptLibraryCasing(tags: readonly string[], existing: ReadonlyMap<string, string>): string[] {
  return dedupeTags(tags.map((t) => existing.get(tagKey(t)) ?? t));
}

// ── the snapshot taken when a paper is saved ─────────────────────────────

/** Cut to `max` UTF-16 units with an ellipsis, never splitting a surrogate pair. Postgres counts characters, so this
 *  never overflows a `VARCHAR(max)`. */
export function clip(text: string, max: number): string {
  if (text.length <= max) return text;
  let cut = text.slice(0, max - 1);
  if (/[\uD800-\uDBFF]$/.test(cut)) cut = cut.slice(0, -1);
  return `${cut.trimEnd()}…`;
}

/** `Jennifer A. Doudna` to `J. Doudna`; an organisation or a single-word name stays as written. */
export function shortName(name: string): string {
  const n = splitName(name);
  if (n.literal !== undefined) return n.literal;
  if (!n.given) return n.family;
  const first = initials(n.given).split(' ')[0];
  return first ? `${first} ${n.family}` : n.family;
}

/** Up to three names in full; past that (or when the source cut the byline), the first two and `et al.`. */
export function bylineOf(names: readonly string[], more: boolean): string {
  const list = names.map((n) => n.trim()).filter(Boolean);
  if (!list.length) return '';
  const cut = more || list.length > 3;
  const shown = (cut ? list.slice(0, 2) : list).map(shortName).join(', ');
  return clip(cut ? `${shown} et al.` : shown, 600);
}

/** The columns a save writes, and a re-save refreshes: everything the library shows that the sources supplied. */
export interface WorkSnapshot {
  title: string;
  authors: string;
  year: number | null;
  venue: string | null;
  doi: string | null;
  fieldId: number | null;
  citation: CiteRecord;
}

export function snapshotOf(work: Work): WorkSnapshot {
  const citation = toCiteRecord(work);
  const doi = work.ids.doi?.trim() || null;
  return {
    title: clip(work.title.trim(), 600),
    authors: bylineOf(citation.authors, citation.moreAuthors),
    year: work.year,
    venue: work.venue ? clip(work.venue.trim(), 300) : null,
    // A cut DOI would point at another paper or at nothing, so one too long for the column is left out; the
    // citation snapshot still carries it whole.
    doi: doi && doi.length <= 200 ? doi : null,
    fieldId: work.field?.id ?? null,
    citation,
  };
}

// ── the stored row as the page sees it ───────────────────────────────────

function isCiteRecord(value: unknown): value is CiteRecord {
  if (!value || typeof value !== 'object' || Array.isArray(value)) return false;
  const v = value as Record<string, unknown>;
  return (
    typeof v.id === 'string' &&
    typeof v.title === 'string' &&
    Array.isArray(v.authors) &&
    typeof v.biblio === 'object' &&
    v.biblio !== null &&
    typeof v.ids === 'object' &&
    v.ids !== null
  );
}

/**
 * The row's citation snapshot. The server writes it, so it is always a `CiteRecord` in practice; a row that somehow
 * holds something else is cited from its own columns rather than breaking the page or the export.
 */
export function citationOf(row: Pick<ResearchSavedWork, 'workId' | 'title' | 'year' | 'venue' | 'doi' | 'citation'>): CiteRecord {
  if (isCiteRecord(row.citation)) return row.citation;
  const pmid = /^pmid:(\d+)$/.exec(row.workId)?.[1] ?? null;
  return {
    id: row.workId,
    title: row.title,
    authors: [],
    moreAuthors: false,
    year: row.year,
    date: null,
    type: null,
    venue: row.venue,
    publisher: null,
    biblio: { volume: null, issue: null, firstPage: null, lastPage: null },
    ids: { openalex: pmid ? null : row.workId, doi: row.doi, pmid, pmcid: null, arxiv: null },
    url: row.doi ? `https://doi.org/${row.doi}` : null,
  };
}

/** What a library query includes so a row carries its highlight count (`SavedWorkView.highlights`). */
export const WITH_HIGHLIGHT_COUNT = { _count: { select: { highlights: true } } } as const;

export function toSavedWorkView(row: ResearchSavedWork & { _count?: { highlights: number } }): SavedWorkView {
  return {
    workId: row.workId,
    title: row.title,
    authors: row.authors,
    year: row.year,
    venue: row.venue,
    doi: row.doi,
    fieldId: row.fieldId,
    tags: row.tags,
    note: row.note,
    status: row.status,
    lastPage: row.lastPage,
    highlights: row._count?.highlights ?? 0,
    createdAt: row.createdAt.toISOString(),
    updatedAt: row.updatedAt.toISOString(),
    citation: citationOf(row),
  };
}

// ── list order and cursor ────────────────────────────────────────────────

/**
 * Where the last row of a page sat in the sort: the sort key's value and the row id that breaks ties. The next page
 * starts strictly after it (keyset paging), so a row added, removed or edited elsewhere never makes a row repeat or go
 * missing, and the cursor still works after the row it came from is deleted.
 */
export interface LibraryCursor {
  sort: LibrarySort;
  /** An ISO timestamp for `added` and `updated`, a year or null for `year`, the title for `title`. */
  value: string | number | null;
  id: string;
}

export function orderFor(sort: LibrarySort): Db.OrderBy<'researchSavedWork'>[] {
  switch (sort) {
    case 'added':
      return [{ createdAt: 'desc' }, { id: 'desc' }];
    case 'updated':
      return [{ updatedAt: 'desc' }, { id: 'desc' }];
    case 'year':
      return [{ year: { sort: 'desc', nulls: 'last' } }, { id: 'desc' }];
    case 'title':
      return [{ title: 'asc' }, { id: 'asc' }];
  }
}

export function cursorFor(row: Pick<ResearchSavedWork, 'id' | 'createdAt' | 'updatedAt' | 'year' | 'title'>, sort: LibrarySort): LibraryCursor {
  switch (sort) {
    case 'added':
      return { sort, value: row.createdAt.toISOString(), id: row.id };
    case 'updated':
      return { sort, value: row.updatedAt.toISOString(), id: row.id };
    case 'year':
      return { sort, value: row.year, id: row.id };
    case 'title':
      return { sort, value: row.title, id: row.id };
  }
}

/**
 * The rows after the cursor, in the order `orderFor` gives. Each branch mirrors its order: a later timestamp or year
 * is earlier in the list, undated papers come after every dated one, and the id settles rows that tie. Titles compare
 * under the column's collation on both sides, so the order and the comparison agree.
 */
export function keysetWhere(c: LibraryCursor): Db.Where<'researchSavedWork'> {
  switch (c.sort) {
    case 'added': {
      const at = new Date(c.value as string);
      return { OR: [{ createdAt: { lt: at } }, { createdAt: at, id: { lt: c.id } }] };
    }
    case 'updated': {
      const at = new Date(c.value as string);
      return { OR: [{ updatedAt: { lt: at } }, { updatedAt: at, id: { lt: c.id } }] };
    }
    case 'year':
      if (c.value === null) return { year: null, id: { lt: c.id } };
      return { OR: [{ year: { lt: c.value as number } }, { year: null }, { year: c.value as number, id: { lt: c.id } }] };
    case 'title':
      return { OR: [{ title: { gt: c.value as string } }, { title: c.value as string, id: { gt: c.id } }] };
  }
}

function toBase64Url(text: string): string {
  let bin = '';
  for (const byte of new TextEncoder().encode(text)) bin += String.fromCharCode(byte);
  return btoa(bin).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

function fromBase64Url(text: string): string | null {
  if (!/^[A-Za-z0-9_-]+$/.test(text)) return null;
  try {
    const bin = atob(text.replace(/-/g, '+').replace(/_/g, '/'));
    return new TextDecoder('utf-8', { fatal: true }).decode(Uint8Array.from(bin, (c) => c.charCodeAt(0)));
  } catch {
    return null;
  }
}

/** Opaque to the client: base64url of `[sort, value, id]`. */
export function encodeCursor(c: LibraryCursor): string {
  return toBase64Url(JSON.stringify([c.sort, c.value, c.id]));
}

/**
 * The cursor, or null when it is malformed or was made for another sort. A cursor is only ever one the server made,
 * so anything that does not read back exactly is refused rather than guessed at.
 */
export function decodeCursor(raw: string, sort: LibrarySort): LibraryCursor | null {
  const json = fromBase64Url(raw);
  if (json === null) return null;
  let parsed: unknown;
  try {
    parsed = JSON.parse(json);
  } catch {
    return null;
  }
  if (!Array.isArray(parsed) || parsed.length !== 3) return null;
  const [s, value, id] = parsed as unknown[];
  if (s !== sort || typeof id !== 'string' || !/^[a-z0-9]{1,40}$/i.test(id)) return null;
  switch (sort) {
    case 'added':
    case 'updated':
      if (typeof value !== 'string' || Number.isNaN(Date.parse(value))) return null;
      return { sort, value: new Date(value).toISOString(), id };
    case 'year':
      if (value !== null && !(typeof value === 'number' && Number.isInteger(value))) return null;
      return { sort, value, id };
    case 'title':
      if (typeof value !== 'string' || value.length > 1200) return null;
      return { sort, value, id };
  }
}
