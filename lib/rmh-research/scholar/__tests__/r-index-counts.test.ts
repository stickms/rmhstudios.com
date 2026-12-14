import { beforeEach, describe, expect, it, vi } from 'vitest';

const m = vi.hoisted(() => ({
  countWorks: vi.fn(),
  oaGet: vi.fn(),
  getResearcher: vi.fn(),
  budgetLevel: vi.fn(),
  budgetSnapshot: vi.fn(),
  findUnique: vi.fn(),
  update: vi.fn(),
  upsert: vi.fn(),
  count: vi.fn(),
}));
vi.mock('../openalex.server', () => ({ countWorks: m.countWorks, oaGet: m.oaGet, getResearcher: m.getResearcher }));
vi.mock('../net/budget.server', () => ({ budgetLevel: m.budgetLevel, budgetSnapshot: m.budgetSnapshot }));
vi.mock('@/lib/prisma.server', () => ({
  prisma: { researchAuthorMetric: { findUnique: m.findUnique, update: m.update, upsert: m.upsert, count: m.count } },
}));

import { emptySnapshot, nextMidnightUtc } from '../net/budget-policy';
import { SourceError } from '../net/http.server';
import type { RawWork } from '../openalex.server';
import { emptyState, independentBase, measurePaper, measurePaperCounts, measureResearcher } from '../r-index.server';
import { runRIndex, startRIndex, waitingStart } from '../r-index-store.server';

let n = 0;
function paper(cited: number, field: number | null = 17, authors = ['A1', 'A2']): RawWork {
  return {
    id: `https://openalex.org/W${String(Date.now()).slice(-7)}${++n}`,
    display_name: `Paper ${n}`,
    publication_year: 2015,
    cited_by_count: cited,
    authorships: authors.map((a) => ({ author: { id: `https://openalex.org/${a}` } })),
    primary_topic: field == null ? null : { field: { id: `https://openalex.org/fields/${field}` } },
  } as unknown as RawWork;
}

beforeEach(() => {
  Object.values(m).forEach((f) => f.mockReset());
  m.budgetLevel.mockResolvedValue({ level: 'normal', until: null, share: 0.9 });
});

describe('one paper from counts', () => {
  it('asks four free counts in the job lane and splits live from carried', async () => {
    const w = paper(30);
    // live cited, live recent uncited, same-field cited, same-field recent uncited
    m.countWorks.mockImplementation(async (filter: string) => {
      const same = filter.includes('primary_topic.field.id:17');
      if (filter.includes('cited_by_count:>0')) return same ? 6 : 10;
      return same ? 1 : 2;
    });
    const res = await measurePaperCounts(w, 2026);
    expect(m.countWorks).toHaveBeenCalledTimes(4);
    for (const call of m.countWorks.mock.calls) {
      expect(call[0]).toMatch(/^cites:W\d+,authorships\.author\.id:!A1\|A2,/);
      expect(call[1]).toMatchObject({ lane: 'job' });
    }
    expect(m.countWorks.mock.calls.map((c) => c[0] as string).some((f) => f.includes('publication_year:>2024'))).toBe(true);
    expect(res).toMatchObject({ raw: 30, live: 12, carried: 5, score: 17, field: { id: 17 } });
  });
  it('asks two counts for a paper with no field, and carries nothing', async () => {
    m.countWorks.mockResolvedValue(4);
    const res = await measurePaperCounts(paper(9, null), 2026);
    expect(m.countWorks).toHaveBeenCalledTimes(2);
    expect(res).toMatchObject({ live: 8, carried: 0, score: 8, field: null });
  });
  it('names no authors when the paper lists none', () => {
    expect(independentBase(paper(1, 17, []))).toMatch(/^cites:W\d+$/);
  });
});

