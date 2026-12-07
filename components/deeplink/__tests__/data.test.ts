/**
 * The pure functions behind the glossary's thumb index and "see also", and the bibliography's strip, filter and
 * backlinks. They are computed from the data, so they are tested on small fixtures and on the real citation list.
 */
import { describe, expect, it } from 'vitest';
import { CITATIONS } from '../data/citations';
import { citedOn, decades, filterWorks, yearCounts, yearSpan } from '../data/bibliography';
import { letterGroups, letterOf, seeAlso, sortTerms, type Term } from '../data/glossary';

const T = (id: string, term: string, def: string): Term => ({ id, term, def });

describe('glossary data', () => {
  const terms = sortTerms([
    T('decoder', 'Decoder', 'Maps features to output.'),
    T('kalman', 'Kalman filter', 'A decoder that predicts the state.'),
    T('bci', 'Brain–computer interface (BCI)', 'A system with a decoder. The BCI is closed loop.'),
    T('drift', 'Drift (non-stationarity)', 'Change that the decoder must follow.'),
  ]);

  it('sorts headwords and files them under their first letter, one group per letter', () => {
    expect(terms.map((x) => x.id)).toEqual(['bci', 'decoder', 'drift', 'kalman']);
    expect(letterGroups(terms).map((g) => [g.letter, g.terms.length])).toEqual([
      ['B', 1],
      ['D', 2],
      ['K', 1],
    ]);
    expect(letterOf('Édouard')).toBe('E');
  });
  it('finds see-also from whole words in the definition, never the term itself', () => {
    const also = seeAlso(terms);
    expect(also.kalman!.map((x) => x.id)).toEqual(['decoder']);
    expect(also.decoder).toEqual([]);
    expect(also.bci!.map((x) => x.id)).toEqual(['decoder']);
  });
  it('caps see-also at max', () => {
    const many = [T('a', 'Alpha', 'beta gamma delta epsilon zeta'), ...['beta', 'gamma', 'delta', 'epsilon', 'zeta'].map((w) => T(w, w[0]!.toUpperCase() + w.slice(1), 'x'))];
    expect(seeAlso(many, 3).a).toHaveLength(3);
  });
});

describe('bibliography data', () => {
  const works = CITATIONS.map((c) => c);
  const span = yearSpan(works);

  it('spans the first and last year and counts every work once', () => {
    expect(span[0]).toBeLessThan(span[1]);
    const counts = yearCounts(works, span);
    expect(counts).toHaveLength(span[1] - span[0] + 1);
    expect(counts.reduce((a, c) => a + c.n, 0)).toBe(works.length);
  });
  it('lists the decades the span touches', () => {
    expect(decades([1943, 2021])).toEqual([1940, 1950, 1960, 1970, 1980, 1990, 2000, 2010, 2020]);
  });
  it('filters by topic, range and folded text', () => {
    const all = filterWorks(works, { topic: null, range: null, query: '' });
    expect(all).toHaveLength(works.length);
    const dec = filterWorks(works, { topic: 'decoding', range: null, query: '' });
    expect(dec.length).toBeGreaterThan(0);
    expect(dec.every((w) => w.topic === 'decoding')).toBe(true);
    const range = filterWorks(works, { topic: null, range: [2000, 2009], query: '' });
    expect(range.every((w) => w.year >= 2000 && w.year <= 2009)).toBe(true);
    const first = works[0]!;
    expect(filterWorks(works, { topic: null, range: null, query: first.title.toUpperCase() }).map((w) => w.id)).toContain(first.id);
  });
  it('maps works to the lists that cite them', () => {
    const lists = [
      { id: 'a', cites: [works[0]!.id, works[1]!.id] },
      { id: 'b', cites: [works[1]!.id] },
    ];
    const m = citedOn(lists);
    expect(m.get(works[1]!.id)!.map((l) => l.id)).toEqual(['a', 'b']);
    expect(m.get(works[0]!.id)!.map((l) => l.id)).toEqual(['a']);
  });
});
