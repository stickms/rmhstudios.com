import { describe, expect, it } from 'vitest';
import type { WorkListResponse } from '@/lib/rmh-research/scholar.contract';
import type { WorkSummary } from '@/lib/rmh-research/scholar/types';
import { placeIdOf, rankOf } from '../silo/place';
import { placeCapacity, PLACE_CHOICES_MAX, PLACE_ROWS } from '../silo/silo-math';
import { worksAddress, worksPlace, type WorksPlaceInput, type WorksPlaceWords } from './works-place';

const words: WorksPlaceWords = {
  title: 'Papers by Ada Lovelace',
  name: 'Ada Lovelace',
  line: (n, top) => (top ? 'The ten most cited papers' : n ? `${n} papers` : ''),
  researcher: 'Researcher',
  researchers: 'Researchers',
  lobby: 'RMH Research',
  paper: 'Paper',
  untitled: 'Untitled',
  etAl: 'et al.',
  order: 'Sort',
  cited: 'Most cited',
  newest: 'Newest',
  range: (a, b) => `Papers ${a} to ${b}`,
  fieldName: (id, fallback) => fallback || `field ${id}`,
  failed: 'The index did not answer, so the works are missing.',
  none: 'The index lists no works for this researcher.',
};

const here = (landingUrl: string | null): WorkSummary['locations'] => ({ pdfUrl: null, landingUrl, isOpenAccess: false, oaStatus: null, readable: false });
const work = (i: number, over: Partial<WorkSummary> = {}): WorkSummary => ({
  id: `W${1000 + i}`,
  title: `Paper ${i}`,
  year: 2020,
  date: null,
  type: 'article',
  venue: 'Nature',
  authors: [{ id: 'A1', name: 'Ada Lovelace', orcid: null, institutions: [] }],
  moreAuthors: false,
  citedBy: 10,
  field: { id: 17, name: 'Computer Science' },
  ids: { openalex: null, doi: null, pmid: null, pmcid: null, arxiv: null },
  locations: here(null),
  source: 'openalex',
  ...over,
});
const list = (n: number, over: Partial<WorkListResponse> = {}): WorkListResponse => ({
  total: n,
  page: 1,
  perPage: 20,
  results: Array.from({ length: n }, (_, i) => work(i)),
  mode: 'full',
  until: null,
  ...over,
});
const input = (over: Partial<WorksPlaceInput> = {}): WorksPlaceInput => ({ authorId: 'A5', order: 'cited', page: 1, data: list(20), status: 'success', ...over });

describe("a researcher's papers place", () => {
  const place = worksPlace(input(), words);

  it('is the address the router calls the place, ranked under the researchers', () => {
    expect(place.id).toBe('/rmh-research/authors/A5/works');
    expect(placeIdOf('/rmh-research/authors/A5/works')).toBe(place.id);
    expect(place.rank).toEqual(rankOf(place.id));
    expect(worksAddress('A5', 'newest', 2)).toBe(placeIdOf('/rmh-research/authors/A5/works', { sort: 'newest', page: 2 }));
  });

  it('is titled with the researcher, and its line is the count', () => {
    expect(place.title).toBe('Papers by Ada Lovelace');
    expect(place.line).toBe('20 papers');
  });

  it('hangs both orders first, then one leaf per paper in order, within the wall', () => {
    expect(place.state).toBe('ready');
    expect(place.sheets).toHaveLength(22);
    expect(place.sheets.length).toBeLessThanOrEqual(placeCapacity(PLACE_ROWS));
    expect(new Set(place.sheets.map((s) => s.record.id)).size).toBe(22);
    const choices = place.sheets.filter((s) => s.role === 'choice');
    expect(choices).toHaveLength(2);
    expect(choices.length).toBeLessThanOrEqual(PLACE_CHOICES_MAX);
    expect(place.sheets.slice(0, 2).every((s) => s.role === 'choice')).toBe(true);
    expect(place.sheets.slice(2).every((s) => s.role === 'leaf' && s.target.kind === 'paper')).toBe(true);
    expect(place.sheets[2]?.record).toMatchObject({ kind: 'Paper', title: 'Paper 0', meta: 'Ada Lovelace, 2020, Nature', note: 'Computer Science' });
  });

  it('marks the order in force and goes to the other', () => {
    expect(place.sheets[0]).toMatchObject({ current: true, record: { title: 'Most cited', kind: 'Sort' }, target: { kind: 'href', href: '/rmh-research/authors/A5/works' } });
    expect(place.sheets[1]).toMatchObject({ current: false, record: { title: 'Newest' }, target: { kind: 'href', href: '/rmh-research/authors/A5/works?sort=newest' } });
    const newest = worksPlace(input({ order: 'newest' }), words);
    expect(newest.id).toBe('/rmh-research/authors/A5/works?sort=newest');
    expect(newest.sheets.filter((s) => s.current).map((s) => s.record.title)).toEqual(['Newest']);
  });

  it('hangs the record, the researchers and the lobby behind it', () => {
    expect(place.back).toEqual([
      { href: '/rmh-research/authors/A5', title: 'Ada Lovelace' },
      { href: '/rmh-research/authors', title: 'Researchers' },
      { href: '/rmh-research', title: 'RMH Research' },
    ]);
    expect(place.prev).toBeUndefined();
    expect(place.next).toBeUndefined();
  });

  it('pages through next and prev with the real range, keeping the order', () => {
    const first = worksPlace(input({ data: list(20, { total: 45 }) }), words);
    expect(first.next).toEqual({ href: '/rmh-research/authors/A5/works?page=2', title: 'Papers 21 to 40' });
    const last = worksPlace(input({ order: 'newest', page: 3, data: list(5, { total: 45, page: 3 }) }), words);
    expect(last.prev).toEqual({ href: '/rmh-research/authors/A5/works?page=2&sort=newest', title: 'Papers 21 to 40' });
    expect(last.next).toBeUndefined();
  });

  it('lists the ten most cited alone when the index holds only the top, with no next', () => {
    const top = worksPlace(input({ data: list(10, { mode: 'top', total: 10 }) }), words);
    expect(top.line).toBe('The ten most cited papers');
    expect(top.next).toBeUndefined();
  });

  it('sends a paper with no site address to its landing page, and leaves out one with nowhere to go', () => {
    const data = list(0, {
      results: [
        work(1, { id: '', locations: here('https://example.org/p') }),
        work(2, { id: '', locations: here(null) }),
      ],
    });
    const p = worksPlace(input({ data }), words);
    expect(p.sheets).toHaveLength(3);
    expect(p.sheets[2]?.target).toEqual({ kind: 'external', href: 'https://example.org/p' });
  });

  it('is one sheet when failed or empty, and no sheets while loading', () => {
    const failed = worksPlace(input({ data: null, status: 'error' }), words);
    expect(failed.state).toBe('failed');
    expect(failed.sheets).toHaveLength(1);
    expect(failed.sheets[0]?.target).toEqual({ kind: 'retry' });
    const empty = worksPlace(input({ data: list(0) }), words);
    expect(empty.state).toBe('empty');
    expect(empty.sheets).toHaveLength(1);
    expect(empty.sheets[0]?.record.title).toBe('The index lists no works for this researcher.');
    const loading = worksPlace(input({ data: null, status: 'pending' }), words);
    expect(loading.state).toBe('loading');
    expect(loading.sheets).toHaveLength(0);
  });
});
