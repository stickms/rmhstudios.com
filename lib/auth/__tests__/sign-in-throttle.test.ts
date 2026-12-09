/**
 * The per-address limit on wrong passwords (`lib/auth/sign-in-throttle.server.ts`): ten wrong passwords
 * lock password sign-in for that address, a correct one or a completed reset clears the count, an unknown
 * address locks exactly like a real one (no enumeration), and Redis is used when it answers.
 *
 * Each attempt is reserved before the password is checked (`reserveSignInAttempt`, hooks.before), stays
 * counted when the password was wrong and is given back otherwise (`releaseSignInAttempt`), so a burst of
 * simultaneous guesses gets ten checks, not one per request in flight.
 */
import { beforeEach, describe, expect, it, vi } from 'vitest';

const h = vi.hoisted(() => ({
  redisIncrBy: vi.fn(async (..._a: unknown[]): Promise<number | null> => null),
  redisGetDel: vi.fn(async (_k: string): Promise<string | null> => null),
}));
vi.mock('@/lib/redis.server', () => ({ redisIncrBy: h.redisIncrBy, redisGetDel: h.redisGetDel }));

import {
  MAX_FAILURES,
  WINDOW_MS,
  clearSignInFailures,
  releaseSignInAttempt,
  reserveSignInAttempt,
  throttleKey,
} from '@/lib/auth/sign-in-throttle.server';

let n = 0;
const fresh = () => `person${++n}@example.com`;

/** `times` wrong passwords: each one reserves an attempt that is never given back. */
async function fail(email: string, times: number) {
  for (let i = 0; i < times; i++) await reserveSignInAttempt(email);
}

beforeEach(() => {
  vi.clearAllMocks();
  h.redisIncrBy.mockResolvedValue(null);
});

describe('sign-in throttle (in-process)', () => {
  it(`allows ${MAX_FAILURES} wrong passwords and refuses the next attempt`, async () => {
    const email = fresh();
    await fail(email, MAX_FAILURES - 1);
    await expect(reserveSignInAttempt(email)).resolves.toBeUndefined();
    await expect(reserveSignInAttempt(email)).rejects.toMatchObject({
      statusCode: 429,
      body: { code: 'SIGN_IN_LOCKED' },
    });
  });

  it(`a burst of simultaneous attempts gets at most ${MAX_FAILURES} password checks`, async () => {
    const email = fresh();
    const results = await Promise.allSettled(Array.from({ length: 25 }, () => reserveSignInAttempt(email)));
    expect(results.filter((r) => r.status === 'fulfilled')).toHaveLength(MAX_FAILURES);
    expect(results.filter((r) => r.status === 'rejected')).toHaveLength(25 - MAX_FAILURES);
  });

  it('gives back an attempt that was not a wrong password', async () => {
    const email = fresh();
    await fail(email, MAX_FAILURES);
    await releaseSignInAttempt(email);
    await expect(reserveSignInAttempt(email)).resolves.toBeUndefined();
    await expect(reserveSignInAttempt(email)).rejects.toMatchObject({ statusCode: 429 });
  });

  it('a release with nothing reserved does not hand out extra attempts', async () => {
    const email = fresh();
    await releaseSignInAttempt(email);
    await releaseSignInAttempt(email);
    await fail(email, MAX_FAILURES);
    await expect(reserveSignInAttempt(email)).rejects.toMatchObject({ statusCode: 429 });
  });

  it('treats case and surrounding space as the same address', async () => {
    const email = fresh();
    await fail(`  ${email.toUpperCase()} `, MAX_FAILURES);
    await expect(reserveSignInAttempt(email)).rejects.toMatchObject({ statusCode: 429 });
    expect(throttleKey(email)).toBe(throttleKey(` ${email.toUpperCase()}`));
  });

  it('does not store the address itself', () => {
    expect(throttleKey('someone@example.com')).not.toContain('someone');
  });

  it('a correct password (or a reset) clears the count', async () => {
    const email = fresh();
    await fail(email, MAX_FAILURES);
    await clearSignInFailures(email);
    await expect(reserveSignInAttempt(email)).resolves.toBeUndefined();
    expect(h.redisGetDel).toHaveBeenCalledWith(throttleKey(email));
  });

  it('one address being locked does not lock another', async () => {
    const a = fresh();
    await fail(a, MAX_FAILURES);
    await expect(reserveSignInAttempt(fresh())).resolves.toBeUndefined();
  });

  it('ignores a missing or non-string address', async () => {
    await expect(reserveSignInAttempt(undefined)).resolves.toBeUndefined();
    await expect(releaseSignInAttempt(42)).resolves.toBeUndefined();
    expect(h.redisIncrBy).not.toHaveBeenCalled();
  });

  it('unlocks when the window ends', async () => {
    vi.useFakeTimers();
    try {
      const email = fresh();
      await fail(email, MAX_FAILURES);
      await expect(reserveSignInAttempt(email)).rejects.toMatchObject({ statusCode: 429 });
      vi.advanceTimersByTime(WINDOW_MS + 1);
      await expect(reserveSignInAttempt(email)).resolves.toBeUndefined();
    } finally {
      vi.useRealTimers();
    }
  });
});

describe('sign-in throttle (Redis)', () => {
  it('reserves on the state plane in one increment, with the window as TTL', async () => {
    const email = fresh();
    h.redisIncrBy.mockResolvedValueOnce(MAX_FAILURES);
    await expect(reserveSignInAttempt(email)).resolves.toBeUndefined();
    expect(h.redisIncrBy).toHaveBeenLastCalledWith(throttleKey(email), 1, WINDOW_MS);
    h.redisIncrBy.mockResolvedValueOnce(MAX_FAILURES + 1);
    await expect(reserveSignInAttempt(email)).rejects.toMatchObject({ statusCode: 429 });
    expect(h.redisIncrBy).toHaveBeenCalledTimes(2);
  });

  it('releases with a decrement, and drops a counter that went below zero', async () => {
    const email = fresh();
    h.redisIncrBy.mockResolvedValueOnce(3);
    await releaseSignInAttempt(email);
    expect(h.redisIncrBy).toHaveBeenLastCalledWith(throttleKey(email), -1, WINDOW_MS);
    expect(h.redisGetDel).not.toHaveBeenCalled();
    h.redisIncrBy.mockResolvedValueOnce(-1);
    await releaseSignInAttempt(email);
    expect(h.redisGetDel).toHaveBeenCalledWith(throttleKey(email));
  });
});
