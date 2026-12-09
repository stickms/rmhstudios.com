/**
 * Per-account limit on wrong passwords. Better Auth's limit on `/sign-in/email` is per IP (10 a minute),
 * so guesses spread over many IPs at one account were never slowed. This counts wrong passwords per
 * address: after `MAX_FAILURES` in `WINDOW_MS`, password sign-in for that address is refused until the
 * window ends. Passkeys, the other providers and "Forgot password?" keep working, and a completed reset
 * clears the count, so the owner is never stuck behind someone else's guessing.
 *
 * Keyed by the address as typed (trimmed, lowercased), whether or not an account has it, so the refusal
 * says nothing about who is signed up: an unknown address locks exactly like a real one. Shared across
 * processes through Redis when it is up; otherwise each process counts on its own (`lruL1`), which still
 * bounds one process's share of an attack.
 *
 * The second factor has its own lock (10 wrong codes, 15 minutes) in Better Auth's twoFactor plugin.
 */
import { createHash } from 'node:crypto';
import { APIError } from 'better-auth/api';
import { lruL1 } from '@/lib/cached.server';
import { redisGetDel, redisIncrBy } from '@/lib/redis.server';

export const MAX_FAILURES = 10;
export const WINDOW_MS = 15 * 60 * 1000;

/**
 * In-process on purpose when Redis is down (`lruL1`, not `cached`): a counter that must change on every
 * wrong password cannot wait on a broadcast, and a per-process count still slows an attack.
 */
const local = lruL1('sign-in-failures', { maxEntries: 20_000 });

interface LocalCount {
  count: number;
  until: number;
}

/** The key for an address. Hashed so the store never holds the address itself. */
export function throttleKey(email: string): string {
  return `sign-in-fail:${createHash('sha256').update(email.trim().toLowerCase()).digest('base64url')}`;
}

/**
 * Add `by` to the address's count in this process and return the new count. Synchronous on purpose: the read and
 * the write have no `await` between them, so concurrent requests in one process cannot both see the old count.
 * Never below zero, and the window never moves: it ends `WINDOW_MS` after the first attempt.
 */
function localAdd(key: string, by: number): number {
  const now = Date.now();
  const entry = local.get<LocalCount>(key);
  if (!entry && by <= 0) return 0;
  const next: LocalCount = entry
    ? { count: Math.max(0, entry.count + by), until: entry.until }
    : { count: by, until: now + WINDOW_MS };
  local.set(key, next, Math.max(1, next.until - now));
  return next.count;
}

/**
 * `hooks.before` on `/sign-in/email`: take one of the address's attempts, or refuse once they are spent.
 *
 * The attempt is counted BEFORE the password is checked, in one atomic step: Redis `INCRBY` on its state plane (the
 * cache plane may be another server), or `localAdd` when Redis is off. Counting only after a wrong password let a
 * burst of simultaneous requests all pass the check before the first failure landed, so the limit bounded one burst
 * rather than ten guesses. `hooks.after` keeps the attempt counted when the password was wrong, clears the count
 * when it was right (`clearSignInFailures`) and gives the attempt back on any other outcome
 * (`releaseSignInAttempt`).
 */
export async function reserveSignInAttempt(email: unknown): Promise<void> {
  if (typeof email !== 'string' || !email) return;
  const key = throttleKey(email);
  const count = (await redisIncrBy(key, 1, WINDOW_MS)) ?? localAdd(key, 1);
  if (count <= MAX_FAILURES) return;
  throw new APIError('TOO_MANY_REQUESTS', {
    message:
      'Too many wrong passwords for this account. Try again in 15 minutes, sign in another way, or reset your password.',
    code: 'SIGN_IN_LOCKED',
  });
}

/**
 * `hooks.after` when the attempt was neither a wrong password nor a sign-in (an unconfirmed email, a malformed
 * address, another refusal): give the reserved attempt back. Never throws.
 */
export async function releaseSignInAttempt(email: unknown): Promise<void> {
  if (typeof email !== 'string' || !email) return;
  try {
    const key = throttleKey(email);
    const shared = await redisIncrBy(key, -1, WINDOW_MS);
    if (shared === null) {
      localAdd(key, -1);
      return;
    }
    // The window ended between the reservation and now, so the decrement made a fresh, negative counter. Drop it:
    // it must not hand out extra attempts in the next window.
    if (shared < 0) await redisGetDel(key);
  } catch (err) {
    console.error('[auth] sign-in attempt release failed:', err);
  }
}

/** A correct password, or a completed reset, clears the address's count. Never throws. */
export async function clearSignInFailures(email: unknown): Promise<void> {
  if (typeof email !== 'string' || !email) return;
  try {
    const key = throttleKey(email);
    local.delete(key);
    await redisGetDel(key);
  } catch (err) {
    console.error('[auth] sign-in failure reset failed:', err);
  }
}
