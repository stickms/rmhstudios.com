// @vitest-environment node
/**
 * The silo's records are the API's own rows and nothing else: ids unique across the room, at most twelve to a
 * section, the fixed order of sections, and every sheet leading somewhere real. A regression here puts an invented
 * or unreachable sheet on the wall.
 */
import { describe, expect, it } from 'vitest';
import type { BrowserKeep } from '@/lib/rmh-research/browser-keeps';
import type { SavedWorkView } from '@/lib/rmh-research/library.contract';
import type { PulseResponse, SearchResponse } from '@/lib/rmh-research/scholar.contract';
import type { RegisterEntry, ResearcherSummary, Work, WorkSummary } from '@/lib/rmh-research/scholar/types';
import {
  belowEntries,
  byline,
  fieldEntries,
  isReaderAddress,
  libraryEntries,
  paperEntry,
  readerEntries,
  readingActions,
  readingBody,
  registerEntries,
  rindexEntries,
  searchEntries,
  SILO_BELOW,
  SILO_MAX,
  SILO_SECTIONS,
  type SiloWords,
} from '../silo-data';

const words: SiloWords = {
  paper: 'Paper',
  researcher: 'Researcher',
  field: 'Field',
  page: 'Page',
  report: 'Report',
  search: 'Search',
  rindex: 'r-index',
  untitled: 'Untitled',
  etAl: 'et al.',
  nothing: 'Nothing matched.',
  failed: 'The index did not answer.',
  summary: 'Summary',
  noSummary: 'No abstract.',
  authors: 'Authors',
  topics: 'Topics',
  openPaper: 'Open paper',
  readHere: 'Read here',
  keep: 'Keep',
  kept: 'Kept',
  pageName: {
    search: 'Search the index',
    fields: '26 fields',
    register: 'The register',
    rindex: 'The r-index',
    reader: 'Read a PDF you have',
    library: 'Library',
    topics: 'Papers on a topic',
    sources: 'Where the data comes from',
    credits: 'What others made',
    psychology: 'Psychology',
    'feature-leak': 'The feature leak',
    optimization: 'Speed and optimization',
  },
  fieldName: (id) => `field ${id}`,
  articles: (n) => `${n} articles`,
  rValue: (r) => `r = ${r}`,
  allResults: (q) => `All results for ${q}`,
};

const summary = (n: number, over: Partial<WorkSummary> = {}): WorkSummary => ({
  id: `W${1000 + n}`,
  title: `Paper ${n}`,
  year: 2026,
  date: null,
  type: 'article',
  venue: 'Nature',
  authors: [
    { id: null, name: 'Ada Lovelace', orcid: null, institutions: [] },
    { id: null, name: 'Alan Turing', orcid: null, institutions: [] },
    { id: null, name: 'Grace Hopper', orcid: null, institutions: [] },
  ],
  moreAuthors: false,
  citedBy: n,
  field: { id: 17, name: 'Computer Science' },
  ids: { openalex: `W${1000 + n}`, doi: null, pmid: null, pmcid: null, arxiv: null },
  locations: { pdfUrl: null, landingUrl: 'https://example.org/p', isOpenAccess: false, oaStatus: null, readable: false },
  source: 'openalex',
  ...over,
});

const pulse = (rows: WorkSummary[], mode: PulseResponse['mode'] = 'full'): PulseResponse => ({
  since: '2026-11-01',
  total: rows.length,
  results: rows,
  fields: [
    { id: 27, count: 900 },
    { id: 17, count: 1200 },
    { id: 26, count: 10 },
  ],
  mode,
  until: null,
});

const found = (rows: WorkSummary[]): Extract<SearchResponse, { kind: 'works' }> => ({
  kind: 'works',
  source: 'all',
  total: rows.length,
  exactTotal: false,
  page: 1,
  perPage: 20,
  hasMore: false,
  results: rows,
  years: [],
  yearsScope: 'results',
  sortApplied: 'relevance',
  typeApplied: 'any',
  sources: [],
  pending: [],
  pass: 0,
  notices: [],
  level: 'normal',
  until: null,
  resolved: null,
});

const person = (n: number): RegisterEntry => ({
  id: `A${5000 + n}`,
  name: `Researcher ${n}`,
  institution: n % 2 ? 'ETH Zurich' : null,
  r: 40 - n,
  h: 12,
  works: 30,
  citations: 900,
  field: { id: 31, name: 'Physics and Astronomy' },
  computedAt: '2026-12-01T00:00:00Z',
});

const researcher = (n: number, over: Partial<ResearcherSummary> = {}): ResearcherSummary => ({
  id: `A${7000 + n}`,
  name: `Scholar ${n}`,
  orcid: null,
  institution: { id: null, name: 'MIT', country: 'US' },
  works: 10,
  citations: 100,
  h: 5,
  fields: [{ id: 17, name: 'Computer Science' }],
  topTopics: [],
  ...over,
});

