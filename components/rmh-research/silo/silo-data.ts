/**
 * The silo's records: a pure mapping from what the research API answers to the sheets on the wall
 * (`SiloRecord`, silo-types.ts). Nothing is made up here. A list the API has not answered yet gives
 * no sheets, and each section ends with the sheet that opens its own page.
 *
 * Every record comes with its target, which says where the sheet leads. SiloHome.tsx turns a target
 * into a typed route. Words reach this file already translated, in `SiloWords`.
 */
import type { BrowserKeep } from '@/lib/rmh-research/browser-keeps';
import type { SavedWorkView } from '@/lib/rmh-research/library.contract';
import type { PulseResponse, SearchResponse } from '@/lib/rmh-research/scholar.contract';
import { FIELDS } from '@/lib/rmh-research/scholar/fields';
import { isWorkAddress } from '@/lib/rmh-research/scholar/ids';
import type { FieldRef, RegisterEntry, Work, WorkSummary } from '@/lib/rmh-research/scholar/types';
import { paperLink } from '../paper-link';
import { SECTIONS, type SectionId } from '../page-keys';
import type { SiloAction, SiloBlock, SiloRecord } from './silo-types';

/** The six sections, in the order the wall and the running head name them. */
export const SILO_SECTIONS: readonly SectionId[] = SECTIONS;
/** Sheets one section shows. */
export const SILO_MAX = 12;
/** Records ahead of a section's own page sheet. */
export const SILO_LIST = SILO_MAX - 1;

export type SiloPageId = SectionId | 'topics' | 'sources' | 'credits' | 'psychology' | 'feature-leak' | 'optimization';

/** The secondary pages that exist as routes, in the order of the row under the ring. */
export const SILO_BELOW: readonly SiloPageId[] = ['topics', 'sources', 'credits', 'psychology', 'feature-leak', 'optimization'];

export type SiloTarget =
  | { kind: 'paper'; workId: string }
  | { kind: 'reader'; workId: string }
  | { kind: 'researcher'; id: string }
  | { kind: 'rindex'; id: string }
  | { kind: 'field'; slug: string }
  | { kind: 'page'; page: SiloPageId }
  | { kind: 'search'; q: string }
  | { kind: 'external'; href: string };

export type SiloEntry = { record: SiloRecord; target: SiloTarget };

export type SiloWords = {
  paper: string;
  researcher: string;
  field: string;
  page: string;
  report: string;
  search: string;
  rindex: string;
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
  /** "r = 42". */
  rValue(r: number): string;
  allResults(q: string): string;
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
): SiloEntry {
  const note = who.field ? words.fieldName(who.field.id) || who.field.name : '';
  return {
    record: { id: `${section}:researcher:${who.id}`, kind: words.researcher, title: who.name, meta: who.institution ?? '', ...(note ? { note } : {}), open: 'go' },
    target: { kind: 'researcher', id: who.id },
  };
}

/**
 * A paper as a sheet. With an address the site can open it reads on the wall; with only a landing page it
 * leaves for that page; with neither there is nowhere to go and it is left out.
 */
export function paperEntry(section: SectionId, w: WorkSummary, words: SiloWords): SiloEntry | null {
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
    return { record: { ...base, id: `${section}:paper:${w.id}`, open: 'read' }, target: { kind: 'paper', workId: w.id } };
  }
  const link = paperLink(w.id, w.locations.landingUrl);
  if (link?.kind !== 'external') return null;
  return { record: { ...base, id: `${section}:out:${link.href}`, open: 'go' }, target: { kind: 'external', href: link.href } };
}

