import { describe, expect, it } from 'vitest';
import { placeIdOf, rankOf } from '../silo/place';
import { placeCapacity, PLACE_ROWS } from '../silo/silo-math';
import { REPORTS_PLACE_ID, reportsPlace, type ReportsPlaceWords } from './reports-place';

const words: ReportsPlaceWords = {
  title: 'Reports',
  line: 'Three reports, and the sources they stand on',
  lobby: 'RMH Research',
  researchers: 'Researchers',
  reader: 'Free to read',
  report: 'Report',
  sources: 'Sources',
  psychology: 'Psychology',
  featureLeak: 'The feature leak',
  optimization: 'Speed and optimization',
  sourcesTitle: 'Sources and credits',
};

describe('the reports place', () => {
  const place = reportsPlace(words);

  it('is the address the router calls the place, and its rank is the router side rank', () => {
    expect(place.id).toBe(REPORTS_PLACE_ID);
    expect(placeIdOf('/rmh-research/reports')).toBe(place.id);
    expect(place.rank).toEqual(rankOf(place.id));
  });

  it('hangs the three reports and Sources as leaves, in order, within the wall', () => {
    expect(place.state).toBe('ready');
    expect(place.sheets.map((s) => s.target)).toEqual([
      { kind: 'page', page: 'psychology' },
      { kind: 'page', page: 'feature-leak' },
      { kind: 'page', page: 'optimization' },
      { kind: 'page', page: 'sources' },
    ]);
    expect(place.sheets.every((s) => s.role === 'leaf')).toBe(true);
    expect(place.sheets.map((s) => s.record.kind)).toEqual(['Report', 'Report', 'Report', 'Sources']);
    expect(place.sheets.length).toBeLessThanOrEqual(placeCapacity(PLACE_ROWS));
    expect(new Set(place.sheets.map((s) => s.record.id)).size).toBe(place.sheets.length);
  });

  it('knows its neighbours in the ring and its way back', () => {
    expect(place.back).toEqual([{ href: '/rmh-research', title: 'RMH Research' }]);
    expect(place.prev?.href).toBe('/rmh-research/authors');
    expect(place.next?.href).toBe('/rmh-research/read');
  });
});
