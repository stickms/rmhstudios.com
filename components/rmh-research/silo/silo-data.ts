/**
 * The silo's records: a pure mapping from what the research API answers to the sheets on the wall
 * (`SiloRecord`, silo-types.ts). Nothing is made up here. A list the API has not answered yet gives
 * no sheets, and each section but Reports ends with the sheet that opens its own page.
 *
 * The six stacks, in ring order: Search (the last question's results, or this week's most cited papers), Fields (the
 * ten busiest, Topics, all fields), Researchers (ten measured people, the r-index method, all researchers), Reports
 * (the three reports and Sources and credits), Free to read (eleven readable papers, then the local reader) and
 * Library (eleven kept papers, then the library). The row under the ring hangs the sheets held lately.
 *
 * Every record comes with its target, which says where the sheet leads. SiloHome.tsx turns a target
 * into a typed route. Words reach this file already translated, in `SiloWords`.
 */
import type { BrowserKeep } from '@/lib/rmh-research/browser-keeps';
import type { SavedWorkView } from '@/lib/rmh-research/library.contract';
import type { PulseResponse, SearchResponse } from '@/lib/rmh-research/scholar.contract';
import { FIELDS } from '@/lib/rmh-research/scholar/fields';
import { isWorkAddress } from '@/lib/rmh-research/scholar/ids';
import type { FieldRef, RegisterEntry, WorkSummary } from '@/lib/rmh-research/scholar/types';
import { paperLink } from '../paper-link';
import { SECTIONS, type SectionId } from '../page-keys';
import type { LatelyEntry } from '../paper/lately';
import type { Place, PlaceLink, PlaceSheet, SiloRecord } from './silo-types';

/** The six sections, in the order the wall and the running head name them. */
export const SILO_SECTIONS: readonly SectionId[] = SECTIONS;
/** Sheets one section shows. */
export const SILO_MAX = 12;
/** Records ahead of a section's own page sheet. */
export const SILO_LIST = SILO_MAX - 1;
/** Fields before the Topics sheet and the sheet for all of them. */
export const SILO_FIELDS = SILO_MAX - 2;
/** Researchers before the method sheet and the sheet for all of them. */
export const SILO_PEOPLE = SILO_MAX - 2;
/** The Reports stack, in order. */
export const REPORT_PAGES = ['psychology', 'feature-leak', 'optimization', 'sources'] as const satisfies readonly SiloPageId[];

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

/** The most sheets held lately that hang under the ring. */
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
  nothing: string;
  failed: string;
  summary: string;
  noSummary: string;
  authors: string;
  topics: string;
  openPaper: string;
  readHere: string;
  keep: string;
  kept: string;
  /** The name of each page, as its own page writes it. */
  pageName: Record<SiloPageId, string>;
  fieldName(id: number): string;
  /** "12,480 articles", in the reader's language. */
  articles(count: number): string;
  /** "r 42". */
  rValue(r: number): string;
  allResults(q: string): string;
  /** "All 26 fields". */
  allFields: string;
  allPeople: string;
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

