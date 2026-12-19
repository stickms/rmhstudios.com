// @vitest-environment node
/**
 * The silo's records are the API's own rows and nothing else: a paper's sheet, the lobby, the sheets held lately and
 * the way back. A regression here puts an invented or unreachable sheet on the wall.
 */
import { describe, expect, it } from 'vitest';
import type { PulseResponse } from '@/lib/rmh-research/scholar.contract';
import type { WorkSummary } from '@/lib/rmh-research/scholar/types';
import { backEntries, byline, isReaderAddress, latelyEntries, lobbyPlace, paperEntry, SILO_LATELY, type SiloWords } from '../silo-data';

const words: SiloWords = {
  paper: 'Paper',
  researcher: 'Researcher',
  field: 'Field',
  page: 'Page',
  report: 'Report',
  search: 'Search',
  untitled: 'Untitled',
  etAl: 'et al.',
  pageName: {
    reports: 'Reports',
    search: 'Search the index',
    fields: '26 fields',
    register: 'Researchers',
    reader: 'Read a PDF you have',
    library: 'Your library',
    topics: 'Topics',
    'rindex-method': 'The r-index',
    sources: 'Sources and credits',
    psychology: 'Psychology',
    'feature-leak': 'The feature leak',
    optimization: 'Speed and optimization',
  },
  fieldName: (id) => `field ${id}`,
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

const many = (n: number) => Array.from({ length: n }, (_, i) => summary(i));
const ids = (list: { record: { id: string } }[]) => list.map((e) => e.record.id);

describe('a paper', () => {
  it('reads on the wall when the site can address it, with its authors, year and venue', () => {
    const e = paperEntry('search', summary(1), words);
    expect(e?.record).toMatchObject({ id: 'search:paper:W1001', kind: 'Paper', title: 'Paper 1', open: 'go', note: 'field 17' });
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

describe('the reader', () => {
  it('offers no reader link for an address with a slash, which the reader route cannot take on a full load', () => {
    expect(isReaderAddress('W1001')).toBe(true);
    expect(isReaderAddress('pmid:123')).toBe(true);
    expect(isReaderAddress('arxiv:2401.00001')).toBe(true);
    expect(isReaderAddress('doi:10.1000/x')).toBe(false);
    expect(isReaderAddress('arxiv:hep-th/9901001')).toBe(false);
    expect(isReaderAddress('')).toBe(false);
  });
});

describe('the row of sheets held lately', () => {
  const held = (n: number) => ({ href: `/rmh-research/paper/W${n}`, kind: 'Paper', title: `Held ${n}`, meta: 'Nature, 2026' });

  it('is bare when nothing was held, so nothing hangs under the ring', () => {
    expect(latelyEntries([])).toEqual([]);
  });

  it('keeps the order it is given, newest first, and no more than six', () => {
    const list = latelyEntries(Array.from({ length: 9 }, (_, i) => held(i)));
    expect(list).toHaveLength(SILO_LATELY);
    expect(list[0]).toEqual({
      record: { id: 'lately:/rmh-research/paper/W0', kind: 'Paper', title: 'Held 0', meta: 'Nature, 2026', open: 'go' },
      target: { kind: 'href', href: '/rmh-research/paper/W0' },
    });
  });

  it('shows a sheet held twice once', () => {
    expect(latelyEntries([held(1), held(2), held(1)]).map((e) => e.record.title)).toEqual(['Held 1', 'Held 2']);
  });
});

describe('the lobby place', () => {
  const doors = (['fields', 'register', 'reports', 'reader', 'library'] as const).map((page) => ({ page, name: page, line: `${page} line` }));
  const head = { title: 'RMH Research', next: { href: '/rmh-research/fields', title: 'Fields' } };

  it('is five places before the pulse answers, and the papers fall in after them', () => {
    const lobby = lobbyPlace(null, words, doors, head);
    expect(lobby.id).toBe('/rmh-research');
    expect(lobby.sheets).toHaveLength(5);
    expect(lobby.sheets.every((s) => s.role === 'place' && s.record.large)).toBe(true);
    expect(lobby.state).toBe('ready');
    expect(lobby.back).toEqual([]);
  });

  it('hangs the pulse\'s papers as leaves after the five places, twelve at most, each id once', () => {
    const lobby = lobbyPlace(pulse([...many(15), summary(0)]), words, doors, head);
    expect(lobby.sheets.slice(5).every((s) => s.role === 'leaf')).toBe(true);
    expect(lobby.sheets).toHaveLength(5 + 12);
    expect(new Set(ids(lobby.sheets)).size).toBe(lobby.sheets.length);
  });

  it('keeps unique ids and leaves the title sheet to the scene', () => {
    const lobby = lobbyPlace(null, words, doors, head);
    expect(new Set(lobby.sheets.map((s) => s.record.id)).size).toBe(lobby.sheets.length);
  });
});

describe('the way back', () => {
  it('hangs the parents first, then what was held lately, once each, six at most', () => {
    const lately = Array.from({ length: 8 }, (_, i) => ({
      record: { id: `lately:${i}`, kind: '', title: `L${i}`, meta: '', open: 'go' as const },
      target: { kind: 'href' as const, href: `/rmh-research/paper/W${i}` },
    }));
    lately[0] = { ...lately[0]!, target: { kind: 'href', href: '/rmh-research/fields' } };
    const back = backEntries([{ href: '/rmh-research/fields', title: 'Fields' }, { href: '/rmh-research', title: 'RMH Research' }], lately);
    expect(back).toHaveLength(6);
    expect(back.slice(0, 2).map((e) => e.record.title)).toEqual(['Fields', 'RMH Research']);
    expect(back.filter((e) => e.target.kind === 'href' && e.target.href === '/rmh-research/fields')).toHaveLength(1);
  });
});
