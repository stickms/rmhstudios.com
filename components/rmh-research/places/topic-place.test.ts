import { describe, expect, it } from 'vitest';
import type { TopicList, TopicResponse, TopicRow } from '@/lib/rmh-research/topics.contract';
import type { WorkSummary } from '@/lib/rmh-research/scholar/types';
import { placeIdOf, rankOf } from '../silo/place';
import { placeCapacity, PLACE_ROWS } from '../silo/silo-math';
import { topicAddress, topicPages, topicPlace, TOPIC_PAGE_SIZE, type TopicPlaceWords } from './topic-place';

const words: TopicPlaceWords = {
  topics: 'Topics',
  lobby: 'RMH Research',
  fields: 'Fields',
  page: 'Topic',
  paper: 'Paper',
  order: 'Sort',
  orderCited: 'Most cited',
  orderNewest: 'Newest',
  untitled: 'Untitled',
  etAl: 'et al.',
  count: (n) => `${n} papers carry every pick.`,
  range: (a, b) => `Papers ${a} to ${b}`,
  facts: (r) => `cited by ${r.work.citedBy}`,
  resting: (s) => `resting ${s}`,
  none: 'No papers carry every pick.',
  failed: 'OpenAlex did not answer, so the topics are missing.',
  signIn: 'Sign in to list the papers OpenAlex files under a topic.',
  missing: (ids) => `OpenAlex holds no keyword or topic ${ids.join(', ')}.`,
};

const work = (n: number, over: Partial<WorkSummary> = {}): WorkSummary => ({
  id: `W${1000 + n}`,
  title: `Paper ${n}`,
  year: 2020,
  date: null,
  type: 'article',
  venue: 'Nature',
  authors: [{ id: 'A1', name: 'Ada Lovelace', orcid: null, institutions: [] }],
  moreAuthors: false,
  citedBy: n,
  field: null,
  ids: { openalex: `W${1000 + n}`, doi: null, pmid: null, pmcid: null, arxiv: null },
  locations: { pdfUrl: null, landingUrl: null, isOpenAccess: false, oaStatus: null, readable: false },
  source: 'openalex',
  ...over,
});
const row = (n: number, over: Partial<WorkSummary> = {}): TopicRow => ({ work: work(n, over), saved: false, citesSaved: 0 });
const list = (rows: TopicRow[], over: Partial<TopicList> = {}): TopicList => ({ order: 'cited', page: 1, total: rows.length, rows, narrow: null, status: 'ok', until: null, ...over });
const response = (l: TopicList | null, over: Partial<TopicResponse> = {}): TopicResponse => ({
  query: null,
  matches: null,
  picks: [
    { kind: 'topic', id: 'T10682', name: 'Protein folding', works: 900 },
    { kind: 'keyword', id: 'medieval-trade', name: 'Medieval trade', works: 40 },
  ],
  missing: [],
  list: l,
  ...over,
});
const ready = (l: TopicList | null, over?: Partial<TopicResponse>) => ({ state: 'ready' as const, data: response(l, over) });