/** The sheet that opens a page of the site. */
export function pageEntry(section: string, page: SiloPageId, words: SiloWords): SiloEntry {
  const report = page === 'feature-leak' || page === 'optimization';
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

/** Fields, the busiest in the pulse first. Without counts they keep the table's own order and carry no figure. */
export function fieldEntries(pulse: PulseResponse | null | undefined, words: SiloWords): SiloEntry[] {
  const counts = new Map((pulse && pulse.mode !== 'top' ? pulse.fields : []).map((f) => [f.id, f.count]));
  const ordered = FIELDS.map((f, i) => ({ f, i, n: counts.get(f.id) ?? 0 })).sort((a, b) => b.n - a.n || a.i - b.i);
  const fields = ordered.slice(0, SILO_LIST).map(({ f, n }): SiloEntry => ({
    record: { id: `fields:field:${f.id}`, kind: words.field, title: words.fieldName(f.id) || f.name, meta: n > 0 ? words.articles(n) : '', open: 'go' },
    target: { kind: 'field', slug: f.slug },
  }));
  return [...fields, pageEntry('fields', 'fields', words)];
}

/** The register: each measured researcher leads to their own page. */
export function registerEntries(entries: readonly RegisterEntry[] | null | undefined, words: SiloWords): SiloEntry[] {
  const people = cap(
    (entries ?? []).map((e) => researcherEntry('register', e, words)),
    SILO_LIST,
  );
  return [...people, pageEntry('register', 'register', words)];
}

/**
 * The r-index. Without a chosen researcher the r-index page shows a worked example on labelled papers, which
 * is no record. The real records are the measurements the register holds: each leads to that researcher's
 * r-index. With none measured, the one sheet opens the r-index page.
 */
export function rindexEntries(entries: readonly RegisterEntry[] | null | undefined, words: SiloWords): SiloEntry[] {
  const measured = cap(
    (entries ?? []).map((e): SiloEntry => ({
      record: { id: `rindex:r:${e.id}`, kind: words.rindex, title: e.name, meta: words.rValue(e.r), open: 'go' },
      target: { kind: 'rindex', id: e.id },
    })),
    SILO_LIST,
  );
  return [...measured, pageEntry('rindex', 'rindex', words)];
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
    record: { id: `library:paper:${id}`, kind: words.paper, title: title.trim() || words.untitled, meta, open: 'read' },
    target: { kind: 'paper', workId: id },
  });
  const rows = !source
    ? []
    : 'saved' in source
      ? source.saved.map((s) => row(s.workId, s.title, clean([s.authors, s.year, s.venue]).join(', ')))
      : source.keeps.map((k) => row(k.id, k.rec.title, byline(k.rec.authors, k.rec.moreAuthors, k.rec.year, k.rec.venue, words.etAl)));
  return [...cap(rows, SILO_LIST), pageEntry('library', 'library', words)];
}

/** The row under the ring: the six secondary pages. */
export function belowEntries(words: SiloWords): SiloEntry[] {
  return SILO_BELOW.map((page) => pageEntry('below', page, words));
}

/** What the reading sheet says about a paper: its abstract, then who wrote it, then its topics when it has any. */
export function readingBody(work: Work, words: SiloWords): SiloBlock[] {
  const authors = work.authors.map((a) => a.name.trim()).filter(Boolean);
  const topics = work.topics.map((t) => t.name.trim()).filter(Boolean);
  return [
    { heading: words.summary, text: work.abstract?.trim() || words.noSummary },
    ...(authors.length ? [{ heading: words.authors, list: work.moreAuthors ? [...authors, words.etAl] : authors }] : []),
    ...(topics.length ? [{ heading: words.topics, list: topics }] : []),
  ];
}

export type ReadingActionId = 'open' | 'read' | 'keep';

/** The actions a paper really has: its page, the site reader when a copy may be served, and Keep. */
export function readingActions(work: Work, kept: boolean, words: SiloWords): (SiloAction & { id: ReadingActionId })[] {
  return [
    ...(paperLink(work.id, work.locations.landingUrl) ? [{ id: 'open' as const, label: words.openPaper }] : []),
    ...(work.locations.readable && isReaderAddress(work.id) ? [{ id: 'read' as const, label: words.readHere }] : []),
    { id: 'keep' as const, label: kept ? words.kept : words.keep },
  ];
}