const people = (rows: ResearcherSummary[], resolved: SearchResponse['resolved'] = null): SearchResponse => ({
  kind: 'authors',
  source: 'openalex',
  total: rows.length,
  exactTotal: true,
  page: 1,
  perPage: 20,
  hasMore: false,
  results: rows,
  years: [],
  notices: [],
  until: null,
  resolved,
});

const many = (n: number) => Array.from({ length: n }, (_, i) => summary(i));
const ids = (list: { record: { id: string } }[]) => list.map((e) => e.record.id);

describe('the sections', () => {
  it('are the six the running head names, in its order', () => {
    expect(SILO_SECTIONS).toEqual(['search', 'fields', 'register', 'rindex', 'reader', 'library']);
  });

  it('never show more than twelve sheets, and no id twice across the room', () => {
    const p = pulse(many(30).map((w) => ({ ...w, locations: { ...w.locations, readable: true } })));
    const people = Array.from({ length: 30 }, (_, i) => person(i));
    const all = [
      searchEntries(p, null, words),
      fieldEntries(p, words),
      registerEntries(people, words),
      rindexEntries(people, words),
      readerEntries(p, words),
      libraryEntries({ keeps: [] }, words),
      belowEntries(words),
    ];
    for (const list of all) expect(list.length).toBeLessThanOrEqual(SILO_MAX);
    const flat = all.flatMap(ids);
    expect(new Set(flat).size).toBe(flat.length);
  });
});

describe('a paper', () => {
  it('reads on the wall when the site can address it, with its authors, year and venue', () => {
    const e = paperEntry('search', summary(1), words);
    expect(e?.record).toMatchObject({ id: 'search:paper:W1001', kind: 'Paper', title: 'Paper 1', open: 'read', note: 'field 17' });
    expect(e?.record.meta).toBe('Ada Lovelace, Alan Turing et al., 2026, Nature');
    expect(e?.target).toEqual({ kind: 'paper', workId: 'W1001' });
  });

  it('leaves for its landing page when it has no address, and is left out when it has neither', () => {
    const out = paperEntry('search', summary(2, { id: '' }), words);
    expect(out?.record.open).toBe('go');
    expect(out?.target).toEqual({ kind: 'external', href: 'https://example.org/p' });
    const nowhere = summary(3, { id: '' });
    nowhere.locations = { ...nowhere.locations, landingUrl: 'javascript:alert(1)' };
    expect(paperEntry('search', nowhere, words)).toBeNull();
  });

  it('writes a byline from what is there and adds nothing', () => {
    expect(byline([], false, null, null, 'et al.')).toBe('');
    expect(byline(['One'], false, 1999, null, 'et al.')).toBe('One, 1999');
    expect(byline(['One', 'Two'], true, null, 'Science', 'et al.')).toBe('One, Two et al., Science');
  });
});

describe('search', () => {
  it('shows the pulse before a question, and only its own page when the pulse is empty', () => {
    expect(ids(searchEntries(pulse(many(3)), null, words))).toEqual(['search:paper:W1000', 'search:paper:W1001', 'search:paper:W1002']);
    expect(searchEntries(pulse(many(3), 'top'), null, words).map((e) => e.target)).toEqual([{ kind: 'page', page: 'search' }]);
    expect(searchEntries(undefined, null, words)).toHaveLength(1);
  });

  it('shows eleven results and the sheet for the full search of that question', () => {
    const list = searchEntries(pulse(many(3)), { q: 'crispr', data: found(many(20)), failed: false }, words);
    expect(list).toHaveLength(12);
    expect(list.at(-1)).toEqual({
      record: { id: 'search:all', kind: 'Search', title: 'All results for crispr', meta: '', open: 'go' },
      target: { kind: 'search', q: 'crispr' },
    });
  });

  it('says so on one sheet when nothing matched or the index did not answer', () => {
    const none = searchEntries(null, { q: 'zzz', data: found([]), failed: false }, words);
    expect(none.map((e) => e.record.title)).toEqual(['Nothing matched.']);
    expect(none[0]?.target).toEqual({ kind: 'search', q: 'zzz' });
    const failed = searchEntries(null, { q: 'zzz', data: null, failed: true }, words);
    expect(failed.map((e) => e.record.title)).toEqual(['The index did not answer.']);
  });
});

