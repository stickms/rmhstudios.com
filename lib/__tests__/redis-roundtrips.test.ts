/**
 * Round-trip shape of the hot Redis helpers: scripts are registered once with
 * `defineCommand` (EVALSHA, not EVAL), and multi-step writes are a single call.
 * ioredis is mocked, so this pins what we SEND and the degrade-to-null contract.
 */
import { describe, it, expect, vi, beforeEach } from 'vitest';

const defined: Record<string, { numberOfKeys: number; lua: string }> = {};
const rmhRateLimit = vi.fn();
const rmhIncrByTtl = vi.fn();
const rmhIncrBySadd = vi.fn();
const rmhPaceSlot = vi.fn();
const rmhLeaseAcquire = vi.fn();
const rmhDelIfValue = vi.fn();
const rmhMinTtl = vi.fn();
const rmhReserve = vi.fn();
const setFn = vi.fn();
const exec = vi.fn();
const pipelineCalls: string[] = [];
const evalFn = vi.fn();

class FakeRedis {
  rmhRateLimit = rmhRateLimit;
  rmhIncrByTtl = rmhIncrByTtl;
  rmhIncrBySadd = rmhIncrBySadd;
  rmhPaceSlot = rmhPaceSlot;
  rmhLeaseAcquire = rmhLeaseAcquire;
  rmhDelIfValue = rmhDelIfValue;
  rmhMinTtl = rmhMinTtl;
  rmhReserve = rmhReserve;
  set = setFn;
  eval = evalFn;
  on() {
    return this;
  }
  duplicate() {
    return new FakeRedis();
  }
  defineCommand(name: string, def: { numberOfKeys: number; lua: string }) {
    defined[name] = def;
  }
  pipeline() {
    const p = {
      sadd: (...a: unknown[]) => (pipelineCalls.push(`sadd:${a.join(',')}`), p),
      pexpire: (...a: unknown[]) => (pipelineCalls.push(`pexpire:${a.join(',')}`), p),
      exec,
    };
    return p;
  }
}
vi.mock('ioredis', () => ({ default: FakeRedis }));

async function load() {
  vi.resetModules();
  process.env.REDIS_URL = 'redis://fake:6379';
  delete process.env.REDIS_STATE_URL;
  return import('@/lib/redis.server');
}

beforeEach(() => {
  for (const k of Object.keys(defined)) delete defined[k];
  pipelineCalls.length = 0;
  [rmhRateLimit, rmhIncrByTtl, rmhIncrBySadd, rmhPaceSlot, rmhLeaseAcquire, rmhDelIfValue, rmhMinTtl, rmhReserve, setFn, exec, evalFn].forEach((f) =>
    f.mockReset(),
  );
});

