// @vitest-environment node
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { WorkSearchResult } from '@/lib/rmh-research/scholar/types';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_k: string, o?: { defaultValue?: string; defaultValue_one?: string; count?: number; [k: string]: unknown }) =>
      ((o?.count === 1 ? o.defaultValue_one : undefined) ?? o?.defaultValue ?? _k).replace(/\{\{(\w+)\}\}/g, (_m, k: string) => String(o?.[k] ?? '')),
    i18n: { language: 'en' },
  }),
}));

const search = { q: 'zebrafish heart regeneration' };
vi.mock('@tanstack/react-router', () => ({
  getRouteApi: () => ({ useSearch: () => search }),
  useNavigate: () => () => Promise.resolve(),
  useRouter: () => ({ navigate: () => Promise.resolve(), buildLocation: () => ({ href: '/' }) }),
  Link: ({ children, className, to }: { children?: unknown; className?: string; to?: string }) =>
    createElement('a', { className, 'data-to': to }, children as never),
}));

/** What the page asked for, and what the query answers. */
const asked: number[] = [];
let answer: { data: unknown; isPending: boolean; isPlaceholderData: boolean } = { data: undefined, isPending: true, isPlaceholderData: false };
vi.mock('@/lib/rmh-research/scholar.queries', () => ({
  searchQueryOptions: (s: { q: string }, pass = 0) => {
    return { queryKey: ['rr', 'search', s.q, pass] };
  },
}));
// The page asks the understood search, whose `search` is the plain search's answer; the plain search is its fallback.
vi.mock('@/lib/rmh-research/find.queries', () => ({
  findQueryOptions: (s: { q: string }, pass = 0) => {
    asked.push(pass);
    return { queryKey: ['rr', 'find', s.q, pass] };
  },
}));
const understood = (search: unknown) => ({
  mode: 'keyword',
  reading: { intent: 'papers', topic: '', people: [], institutions: [], venue: null, field: null, years: { from: null, to: null }, type: null, openAccess: false, sort: null },
  readBy: 'none',
  model: 'not-needed',
  understood: [],
  unmatched: [],
  suggestions: [],
  filters: { q: 'zebrafish heart regeneration', institution: null, author: null, venue: null, field: null, from: null, to: null, type: 'any', oa: false, sort: 'relevance', source: 'all', inferred: [] },
  people: [],
  lab: null,
  search,
  facets: { years: { scope: 'results', values: [] }, types: { scope: 'results', values: [] }, fields: { scope: 'results', values: [] }, openAccess: null, institutions: { scope: 'results', values: [] } },
});
vi.mock('@tanstack/react-query', () => ({
  useQuery: (o: { queryKey: readonly unknown[] }) =>
    o.queryKey[1] === 'find'
      ? { ...answer, data: answer.data ? understood(answer.data) : undefined, isError: false, isFetching: false, refetch: () => undefined }
      : { data: undefined, isPending: true, isPlaceholderData: false, isError: false, isFetching: false, refetch: () => undefined },
}));
// The room's words are translated by the real hook, which reads the session and the pulse; the place needs only the words.
vi.mock('@/components/rmh-research/silo/silo-content', () => ({
  useSiloContent: () => ({
    words: {
      paper: 'Paper', researcher: 'Researcher', field: 'Field', page: 'Page', report: 'Report', search: 'Search', untitled: 'Untitled', etAl: 'et al.',
      nothing: 'Nothing', failed: 'Failed', summary: 'Summary', noSummary: 'No summary', authors: 'Authors', topics: 'Topics', openPaper: 'Open paper',
      readHere: 'Read here', keep: 'Keep', kept: 'Kept', pageName: {}, fieldName: () => '', articles: (n: number) => `${n}`, rValue: (r: number) => `r ${r}`,
    },
  }),
}));
vi.mock('@/components/rmh-research/paper/AskField', () => ({ AskField: () => null }));
vi.mock('@/components/rmh-research/SaveControl', () => ({ KeepButton: () => null }));

const { LAST_PASS, nextPass, sameSearch, stillComing } = await import('@/components/rmh-research/search-passes');
// The page loads the place on demand (SearchPage.tsx); the place itself is what is rendered here.
const { default: SearchPage } = await import('@/components/rmh-research/places/ResultsPlace');

function result(over: Partial<WorkSearchResult>): WorkSearchResult & { resolved: null } {
  return {
    kind: 'works',
    source: 'all',
    total: 0,
    exactTotal: false,
    page: 1,
    perPage: 20,
    hasMore: false,
    results: [],
    years: [],
    yearsScope: 'results',
    sortApplied: 'relevance',
    typeApplied: 'any',
    sources: [{ source: 'arxiv', state: 'pending', total: null, reason: 'results' }],
    pending: ['arxiv'],
    pass: 0,
    notices: [],
    level: 'normal',
    until: null,
    resolved: null,
    ...over,
  };
}

