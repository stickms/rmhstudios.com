/**
 * The composer's count costs. Words are counted by OpenAlex's free title autocomplete and never ask `search=`
 * (10 credits); filters alone are one list credit in the `page` lane, and a closed gate is a null count with the
 * reason, never a guess; PubMed counts with esearch `retmax=0`.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

const m = vi.hoisted(() => ({ oaGet: vi.fn(), sourceFetch: vi.fn() }));
vi.mock('../openalex.server', () => ({
  oaGet: m.oaGet,
  // the real filter string is pinned by its own tests; here only its presence matters
  oaWorkFilter: (f: { from: number | null; to: number | null; oa: boolean; field: number | null }) =>
    [f.field ? `field:${f.field}` : '', f.from ? `from:${f.from}` : '', f.to ? `to:${f.to}` : '', f.oa ? 'oa' : ''].filter(Boolean).join(','),
}));
vi.mock('../net/http.server', async (orig) => ({ ...(await orig<typeof import('../net/http.server')>()), sourceFetch: m.sourceFetch }));
vi.mock('../pubmed.server', () => ({ pubmedTerm: (q: { q: string }) => `(${q.q}) AND term` }));

import { SourceError } from '../net/http.server';
import { countWorksFor } from '../count.server';

beforeEach(() => {
  m.oaGet.mockReset();
  m.sourceFetch.mockReset();
});

describe('countWorksFor: the cost rule', () => {
  it('counts words by free title autocomplete and never asks search=', async () => {
    m.oaGet.mockResolvedValue({ meta: { count: 437_875 } });
    const out = await countWorksFor({ q: 'crispr', field: 27, from: 2020 });
    expect(out).toEqual({ count: 437_875, basis: 'titles' });
    expect(m.oaGet).toHaveBeenCalledTimes(1);
    const [path, params, opts] = m.oaGet.mock.calls[0]!;
    expect(path).toBe('/autocomplete/works');
    expect(params).toMatchObject({ q: 'crispr', filter: 'field:27,from:2020' });
    expect(params).not.toHaveProperty('search');
    expect(opts).toMatchObject({ lane: 'free', kind: 'autocomplete' });
  });

  it('never sends search= for any words, with or without filters', async () => {
    m.oaGet.mockResolvedValue({ meta: { count: 3 } });
    for (const input of [{ q: 'a' }, { q: 'graphs', oa: '1' as const }, { q: 'x', field: 17, from: 2000, to: 2010 }]) await countWorksFor(input);
    for (const [, params, opts] of m.oaGet.mock.calls) {
      expect(params).not.toHaveProperty('search');
      expect(opts).toMatchObject({ lane: 'free', kind: 'autocomplete' });
    }
  });

  it('counts filters alone with one list credit in the page lane: per_page=1, select=id, meta.count', async () => {
    m.oaGet.mockResolvedValue({ meta: { count: 104_257 } });
    const out = await countWorksFor({ field: 27, oa: '1' });
    expect(out).toEqual({ count: 104_257, basis: 'filters' });
    const [path, params, opts] = m.oaGet.mock.calls[0]!;
    expect(path).toBe('/works');
    expect(params).toEqual({ filter: 'field:27,oa', per_page: 1, select: 'id' });
    expect(opts).toMatchObject({ lane: 'page', kind: 'list' });
  });

  it('is null with the reason "budget" when the gate refuses, for words and for filters', async () => {
    m.oaGet.mockRejectedValue(new SourceError('openalex', 0, 'budget', 'closed', Date.now() + 1000));
    expect(await countWorksFor({ field: 27 })).toEqual({ count: null, basis: 'filters', reason: 'budget' });
    expect(await countWorksFor({ q: 'crispr' })).toEqual({ count: null, basis: 'titles', reason: 'budget' });
  });

  it('is null with the reason "source" for what a title match cannot count: NOT, operators, quotes', async () => {
    for (const q of ['crispr NOT mouse', 'a AND b', '"base editing"', 'x (y)']) {
      expect(await countWorksFor({ q })).toEqual({ count: null, basis: 'titles', reason: 'source' });
    }
    expect(m.oaGet).not.toHaveBeenCalled();
  });

  it('asks for nothing when there is neither words nor a filter', async () => {
    expect(await countWorksFor({})).toEqual({ count: null, basis: 'filters', reason: 'source' });
    expect(m.oaGet).not.toHaveBeenCalled();
  });

  it('lets a source that is down throw, so the answer is not kept', async () => {
    m.oaGet.mockRejectedValue(new SourceError('openalex', 503, 'down'));
    await expect(countWorksFor({ field: 27 })).rejects.toBeInstanceOf(SourceError);
  });
});

describe('countWorksFor: PubMed', () => {
  it('counts with esearch retmax=0 and reads only the count', async () => {
    m.sourceFetch.mockResolvedValue({ status: 200, headers: new Headers(), body: JSON.stringify({ esearchresult: { count: '1234', idlist: [] } }) });
    const out = await countWorksFor({ q: 'crispr', from: 2020, source: 'pubmed' });
    expect(out).toEqual({ count: 1234, basis: 'pubmed' });
    const url = new URL(String(m.sourceFetch.mock.calls[0]![0]));
    expect(url.pathname).toMatch(/esearch\.fcgi$/);
    expect(url.searchParams.get('retmax')).toBe('0');
    expect(m.oaGet).not.toHaveBeenCalled();
  });

  it('says PubMed has no field filter, with no request and no guess', async () => {
    expect(await countWorksFor({ q: 'crispr', field: 27, source: 'pubmed' })).toEqual({ count: null, basis: 'pubmed', reason: 'source' });
    expect(m.sourceFetch).not.toHaveBeenCalled();
  });
});
