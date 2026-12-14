import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { crossrefWork } from '../clients/crossref.server';
import { dataciteWork } from '../clients/datacite.server';
import { ocCitationCount } from '../clients/opencitations.server';
import { resetBudgetForTests } from '../net/budget.server';
import { resetHealthForTests } from '../net/health.server';
import { resetPaceForTests } from '../net/pace.server';
import { oaGet, workPath } from '../openalex.server';
import { doiPath } from '../search/candidate';

const CRAFTED = 'doi:10.1/x/../../../works?search=crispr&per-page=200';

const answer = async (_url: string | URL, _init?: RequestInit) => new Response('{}', { status: 200 });
let fetchMock = vi.fn(answer);
beforeEach(() => {
  resetBudgetForTests();
  resetHealthForTests();
  resetPaceForTests();
  fetchMock = vi.fn(answer);
  vi.stubGlobal('fetch', fetchMock);
});
afterEach(() => vi.unstubAllGlobals());

describe('a DOI in a path', () => {
  it('can never leave /works/doi: (dot segments are refused, every segment is encoded)', () => {
    expect(workPath(CRAFTED)).toBeNull();
    expect(workPath('doi:10.1/./x')).toBeNull();
    expect(doiPath('10.1/x/..')).toBeNull();
    expect(workPath('doi:10.1000/abc#1')).toBe('/works/doi:10.1000/abc%231');
    expect(workPath('doi:10.1000/a?b=c&d')).toBe('/works/doi:10.1000/a%3Fb%3Dc%26d');
    expect(workPath('doi:10.1002/(SICI)1097-4571(199806)49:8<693::AID-ASI4>3.0.CO;2-0')).toBe(
      '/works/doi:10.1002/(sici)1097-4571(199806)49%3A8%3C693%3A%3Aaid-asi4%3E3.0.co%3B2-0',
    );
    // A dot inside a segment is part of a real DOI and stays.
    expect(workPath('doi:10.1000/a..b')).toBe('/works/doi:10.1000/a..b');
  });
  it('keeps an old-style arXiv id’s slash as a path separator', () => {
    expect(workPath('arxiv:hep-th/9901001v2')).toBe('/works/doi:10.48550/arxiv.hep-th/9901001');
    expect(workPath('arxiv:2401.01234')).toBe('/works/doi:10.48550/arxiv.2401.01234');
  });
  it('accepts only digits for a PMID and a PMC id', () => {
    expect(workPath('pmid:123456')).toBe('/works/pmid:123456');
    expect(workPath('pmid:1/../../works')).toBeNull();
    expect(workPath('pmcid:PMC12345')).toBe('/works/pmcid:PMC12345');
    expect(workPath('pmcid:../x')).toBeNull();
  });
  it('refuses a crafted DOI at Crossref, DataCite and OpenCitations without a request', async () => {
    const walk = '10.1/x/../../members';
    expect(await crossrefWork(walk)).toBeNull();
    expect(await dataciteWork(walk)).toBeNull();
    expect(await ocCitationCount(walk)).toBeNull();
    expect(fetchMock).not.toHaveBeenCalled();
  });
  it('makes oaGet refuse any path that does not reach OpenAlex as written', async () => {
    for (const path of ['/works/doi:10.1/x/../../works', '/works/W1?search=x', '//evil.example/works', '/works/W1#x']) {
      await expect(oaGet(path, {}, { lane: 'free', kind: 'single' })).rejects.toMatchObject({ kind: 'bad-request' });
    }
    expect(fetchMock).not.toHaveBeenCalled();
    await oaGet('/works/doi:10.1000/abc%231', { select: 'id' }, { lane: 'free', kind: 'single' });
    expect(String(fetchMock.mock.calls[0]?.[0])).toBe('https://api.openalex.org/works/doi:10.1000/abc%231?select=id');
  });
});
