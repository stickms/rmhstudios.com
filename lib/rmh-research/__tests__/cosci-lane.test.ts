import { beforeEach, describe, expect, it, vi } from 'vitest';

const m = vi.hoisted(() => ({
  counts: new Map<string, number>(),
  redisIncrBy: vi.fn(),
  oaGet: vi.fn(),
  snapshot: vi.fn(),
}));

vi.mock('@/lib/redis.server', () => ({
  redisIncrBy: m.redisIncrBy,
}));
vi.mock('../scholar/net/budget.server', () => ({ budgetSnapshot: m.snapshot }));
vi.mock('../scholar/openalex.server', () => ({ oaGet: m.oaGet }));

import { emptySnapshot } from '../scholar/net/budget-policy';
import { SourceError } from '../scholar/net/http.server';
import { COSCI_MEMBER_CREDITS_PER_DAY, oaFree, oaPaid } from '../cosci/openalex.server';

const who = { userId: 'u1' };

beforeEach(() => {
  m.counts.clear();
  m.redisIncrBy.mockReset().mockImplementation(async (key: string, by: number) => {
    const next = (m.counts.get(key) ?? 0) + by;
    m.counts.set(key, next);
    return next;
  });
  m.oaGet.mockReset().mockResolvedValue({ results: [] });
  m.snapshot.mockReset().mockImplementation(async () => emptySnapshot(Date.now()));
});

const memberCount = () => [...m.counts.values()][0] ?? 0;

describe('oaPaid', () => {
  it('spends one credit in the cosci lane and counts it against the member', async () => {
    const res = await oaPaid('/works', { filter: 'cites:W2130357926' }, who);
    expect(res).toEqual({ ok: true, value: { results: [] } });
    expect(m.oaGet).toHaveBeenCalledWith('/works', { filter: 'cites:W2130357926' }, { lane: 'cosci', kind: 'list' });
    expect(memberCount()).toBe(1);
    expect([...m.counts.keys()][0]).toMatch(/^rr:cs:m:\d{8}:u1$/);
  });

  it(`refuses past ${COSCI_MEMBER_CREDITS_PER_DAY} credits a day with member-spent, and gives the credit back`, async () => {
    for (let i = 0; i < COSCI_MEMBER_CREDITS_PER_DAY; i++) expect((await oaPaid('/works', {}, who)).ok).toBe(true);
    const res = await oaPaid('/works', {}, who);
    expect(res).toMatchObject({ ok: false, reason: 'member-spent' });
    expect(m.oaGet).toHaveBeenCalledTimes(COSCI_MEMBER_CREDITS_PER_DAY);
    expect(memberCount()).toBe(COSCI_MEMBER_CREDITS_PER_DAY);
  });

  it('turns a closed gate into shut or lane-spent with the reset time, and sends nothing', async () => {
    m.snapshot.mockImplementation(async () => ({ ...emptySnapshot(Date.now()), spent: 900 }));
    const shut = await oaPaid('/works', {}, who);
    expect(shut).toMatchObject({ ok: false, reason: 'shut' });
    if (!shut.ok) expect(new Date(shut.until).getUTCHours()).toBe(0);

    m.snapshot.mockImplementation(async () => {
      const s = emptySnapshot(Date.now());
      return { ...s, lane: { ...s.lane, cosci: 200 } };
    });
    expect(await oaPaid('/works', {}, who)).toMatchObject({ ok: false, reason: 'lane-spent' });
    expect(m.oaGet).not.toHaveBeenCalled();
    expect(memberCount()).toBe(0);
  });

  it('turns a budget refusal from OpenAlex into shut and refunds the member', async () => {
    const until = Date.now() + 3_600_000;
    m.oaGet.mockRejectedValue(new SourceError('openalex', 429, 'budget', 'daily budget', until));
    expect(await oaPaid('/works', {}, who)).toEqual({ ok: false, reason: 'shut', until: new Date(until).toISOString() });
    expect(memberCount()).toBe(0);
  });

  it('rethrows any other failure after refunding the member', async () => {
    m.oaGet.mockRejectedValue(new SourceError('openalex', 503, 'down'));
    await expect(oaPaid('/works', {}, who)).rejects.toBeInstanceOf(SourceError);
    expect(memberCount()).toBe(0);
  });

  it('counts per process when Redis is off', async () => {
    m.redisIncrBy.mockResolvedValue(null);
    for (let i = 0; i < COSCI_MEMBER_CREDITS_PER_DAY; i++) await oaPaid('/works', {}, { userId: 'local' });
    expect(await oaPaid('/works', {}, { userId: 'local' })).toMatchObject({ ok: false, reason: 'member-spent' });
  });
});

describe('oaFree', () => {
  it('never touches the member counter', async () => {
    await oaFree('/works/W2130357926', { select: 'id' });
    expect(m.oaGet).toHaveBeenCalledWith('/works/W2130357926', { select: 'id' }, { lane: 'free', kind: 'single' });
    expect(m.redisIncrBy).not.toHaveBeenCalled();
  });
});
