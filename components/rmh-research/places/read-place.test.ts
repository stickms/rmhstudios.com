import { describe, expect, it } from 'vitest';
import type { WorkSummary } from '@/lib/rmh-research/scholar/types';
import { placeIdOf, rankOf } from '../silo/place';
import { PLACE_ROWS, placeCapacity } from '../silo/silo-math';
import { readPlace, READ, READ_OWN, type ReadPlaceWords } from './read-place';

const words: ReadPlaceWords = {
  title: 'Free to read',
  line: 'Papers you can read here',
  lobby: 'RMH Research',
  reports: 'Reports',
  library: 'Library',
  page: 'Page',
  paper: 'Paper',
  own: 'Read a PDF you have',
  ownNote: 'Read in your browser. The file has not left this device.',
  untitled: 'Untitled',
  etAl: 'et al.',
  field: (id) => `field ${id}`,
};

const work = (n: number, over: Partial<WorkSummary> = {}): WorkSummary =>
  ({ id: `W${n}`, title: `Paper ${n}`, authors: [{ name: 'A. Author' }], moreAuthors: false, year: 2024, venue: 'Journal', field: null, ...over }) as unknown as WorkSummary;

describe('the free to read place', () => {
  it('is the address the router calls the place', () => {
    const place = readPlace({ status: 'ready', papers: [] }, words);
    expect(place.id).toBe(READ);
    expect(placeIdOf('/rmh-research/read')).toBe(place.id);
    expect(placeIdOf('/rmh-research/read', { own: '1' })).toBeNull();
    expect(place.rank).toEqual(rankOf(place.id));
  });

  it('hangs the PDF sheet first, as the leaf of ?own=1, then the papers as reader leaves', () => {
    const place = readPlace({ status: 'ready', papers: [work(1), work(2, { field: { id: 17, name: 'Computer Science' } })] }, words);
    expect(place.sheets[0]).toMatchObject({ role: 'leaf', target: { kind: 'href', href: READ_OWN }, record: { title: 'Read a PDF you have' } });
    expect(place.sheets.slice(1).map((s) => s.target)).toEqual([
      { kind: 'reader', workId: 'W1' },
      { kind: 'reader', workId: 'W2' },
    ]);
    expect(place.sheets[1]?.record).toMatchObject({ kind: 'Paper', title: 'Paper 1', meta: 'A. Author, 2024, Journal' });
    expect(place.sheets[2]?.record.note).toBe('field 17');
    expect(place.state).toBe('ready');
  });

  it('still hangs the PDF sheet when the index gave nothing, and blanks while it waits', () => {
    expect(readPlace({ status: 'ready', papers: [] }, words).sheets).toHaveLength(1);
    expect(readPlace({ status: 'loading' }, words)).toMatchObject({ state: 'loading', sheets: [] });
  });

  it('stays within the wall and repeats nothing', () => {
    const papers = [...Array.from({ length: 70 }, (_, i) => work(i)), work(2)];
    const place = readPlace({ status: 'ready', papers }, words);
    expect(place.sheets).toHaveLength(placeCapacity(PLACE_ROWS));
    expect(new Set(place.sheets.map((s) => s.record.id)).size).toBe(place.sheets.length);
  });

  it('sits between the reports and the library in the ring, with the lobby behind it', () => {
    const place = readPlace({ status: 'loading' }, words);
    expect(place.prev?.href).toBe('/rmh-research/reports');
    expect(place.next?.href).toBe('/rmh-research/library');
    expect(place.back).toEqual([{ href: '/rmh-research', title: 'RMH Research' }]);
  });
});
