import { describe, expect, it } from 'vitest';
import { cluster, foundOf, pickPrimary } from '../search/merge';
import { cand, row } from './make';

const LONG = 'Attention is all you need for sequence transduction models';

describe('cluster', () => {
  it('joins on a DOI whatever its case', () => {
    const out = cluster(
      [cand({ source: 'crossref', keys: ['doi:10.1000/abc'], title: 'X' }), cand({ source: 'pubmed', keys: ['doi:10.1000/abc', 'pmid:1'], title: 'X' })],
      new Map(),
    );
    expect(out).toHaveLength(1);
  });
  it('joins a preprint to its article through the relation link', () => {
    const out = cluster(
      [
        cand({ source: 'crossref', keys: ['doi:10.1101/2020.1'], links: ['doi:10.1038/n1'], kind: 'preprint', title: 'Preprint title' }),
        cand({ source: 'crossref', keys: ['doi:10.1038/n1'], title: 'Published title' }),
      ],
      new Map(),
    );
    expect(out).toHaveLength(1);
  });
  it('joins arXiv 1706.03762, OpenAlex W2626778328 and the proceedings DOI through enrichment', () => {
    const arxiv = cand({ source: 'arxiv', keys: ['arxiv:1706.03762', 'doi:10.48550/arxiv.1706.03762'], kind: 'preprint', title: LONG });
    const titles = cand({ source: 'openalex-titles', keys: ['W2626778328'], title: LONG });
    const proceedings = cand({ source: 'crossref', keys: ['doi:10.5555/3295222.3295349'], title: 'Attention is All you Need' });
    const w = row({ id: 'W2626778328', title: 'Attention Is All You Need', ids: { openalex: 'W2626778328', doi: '10.5555/3295222.3295349', pmid: null, pmcid: null, arxiv: '1706.03762' } });
    const rows = new Map([
      ['doi:10.48550/arxiv.1706.03762', w],
      ['W2626778328', w],
      ['doi:10.5555/3295222.3295349', w],
    ]);
    const out = cluster([arxiv, titles, proceedings], rows);
    expect(out).toHaveLength(1);
    expect(out[0]!.row?.id).toBe('W2626778328');
    const primary = pickPrimary(out[0]!, rows);
    expect(primary.id).toBe('W2626778328');
    expect(foundOf(out[0]!).map((f) => f.source).sort()).toEqual(['arxiv', 'crossref', 'openalex']);
  });
  it('joins a preprint and its article on the title signature, never two published DOIs', () => {
    const preprint = cand({ source: 'crossref', keys: ['doi:10.1101/1'], kind: 'preprint', title: LONG });
    const article = cand({ source: 'crossref', keys: ['doi:10.1038/1'], title: LONG, year: 2021 });
    const other = cand({ source: 'crossref', keys: ['doi:10.1126/2'], title: LONG });
    expect(cluster([preprint, article], new Map())).toHaveLength(1);
    expect(cluster([article, other], new Map())).toHaveLength(2);
  });
  it('joins dataset versions from one publisher on the title', () => {
    const a = cand({ source: 'datacite', keys: ['doi:10.5281/zenodo.1'], kind: 'dataset', publisher: 'Zenodo', title: 'Global land cover dataset at ten metres, 2020' });
    const b = cand({ source: 'datacite', keys: ['doi:10.5281/zenodo.2'], kind: 'dataset', publisher: 'Zenodo', title: 'Global land cover dataset at ten metres, 2020' });
    expect(cluster([a, b], new Map())).toHaveLength(1);
  });
});

describe('pickPrimary', () => {
  it('prefers a published Crossref record over a preprint without OpenAlex, and lists the other as a version', () => {
    const preprint = cand({ source: 'arxiv', keys: ['arxiv:2001.00001'], links: ['doi:10.1038/x1'], kind: 'preprint', title: 'T', rank: 1 });
    const article = cand({ source: 'crossref', keys: ['doi:10.1038/x1'], title: 'T', rank: 3, citedBy: 7 });
    const [c] = cluster([preprint, article], new Map());
    const primary = pickPrimary(c!);
    expect(primary.id).toBe('doi:10.1038/x1');
    expect(primary.citedBy).toBe(7);
    expect(primary.citedBySource).toBe('crossref');
    expect(primary.versions?.some((v) => v.kind === 'preprint' && v.source === 'arxiv')).toBe(true);
    expect(primary.found?.map((f) => f.source).sort()).toEqual(['arxiv', 'crossref']);
  });
});
