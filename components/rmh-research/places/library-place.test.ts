import { describe, expect, it } from 'vitest';
import { placeIdOf, rankOf } from '../silo/place';
import { PLACE_CHOICES_MAX, PLACE_ROWS, placeCapacity } from '../silo/silo-math';
import { libraryHref, libraryPlace, LIBRARY_TAGS_MAX, type LibraryItem, type LibraryLoad, type LibraryPlaceWords } from './library-place';

const words: LibraryPlaceWords = {
  title: 'Your library',
  lobby: 'RMH Research',
  reader: 'Free to read',
  statusKind: 'How far along',
  tagKind: 'Your tags',
  page: 'Page',
  untitled: 'Untitled',
  status: (s) => ({ to_read: 'To read', reading: 'Reading', done: 'Done' })[s],
  kept: (n) => `${n} kept`,
  keptHere: (n) => `${n} kept in this browser`,
  view: { connections: 'Connections', map: 'Map', export: 'Export and watches' },
  none: 'Nothing here matches.',
  empty: 'Nothing kept yet.',
  failed: 'Your library did not load. Try again.',
};

const item = (n: number, over: Partial<LibraryItem> = {}): LibraryItem => ({ id: `W${n}`, title: `Paper ${n}`, byline: 'A. Author, 2020', status: 'reading', tags: [], ...over });
const ready = (items: LibraryItem[], tags: { tag: string; count: number }[] = [], total = items.length): LibraryLoad => ({ status: 'ready', items, total, tags });

describe('the library place', () => {
  it('is the address the router calls the place, keeping the words and the order', () => {
    const place = libraryPlace({ q: 'sleep', sort: 'title' }, false, ready([item(1)]), words);
    expect(place.id).toBe(placeIdOf('/rmh-research/library', { q: 'sleep', sort: 'title' }));
    expect(place.id).toBe('/rmh-research/library?q=sleep&sort=title');
    expect(place.rank).toEqual(rankOf(place.id));
    expect(libraryPlace({}, false, ready([item(1)]), words).id).toBe('/rmh-research/library');
  });

  it('hangs the three choices first, then tags (at most six), the pages, then the papers', () => {
    const tags = Array.from({ length: 9 }, (_, i) => ({ tag: `tag${i}`, count: 9 - i }));
    const place = libraryPlace({}, false, ready([item(1), item(2)], tags), words);
    const roles = place.sheets.map((s) => s.role);
    expect(roles.slice(0, 3)).toEqual(['choice', 'choice', 'choice']);
    expect(roles.slice(0, 3).length).toBeLessThanOrEqual(PLACE_CHOICES_MAX);
    expect(place.sheets.filter((s) => s.role === 'place')).toHaveLength(LIBRARY_TAGS_MAX);
    const leaves = place.sheets.filter((s) => s.role === 'leaf');
    expect(leaves.slice(0, 3).map((s) => s.record.title)).toEqual(['Connections', 'Map', 'Export and watches']);
    expect(leaves.slice(3).map((s) => s.target)).toEqual([
      { kind: 'paper', workId: 'W1' },
      { kind: 'paper', workId: 'W2' },
    ]);
    expect(place.line).toBe('2 kept');
    expect(place.state).toBe('ready');
  });

  it('marks the status in force and clears it when it is chosen again; the others set it', () => {
    const place = libraryPlace({ status: 'reading', sort: 'year' }, false, ready([item(1)]), words);
    const [todo, reading, done] = place.sheets;
    expect(reading?.current).toBe(true);
    expect(todo?.current).toBeFalsy();
    expect(reading?.target).toEqual({ kind: 'href', href: '/rmh-research/library?sort=year' });
    expect(done?.target).toEqual({ kind: 'href', href: '/rmh-research/library?sort=year&status=done' });
    expect(place.back[0]?.href).toBe('/rmh-research/library');
  });

  it('makes a tag a place of its own, one level down, with the statuses and the papers only', () => {
    const root = libraryPlace({}, false, ready([item(1, { tags: ['sleep'] })], [{ tag: 'sleep', count: 4 }]), words);
    const sheet = root.sheets.find((s) => s.role === 'place');
    expect(sheet?.target).toEqual({ kind: 'href', href: '/rmh-research/library?tag=sleep' });
    expect(sheet?.record.meta).toBe('4 kept');
    const place = libraryPlace({ tag: 'sleep' }, false, ready([item(1, { tags: ['sleep'] })], [{ tag: 'sleep', count: 4 }]), words);
    expect(place.title).toBe('sleep');
    expect(place.rank).toEqual([5, 1]);
    expect(place.sheets.map((s) => s.role)).toEqual(['choice', 'choice', 'choice', 'leaf']);
    expect(place.back).toEqual([
      { href: '/rmh-research/library', title: 'Your library' },
      { href: '/rmh-research', title: 'RMH Research' },
    ]);
    expect(place.prev).toBeUndefined();
    expect(place.next).toBeUndefined();
  });

  it('prints status, notice and tags on a paper, and has no pages for papers kept in this browser but export', () => {
    const place = libraryPlace({}, true, ready([item(1, { status: 'done', flag: 'Retraction', tags: ['a', 'b'] })]), words);
    const paper = place.sheets.find((s) => s.target.kind === 'paper');
    expect(paper?.record).toMatchObject({ kind: 'Done · Retraction', title: 'Paper 1', meta: 'A. Author, 2020', note: 'a, b' });
    expect(place.line).toBe('1 kept in this browser');
    expect(place.sheets.filter((s) => s.target.kind === 'href' && s.target.href.includes('view='))).toHaveLength(1);
  });

  it('keeps the wall within what it holds and never repeats a paper', () => {
    const many = Array.from({ length: 80 }, (_, i) => item(i));
    const place = libraryPlace({}, false, ready([...many, item(3)], [], 81), words);
    expect(place.sheets.length).toBe(placeCapacity(PLACE_ROWS));
    expect(new Set(place.sheets.map((s) => s.record.id)).size).toBe(place.sheets.length);
  });

  it('is one sheet when it failed, has nothing, or nothing matches, and blanks while it loads', () => {
    expect(libraryPlace({}, false, { status: 'loading' }, words)).toMatchObject({ state: 'loading', sheets: [] });
    const failed = libraryPlace({}, false, { status: 'failed' }, words);
    expect(failed.state).toBe('failed');
    expect(failed.sheets).toHaveLength(1);
    expect(failed.sheets[0]?.record.title).toBe('Your library did not load. Try again.');
    const empty = libraryPlace({}, true, ready([]), words);
    expect(empty.state).toBe('empty');
    expect(empty.sheets.map((s) => s.record.title)).toEqual(['Nothing kept yet.']);
    const none = libraryPlace({ status: 'done' }, true, ready([]), words);
    expect(none.sheets.map((s) => s.record.title)).toEqual(['Nothing here matches.']);
    expect(none.back[0]?.href).toBe('/rmh-research/library');
  });

  it('neighbours the reader in the ring and has the lobby behind it', () => {
    const place = libraryPlace({}, false, ready([item(1)]), words);
    expect(place.prev?.href).toBe('/rmh-research/read');
    expect(place.next).toBeUndefined();
    expect(place.back).toEqual([{ href: '/rmh-research', title: 'RMH Research' }]);
    expect(libraryHref({ status: 'done' })).toBe('/rmh-research/library?status=done');
  });
});