describe('measurePaper', () => {
  it('falls back to two group_by requests when OpenAlex refuses a count’s filter', async () => {
    m.countWorks.mockRejectedValue(new SourceError('openalex', 400, 'bad-request'));
    m.oaGet.mockResolvedValueOnce({ group_by: [{ key: 'https://openalex.org/fields/17', count: 3 }, { key: 'https://openalex.org/fields/26', count: 2 }] });
    m.oaGet.mockResolvedValueOnce({ group_by: [{ key: 'https://openalex.org/fields/26', count: 1 }] });
    const res = await measurePaper(paper(10), 2026);
    expect(m.oaGet).toHaveBeenCalledTimes(2);
    expect(m.oaGet.mock.calls[0]?.[2]).toMatchObject({ lane: 'job', kind: 'group' });
    // The same corpus as the counts: xpac works included in both fallback groups.
    expect(m.oaGet.mock.calls.map((c) => (c[1] as Record<string, string>).include_xpac)).toEqual(['true', 'true']);
    expect(res).toMatchObject({ live: 6, carried: 3 });
  });
  it('costs nothing the second time: the paper is cached', async () => {
    m.countWorks.mockResolvedValue(1);
    const w = paper(5);
    await measurePaper(w, 2026);
    await measurePaper(w, 2026);
    expect(m.countWorks).toHaveBeenCalledTimes(4);
  });
  it('lets a budget refusal through so the run can wait', async () => {
    m.countWorks.mockRejectedValue(new SourceError('openalex', 0, 'budget', 'closed', Date.now() + 1000));
    await expect(measurePaper(paper(5), 2026)).rejects.toMatchObject({ kind: 'budget' });
    expect(m.oaGet).not.toHaveBeenCalled();
  });
});

describe('measureResearcher', () => {
  const papers = () => [paper(50), paper(20), paper(1)];
  function lists(ps: RawWork[]) {
    m.oaGet.mockImplementation(async (_path: string, params: Record<string, string>, opts: { kind: string }) => {
      if (opts.kind === 'list') return { meta: { count: ps.length }, results: ps };
      expect(params.include_xpac).toBe('true');
      return { group_by: [{ key: 'https://openalex.org/fields/26', count: 2 }] };
    });
  }
  it('measures where the strongest papers travelled while credits are plentiful', async () => {
    lists(papers());
    m.countWorks.mockResolvedValue(3);
    const state = await measureResearcher(`A${String(Date.now()).slice(-7)}1`, { year: 2026 });
    expect(state.status).toBe('done');
    expect(state.metric).toBe('r2');
    expect(state.reachFrom).toBeGreaterThan(0);
    expect(state.reach[0]?.field.id).toBe(26);
  });
  it('skips reach below 40% remaining', async () => {
    m.budgetLevel.mockResolvedValue({ level: 'frugal', until: null, share: 0.39 });
    lists(papers());
    m.countWorks.mockResolvedValue(3);
    const state = await measureResearcher(`A${String(Date.now()).slice(-7)}2`, { year: 2026 });
    expect(m.oaGet.mock.calls.every((c) => (c[2] as { kind: string }).kind === 'list')).toBe(true);
    expect(state).toMatchObject({ reach: [], reachFrom: 0 });
  });
  it('keeps the r-index whole when reach is refused', async () => {
    const ps = papers();
    m.oaGet.mockImplementation(async (_p: string, _q: unknown, opts: { kind: string }) => {
      if (opts.kind === 'list') return { meta: { count: ps.length }, results: ps };
      throw new SourceError('openalex', 0, 'budget', 'closed', Date.now() + 1000);
    });
    m.countWorks.mockResolvedValue(3);
    const state = await measureResearcher(`A${String(Date.now()).slice(-7)}3`, { year: 2026 });
    expect(state).toMatchObject({ status: 'done', reach: [], reachFrom: 0 });
    expect(state.r).toBeGreaterThan(0);
  });
});