describe('the topic place', () => {
  const request = { pick: 'T10682,medieval-trade' };
  const rows = Array.from({ length: TOPIC_PAGE_SIZE }, (_, i) => row(i));
  const place = topicPlace(request, ready(list(rows, { total: 61 })), words);

  it('is the address the router calls the place, ranked in Fields', () => {
    expect(place.id).toBe(topicAddress(request));
    expect(placeIdOf('/rmh-research/topics', 'pick=T10682%2Cmedieval-trade&q=x&order=cited')).toBe(place.id);
    expect(place.rank).toEqual(rankOf(place.id));
    expect(place.rank).toEqual([1, 2]);
  });

  it('is titled with the picks and counts the papers', () => {
    expect(place.title).toBe('Protein folding + Medieval trade');
    expect(place.line).toBe('61 papers carry every pick.');
    expect(place.state).toBe('ready');
  });

  it('hangs both orders first, then each paper as a leaf, then the Topics page, within the wall', () => {
    expect(place.sheets.slice(0, 2).map((s) => [s.role, s.record.title, s.current])).toEqual([
      ['choice', 'Most cited', true],
      ['choice', 'Newest', false],
    ]);
    expect(place.sheets.slice(2, -1)).toHaveLength(TOPIC_PAGE_SIZE);
    expect(place.sheets.slice(2, -1).every((s) => s.role === 'leaf' && s.target.kind === 'paper')).toBe(true);
    expect(place.sheets.at(-1)?.target).toEqual({ kind: 'page', page: 'topics' });
    expect(place.sheets.length).toBeLessThanOrEqual(placeCapacity(PLACE_ROWS));
    expect(new Set(place.sheets.map((s) => s.record.id)).size).toBe(place.sheets.length);
    expect(place.sheets[2]?.record).toMatchObject({ kind: 'Paper', title: 'Paper 0', meta: 'Ada Lovelace, 2020, Nature', note: 'cited by 0' });
  });

  it('marks the order in force, and each order keeps the picks', () => {
    expect(place.sheets[1]?.target).toEqual({ kind: 'href', href: topicAddress({ pick: request.pick, order: 'newest' }) });
    const newest = topicPlace({ ...request, order: 'newest' }, ready(list(rows, { total: 61, order: 'newest' })), words);
    expect(newest.sheets.slice(0, 2).map((s) => [s.record.title, s.current])).toEqual([['Most cited', false], ['Newest', true]]);
    expect(newest.sheets[0]?.target).toEqual({ kind: 'href', href: topicAddress(request) });
  });

  it('chains pages through next and previous with the real range, and stops at the last', () => {
    expect(topicPages(61)).toBe(3);
    expect(place.prev).toBeUndefined();
    expect(place.next).toEqual({ href: topicAddress({ ...request, page: 2 }), title: 'Papers 26 to 50' });
    const last = topicPlace({ ...request, page: 3 }, ready(list([row(60)], { total: 61, page: 3 })), words);
    expect(last.prev).toEqual({ href: topicAddress({ ...request, page: 2 }), title: 'Papers 26 to 50' });
    expect(last.next).toBeUndefined();
    expect(topicPlace({ ...request, page: 2 }, ready(list(rows, { total: 61, page: 2 })), words).prev?.href).toBe(topicAddress(request));
    expect(topicPages(5000)).toBe(4);
    expect(topicPages(0)).toBe(0);
  });

  it('knows its way back', () => {
    expect(place.back).toEqual([
      { href: '/rmh-research/fields', title: 'Fields' },
      { href: '/rmh-research', title: 'RMH Research' },
    ]);
  });

  it('leaves out a row with nowhere to go, and a paper listed twice', () => {
    const p = topicPlace(request, ready(list([row(1), row(1), row(2, { id: '', locations: { ...work(2).locations, landingUrl: null } }), row(3, { id: '', locations: { ...work(3).locations, landingUrl: 'https://example.org/p' } })])), words);
    expect(p.sheets.filter((s) => s.record.kind === 'Paper')).toHaveLength(2);
    expect(p.sheets.some((s) => s.target.kind === 'external')).toBe(true);
  });

  it('is one sheet when signed out, loading, failed, empty or resting', () => {
    const out = topicPlace(request, { state: 'signed-out', signInHref: '/login?callbackURL=%2Frmh-research%2Ftopics' }, words);
    expect(out.sheets).toHaveLength(1);
    expect(out.sheets[0]?.record.title).toBe(words.signIn);
    expect(out.sheets[0]?.target).toEqual({ kind: 'external', href: '/login?callbackURL=%2Frmh-research%2Ftopics' });
    expect(topicPlace(request, { state: 'loading' }, words)).toMatchObject({ state: 'loading', sheets: [] });
    const failed = topicPlace(request, { state: 'failed' }, words);
    expect(failed.state).toBe('failed');
    expect(failed.sheets).toHaveLength(1);
    expect(failed.sheets[0]?.target).toEqual({ kind: 'retry' });
    expect(failed.sheets[0]?.record.title).toBe(words.failed);
    const none = topicPlace(request, ready(list([])), words);
    expect([none.state, none.sheets.length, none.sheets[0]?.record.title]).toEqual(['empty', 1, words.none]);
    const rest = topicPlace(request, ready(list([row(1)], { status: 'member-spent' })), words);
    expect([rest.state, rest.sheets.length, rest.sheets[0]?.record.title]).toEqual(['empty', 1, 'resting member-spent']);
    const gone = topicPlace(request, ready(null, { picks: [], missing: ['T1'] }), words);
    expect([gone.state, gone.sheets[0]?.record.title]).toEqual(['empty', 'OpenAlex holds no keyword or topic T1.']);
  });
});