describe('search, for an identifier, for researchers and while indexes still answer', () => {
  it('gives one sheet for the researcher an ORCID resolved to', () => {
    const data = people([researcher(1)], { kind: 'author', id: 'A7001' });
    const list = searchEntries(null, { q: '0000-0002-1825-0097', data, failed: false }, words);
    expect(list).toHaveLength(1);
    expect(list[0]?.record).toMatchObject({ id: 'search:researcher:A7001', kind: 'Researcher', title: 'Scholar 1', meta: 'MIT', note: 'field 17', open: 'go' });
    expect(list[0]?.target).toEqual({ kind: 'researcher', id: 'A7001' });
  });

  it('gives one sheet for the paper a DOI or an OpenAlex id resolved to', () => {
    const data: SearchResponse = { ...found([summary(4)]), resolved: { kind: 'work', id: 'W1004' } };
    const list = searchEntries(null, { q: 'W1004', data, failed: false }, words);
    expect(ids(list)).toEqual(['search:paper:W1004']);
    expect(list[0]?.record.open).toBe('read');
    expect(list[0]?.target).toEqual({ kind: 'paper', workId: 'W1004' });
  });

  it('still leads to the resolved page when its row did not come with the answer', () => {
    const work = searchEntries(null, { q: '10.1000/x', data: { ...found([]), resolved: { kind: 'work', id: 'doi:10.1000/x' } }, failed: false }, words);
    expect(work).toHaveLength(1);
    expect(work[0]?.record).toMatchObject({ kind: 'Paper', title: '10.1000/x', open: 'go' });
    expect(work[0]?.target).toEqual({ kind: 'paper', workId: 'doi:10.1000/x' });
    const who = searchEntries(null, { q: 'A9', data: people([], { kind: 'author', id: 'A9' }), failed: false }, words);
    expect(who.map((e) => e.target)).toEqual([{ kind: 'researcher', id: 'A9' }]);
  });

  it('lists researchers when the answer is researchers, then the sheet for the full search', () => {
    const list = searchEntries(null, { q: 'lovelace', data: people([researcher(1), researcher(2, { institution: null, fields: [] })]), failed: false }, words);
    expect(list.map((e) => e.target)).toEqual([
      { kind: 'researcher', id: 'A7001' },
      { kind: 'researcher', id: 'A7002' },
      { kind: 'search', q: 'lovelace' },
    ]);
    expect(list[1]?.record).toEqual({ id: 'search:researcher:A7002', kind: 'Researcher', title: 'Scholar 2', meta: '', open: 'go' });
    expect(searchEntries(null, { q: 'lovelace', data: people(Array.from({ length: 30 }, (_, i) => researcher(i))), failed: false }, words)).toHaveLength(SILO_MAX);
    expect(searchEntries(null, { q: 'nobody', data: people([]), failed: false }, words).map((e) => e.record.title)).toEqual(['Nothing matched.']);
  });

  it('does not say nothing matched while indexes are still answering: the one sheet opens the full search', () => {
    const data: SearchResponse = { ...found([]), pending: ['crossref', 'pubmed'] };
    const list = searchEntries(null, { q: 'crispr', data, failed: false }, words);
    expect(list).toEqual([
      { record: { id: 'search:all', kind: 'Search', title: 'All results for crispr', meta: '', open: 'go' }, target: { kind: 'search', q: 'crispr' } },
    ]);
  });
});

describe('fields, the register and the r-index', () => {
  it('orders the fields by the pulse counts and ends with the fields page', () => {
    const list = fieldEntries(pulse([]), words);
    expect(list).toHaveLength(12);
    expect(list.slice(0, 3).map((e) => [e.record.title, e.record.meta])).toEqual([
      ['field 17', '1200 articles'],
      ['field 27', '900 articles'],
      ['field 26', '10 articles'],
    ]);
    expect(list[0]?.target).toEqual({ kind: 'field', slug: 'computer-science' });
    expect(list[3]?.record.meta).toBe('');
    expect(list.at(-1)?.target).toEqual({ kind: 'page', page: 'fields' });
  });

  it('prints no figure when the pulse has none', () => {
    expect(fieldEntries(undefined, words).every((e) => e.record.meta === '')).toBe(true);
  });

  it('lists measured researchers twice, once to their page and once to their r-index', () => {
    const people = [person(0), person(1)];
    const reg = registerEntries(people, words);
    expect(reg.map((e) => e.target)).toEqual([{ kind: 'researcher', id: 'A5000' }, { kind: 'researcher', id: 'A5001' }, { kind: 'page', page: 'register' }]);
    expect(reg[1]?.record).toMatchObject({ kind: 'Researcher', title: 'Researcher 1', meta: 'ETH Zurich', note: 'field 31', open: 'go' });
    const rx = rindexEntries(people, words);
    expect(rx[0]?.record).toMatchObject({ kind: 'r-index', title: 'Researcher 0', meta: 'r = 40' });
    expect(rx[0]?.target).toEqual({ kind: 'rindex', id: 'A5000' });
  });

  it('is one sheet for the page while nobody is measured', () => {
    expect(rindexEntries(undefined, words).map((e) => e.target)).toEqual([{ kind: 'page', page: 'rindex' }]);
    expect(registerEntries([], words)).toHaveLength(1);
  });
});