describe('the store', () => {
  const NOW = new Date('2026-12-13T15:00:00Z');
  function storedRow(over: Record<string, unknown>) {
    return {
      authorId: 'A123',
      status: 'queued',
      r: 0,
      h: null,
      progressDone: 0,
      progressTotal: 0,
      computedAt: null,
      error: null,
      updatedAt: new Date(NOW.getTime() - 3 * 3_600_000),
      state: null,
      ...over,
    };
  }

  it('spreads waiting runs from the author id, the same each time', () => {
    const at = Date.parse('2026-12-14T00:00:00Z');
    const a = waitingStart(at, 'A1').getTime();
    expect(a).toBe(waitingStart(at, 'A1').getTime());
    expect(a - at).toBeGreaterThanOrEqual(5 * 60_000);
    expect(a - at).toBeLessThan(20 * 60_000);
  });

  it('never treats a row waiting for the reset as stale', async () => {
    const waitingUntil = new Date(NOW.getTime() + 9 * 3_600_000).toISOString();
    m.findUnique.mockResolvedValue(storedRow({ state: { ...emptyState('A123', 'queued'), waitingUntil } }));
    const res = await startRIndex('A123', NOW, vi.fn());
    expect(res).toMatchObject({ ok: true, started: false, waiting: true, state: { waitingUntil } });
    expect(m.upsert).not.toHaveBeenCalled();
    expect(m.count).not.toHaveBeenCalled();
  });

  it('queues a run for after the reset when the gate would not leave enough', async () => {
    m.findUnique.mockResolvedValue(null);
    m.count.mockResolvedValue(0);
    m.getResearcher.mockResolvedValue({ name: 'R', institution: null, fields: [], works: 400, citations: 9000, h: 30 });
    m.budgetSnapshot.mockResolvedValue({ ...emptySnapshot(NOW.getTime()), spent: 800 });
    m.upsert.mockImplementation(async (args: { create: Record<string, unknown> }) => storedRow({ ...args.create, updatedAt: NOW }));
    const enqueue = vi.fn().mockResolvedValue(true);
    const res = await startRIndex('A123', NOW, enqueue);
    const at = waitingStart(nextMidnightUtc(NOW.getTime()), 'A123');
    expect(enqueue).toHaveBeenCalledWith('A123', { startAfter: at });
    expect(res).toMatchObject({ ok: true, started: true, waiting: true, state: { waitingUntil: at.toISOString() } });
  });

  it('keeps the progress and re-queues when the gate closes mid-run, then fails with allowance after one wait', async () => {
    vi.spyOn(console, 'error').mockImplementation(() => undefined);
    const reopens = Date.parse('2026-12-14T00:01:00Z');
    m.oaGet.mockRejectedValue(new SourceError('openalex', 0, 'budget', 'closed', reopens));
    m.findUnique.mockResolvedValueOnce({ state: null });
    const enqueue = vi.fn().mockResolvedValue(true);
    await runRIndex('A777', 2026, { enqueue });
    const at = waitingStart(reopens, 'A777');
    expect(enqueue).toHaveBeenCalledWith('A777', { startAfter: at });
    const wait = m.update.mock.calls.at(-1)?.[0] as { data: { status: string; state: { waitingUntil: string } } };
    expect(wait.data.status).toBe('queued');
    expect(wait.data.state.waitingUntil).toBe(at.toISOString());

    m.update.mockClear();
    enqueue.mockClear();
    m.findUnique.mockResolvedValueOnce({ state: wait.data.state });
    await runRIndex('A777', 2026, { enqueue });
    // The start clears the wait; the second refusal is final.
    expect((m.update.mock.calls[0]?.[0] as { data: { state: { waitingUntil: unknown } } }).data.state.waitingUntil).toBeNull();
    expect(m.update.mock.calls.at(-1)?.[0]).toMatchObject({ data: { status: 'failed', error: 'allowance' } });
    expect(enqueue).not.toHaveBeenCalled();
  });

  it('stores stopped for a run aborted early and source for an index failure', async () => {
    vi.spyOn(console, 'error').mockImplementation(() => undefined);
    m.findUnique.mockResolvedValue({ state: null });
    const ctrl = new AbortController();
    ctrl.abort(new Error('shutdown'));
    // The client honours the signal, as sourceFetch does.
    m.oaGet.mockImplementation(async (_p: string, _q: unknown, opts: { signal?: AbortSignal }) => {
      opts.signal?.throwIfAborted();
      return { meta: { count: 0 }, results: [] };
    });
    await runRIndex('A888', 2026, { signal: ctrl.signal });
    expect(m.update.mock.calls.at(-1)?.[0]).toMatchObject({ data: { status: 'failed', error: 'stopped' } });
    m.oaGet.mockRejectedValue(new SourceError('openalex', 503, 'down'));
    await runRIndex('A889', 2026);
    expect(m.update.mock.calls.at(-1)?.[0]).toMatchObject({ data: { status: 'failed', error: 'source' } });
  });

  it('reads legacy free-text errors as a source failure', async () => {
    m.findUnique.mockResolvedValue(storedRow({ status: 'failed', error: 'OpenAlex 500 Internal Server Error' }));
    const { readRIndex } = await import('../r-index-store.server');
    expect(await readRIndex('A123')).toMatchObject({ errorCode: 'source', error: null });
  });
});
