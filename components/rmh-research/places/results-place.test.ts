import { describe, expect, it } from 'vitest';
import type { ResearchSearch } from '@/lib/rmh-research/params';
import type { ResearcherSummary } from '@/lib/rmh-research/scholar/types';
import { placeIdOf, rankOf } from '../silo/place';
import type { SiloEntry } from '../silo/silo-data';
import { PLACE_CHOICES_MAX, PLACE_ROWS, placeCapacity } from '../silo/silo-math';
import {
  plausiblePerson,
  resultsChoices,
  resultsPlace,
  researcherEntry,
  searchHref,
  type ChoiceWords,
  type ResultsPlaceInput,
  type ResultsPlaceWords,
} from './results-place';

const words: ResultsPlaceWords = {
  title: 'Results for retina',
  line: '412 papers · by relevance',
  lobby: 'RMH Research',
  failed: 'The indexes did not answer.',
  none: 'Nothing matched.',
  range: (from, to) => `Results ${from} to ${to}`,
};
const choiceWords: ChoiceWords = {
  sort: 'Sort',
  sortNames: { relevance: 'Relevance', cited: 'Most cited', newest: 'Newest' },
  openAccess: 'Open access',
  freeOnly: 'Free to read only',
  show: 'Show',
  researchers: (q) => `Researchers named ${q}`,
  papers: (q) => `Papers matching ${q}`,
};
const paper = (n: number): SiloEntry => ({
  record: { id: `search:paper:W${n}`, kind: 'Paper', title: `Paper ${n}`, meta: 'A. Author, 2024', open: 'go' },
  target: { kind: 'paper', workId: `W${n}` },
});
const rows = (n: number) => Array.from({ length: n }, (_, i) => paper(i + 1));
const s: ResearchSearch = { q: 'retina' };
const input = (over: Partial<ResultsPlaceInput> = {}): ResultsPlaceInput => ({
  s,
  state: 'ready',
  rows: rows(20),
  choices: resultsChoices(s, null, choiceWords),
  paging: { page: 1, perPage: 20, total: 412, hasNext: true },
  ...over,
});

