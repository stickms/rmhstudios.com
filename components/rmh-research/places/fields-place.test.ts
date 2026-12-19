import { describe, expect, it } from 'vitest';
import { FIELDS } from '@/lib/rmh-research/scholar/fields';
import { placeIdOf, rankOf } from '../silo/place';
import { placeCapacity, PLACE_ROWS } from '../silo/silo-math';
import { FIELDS_PLACE_ID, fieldsPlace, type FieldsPlaceWords } from './fields-place';

const words: FieldsPlaceWords = {
  title: 'Fields',
  line: '26 fields in four domains',
  lobby: 'RMH Research',
  researchers: 'Researchers',
  kind: 'Field',
  topic: 'Topic',
  topics: 'Topics',
  domain: (id) => `domain ${id}`,
  field: (id) => `field ${id}`,
  articles: (n) => `${n} articles`,
};

describe('the fields place', () => {
  const place = fieldsPlace(null, words);

  it('is the address the router calls the place, and its rank is the router side rank', () => {
    expect(place.id).toBe(FIELDS_PLACE_ID);
    expect(placeIdOf('/rmh-research/fields')).toBe(place.id);
    expect(place.rank).toEqual(rankOf(place.id));
  });

  it('hangs the 26 fields in domain order, then Topics, within the wall', () => {
    expect(place.sheets).toHaveLength(FIELDS.length + 1);
    expect(place.sheets.length).toBeLessThanOrEqual(placeCapacity(PLACE_ROWS));
    expect(new Set(place.sheets.map((s) => s.record.id)).size).toBe(place.sheets.length);
    const fields = place.sheets.slice(0, FIELDS.length);
    expect(fields.every((s) => s.role === 'place' && s.target.kind === 'field')).toBe(true);
    // every field says what it is; the domain, which changes only at a domain's end, is on its typed line
    expect(fields.every((s) => s.record.kind === 'Field')).toBe(true);
    const domains = fields.map((s) => s.record.meta);
    expect(domains.filter((k, i) => i === 0 || k !== domains[i - 1])).toHaveLength(4);
    expect(place.sheets.at(-1)?.target).toEqual({ kind: 'page', page: 'topics' });
    expect(place.sheets.at(-1)?.role).toBe('leaf');
  });

  it('is ready before any count arrives and prints counts only for fields that have one', () => {
    expect(place.state).toBe('ready');
    expect(place.sheets.every((s) => !s.record.note)).toBe(true);
    const counted = fieldsPlace(new Map([[26, 1200]]), words);
    expect(counted.sheets.find((s) => s.record.id === 'fields:field:26')?.record.note).toBe('1200 articles');
    expect(counted.sheets.filter((s) => s.record.note).length).toBe(1);
  });

  it('knows its neighbours and its way back', () => {
    expect(place.back).toEqual([{ href: '/rmh-research', title: 'RMH Research' }]);
    expect(place.prev?.href).toBe('/rmh-research');
    expect(place.next?.href).toBe('/rmh-research/authors');
  });

  it('hangs no Topics sheet for a reader who is signed out, so no sheet leads to a lone sign-in sentence', () => {
    const out = fieldsPlace(null, { ...words, topics: null });
    expect(out.sheets.every((x) => x.target.kind === 'field')).toBe(true);
    expect(out.sheets).toHaveLength(fieldsPlace(null, words).sheets.length - 1);
  });
});