describe('the reader and the library', () => {
  it('lists only papers the site may serve, each opening in the reader', () => {
    const rows = [summary(0), summary(1, { locations: { ...summary(1).locations, readable: true } })];
    const list = readerEntries(pulse(rows), words);
    expect(list.map((e) => e.target)).toEqual([{ kind: 'reader', workId: 'W1001' }, { kind: 'page', page: 'reader' }]);
    expect(list[0]?.record.open).toBe('go');
  });

  it('offers no reader link for an address with a slash, which the reader route cannot take on a full load', () => {
    expect(isReaderAddress('W1001')).toBe(true);
    expect(isReaderAddress('pmid:123')).toBe(true);
    expect(isReaderAddress('arxiv:2401.00001')).toBe(true);
    expect(isReaderAddress('doi:10.1000/x')).toBe(false);
    expect(isReaderAddress('arxiv:hep-th/9901001')).toBe(false);
    expect(isReaderAddress('')).toBe(false);
    const open = { ...summary(1).locations, readable: true };
    const rows = [summary(0, { id: 'doi:10.1000/x', locations: open }), summary(1, { locations: open })];
    expect(readerEntries(pulse(rows), words).map((e) => e.target)).toEqual([{ kind: 'reader', workId: 'W1001' }, { kind: 'page', page: 'reader' }]);
    const work = { ...summary(2, { id: 'doi:10.1000/x', locations: open }), abstract: null, topics: [] } as unknown as Work;
    expect(readingActions(work, false, words).map((a) => a.id)).toEqual(['open', 'keep']);
  });

  it('maps saved papers and browser keeps, and is only the library page when nothing is kept', () => {
    const saved = { workId: 'W7', title: 'Saved', authors: 'J. Doudna et al.', year: 2012, venue: 'Science' } as SavedWorkView;
    expect(libraryEntries({ saved: [saved] }, words)[0]?.record).toMatchObject({ id: 'library:paper:W7', meta: 'J. Doudna et al., 2012, Science', open: 'read' });
    const keep = { id: 'W8', rec: { id: 'W8', title: 'Kept', authors: ['A', 'B', 'C'], moreAuthors: false, year: null, venue: null } } as BrowserKeep;
    expect(libraryEntries({ keeps: [keep] }, words)[0]?.record).toMatchObject({ title: 'Kept', meta: 'A, B et al.' });
    expect(libraryEntries({ keeps: [] }, words).map((e) => e.target)).toEqual([{ kind: 'page', page: 'library' }]);
    expect(libraryEntries(null, words)).toHaveLength(1);
  });
});

describe('the row below', () => {
  it('is the six secondary pages, the two reports named as reports', () => {
    const list = belowEntries(words);
    expect(list.map((e) => e.target)).toEqual(SILO_BELOW.map((page) => ({ kind: 'page', page })));
    expect(list.map((e) => e.record.kind)).toEqual(['Page', 'Page', 'Page', 'Page', 'Report', 'Report']);
    expect(list.every((e) => e.record.open === 'go')).toBe(true);
  });
});

describe('the reading sheet', () => {
  const work = {
    ...summary(1),
    abstract: ' Cas9 cuts DNA. ',
    topics: [{ id: 'T1', name: 'Genome editing', field: null, subfield: null }],
  } as Work;

  it('is the abstract, then the authors, then the topics', () => {
    expect(readingBody(work, words)).toEqual([
      { heading: 'Summary', text: 'Cas9 cuts DNA.' },
      { heading: 'Authors', list: ['Ada Lovelace', 'Alan Turing', 'Grace Hopper'] },
      { heading: 'Topics', list: ['Genome editing'] },
    ]);
    expect(readingBody({ ...work, abstract: null, topics: [] }, words)).toEqual([
      { heading: 'Summary', text: 'No abstract.' },
      { heading: 'Authors', list: ['Ada Lovelace', 'Alan Turing', 'Grace Hopper'] },
    ]);
  });

  it('offers the reader only for a copy the site may serve, and says when the paper is kept', () => {
    expect(readingActions(work, false, words).map((a) => a.id)).toEqual(['open', 'keep']);
    const readable = { ...work, locations: { ...work.locations, readable: true } };
    expect(readingActions(readable, true, words)).toEqual([
      { id: 'open', label: 'Open paper' },
      { id: 'read', label: 'Read here' },
      { id: 'keep', label: 'Kept' },
    ]);
  });
});
