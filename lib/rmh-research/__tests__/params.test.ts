/**
 * The r-index page's one parameter. A shared link `/rmh-research/r-index?id=A…` names whose r-index the page reads,
 * so a malformed id must fall back to the page without an argument (the demonstration), never reach the API.
 */
import { describe, expect, it } from 'vitest';
import { dropKeys, parseRIndexSearch, parseResearchSearch } from '../params';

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

/**
 * The search address carries every filter of the understood search, so a filtered search is a link. Each value is
 * checked by shape here: a malformed id or an unknown filter name is dropped and never reaches the API (which would
 * refuse the whole request with a 400).
 */
describe('parseResearchSearch: the understood search', () => {
  it('keeps the entity ids, upper-cased, each under its own letter', () => {
    expect(parseResearchSearch({ q: 'crispr', institution: 'I145311948', author: 'a5067184382', venue: ' S137773608 ' })).toEqual({
      q: 'crispr',
      institution: 'I145311948',
      author: 'A5067184382',
      venue: 'S137773608',
    });
  });

  it('drops a malformed id, an id of another kind, and anything that is not a string', () => {
    for (const bad of ['I1,is_oa:true', 'W123', 'A5067184382', 'I1', 'I1234567890123', 'I12x', '', 'https://openalex.org/I145311948']) {
      expect(parseResearchSearch({ q: 'crispr', institution: bad }), bad).toEqual({ q: 'crispr' });
    }
    expect(parseResearchSearch({ q: 'crispr', author: 'I145311948', venue: 'A5067184382' })).toEqual({ q: 'crispr' });
    expect(parseResearchSearch({ q: 'crispr', institution: 145311948, author: ['A5067184382'] })).toEqual({ q: 'crispr' });
  });

  it('takes review as a type beside the search’s own', () => {
    expect(parseResearchSearch({ type: 'review' })).toEqual({ type: 'review' });
    expect(parseResearchSearch({ type: 'article' })).toEqual({ type: 'article' });
    expect(parseResearchSearch({ type: 'editorial' })).toEqual({});
  });

  it('keeps the removed filters it knows, once each, in one order', () => {
    expect(parseResearchSearch({ drop: 'years,institution' })).toEqual({ drop: 'institution,years' });
    expect(parseResearchSearch({ drop: 'sort, oa ,sort,everything' })).toEqual({ drop: 'oa,sort' });
    expect(parseResearchSearch({ drop: 'everything' })).toEqual({});
    expect(parseResearchSearch({ drop: ['years'] })).toEqual({});
    expect(dropKeys('person,venue,field,type')).toEqual(['person', 'venue', 'field', 'type']);
    expect(dropKeys(undefined)).toEqual([]);
  });

  it('carries interpret only when it switches the reading off', () => {
    expect(parseResearchSearch({ q: 'x', interpret: '0' })).toEqual({ q: 'x', interpret: '0' });
    expect(parseResearchSearch({ q: 'x', interpret: 0 })).toEqual({ q: 'x', interpret: '0' });
    expect(parseResearchSearch({ q: 'x', interpret: '1' })).toEqual({ q: 'x' });
  });

  it('reads open access as a plain 1, so the address stays oa=1', () => {
    for (const raw of ['1', 1, true]) expect(parseResearchSearch({ q: 'x', oa: raw })).toEqual({ q: 'x', oa: 1 });
    expect(parseResearchSearch({ q: 'x', oa: '0' })).toEqual({ q: 'x' });
  });

  it('round-trips a fully filtered search', () => {
    const s = { q: 'crispr', kind: 'works', source: 'openalex', type: 'review', page: 3, from: 2015, to: 2020, oa: 1, sort: 'cited', field: 13, institution: 'I145311948', author: 'A5067184382', venue: 'S137773608', drop: 'years,oa', interpret: '0' };
    expect(parseResearchSearch(s)).toEqual(s);
  });
});
