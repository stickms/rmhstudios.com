/**
 * The silo's records: a pure mapping from what the research API answers to the sheets on the wall
 * (`SiloRecord`, silo-types.ts). Nothing is made up here. It holds what every place shares: the sheet of a paper, the
 * lobby (five places and the pulse's papers), the sheets held lately and the way back. Each other place makes its own
 * sheets in its builder (places/*-place.ts).
 *
 * Every record comes with its target, which says where the sheet leads. SheetLink.tsx turns a target into a typed
 * route. Words reach this file already translated, in `SiloWords`.
 */
import type { PulseResponse } from '@/lib/rmh-research/scholar.contract';
import { isWorkAddress } from '@/lib/rmh-research/scholar/ids';
import type { WorkSummary } from '@/lib/rmh-research/scholar/types';
import { paperLink } from '../paper-link';
import type { SectionId } from '../page-keys';
import type { LatelyEntry } from '../paper/lately';
import type { Place, PlaceLink, PlaceSheet, SiloRecord } from './silo-types';

/** Pages that have a sheet of their own: the five stacks' doors (Reports has none) and the pages inside the stacks. */
export type SiloPageId =
  | SectionId
  | 'topics'
  | 'rindex-method'
  | 'sources'
  | 'psychology'
  | 'feature-leak'
  | 'optimization';

/** Where each page's sheet leads. */
export const PAGE_TO = {
  search: '/rmh-research/search',
  reports: '/rmh-research/reports',
  fields: '/rmh-research/fields',
  register: '/rmh-research/authors',
  reader: '/rmh-research/read',
  library: '/rmh-research/library',
  topics: '/rmh-research/topics',
  'rindex-method': '/rmh-research/r-index',
  sources: '/rmh-research/sources',
  psychology: '/rmh-research/psychology',
  'feature-leak': '/rmh-research/reports/feature-leak',
  optimization: '/rmh-research/reports/optimization',
} as const satisfies Record<SiloPageId, string>;

/** The most sheets held lately that hang on the way back. */
export const SILO_LATELY = 6;

export type SiloTarget =
  | { kind: 'paper'; workId: string }
  | { kind: 'reader'; workId: string }
  | { kind: 'researcher'; id: string }
  | { kind: 'field'; slug: string }
  | { kind: 'page'; page: SiloPageId }
  | { kind: 'search'; q: string }
  /** A failed place's one sheet: asking again (the page that published the place says how). */
  | { kind: 'retry' }
  /** An address of the site the reader held lately (`rr-lately`). */
  | { kind: 'href'; href: string }
  | { kind: 'external'; href: string };

export type SiloEntry = { record: SiloRecord; target: SiloTarget };

export type SiloWords = {
  paper: string;
  researcher: string;
  field: string;
  page: string;
  report: string;
  search: string;
  untitled: string;
  etAl: string;
  /** The name of each page, as its own page writes it. */
  pageName: Record<SiloPageId, string>;
  fieldName(id: number): string;
};

const clean = (parts: readonly (string | number | null | undefined)[]) =>
  parts.map((p) => (p == null ? '' : String(p).trim())).filter(Boolean);

/** "A. Author, B. Author et al., 2024, Venue": the first two names, then the year and the venue as the source gave them. */
export function byline(authors: readonly string[], more: boolean, year: number | null, venue: string | null, etAl: string): string {
  const names = authors.map((a) => a.trim()).filter(Boolean);
  const head = names.slice(0, 2).join(', ');
  const who = head && (more || names.length > 2) ? `${head} ${etAl}` : head;
  return clean([who, year, venue]).join(', ');
}

/**
 * A paper the site reader can be linked to. Its route takes the address as one path segment, and a `/` in a
 * segment is sent as `%2F`, which the web server refuses on a full load (paper-link.ts). A DOI always has one,
 * so a paper known only by its DOI has no reader link here; its own page still leads to the reader.
 */
export function isReaderAddress(id: string): boolean {
  return isWorkAddress(id) && !id.includes('/');
}

/**
 * A paper as a sheet. With an address the site can open it goes to its own page; with only a landing page it
 * leaves for that page; with neither there is nowhere to go and it is left out.
 */
