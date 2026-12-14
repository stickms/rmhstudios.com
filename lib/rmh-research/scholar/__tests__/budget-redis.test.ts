import { beforeEach, describe, expect, it, vi } from 'vitest';

const r = vi.hoisted(() => ({
  redisReserve: vi.fn(),
  redisIncrBy: vi.fn(),
  redisMinWithTtl: vi.fn(),
  redisStateGet: vi.fn(),
  redisStateMGet: vi.fn(),
  redisStateSet: vi.fn(),
}));
vi.mock('@/lib/redis.server', () => r);
vi.mock('@/server/shared/logger', () => ({ createLogger: () => ({ info: vi.fn(), warn: vi.fn(), error: vi.fn(), debug: vi.fn() }) }));

import { noteOpenAlexResponse, releaseOpenAlex, reserveOpenAlex, resetBudgetForTests } from '../net/budget.server';
import { fixtureText } from './fixture';

beforeEach(() => {
  resetBudgetForTests();
  Object.values(r).forEach((f) => f.mockReset());
  // Redis is on and empty: every counter reads 0.
  r.redisStateMGet.mockImplementation(async (keys: string[]) => keys.map(() => null));
  r.redisStateGet.mockResolvedValue(null);
  r.redisStateSet.mockResolvedValue(true);
  r.redisIncrBy.mockResolvedValue(1);
});

describe('reservations on Redis', () => {
  it('reserve atomically with the lane’s bounds, and refuse when another process already reached a cap', async () => {
    r.redisReserve.mockResolvedValueOnce(1).mockResolvedValueOnce(-3);
    const ok = await reserveOpenAlex('search', 10);
    expect(ok.shared).toBe(true);
    const [keys, price, bounds] = r.redisReserve.mock.calls[0] as [Record<string, string>, number, Record<string, number | null>];
    expect(keys.hour).toMatch(/^rr:oa:b:\d{8}:\d{2}:search$/);
    expect(price).toBe(10);
    expect(bounds).toMatchObject({ spentMax: 500, laneMax: 200, hourMax: 50 });
    const err = await reserveOpenAlex('search', 10).catch((e: unknown) => e);
    expect(err).toMatchObject({ kind: 'budget' });
    expect((err as { until: number }).until % 3_600_000).toBe(0);
  });
  it('refund a reservation on Redis when its request was never answered', async () => {
    r.redisReserve.mockResolvedValue(1);
    const res = await reserveOpenAlex('enrich', 1);
    releaseOpenAlex(res);
    expect(r.redisIncrBy.mock.calls.map((c) => c[1])).toEqual([-1, -1, -1]);
  });
  it('correct by the credits used: a 1-credit batch that cost 2 adds 1 more', async () => {
    r.redisReserve.mockResolvedValue(1);
    const res = await reserveOpenAlex('enrich', 1);
    await noteOpenAlexResponse('enrich', 'batch', 1, 200, new Headers({ 'x-ratelimit-credits-used': '2' }), '{}', res);
    expect(r.redisIncrBy.mock.calls.map((c) => c[1])).toEqual([1, 1, 1]);
  });
  it('never narrow another process’s scope-all refusal with a paid one', async () => {
    const until = Date.now() + 3_600_000;
    r.redisStateGet.mockImplementation(async (key: string) => (key === 'rr:oa:b:out' ? JSON.stringify({ until, scope: 'all' }) : null));
    await noteOpenAlexResponse('page', 'list', 1, 429, new Headers({ 'x-ratelimit-reset': '60' }), fixtureText('openalex/error-429-daily-budget.json'));
    const stored = r.redisStateSet.mock.calls.find((c) => c[0] === 'rr:oa:b:out');
    expect(JSON.parse(stored?.[1] as string)).toMatchObject({ scope: 'all', until });
  });
});