describe('redis round trips', () => {
  it('registers the Lua scripts once and rate-limits via the defined command, not EVAL', async () => {
    const r = await load();
    rmhRateLimit.mockResolvedValue([3, 40_000]);
    const res = await r.redisRateLimit('k', 5, 60_000);
    expect(defined.rmhRateLimit.numberOfKeys).toBe(1);
    expect(rmhRateLimit).toHaveBeenCalledWith('rl:k', '60000');
    expect(evalFn).not.toHaveBeenCalled();
    expect(res).toMatchObject({ allowed: true, remaining: 2, limit: 5 });
  });

  it('rate limit blocks over the limit and degrades to null on error', async () => {
    const r = await load();
    rmhRateLimit.mockResolvedValueOnce([9, 5_000]);
    expect(await r.redisRateLimit('k', 5, 60_000)).toMatchObject({
      allowed: false,
      retryAfter: 5,
    });
    rmhRateLimit.mockRejectedValueOnce(new Error('down'));
    expect(await r.redisRateLimit('k', 5, 60_000)).toBeNull();
  });

  it('redisIncrBy is one command carrying the TTL', async () => {
    const r = await load();
    rmhIncrByTtl.mockResolvedValue(1);
    expect(await r.redisIncrBy('c', 1, 1000)).toBe(1);
    expect(rmhIncrByTtl).toHaveBeenCalledWith('c', '1', '1000');
    await r.redisIncrBy('c', 2);
    expect(rmhIncrByTtl).toHaveBeenLastCalledWith('c', '2', '0');
    rmhIncrByTtl.mockRejectedValue(new Error('down'));
    expect(await r.redisIncrBy('c', 1, 1000)).toBeNull();
  });

  it('the Lua only stamps the TTL on first touch', async () => {
    (await load()).redisEnabled();
    expect(defined.rmhIncrByTtl.lua).toContain('n == tonumber(ARGV[1])');
    expect(defined.rmhIncrBySadd.numberOfKeys).toBe(2);
  });

  it('redisIncrByAndSadd is one command and null on failure', async () => {
    const r = await load();
    rmhIncrBySadd.mockResolvedValue(4);
    expect(await r.redisIncrByAndSadd('buf:1', 1, 500, 'dirty', 'p1')).toBe(4);
    expect(rmhIncrBySadd).toHaveBeenCalledWith('buf:1', 'dirty', '1', '500', 'p1');
    rmhIncrBySadd.mockRejectedValue(new Error('down'));
    expect(await r.redisIncrByAndSadd('buf:1', 1, 500, 'dirty', 'p1')).toBeNull();
  });

  it('redisPresenceMark pipelines sadd+pexpire and reads per-command errors', async () => {
    const r = await load();
    exec.mockResolvedValueOnce([
      [null, 1],
      [null, 1],
    ]);
    expect(await r.redisPresenceMark('u1', 'b', 9000)).toBe(true);
    expect(pipelineCalls).toEqual(['sadd:b,u1', 'pexpire:b,9000']);
    exec.mockResolvedValueOnce([
      [null, 1],
      [new Error('READONLY'), undefined],
    ]);
    expect(await r.redisPresenceMark('u1', 'b', 9000)).toBe(false);
    exec.mockRejectedValueOnce(new Error('down'));
    expect(await r.redisPresenceMark('u1', 'b', 9000)).toBe(false);
  });

  it('paces, leases and keeps minimums with defined state-plane commands, and degrades to null', async () => {
    const r = await load();
    rmhPaceSlot.mockResolvedValue(120);
    expect(await r.redisPaceSlot('rr:pace:openalex', 120, 2000)).toBe(120);
    expect(rmhPaceSlot).toHaveBeenCalledWith('rr:pace:openalex', '120', '2000');
    expect(defined.rmhPaceSlot.numberOfKeys).toBe(1);
    expect(defined.rmhPaceSlot.lua).toContain("redis.call('TIME')");
    rmhPaceSlot.mockRejectedValue(new Error('down'));
    expect(await r.redisPaceSlot('rr:pace:openalex', 120, 2000)).toBeNull();

    rmhLeaseAcquire.mockResolvedValueOnce(1).mockResolvedValueOnce(0).mockRejectedValueOnce(new Error('down'));
    expect(await r.redisLeaseAcquire('rr:lease:arxiv', 't1', 1, 30_000)).toBe(true);
    expect(rmhLeaseAcquire).toHaveBeenCalledWith('rr:lease:arxiv', 't1', '1', '30000');
    expect(await r.redisLeaseAcquire('rr:lease:arxiv', 't2', 1, 30_000)).toBe(false);
    expect(await r.redisLeaseAcquire('rr:lease:arxiv', 't3', 1, 30_000)).toBeNull();
    expect(defined.rmhLeaseAcquire.lua).toContain('ZREMRANGEBYSCORE');

    await r.redisMinWithTtl('rr:oa:b:20261213:low', 700, 86_400_000);
    expect(rmhMinTtl).toHaveBeenCalledWith('rr:oa:b:20261213:low', '700', '86400000');
    expect(defined.rmhMinTtl.lua).toContain('KEEPTTL');
    await r.redisStateDelIfValue('rr:fill:k', 'tok');
    expect(rmhDelIfValue).toHaveBeenCalledWith('rr:fill:k', 'tok');

    setFn.mockResolvedValueOnce('OK').mockResolvedValueOnce(null);
    expect(await r.redisStateSetNx('rr:fill:k', 'tok', 5000)).toBe(true);
    expect(setFn).toHaveBeenCalledWith('rr:fill:k', 'tok', 'PX', 5000, 'NX');
    expect(await r.redisStateSetNx('rr:fill:k', 'tok', 5000)).toBe(false);
    expect(evalFn).not.toHaveBeenCalled();
  });

  it('reserves a price against three counters in one defined command, and degrades to null', async () => {
    const r = await load();
    rmhReserve.mockResolvedValueOnce(1).mockResolvedValueOnce(-2).mockRejectedValueOnce(new Error('down'));
    const keys = { spent: 'rr:oa:b:d:spent', lane: 'rr:oa:b:d:lane:search', hour: 'rr:oa:b:d:10:search' };
    const bounds = { spentMax: 500, laneMax: 200, hourMax: null, keepMs: 1000, hourKeepMs: 500 };
    expect(await r.redisReserve(keys, 10, bounds)).toBe(1);
    expect(rmhReserve).toHaveBeenCalledWith(keys.spent, keys.lane, keys.hour, '10', '500', '200', '-1', '1000', '500');
    expect(await r.redisReserve(keys, 10, bounds)).toBe(-2);
    expect(await r.redisReserve(keys, 10, bounds)).toBeNull();
    expect(defined.rmhReserve.numberOfKeys).toBe(3);
    expect(defined.rmhReserve.lua).toContain("redis.call('INCRBY', k, price)");
    expect(evalFn).not.toHaveBeenCalled();
  });
});