export function paperEntry(section: SectionId | 'lobby', w: WorkSummary, words: SiloWords): SiloEntry | null {
  const title = w.title.trim() || words.untitled;
  const meta = byline(
    w.authors.map((a) => a.name),
    w.moreAuthors,
    w.year,
    w.venue,
    words.etAl,
  );
  const note = w.field ? words.fieldName(w.field.id) || w.field.name : '';
  const base = { kind: words.paper, title, meta, ...(note ? { note } : {}) };
  if (w.id && isWorkAddress(w.id)) {
    return { record: { ...base, id: `${section}:paper:${w.id}`, open: 'go' }, target: { kind: 'paper', workId: w.id } };
  }
  const link = paperLink(w.id, w.locations.landingUrl);
  if (link?.kind !== 'external') return null;
  return { record: { ...base, id: `${section}:out:${link.href}`, open: 'go' }, target: { kind: 'external', href: link.href } };
}

/** Entries with a repeated id dropped (an index can list one paper twice), then cut to what a section shows. */
function cap(entries: readonly (SiloEntry | null)[], n: number): SiloEntry[] {
  const seen = new Set<string>();
  const out: SiloEntry[] = [];
  for (const e of entries) {
    if (!e || seen.has(e.record.id)) continue;
    seen.add(e.record.id);
    out.push(e);
    if (out.length >= n) break;
  }
  return out;
}

/** The pulse, when it has one: 'top' means it could not be fetched and is empty. */
const pulseRows = (pulse: PulseResponse | null | undefined): WorkSummary[] => (pulse && pulse.mode !== 'top' ? pulse.results : []);

/**
 * The sheets held lately, which fill the way back after the place's parents, newest first, at most six, each with the face it had on the wall.
 * With none nothing hangs there. A sheet held again is one sheet, not two.
 */
export function latelyEntries(list: readonly LatelyEntry[]): SiloEntry[] {
  const seen = new Set<string>();
  const out: SiloEntry[] = [];
  for (const l of list) {
    if (seen.has(l.href)) continue;
    seen.add(l.href);
    out.push({
      record: { id: `lately:${l.href}`, kind: l.kind, title: l.title, meta: l.meta, open: 'go' },
      target: { kind: 'href', href: l.href },
    });
    if (out.length >= SILO_LATELY) break;
  }
  return out;
}

/** A place's sheets from entries: leaves (papers, pages that are read) and places (lists). */
export const asSheets = (entries: readonly SiloEntry[], role: PlaceSheet['role']): PlaceSheet[] => entries.map((e) => ({ record: e.record, target: e.target, role }));

/** The lobby's door to one list: its name large, its line under it. */
export type LobbyDoor = { page: Exclude<SectionId, 'search'>; name: string; line: string };

/** How many of the pulse's papers hang in the lobby, in the two rows over the eye row. */
export const LOBBY_PAPERS = 12;

/**
 * The lobby: the blank sheet straight ahead (the scene's title sheet), five sheets that are places in the ring's order,
 * and the twelve papers of the pulse as leaves. Before the pulse has answered only the five places hang, and the papers
 * fall in when it does. Nothing is made up here.
 */
export function lobbyPlace(
  pulse: PulseResponse | null | undefined,
  words: SiloWords,
  doors: readonly LobbyDoor[],
  head: { title: string; next: { href: string; title: string } },
): Place {
  const places: PlaceSheet[] = doors.map((d) => ({
    record: { id: `lobby:place:${d.page}`, kind: '', title: d.name, meta: '', note: d.line, open: 'go', large: true },
    target: { kind: 'page', page: d.page },
    role: 'place',
  }));
  const papers = cap(
    pulseRows(pulse).map((w) => paperEntry('lobby', w, words)),
    LOBBY_PAPERS,
  );
  return {
    id: '/rmh-research',
    title: head.title,
    line: '',
    back: [],
    next: head.next,
    sheets: [...places, ...asSheets(papers, 'leaf')],
    state: 'ready',
    rank: [0, 0],
  };
}

/**
 * The row under the eye: the place's parents first (`back[0]` at column 1, `[1]` at 11, `[2]` at 3), then the sheets
 * held lately in the cells that are left, six in all. A parent that is also held lately is hung once.
 */
export function backEntries(back: readonly PlaceLink[], lately: readonly SiloEntry[], max = 6): SiloEntry[] {
  const seen = new Set<string>();
  const out: SiloEntry[] = [];
  for (const b of back.slice(0, 3)) {
    if (seen.has(b.href)) continue;
    seen.add(b.href);
    out.push({ record: { id: `back:${b.href}`, kind: '', title: b.title, meta: '', open: 'go' }, target: { kind: 'href', href: b.href } });
  }
  for (const l of lately) {
    const href = l.target.kind === 'href' ? l.target.href : null;
    if (href !== null && seen.has(href)) continue;
    if (href !== null) seen.add(href);
    out.push(l);
  }
  return out.slice(0, max);
}
