import { beforeEach, describe, expect, it, vi } from 'vitest';

const m = vi.hoisted(() => ({
  crossrefSearch: vi.fn(),
  pubmedSearch: vi.fn(),
  dataciteSearch: vi.fn(),
  arxivSearch: vi.fn(),
  titlesAutocomplete: vi.fn(),
  searchWorksOpenAlex: vi.fn(),
  rowsByDoi: vi.fn(),
  rowsByIds: vi.fn(),
  rowsByPmid: vi.fn(),
  rowSingle: vi.fn(),
}));
vi.mock('../clients/crossref.server', () => ({ crossrefSearch: m.crossrefSearch }));
vi.mock('../clients/datacite.server', () => ({ dataciteSearch: m.dataciteSearch }));
vi.mock('../clients/arxiv.server', () => ({ arxivSearch: m.arxivSearch }));
vi.mock('../clients/europepmc.server', () => ({ EUROPEPMC_PAGE_CAP: 10, europepmcSearch: vi.fn() }));
vi.mock('../pubmed.server', () => ({ pubmedSearch: m.pubmedSearch }));
vi.mock('../openalex.server', () => ({
  oaWorkFilter: () => '',
  titlesAutocomplete: m.titlesAutocomplete,
  searchWorksOpenAlex: m.searchWorksOpenAlex,
  rowsByDoi: m.rowsByDoi,
  rowsByIds: m.rowsByIds,
  rowsByPmid: m.rowsByPmid,
  rowSingle: m.rowSingle,
}));

import { resetFillsForTests } from '../net/fills.server';
import { SourceError } from '../net/http.server';
import type { SourcePage } from '../search/candidate';
import { searchJoined, type JoinedInput } from '../search/joined.server';
import { searchOne } from '../search/single.server';
import { cand } from './make';

let n = 0;
const uniq = (q: string) => `${q} u${Date.now()}x${++n}`;
const input = (q: string, over: Partial<JoinedInput> = {}): JoinedInput => ({
  q,
  page: 1,
  sort: 'relevance',
  type: 'any',
  field: null,
  from: null,
  to: null,
  oa: false,
  pass: 0,
  ...over,
});
const page = (source: SourcePage['source'], titles: string[], prefix: string, kind: 'article' | 'book' = 'article'): SourcePage => ({
  source,
  total: titles.length,
  candidates: titles.map((title, i) =>
    cand({ source, keys: source === 'pubmed' ? [`pmid:${prefix}${i}`] : [`doi:10.9999/${prefix}.${i}`], title, rank: i + 1, kind }),
  ),
});
const later = <T>(ms: number, value: T) => new Promise<T>((resolve) => setTimeout(() => resolve(value), ms));

beforeEach(() => {
  Object.values(m).forEach((f) => f.mockReset());
  resetFillsForTests();
  m.titlesAutocomplete.mockResolvedValue([]);
  m.rowsByDoi.mockResolvedValue(new Map());
  m.rowsByPmid.mockResolvedValue(new Map());
  m.rowsByIds.mockResolvedValue(new Map());
  m.rowSingle.mockResolvedValue(null);
});