describe('the results place', () => {
  it('is the address the router calls the place, with the rank the router uses', () => {
    const place = resultsPlace(input(), words);
    expect(place.id).toBe(placeIdOf('/rmh-research/search', { q: 'retina' }));
    expect(place.rank).toEqual(rankOf(place.id));
    expect(place.title).toBe('Results for retina');
    expect(place.line).toBe('412 papers · by relevance');
    expect(place.back).toEqual([{ href: '/rmh-research', title: 'RMH Research' }]);
  });

  it('hangs the choices first, then the papers as leaves, within the wall', () => {
    const place = resultsPlace(input(), words);
    const roles = place.sheets.map((x) => x.role);
    expect(roles.slice(0, 4)).toEqual(['choice', 'choice', 'choice', 'choice']);
    expect(roles.slice(4).every((r) => r === 'leaf')).toBe(true);
    expect(place.sheets).toHaveLength(4 + 20);
    expect(place.sheets.length).toBeLessThanOrEqual(placeCapacity(PLACE_ROWS));
    expect(new Set(place.sheets.map((x) => x.record.id)).size).toBe(place.sheets.length);
  });

  it('is capped at the wall and a repeated row is one sheet', () => {
    const many = resultsPlace(input({ rows: [...rows(80), paper(1)] }), words);
    expect(many.sheets).toHaveLength(placeCapacity(PLACE_ROWS));
    const twice = resultsPlace(input({ rows: [paper(1), paper(1), null, paper(2)] }), words);
    expect(twice.sheets.filter((x) => x.role === 'leaf')).toHaveLength(2);
  });

  it('hangs every order with the one in force marked, and free to read', () => {
    const on = resultsChoices({ q: 'retina', sort: 'cited', oa: 1 }, null, choiceWords);
    expect(on.map((c) => c.title)).toEqual(['Relevance', 'Most cited', 'Newest', 'Free to read only']);
    expect(on.filter((c) => c.current).map((c) => c.title)).toEqual(['Most cited', 'Free to read only']);
    expect(on.length).toBeLessThanOrEqual(PLACE_CHOICES_MAX);
    expect(on.find((c) => c.id === 'free')?.search).toEqual({ q: 'retina', sort: 'cited' });
    const off = resultsChoices(s, null, choiceWords);
    expect(off.filter((c) => c.current).map((c) => c.title)).toEqual(['Relevance']);
    expect(off.find((c) => c.id === 'free')?.search).toEqual({ q: 'retina', oa: 1 });
    const place = resultsPlace(input({ choices: on }), words);
    expect(place.sheets.filter((x) => x.current).map((x) => x.record.title)).toEqual(['Most cited', 'Free to read only']);
    expect(resultsPlace(input({ choices: off }), words).sheets.find((x) => x.record.title === 'Free to read only')?.target).toEqual({
      kind: 'href',
      href: '/rmh-research/search?q=retina&oa=1',
    });
  });

  it('hangs the researchers choice only when the words could name someone', () => {
    const named = (q: string, people?: boolean) => resultsChoices({ q }, null, choiceWords, people).some((c) => c.id === 'researchers');
    expect(named('graphene')).toBe(false);
    expect(named('graphene oxide')).toBe(false);
    expect(named('Geoffrey Hinton')).toBe(true);
    expect(named('graphene', true)).toBe(true);
    // free to read stays beside it as long as the wall has room for a fifth choice
    const withBoth = resultsChoices({ q: 'Geoffrey Hinton' }, null, choiceWords).map((c) => c.id);
    expect(withBoth.includes('free')).toBe(PLACE_CHOICES_MAX >= 5);
    expect(named('Geoffrey Hinton', false)).toBe(false);
    expect(plausiblePerson('J. R. R. Tolkien')).toBe(true);
    expect(plausiblePerson('Hinton')).toBe(false);
    expect(resultsChoices({ q: 'Geoffrey Hinton' }, null, choiceWords).find((c) => c.id === 'researchers')?.search).toEqual({ q: 'Geoffrey Hinton', kind: 'authors' });
  });

  it('has one choice back to the papers for a list of researchers, and researchers as leaves', () => {
    const authors: ResearchSearch = { q: 'hinton', kind: 'authors' };
    const who: ResearcherSummary = { id: 'A1', name: 'G. Hinton', orcid: null, institution: { id: 'I1', name: 'Toronto', country: null }, works: 3, citations: 9, h: 2, fields: [{ id: 17, name: 'Computer science' }], topTopics: [] };
    const place = resultsPlace(
      input({ s: authors, rows: [researcherEntry(who, { researcher: 'Researcher', field: () => 'Computer science' })], choices: resultsChoices(authors, null, choiceWords) }),
      words,
    );
    expect(place.sheets.map((x) => x.role)).toEqual(['choice', 'leaf']);
    expect(place.sheets[0]?.record.title).toBe('Papers matching hinton');
    expect(place.sheets[1]?.target).toEqual({ kind: 'researcher', id: 'A1' });
    expect(place.sheets[1]?.record.meta).toBe('Toronto');
  });

  it('reaches the next and the previous page through height, titled with the real range', () => {
    const first = resultsPlace(input(), words);
    expect(first.prev).toBeUndefined();
    expect(first.next).toEqual({ href: '/rmh-research/search?q=retina&page=2', title: 'Results 21 to 40' });
    expect(first.next?.href.split('?')[0]).toBe('/rmh-research/search');
    const last = resultsPlace(input({ s: { q: 'retina', page: 21 }, paging: { page: 21, perPage: 20, total: 412, hasNext: false } }), words);
    expect(last.next).toBeUndefined();
    expect(last.prev?.title).toBe('Results 381 to 400');
    const second = resultsPlace(input({ s: { q: 'retina', page: 2 }, paging: { page: 2, perPage: 20, total: 412, hasNext: true } }), words);
    expect(second.prev?.href).toBe('/rmh-research/search?q=retina');
    expect(second.id).not.toBe(first.id);
    expect(second.rank[1]).toBe(2);
  });

  it('is one sheet with the existing sentence when it failed or nothing matched', () => {
    const failed = resultsPlace(input({ state: 'failed' }), words);
    expect(failed.state).toBe('failed');
    expect(failed.sheets.map((x) => x.record.title)).toEqual(['The indexes did not answer.']);
    expect(failed.next).toBeUndefined();
    const empty = resultsPlace(input({ rows: [] }), words);
    expect(empty.state).toBe('empty');
    expect(empty.sheets.map((x) => x.record.title)).toEqual(['Nothing matched.']);
    expect(empty.line).toBe('');
  });

  it('has no sheets while the indexes are answering', () => {
    const asking = resultsPlace(input({ state: 'loading', rows: [] }), words);
    expect(asking.state).toBe('loading');
    expect(asking.sheets).toEqual([]);
  });

  it('writes an address the router reads back as the same place', () => {
    const search: ResearchSearch = { q: 'a b', kind: 'authors', sort: 'cited', oa: 1, from: 2020, page: 3 };
    const href = searchHref(search);
    const [path, query] = href.split('?');
    expect(path).toBe('/rmh-research/search');
    expect(placeIdOf(path!, query)).toBe(placeIdOf(path!, { ...search }));
  });
});
