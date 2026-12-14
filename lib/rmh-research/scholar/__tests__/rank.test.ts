import { describe, expect, it } from 'vitest';
import { cluster, pickPrimary } from '../search/merge';
import { order, passesFloor, postFilter, scoreAll, type RankContext } from '../search/rank';
import type { Candidate } from '../search/candidate';
import { cand } from './make';

const NOW = new Date('2026-12-13T00:00:00Z');
const ctx = (over: Partial<RankContext> = {}): RankContext => ({
  terms: ['zebrafish', 'heart', 'regeneration'],
  phrases: [],
  wholeQuery: 'zebrafish heart regeneration',
  sourcesWithRows: 2,
  lifeShare: null,
  now: NOW,
  type: 'any',
  ...over,
});

function scored(cands: Candidate[], c = ctx()) {
  const clusters = cluster(cands, new Map());
  return scoreAll(
    clusters.map((cl) => ({ cluster: cl, row: pickPrimary(cl) })),
    c,
  );
}

describe('score', () => {
  it('follows the formula for a fixed cluster', () => {
    const [s] = scored([
      cand({ source: 'crossref', keys: ['doi:10.1/a'], title: 'Zebrafish heart regeneration', rank: 1, citedBy: 100, year: 2016 }),
    ]);
    // match: every term in the title plus the whole-query bonus, capped at 1.
    expect(s!.match).toBe(1);
    // fusion: 1/61 over (2 / 61).
    expect(s!.fusion).toBeCloseTo(0.5, 5);
    // impact: the batch maximum is this row.
    expect(s!.impact).toBeCloseTo(1, 5);
    expect(s!.score).toBeCloseTo(0.5 + 0.15 + 0.2, 5);
  });
  it('sinks errata and retracted papers', () => {
    const [erratum] = scored([cand({ source: 'crossref', keys: ['doi:10.1/e'], title: 'Correction to: Zebrafish heart regeneration' })]);
    expect(erratum!.penalty).toBeCloseTo(0.3, 5);
    const [retracted] = scored([cand({ source: 'crossref', keys: ['doi:10.1/r'], title: 'Zebrafish heart regeneration', retracted: true })]);
    expect(retracted!.penalty).toBeCloseTo(0.5, 5);
  });
});

describe('passesFloor', () => {
  const thin = cand({ source: 'crossref', keys: ['doi:10.1/thin'], title: 'Heart failure in adults' });
  const pubmed = cand({ source: 'pubmed', keys: ['pmid:1'], title: 'Heart failure in adults' });
  it('drops a Crossref row holding 1 of 3 terms', () => {
    const [s] = scored([thin]);
    expect(passesFloor(s!, s!.cluster, ctx(), 'relevance')).toBe(false);
  });
  it('lets PubMed through unless the query is mostly outside the life sciences', () => {
    const [s] = scored([pubmed]);
    expect(passesFloor(s!, s!.cluster, ctx(), 'relevance')).toBe(true);
    expect(passesFloor(s!, s!.cluster, ctx({ lifeShare: 0.1 }), 'relevance')).toBe(false);
  });
  it('applies to every source when sorted by citations, and at two thirds for newest', () => {
    const [s] = scored([pubmed]);
    expect(passesFloor(s!, s!.cluster, ctx(), 'cited')).toBe(false);
    const half = cand({ source: 'crossref', keys: ['doi:10.1/half'], title: 'Zebrafish heart failure', authors: [] });
    const [h] = scored([half]);
    expect(passesFloor(h!, h!.cluster, ctx(), 'relevance')).toBe(true);
    expect(passesFloor(h!, h!.cluster, ctx(), 'newest')).toBe(true);
    const [one] = scored([cand({ source: 'crossref', keys: ['doi:10.1/one'], title: 'Zebrafish and something', authors: [] })]);
    expect(passesFloor(one!, one!.cluster, ctx({ terms: ['zebrafish', 'heart', 'regeneration'] }), 'newest')).toBe(false);
  });
});

describe('order', () => {
  it('breaks ties by the number of indexes, then citations, then year', () => {
    const list = scored(
      [
        cand({ source: 'crossref', keys: ['doi:10.1/a'], title: 'Zebrafish heart regeneration A', citedBy: 5, rank: 1 }),
        cand({ source: 'crossref', keys: ['doi:10.1/b'], title: 'Zebrafish heart regeneration B', citedBy: 9, rank: 1 }),
      ],
      ctx({ sourcesWithRows: 1 }),
    );
    const cited = order(list, 'cited');
    expect(cited.map((s) => s.row.id)).toEqual(['doi:10.1/b', 'doi:10.1/a']);
  });
  it('orders newest by date', () => {
    const list = scored([
      cand({ source: 'crossref', keys: ['doi:10.1/old'], title: 'Zebrafish heart regeneration', year: 2001 }),
      cand({ source: 'crossref', keys: ['doi:10.1/new'], title: 'Zebrafish heart regeneration now', year: 2024 }),
    ]);
    expect(order(list, 'newest')[0]!.row.id).toBe('doi:10.1/new');
  });
});

describe('postFilter', () => {
  it('makes year, type, open access and field exact', () => {
    const [s] = scored([cand({ source: 'arxiv', keys: ['arxiv:2001.00001'], title: 'Zebrafish heart regeneration', kind: 'preprint', arxivCategory: 'q-bio.TO', year: 2020 })]);
    const f = { from: null, to: null, type: 'any' as const, oa: false, field: null };
    expect(postFilter(s!.row, s!.cluster, f)).toBe(true);
    expect(postFilter(s!.row, s!.cluster, { ...f, from: 2021 })).toBe(false);
    expect(postFilter(s!.row, s!.cluster, { ...f, type: 'article' })).toBe(false);
    expect(postFilter(s!.row, s!.cluster, { ...f, oa: true })).toBe(false);
    expect(postFilter(s!.row, s!.cluster, { ...f, field: 17 })).toBe(false);
  });
});