describe('the search asks for passes while indexes are still answering', () => {
  it('asks pass n + 1 while the answer to pass n lists pending indexes', () => {
    expect(nextPass({ pass: 0, pending: ['arxiv'] }, 0, false)).toBe(1);
    expect(nextPass({ pass: 1, pending: ['arxiv', 'pubmed'] }, 1, false)).toBe(2);
    expect(nextPass({ pass: 2, pending: ['arxiv'] }, 2, false)).toBe(3);
  });

  it('stops at the last pass, and when nothing is pending', () => {
    expect(LAST_PASS).toBe(3);
    expect(nextPass({ pass: 3, pending: ['arxiv'] }, 3, false)).toBeNull();
    expect(nextPass({ pass: 0, pending: [] }, 0, false)).toBeNull();
  });

  it('never counts a placeholder kept from an earlier pass, or an answer to another pass', () => {
    expect(nextPass({ pass: 0, pending: ['arxiv'] }, 1, true)).toBeNull();
    expect(nextPass({ pass: 0, pending: ['arxiv'] }, 1, false)).toBeNull();
    expect(nextPass(null, 0, false)).toBeNull();
  });

  it('keeps rows up across the passes of one search, and never across searches', () => {
    expect(sameSearch(['rr', 'search', 'q', 0], ['rr', 'search', 'q', 1])).toBe(true);
    expect(sameSearch(['rr', 'search', 'q', 0], ['rr', 'search', 'other', 1])).toBe(false);
  });
});

describe('the results while indexes are still answering', () => {
  beforeEach(() => {
    asked.length = 0;
  });

  it('starts every search at pass 0 (the address never holds a pass)', () => {
    answer = { data: undefined, isPending: true, isPlaceholderData: false };
    renderToString(createElement(SearchPage));
    expect(asked).toEqual([0]);
  });

  it('shows the loading ledger, never the empty state, when there are no rows yet and indexes are pending', () => {
    expect(stillComing(result({}))).toBe(true);
    answer = { data: result({}), isPending: false, isPlaceholderData: false };
    const out = renderToString(createElement(SearchPage));
    // the place is loading: its blanks hang on the wall and the document says so
    expect(out).toContain('Loading');
    expect(out).toContain('aria-busy="true"');
    expect(out).not.toContain('Nothing matched.');
  });

  it('shows the empty state once nothing is pending', () => {
    const done = result({ pending: [], pass: 1, sources: [{ source: 'crossref', state: 'empty', total: 0, reason: 'always' }] });
    expect(stillComing(done)).toBe(false);
    answer = { data: done, isPending: false, isPlaceholderData: false };
    const out = renderToString(createElement(SearchPage)).replace(/<!-- -->/g, '');
    expect(out).toContain('Nothing matched.');
    expect(out).toContain('Fewer words, another spelling or fewer filters usually finds it.');
  });

  it('says where the rows are, never a count that is not a total, and names the index still answering', () => {
    const rows = result({
      total: 1,
      pending: ['arxiv'],
      sources: [
        { source: 'crossref', state: 'ok', total: 900, reason: 'always' },
        { source: 'arxiv', state: 'pending', total: null, reason: 'results' },
      ],
      results: [
        {
          id: 'doi:10.1/x',
          title: 'Heart regeneration in zebrafish',
          year: 2002,
          date: null,
          type: 'journal-article',
          venue: 'Science',
          authors: [],
          moreAuthors: false,
          citedBy: 10,
          field: null,
          ids: { openalex: null, doi: '10.1/x', pmid: null, pmcid: null, arxiv: null },
          locations: { pdfUrl: null, landingUrl: 'https://doi.org/10.1/x', isOpenAccess: false, oaStatus: null, readable: false },
          source: 'crossref',
          citedBySource: 'crossref',
          found: [{ source: 'crossref', rank: 1 }],
        },
      ],
    });
    answer = { data: rows, isPending: false, isPlaceholderData: false };
    const out = renderToString(createElement(SearchPage)).replace(/<!-- -->/g, '');
    expect(out).toContain('Result 1 · by relevance');
    expect(out).not.toMatch(/best match/);
    expect(out).toContain('arXiv is still answering.');
    // the row is a sheet of the place: its title is the link's face
    expect(out).toContain('Heart regeneration in zebrafish');
    // a paper found by a later pass says which index it came from
    expect(out).toContain('Found in Crossref');
    // The row's DOI address goes to the splat route, never into `$paperId`.
    expect(out).toContain('data-to="/rmh-research/paper/doi/$"');
  });
});
