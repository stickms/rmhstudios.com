/**
 * The r-index page's one parameter. A shared link `/rmh-research/r-index?id=A…` names whose r-index the page reads,
 * so a malformed id must fall back to the page without an argument (the demonstration), never reach the API.
 */
import { describe, expect, it } from 'vitest';
import { parseRIndexSearch } from '../params';

describe('parseRIndexSearch', () => {
  it('keeps an OpenAlex author id', () => {
    expect(parseRIndexSearch({ id: 'A5023888391' })).toEqual({ id: 'A5023888391' });
    expect(parseRIndexSearch({ id: 'A1234' })).toEqual({ id: 'A1234' });
    expect(parseRIndexSearch({ id: 'A123456789012' })).toEqual({ id: 'A123456789012' });
  });

  it('trims the space a pasted link carries', () => {
    expect(parseRIndexSearch({ id: ' A5023888391 ' })).toEqual({ id: 'A5023888391' });
  });

  it('drops anything that is not an author id', () => {
    for (const id of ['', 'A123', 'A1234567890123', 'W2626778328', 'a5023888391', 'A50238x8391', 'orcid:0000-0001-2345-6789', 'A5023888391;drop']) {
      expect(parseRIndexSearch({ id }), id).toEqual({});
    }
    expect(parseRIndexSearch({ id: 5023888391 })).toEqual({});
    expect(parseRIndexSearch({ id: ['A5023888391'] })).toEqual({});
    expect(parseRIndexSearch({})).toEqual({});
  });

  it('ignores every other key', () => {
    expect(parseRIndexSearch({ id: 'A5023888391', q: 'crispr', page: '2' })).toEqual({ id: 'A5023888391' });
  });
});