/** A researcher as a sheet that leads to their page. */
function researcherEntry(
  section: SectionId,
  who: { id: string; name: string; institution: string | null; field: FieldRef | null },
  words: SiloWords,
  noted?: string,
): SiloEntry {
  const note = noted ?? (who.field ? words.fieldName(who.field.id) || who.field.name : '');
  return {
    record: { id: `${section}:researcher:${who.id}`, kind: words.researcher, title: who.name, meta: who.institution ?? '', ...(note ? { note } : {}), open: 'go' },
    target: { kind: 'researcher', id: who.id },
  };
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

/** The sheet that opens a page of the site. The three reports are named as reports. */
export function pageEntry(section: string, page: SiloPageId, words: SiloWords): SiloEntry {
  const report = page === 'psychology' || page === 'feature-leak' || page === 'optimization';
  return {
    record: { id: `${section}:page:${page}`, kind: report ? words.report : words.page, title: words.pageName[page], meta: '', open: 'go' },
    target: { kind: 'page', page },
  };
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

export type SearchAnswer = { q: string; data: SearchResponse | null; failed: boolean };

/**
 * Search. Before a question, the papers of the pulse. After one, its first results and the sheet that opens the
 * full search for it. An identifier that resolved (a DOI, an ORCID, an OpenAlex id) gives the one sheet for that
 * paper or researcher. While indexes are still answering and no row has come, the one sheet opens the full search,
 * which keeps asking. With no hits, or no answer, one sheet says so and leads to the same page.
 */
export function searchEntries(pulse: PulseResponse | null | undefined, answer: SearchAnswer | null, words: SiloWords): SiloEntry[] {
  if (!answer) {
    const papers = cap(
      pulseRows(pulse).map((w) => paperEntry('search', w, words)),
      SILO_MAX,
    );
    return papers.length ? papers : [pageEntry('search', 'search', words)];
  }
  const target: SiloTarget = { kind: 'search', q: answer.q };
  const one = (id: string, title: string): SiloEntry[] => [{ record: { id: `search:${id}`, kind: words.search, title, meta: answer.q, open: 'go' }, target }];
  const all: SiloEntry = { record: { id: 'search:all', kind: words.search, title: words.allResults(answer.q), meta: '', open: 'go' }, target };
  const data = answer.data;
  if (answer.failed || !data) return one('failed', words.failed);
  const rows: (SiloEntry | null)[] =
    data.kind === 'authors'
      ? data.results.map((r) =>
          researcherEntry('search', { id: r.id, name: r.name, institution: r.institution?.name ?? null, field: r.fields[0] ?? null }, words),
        )
      : data.results.map((w) => paperEntry('search', w, words));
  if (data.resolved) {
    const { kind, id } = data.resolved;
    const own = rows.find((e) => e && (kind === 'author' ? e.target.kind === 'researcher' && e.target.id === id : e.target.kind === 'paper' && e.target.workId === id));
    if (own) return [own];
    // The row did not come with the answer: the sheet still leads to the page the identifier names.
    return [
      kind === 'author'
        ? { record: { id: `search:researcher:${id}`, kind: words.researcher, title: answer.q, meta: '', open: 'go' }, target: { kind: 'researcher', id } }
        : { record: { id: `search:paper:${id}`, kind: words.paper, title: answer.q, meta: '', open: 'go' }, target: { kind: 'paper', workId: id } },
    ];
  }
  const found = cap(rows, SILO_LIST);
  if (found.length) return [...found, all];
  if (data.kind === 'works' && data.pending.length > 0) return [all];
  return one('none', words.nothing);
}

/**
 * Fields: the ten busiest in the pulse (without counts they keep the table's own order and carry no figure), then the
 * Topics sheet, then the sheet for all of them.
 */
export function fieldEntries(pulse: PulseResponse | null | undefined, words: SiloWords): SiloEntry[] {
  const counts = new Map((pulse && pulse.mode !== 'top' ? pulse.fields : []).map((f) => [f.id, f.count]));
  const ordered = FIELDS.map((f, i) => ({ f, i, n: counts.get(f.id) ?? 0 })).sort((a, b) => b.n - a.n || a.i - b.i);
  const fields = ordered.slice(0, SILO_FIELDS).map(({ f, n }): SiloEntry => ({
    record: { id: `fields:field:${f.id}`, kind: words.field, title: words.fieldName(f.id) || f.name, meta: n > 0 ? words.articles(n) : '', open: 'go' },
    target: { kind: 'field', slug: f.slug },
  }));
  const all = pageEntry('fields', 'fields', words);
  return [...fields, pageEntry('fields', 'topics', words), { ...all, record: { ...all.record, title: words.allFields } }];
}

/**
 * Researchers: ten measured people, each leading to their own page with the institution and `r 42` on the wall face,
 * then the sheet that defines the r-index, then the sheet for all of them.
 */
export function registerEntries(entries: readonly RegisterEntry[] | null | undefined, words: SiloWords): SiloEntry[] {
  const people = cap(
    (entries ?? []).map((e) => researcherEntry('register', e, words, words.rValue(e.r))),
    SILO_PEOPLE,
  );
  const all = pageEntry('register', 'register', words);
  return [...people, pageEntry('register', 'rindex-method', words), { ...all, record: { ...all.record, title: words.allPeople } }];
}

/** Reports: the three written reports, then Sources and credits. Fixed; nothing is asked for. */
export function reportEntries(words: SiloWords): SiloEntry[] {
  return REPORT_PAGES.map((page) => pageEntry('reports', page, words));
}

/** The reader: the pulse's papers whose free copy the site may serve and whose address the reader's route takes. */
export function readerEntries(pulse: PulseResponse | null | undefined, words: SiloWords): SiloEntry[] {
  const readable = cap(
    pulseRows(pulse)
      .filter((w) => w.locations.readable && isReaderAddress(w.id))
      .map((w): SiloEntry | null => {
        const e = paperEntry('reader', w, words);
        return e ? { record: { ...e.record, open: 'go' }, target: { kind: 'reader', workId: w.id } } : null;
      }),
    SILO_LIST,
  );
  return [...readable, pageEntry('reader', 'reader', words)];
}

/** The library: the account's saved papers, or the papers kept in this browser. With nothing kept, only its page. */
export function libraryEntries(
  source: { saved: readonly SavedWorkView[] } | { keeps: readonly BrowserKeep[] } | null,
  words: SiloWords,
): SiloEntry[] {
  const row = (id: string, title: string, meta: string): SiloEntry => ({
    record: { id: `library:paper:${id}`, kind: words.paper, title: title.trim() || words.untitled, meta, open: 'go' },
    target: { kind: 'paper', workId: id },
  });
  const rows = !source
    ? []
    : 'saved' in source
      ? source.saved.map((s) => row(s.workId, s.title, clean([s.authors, s.year, s.venue]).join(', ')))
      : source.keeps.map((k) => row(k.id, k.rec.title, byline(k.rec.authors, k.rec.moreAuthors, k.rec.year, k.rec.venue, words.etAl)));
  return [...cap(rows, SILO_LIST), pageEntry('library', 'library', words)];
}

/**
 * A list page echoed on the wall: the papers that page lists, first eleven, then the section's own page sheet. A
 * field's papers hang in Fields and a researcher's works in Researchers, so coming back to the room from that page
 * shows what the page showed.
 */
export function listEntries(section: SectionId, works: readonly WorkSummary[], words: SiloWords): SiloEntry[] {
  const papers = cap(
    works.map((w) => paperEntry(section, w, words)),
    SILO_LIST,
  );
  return [...papers, pageEntry(section, section === 'reports' ? 'sources' : section, words)];
}

/**
 * The row under the ring: the sheets held lately, newest first, at most six, each with the face it had on the wall.
 * With none the row is bare and nothing hangs there. A sheet held again is one sheet, not two.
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
