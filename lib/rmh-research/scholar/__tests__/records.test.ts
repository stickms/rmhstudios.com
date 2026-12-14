import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const m = vi.hoisted(() => ({
  fetchWork: vi.fn(),
  getResearcher: vi.fn(),
  crossrefWork: vi.fn(),
  dataciteWork: vi.fn(),
  arxivById: vi.fn(),
  ocCitationCount: vi.fn(),
  pubmedRecord: vi.fn(),
  pubmedAbstract: vi.fn(),
}));
vi.mock('../openalex.server', () => ({ fetchWork: m.fetchWork, getResearcher: m.getResearcher }));
vi.mock('../clients/crossref.server', () => ({ crossrefWork: m.crossrefWork, crossrefSearch: vi.fn() }));
vi.mock('../clients/datacite.server', () => ({ dataciteWork: m.dataciteWork, dataciteSearch: vi.fn() }));
vi.mock('../clients/arxiv.server', () => ({ arxivById: m.arxivById, arxivSearch: vi.fn() }));
vi.mock('../clients/opencitations.server', () => ({ ocCitationCount: m.ocCitationCount }));
vi.mock('../pubmed.server', () => ({ pubmedRecord: m.pubmedRecord, pubmedAbstract: m.pubmedAbstract, pubmedSearch: vi.fn() }));

import { SourceError } from '../net/http.server';
import { candidateToRow } from '../search/candidate';
import { fullWork } from '../service.server';
import type { Work } from '../types';
import { cand, row } from './make';

let n = 0;
const fresh = (kind: string) => `${kind}${Date.now()}${++n}`;

beforeEach(() => {
  Object.values(m).forEach((f) => f.mockReset());
  m.fetchWork.mockResolvedValue(null);
  m.crossrefWork.mockResolvedValue(null);
  m.dataciteWork.mockResolvedValue(null);
  m.arxivById.mockResolvedValue(null);
  m.ocCitationCount.mockResolvedValue(null);
  m.pubmedRecord.mockResolvedValue(null);
  m.pubmedAbstract.mockResolvedValue(null);
});
afterEach(() => vi.useRealTimers());

function openAlexWork(id: string): Work {
  return {
    ...row({ id, title: 'An OpenAlex paper' }),
    abstract: null,
    topics: [],
    keywords: [],
    biblio: { volume: null, issue: null, firstPage: null, lastPage: null },
    publisher: null,
    citesByYear: [],
    referenceCount: 3,
    related: [],
    language: 'en',
    retracted: false,
  };
}

describe('fullWork', () => {
  it('builds a DOI OpenAlex lacks from Crossref, with no abstract and OpenCitations’ larger count', async () => {
    const d = `10.9999/${fresh('cr')}`;
    m.crossrefWork.mockResolvedValue(cand({ source: 'crossref', keys: [`doi:${d}`], title: 'From Crossref', citedBy: 3, abstract: 'publisher text' }));
    m.ocCitationCount.mockResolvedValue(10);
    const work = await fullWork(`doi:${d}`);
    expect(work?.source).toBe('crossref');
    expect(work?.abstract).toBeNull();
    expect(work?.citedBy).toBe(10);
    expect(work?.citedBySource).toBe('opencitations');
    expect(work?.provenance).toEqual({ record: 'crossref', abstract: null, citedBy: 'opencitations' });
    expect(m.dataciteWork).not.toHaveBeenCalled();
  });
  it('falls through to DataCite, whose description is the abstract', async () => {
    const d = `10.9999/${fresh('dc')}`;
    m.dataciteWork.mockResolvedValue(cand({ source: 'datacite', keys: [`doi:${d}`], title: 'A dataset', kind: 'dataset', abstract: 'Plain description', citedBy: 2 }));
    const work = await fullWork(`doi:${d}`);
    expect(work?.source).toBe('datacite');
    expect(work?.provenance).toEqual({ record: 'datacite', abstract: 'datacite', citedBy: 'datacite' });
  });
  it('opens an arXiv id through OpenAlex first, then arXiv', async () => {
    const id = `2401.${String(++n).padStart(5, '0')}`;
    m.arxivById.mockResolvedValue(cand({ source: 'arxiv', keys: [`arxiv:${id}`], title: 'An e-print', kind: 'preprint', abstract: 'Summary', links: ['doi:10.1038/published'] }));
    const work = await fullWork(`arxiv:${id}`);
    expect(m.fetchWork).toHaveBeenCalledWith(`arxiv:${id}`);
    expect(work?.id).toBe(`arxiv:${id}`);
    expect(work?.abstract).toBe('Summary');
    expect(work?.versions?.[0]).toMatchObject({ kind: 'published', doi: '10.1038/published' });
  });
  it('builds a PMID from PubMed', async () => {
    const pmid = String(90_000_000 + ++n);
    m.pubmedRecord.mockResolvedValue(candidateToRow(cand({ source: 'pubmed', keys: [`pmid:${pmid}`], title: 'A PubMed record' })));
    m.pubmedAbstract.mockResolvedValue('Background. Text');
    const work = await fullWork(`pmid:${pmid}`);
    expect(work?.provenance).toEqual({ record: 'pubmed', abstract: 'pubmed', citedBy: null });
  });
  it('remembers that no index knows an address', async () => {
    const d = `doi:10.9999/${fresh('none')}`;
    expect(await fullWork(d)).toBeNull();
    expect(await fullWork(d)).toBeNull();
    expect(m.fetchWork).toHaveBeenCalledTimes(1);
  });
  it('throws when an index failed and no copy is kept, so the page says the index did not answer', async () => {
    m.arxivById.mockRejectedValue(new SourceError('arxiv', 0, 'busy'));
    await expect(fullWork(`arxiv:2402.${String(++n).padStart(5, '0')}`)).rejects.toMatchObject({ source: 'arxiv', kind: 'busy' });
  });
  it('waits a few seconds at most for another index’s abstract, and picks it up on a later view', async () => {
    const id = `W${String(Date.now()).slice(-8)}${++n}`;
    const pmid = String(70_000_000 + n);
    m.fetchWork.mockResolvedValue({ ...openAlexWork(id), ids: { openalex: id, doi: null, pmid, pmcid: null, arxiv: null } });
    let land: (v: string) => void = () => undefined;
    m.pubmedAbstract.mockReturnValueOnce(new Promise<string>((resolve) => (land = resolve)));
    const t0 = Date.now();
    const first = await fullWork(id);
    expect(Date.now() - t0).toBeLessThan(5_500);
    expect(first?.abstract).toBeNull();
    land('Background. Late');
    m.pubmedAbstract.mockResolvedValue('Background. Late');
    const again = await fullWork(id);
    expect(again?.abstract).toBe('Background. Late');
    expect(again?.provenance).toEqual({ record: 'openalex', abstract: 'pubmed', citedBy: 'openalex' });
  }, 15_000);
  it('serves the stale copy when a refresh is refused', async () => {
    vi.useFakeTimers({ toFake: ['Date'] });
    const id = `W${String(Date.now()).slice(-8)}${++n}`;
    m.fetchWork.mockResolvedValue(openAlexWork(id));
    const first = await fullWork(id);
    expect(first?.provenance).toEqual({ record: 'openalex', abstract: null, citedBy: 'openalex' });
    vi.setSystemTime(Date.now() + 25 * 3_600_000);
    m.fetchWork.mockRejectedValue(new SourceError('openalex', 0, 'budget', 'closed', Date.now() + 1000));
    const stale = await fullWork(id);
    expect(stale?.id).toBe(id);
  });
});
