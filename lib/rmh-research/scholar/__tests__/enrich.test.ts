import { beforeEach, describe, expect, it, vi } from 'vitest';

const oa = vi.hoisted(() => ({ rowsByDoi: vi.fn(), rowsByIds: vi.fn(), rowsByPmid: vi.fn(), rowSingle: vi.fn() }));
vi.mock('../openalex.server', () => oa);

import { SourceError } from '../net/http.server';
import { enrich, readRows } from '../search/enrich.server';
import { cand, row } from './make';

let n = 0;
/** A DOI no other test uses, so the in-process row cache never carries over. */
const doi = () => `10.9999/t${Date.now()}.${++n}`;
const crossref = (d: string, rank = 1) => cand({ source: 'crossref', keys: [`doi:${d}`], title: `Paper ${d}`, rank });
const rowFor = (d: string, w: string) => row({ id: w, title: `Paper ${d}`, ids: { openalex: w, doi: d, pmid: null, pmcid: null, arxiv: null } });

beforeEach(() => {
  Object.values(oa).forEach((f) => f.mockReset());
  oa.rowSingle.mockResolvedValue(null);
});

describe('enrich', () => {
  it('asks one DOI batch for 4 or more misses', async () => {
    const dois = [doi(), doi(), doi(), doi()];
    oa.rowsByDoi.mockResolvedValue(new Map(dois.map((d, i) => [d, rowFor(d, `W${i + 1}`)])));
    const res = await enrich(dois.map((d) => crossref(d)), { level: 'normal', timeBoxMs: 2_000 });
    expect(oa.rowsByDoi).toHaveBeenCalledTimes(1);
    expect(oa.rowSingle).not.toHaveBeenCalled();
    expect(res.paidCalls).toBe(1);
    expect(res.rows.get(`doi:${dois[0]}`)?.id).toBe('W1');
  });
  it('asks fewer than 4 as free singles', async () => {
    const dois = [doi(), doi()];
    oa.rowSingle.mockImplementation(async (key: string) => rowFor(key.slice(4), 'W9'));
    const res = await enrich(dois.map((d) => crossref(d)), { level: 'normal', timeBoxMs: 2_000 });
    expect(oa.rowsByDoi).not.toHaveBeenCalled();
    expect(oa.rowSingle).toHaveBeenCalledTimes(2);
    expect(res.paidCalls).toBe(0);
  });
  it('asks up to 5 DOIs absent from the batch singly, caches the rest as misses, and writes no unasked key', async () => {
    const dois = Array.from({ length: 9 }, doi);
    oa.rowsByDoi.mockResolvedValue(new Map([[dois[0]!, rowFor(dois[0]!, 'W1')]]));
    oa.rowSingle.mockImplementation(async (key: string) => (key === `doi:${dois[1]}` ? rowFor('10.1/merged', 'W77') : null));
    const res = await enrich(dois.map((d, i) => crossref(d, i + 1)), { level: 'normal', timeBoxMs: 2_000 });
    expect(oa.rowSingle).toHaveBeenCalledTimes(5);
    // The preprint DOI that OpenAlex merged into W77 joins that work.
    expect(res.rows.get(`doi:${dois[1]}`)?.id).toBe('W77');
    const cached = await readRows([...dois.map((d) => `doi:${d}`), 'doi:10.9999/never-asked']);
    expect(cached.get(`doi:${dois[0]}`)?.id).toBe('W1');
    expect(cached.get(`doi:${dois[8]}`)).toBeNull();
    expect(cached.has('doi:10.9999/never-asked')).toBe(false);
  });
  it('uses the row cache on the next call', async () => {
    const dois = [doi(), doi(), doi(), doi()];
    oa.rowsByDoi.mockResolvedValue(new Map(dois.map((d, i) => [d, rowFor(d, `W${i + 1}`)])));
    await enrich(dois.map((d) => crossref(d)), { level: 'normal', timeBoxMs: 2_000 });
    oa.rowsByDoi.mockClear();
    const again = await enrich(dois.map((d) => crossref(d)), { level: 'normal', timeBoxMs: 2_000 });
    expect(oa.rowsByDoi).not.toHaveBeenCalled();
    expect(again.rows.size).toBe(4);
  });
  it('falls back to at most 10 free singles when the enrich lane is closed', async () => {
    const dois = Array.from({ length: 14 }, doi);
    oa.rowsByDoi.mockRejectedValue(new SourceError('openalex', 0, 'budget', 'closed', Date.now() + 60_000));
    oa.rowSingle.mockImplementation(async (key: string) => rowFor(key.slice(4), 'W5'));
    const res = await enrich(dois.map((d, i) => crossref(d, i + 1)), { level: 'reserve', timeBoxMs: 2_000 });
    expect(res.limited).toBe(true);
    expect(res.paidCalls).toBe(0);
    expect(oa.rowSingle).toHaveBeenCalledTimes(10);
    expect(oa.rowSingle.mock.calls[0]?.[0]).toBe(`doi:${dois[0]}`);
  });
  it('asks PMIDs without a DOI singly up to 3, else in one batch', async () => {
    const pm = (p: string) => cand({ source: 'pubmed', keys: [`pmid:${p}`], title: `P ${p}` });
    await enrich([pm('91'), pm('92')], { level: 'normal', timeBoxMs: 2_000 });
    expect(oa.rowSingle).toHaveBeenCalledTimes(2);
    oa.rowsByPmid.mockResolvedValue(new Map());
    await enrich([pm('81'), pm('82'), pm('83'), pm('84')], { level: 'normal', timeBoxMs: 2_000 });
    expect(oa.rowsByPmid).toHaveBeenCalledTimes(1);
  });
  it('joins a batch already running for the same DOIs instead of paying again', async () => {
    const dois = [doi(), doi(), doi(), doi()];
    let answer: (v: Map<string, unknown>) => void = () => undefined;
    oa.rowsByDoi.mockReturnValue(new Promise((resolve) => (answer = resolve)));
    const first = enrich(dois.map((d) => crossref(d)), { level: 'normal', timeBoxMs: 2_000 });
    const second = enrich(dois.map((d) => crossref(d)), { level: 'normal', timeBoxMs: 2_000 });
    await new Promise((resolve) => setTimeout(resolve, 20));
    answer(new Map(dois.map((d, i) => [d, rowFor(d, `W${i + 1}`)])));
    const [a, b] = await Promise.all([first, second]);
    expect(oa.rowsByDoi).toHaveBeenCalledTimes(1);
    expect(a.paidCalls + b.paidCalls).toBe(1);
    expect(b.rows.get(`doi:${dois[3]}`)?.id).toBe('W4');
  });
  it('keeps to free singles once the request has spent its paid batches', async () => {
    const dois = Array.from({ length: 12 }, doi);
    oa.rowSingle.mockImplementation(async (key: string) => rowFor(key.slice(4), 'W6'));
    const res = await enrich(dois.map((d, i) => crossref(d, i + 1)), { level: 'normal', timeBoxMs: 2_000, allowPaid: false });
    expect(oa.rowsByDoi).not.toHaveBeenCalled();
    expect(oa.rowSingle).toHaveBeenCalledTimes(10);
    expect(res.paidCalls).toBe(0);
  });
});