describe('searchJoined', () => {
  it('answers pass 0 at its deadline with what arrived, and pass 1 collects the rest', async () => {
    const q = uniq('zebrafish');
    m.crossrefSearch.mockResolvedValue(page('crossref', ['Zebrafish fins', 'Zebrafish hearts'], 'cr'));
    m.pubmedSearch.mockImplementation(() => later(3_500, page('pubmed', ['Zebrafish regeneration'], 'pm')));
    const t0 = Date.now();
    const first = await searchJoined(input(q));
    expect(Date.now() - t0).toBeLessThan(4_000);
    expect(first.pending).toEqual(['pubmed']);
    expect(first.results).toHaveLength(2);
    expect(first.sources.find((s) => s.source === 'pubmed')?.state).toBe('pending');
    const second = await searchJoined(input(q, { pass: 1 }));
    expect(second.pending).toEqual([]);
    expect(second.results).toHaveLength(3);
    expect(m.pubmedSearch).toHaveBeenCalledTimes(1);
  }, 15_000);

  it('makes one paid OpenAlex call for page 1', async () => {
    const q = uniq('zebrafish');
    m.crossrefSearch.mockResolvedValue(page('crossref', Array.from({ length: 12 }, (_, i) => `Zebrafish ${i}`), 'one'));
    m.pubmedSearch.mockResolvedValue(page('pubmed', [], 'none'));
    const res = await searchJoined(input(q));
    expect(m.rowsByDoi).toHaveBeenCalledTimes(1);
    expect(res.exactTotal).toBe(false);
    expect(res.yearsScope).toBe('results');
    expect(res.source).toBe('all');
  });

  it('is an error only when every inline source failed with nothing cached', async () => {
    m.crossrefSearch.mockRejectedValue(new SourceError('crossref', 503, 'down'));
    m.pubmedSearch.mockRejectedValue(new SourceError('pubmed', 0, 'timeout'));
    m.titlesAutocomplete.mockRejectedValue(new SourceError('openalex', 500, 'down'));
    await expect(searchJoined(input(uniq('zebrafish')))).rejects.toBeInstanceOf(SourceError);
  });

  it('answers a page past the deepest joined page without asking any index', async () => {
    const res = await searchJoined(input(uniq('zebrafish'), { page: 11 }));
    expect(m.crossrefSearch).not.toHaveBeenCalled();
    expect(res.notices).toEqual(['depth-limit']);
    expect(res.results).toEqual([]);
  });

  it('is a 503 (not "nothing matched") when every inline source was skipped', async () => {
    const soon = Date.now() + 1_000;
    m.crossrefSearch.mockRejectedValue(new SourceError('crossref', 0, 'busy', 'busy', soon));
    m.pubmedSearch.mockRejectedValue(new SourceError('pubmed', 0, 'cooling', 'resting', Date.now() + 60_000));
    m.titlesAutocomplete.mockRejectedValue(new SourceError('openalex', 0, 'budget', 'closed', Date.now() + 3_600_000));
    const err = await searchJoined(input(uniq('zebrafish'))).catch((e: unknown) => e);
    expect(err).toBeInstanceOf(SourceError);
    expect((err as SourceError).until).toBe(soon);
  });

  it('skips a busy source without failing the search', async () => {
    m.crossrefSearch.mockRejectedValue(new SourceError('crossref', 0, 'busy'));
    m.pubmedSearch.mockResolvedValue(page('pubmed', ['Zebrafish'], 'busy'));
    const res = await searchJoined(input(uniq('zebrafish')));
    expect(res.sources.find((s) => s.source === 'crossref')).toMatchObject({ state: 'skipped', skip: 'busy' });
    expect(res.results).toHaveLength(1);
  });

  it('stops at four batches with notice depth-limit', async () => {
    const q = uniq('zebrafish');
    m.crossrefSearch.mockImplementation(async (sq: { offset: number }) =>
      page('crossref', Array.from({ length: 40 }, (_, i) => `Zebrafish ${sq.offset + i}`), `d${sq.offset}`, 'book'),
    );
    const res = await searchJoined(input(q, { type: 'book', page: 9 }));
    expect(m.crossrefSearch).toHaveBeenCalledTimes(4);
    // A deep page walks four batches but pays for three: the fourth keeps to the row cache and free singles.
    expect(m.rowsByDoi).toHaveBeenCalledTimes(3);
    expect(res.total).toBe(160);
    expect(res.results).toHaveLength(0);
    expect(res.hasMore).toBe(false);
    expect(res.notices).toContain('depth-limit');
  }, 15_000);
});

describe('searchOne', () => {
  it('answers with the joined list when the OpenAlex search lane is closed', async () => {
    const q = uniq('zebrafish');
    m.searchWorksOpenAlex.mockRejectedValue(new SourceError('openalex', 0, 'budget', 'closed', Date.now() + 3_600_000));
    m.crossrefSearch.mockResolvedValue(page('crossref', ['Zebrafish'], 'oa'));
    m.pubmedSearch.mockResolvedValue(page('pubmed', [], 'oa2'));
    const res = await searchOne('openalex', input(q));
    expect(res.source).toBe('all');
    expect(res.notices).toContain('openalex-search-resting');
    expect(res.until).not.toBeNull();
  });
  it('says a chosen index could not read the query, rather than that it did not answer', async () => {
    m.pubmedSearch.mockRejectedValue(new SourceError('pubmed', 400, 'bad-request'));
    const res = await searchOne('pubmed', input(uniq('crispr) OR (cancer')));
    expect(res.notices).toContain('query-not-understood');
    expect(res.results).toEqual([]);
    expect(res.sources[0]).toMatchObject({ source: 'pubmed', state: 'empty' });
  });
  it('keeps the index order and count for a chosen index', async () => {
    m.pubmedSearch.mockResolvedValue({ ...page('pubmed', ['B zebrafish', 'A zebrafish'], 'ord'), total: 57 });
    const res = await searchOne('pubmed', input(uniq('zebrafish')));
    expect(res.results.map((r) => r.title)).toEqual(['B zebrafish', 'A zebrafish']);
    expect(res.total).toBe(57);
    expect(res.exactTotal).toBe(true);
    expect(res.hasMore).toBe(true);
    expect(res.sources[0]).toMatchObject({ source: 'pubmed', reason: 'chosen', state: 'ok' });
  });
});
