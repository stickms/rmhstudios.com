import { describe, expect, it } from 'vitest';
import { parseArxivFeed } from '../clients/arxiv.server';
import { crossrefCandidate } from '../clients/crossref.server';
import { dataciteCandidate } from '../clients/datacite.server';
import { classifyEuropePmc, europepmcCandidate } from '../clients/europepmc.server';
import { pubmedCandidate } from '../pubmed.server';
import { candidateToRow, cleanTitle, titleCandidate } from '../search/candidate';
import { fixture, fixtureText } from './fixture';

type Items = { message: { items: Parameters<typeof crossrefCandidate>[0][] } };
const crossref = (file: string, today = '2026-12-13') =>
  fixture<Items>(`crossref/${file}`).message.items.map((item, i) => crossrefCandidate(item, i + 1, today));

describe('Crossref candidates', () => {
  it('maps a record without taking its abstract, and a CC licence as open access', () => {
    const [alphafold, , colabfold] = crossref('works-query-filter.json');
    expect(alphafold?.keys).toEqual(['doi:10.1038/s41586-021-03819-2']);
    expect(alphafold?.abstract).toBeNull();
    expect(alphafold?.kind).toBe('article');
    expect(alphafold?.isOpenAccess).toBe(true);
    expect(alphafold?.authors[0]?.family).toBe('Jumper');
    expect(colabfold?.links.length).toBeGreaterThan(0);
  });
  it('cleans tags and no-break spaces out of titles', () => {
    const [first, second] = crossref('works-html-titles.json');
    expect(first?.title).toMatch(/^In Vivo Targeting of Escherichia coli/);
    expect(second?.title).not.toMatch(/[<> ]/);
  });
  it('rejects years after next year (Crossref holds records dated in the 2060s)', () => {
    for (const c of crossref('works-newest-future-dates.json')) expect(c?.year == null || c.year <= 2027).toBe(true);
  });
  it('links a preprint to its published DOI', () => {
    const [preprint] = crossref('works-preprints.json');
    expect(preprint?.kind).toBe('preprint');
    expect(preprint?.links.some((l) => l.startsWith('doi:'))).toBe(true);
  });
});

describe('Europe PMC', () => {
  it('reads an errCode inside a 200 as a bad request', () => {
    expect(classifyEuropePmc(200, fixtureText('europepmc/error-pagesize-in-200.json'))).toBe('bad-request');
    expect(classifyEuropePmc(200, '{"hitCount":0,"resultList":{"result":[]}}')).toBeNull();
  });
  it('maps lite results', () => {
    const data = fixture<{ resultList: { result: Parameters<typeof europepmcCandidate>[0][] } }>('europepmc/search-lite.json');
    const cands = data.resultList.result.map((r, i) => europepmcCandidate(r, i + 1, 2027)).filter(Boolean);
    expect(cands.length).toBeGreaterThan(0);
    expect(cands[0]?.source).toBe('europepmc');
    expect(cands[0]?.title.length).toBeGreaterThan(5);
  });
});

describe('arXiv', () => {
  it('parses a search feed: ids without versions, abstract pages, no PDF', () => {
    const { total, candidates } = parseArxivFeed(fixtureText('arxiv/query-search.xml'), 0, 2027);
    expect(total).toBe(6623);
    const first = candidates[0]!;
    expect(first.keys).toContain('arxiv:2310.05264');
    expect(first.keys).toContain('doi:10.48550/arxiv.2310.05264');
    expect(first.landingUrl).toBe('https://arxiv.org/abs/2310.05264');
    expect(first.abstract).toMatch(/consistent model reproducibility/);
    expect(first.kind).toBe('preprint');
    expect(candidateToRow(first).locations.pdfUrl).toBeNull();
    expect(candidateToRow(first).locations.readable).toBe(false);
  });
  it('gives nothing for an unknown id or an empty feed', () => {
    expect(parseArxivFeed(fixtureText('arxiv/query-unknown-id.xml'), 0, 2027).candidates).toEqual([]);
    expect(parseArxivFeed(fixtureText('arxiv/query-empty.xml'), 0, 2027).candidates).toEqual([]);
  });
});

describe('DataCite', () => {
  it('maps creators, the publisher and the kind', () => {
    const data = fixture<{ data: { attributes: Parameters<typeof dataciteCandidate>[0] }[] }>('datacite/dois-search.json');
    const c = dataciteCandidate(data.data[0]!.attributes, 1, 2027)!;
    expect(c.keys[0]).toBe('doi:10.5061/dryad.2fqz612kr');
    expect(c.kind).toBe('dataset');
    expect(c.publisher).toBeTruthy();
    expect(c.authors.length).toBeGreaterThan(0);
    expect(c.abstract).toBeNull();
  });
  it('joins a version to its concept through IsVersionOf', () => {
    const c = dataciteCandidate(
      {
        doi: '10.5281/zenodo.2',
        titles: [{ title: 'A dataset of things' }],
        types: { resourceTypeGeneral: 'Dataset' },
        relatedIdentifiers: [{ relationType: 'IsVersionOf', relatedIdentifierType: 'DOI', relatedIdentifier: '10.5281/zenodo.1' }],
      } as Parameters<typeof dataciteCandidate>[0],
      1,
      2027,
    )!;
    expect(c.links).toEqual(['doi:10.5281/zenodo.1']);
  });
});

describe('NCBI', () => {
  it('maps an esummary record to a PubMed candidate with its PMID', () => {
    const data = fixture<{ result: Record<string, unknown> & { uids: string[] } }>('ncbi/esummary.json');
    const uid = data.result.uids[0]!;
    const c = pubmedCandidate(data.result[uid] as Parameters<typeof pubmedCandidate>[0], 1, 2027)!;
    expect(c.keys).toContain(`pmid:${uid}`);
    expect(c.source).toBe('pubmed');
    expect(candidateToRow(c).id).toBe(`pmid:${uid}`);
  });
});

describe('OpenAlex title hits', () => {
  it('become candidates with the W id, the DOI and the byline from the hint', () => {
    const c = titleCandidate({ id: 'W1', title: 'A <i>title</i>', hint: 'A. One, B. Two, et al.', citedBy: 5, doi: '10.1038/X' }, 1, 'other');
    expect(c.keys).toEqual(['W1', 'doi:10.1038/x']);
    expect(c.title).toBe('A title');
    expect(c.authors.map((a) => a.name)).toEqual(['A. One', 'B. Two']);
    expect(c.moreAuthors).toBe(true);
    expect(cleanTitle('Ends with a stop.')).toBe('Ends with a stop');
  });
});
