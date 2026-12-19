import { describe, expect, it } from 'vitest';
import type { RegisterEntry, RegisterPage } from '@/lib/rmh-research/scholar/types';
import { placeIdOf, rankOf } from '../silo/place';
import { placeCapacity, PLACE_CHOICES_MAX, PLACE_ROWS } from '../silo/silo-math';
import { researchersAddress, researchersPlace, type ResearchersPlaceInput, type ResearchersPlaceWords } from './researchers-place';

const words: ResearchersPlaceWords = {
  title: 'Researchers',
  line: (n) => (n ? `${n} measured` : ''),
  lobby: 'RMH Research',
  fields: 'Fields',
  reports: 'Reports',
  fieldKind: 'Field',
  researcher: 'Researcher',
  r: (r) => `r ${r}`,
  counts: (h, works) => `${h != null ? `h ${h} · ` : ''}${works} works`,
  field: (id) => `field ${id}`,
  range: (a, b) => `Researchers ${a} to ${b}`,
  failed: 'The list of researchers did not load.',
  empty: (f) => (f ? `Nobody measured in ${f} yet.` : 'Nobody measured in this field yet.'),
};

const entry = (i: number): RegisterEntry => ({
  id: `A${i + 100}`,
  name: `Person ${i}`,
  institution: i % 2 ? 'Somewhere University' : null,
  r: 90 - i,
  h: i % 3 ? 40 : null,
  works: 200 + i,
  citations: 1000,
  field: i % 4 ? { id: 17, name: 'Computer Science' } : null,
  computedAt: '2026-01-01',
});
const page = (n: number, total = 25, perPage = 25): RegisterPage => ({ total, page: 1, perPage, entries: Array.from({ length: n }, (_, i) => entry(i)) });
const input = (over: Partial<ResearchersPlaceInput> = {}): ResearchersPlaceInput => ({ data: page(25), status: 'success', ...over });

describe('the researchers place', () => {
  const place = researchersPlace(input(), words);

  it('is the address the router calls the place, with the router side rank', () => {
    expect(place.id).toBe('/rmh-research/authors');
    expect(placeIdOf('/rmh-research/authors')).toBe(place.id);
    expect(place.rank).toEqual(rankOf(place.id));
    expect(researchersAddress(17, 2)).toBe(placeIdOf('/rmh-research/authors', { field: 17, page: 2 }));
  });

  it('hangs one leaf per researcher in the list order, within the wall, with unique ids', () => {
    expect(place.state).toBe('ready');
    expect(place.sheets).toHaveLength(25);
    expect(place.sheets.length).toBeLessThanOrEqual(placeCapacity(PLACE_ROWS));
    expect(new Set(place.sheets.map((s) => s.record.id)).size).toBe(25);
    expect(place.sheets.every((s) => s.role === 'leaf' && s.target.kind === 'researcher')).toBe(true);
    expect(place.sheets[0]?.record).toMatchObject({ kind: 'Researcher', title: 'Person 0', meta: '', note: 'r 90 · 200 works' });
    expect(place.sheets[1]?.record).toMatchObject({ meta: 'Somewhere University', note: 'r 89 · h 40 · 201 works · field 17' });
    expect(place.line).toBe('25 measured');
  });

  it('chains through the ring: Fields before, Reports after, the lobby behind', () => {
    expect(place.prev).toEqual({ href: '/rmh-research/fields', title: 'Fields' });
    expect(place.next).toEqual({ href: '/rmh-research/reports', title: 'Reports' });
    expect(place.back).toEqual([{ href: '/rmh-research', title: 'RMH Research' }]);
  });

  it('pages through next and prev, titled with the real range, and never cuts the list', () => {
    const first = researchersPlace(input({ data: page(25, 60) }), words);
    expect(first.next).toEqual({ href: '/rmh-research/authors?page=2', title: 'Researchers 26 to 50' });
    const last = researchersPlace(input({ page: 3, data: page(10, 60) }), words);
    expect(last.id).toBe('/rmh-research/authors?page=3');
    expect(last.prev).toEqual({ href: '/rmh-research/authors?page=2', title: 'Researchers 26 to 50' });
    expect(last.next?.href).toBe('/rmh-research/reports');
    const second = researchersPlace(input({ page: 2, data: page(25, 60) }), words);
    expect(second.prev?.href).toBe('/rmh-research/authors');
    expect(second.next).toEqual({ href: '/rmh-research/authors?page=3', title: 'Researchers 51 to 60' });
  });

  it('names a field with one current choice sheet, hung first, that clears it', () => {
    const f = researchersPlace(input({ field: 17 }), words);
    expect(f.id).toBe('/rmh-research/authors?field=17');
    const choices = f.sheets.filter((s) => s.role === 'choice');
    expect(choices).toHaveLength(1);
    expect(choices.length).toBeLessThanOrEqual(PLACE_CHOICES_MAX);
    expect(f.sheets[0]).toMatchObject({ role: 'choice', current: true, target: { kind: 'href', href: '/rmh-research/authors' } });
    expect(f.sheets[0]?.record.title).toBe('field 17');
    expect(f.back[0]).toEqual({ href: '/rmh-research/authors', title: 'Researchers' });
    expect(f.prev).toBeUndefined();
    expect(f.next).toBeUndefined();
    expect(place.sheets.some((s) => s.role === 'choice')).toBe(false);
  });

  it('is one sheet when failed or empty, and six blanks (no sheets) while loading', () => {
    const failed = researchersPlace(input({ data: null, status: 'error' }), words);
    expect(failed.state).toBe('failed');
    expect(failed.sheets).toHaveLength(1);
    expect(failed.sheets[0]?.target).toEqual({ kind: 'retry' });
    expect(failed.sheets[0]?.record.title).toBe('The list of researchers did not load.');
    const empty = researchersPlace(input({ field: 20, data: page(0, 0) }), words);
    expect(empty.state).toBe('empty');
    expect(empty.sheets).toHaveLength(1);
    expect(empty.sheets[0]?.record.title).toBe('Nobody measured in field 20 yet.');
    const loading = researchersPlace(input({ data: null, status: 'pending' }), words);
    expect(loading.state).toBe('loading');
    expect(loading.sheets).toHaveLength(0);
  });
});
