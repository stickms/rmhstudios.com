/**
 * Site-wide ceilings for an AI feature that signed-out visitors can reach. Server-only.
 *
 * A per-IP rate limit stops one address; it does not stop the sum of many. An anonymous route that calls a model
 * therefore also takes one unit from a per-minute and a per-day allowance counted across every caller, so the bill
 * for the feature has a ceiling whatever the number of addresses asking (the pattern versecraft and auto-moderation
 * use). Both windows live in Redis, shared by every process; without Redis each process counts on its own, which is
 * looser but never absent.
 */
import { rateLimit } from '@/lib/rate-limit';
import { redisRateLimit } from '@/lib/redis.server';

export interface GlobalAiCaps {
  /** Key family, e.g. `thread-summary`. */
  prefix: string;
  perMinute: number;
  perDay: number;
}

const MINUTE_MS = 60_000;
const DAY_MS = 86_400_000;

/** A positive whole number from the environment, or `fallback`. */
export function envCap(name: string, fallback: number): number {
  const raw = Number(process.env[name]);
  return Number.isFinite(raw) && raw > 0 ? Math.floor(raw) : fallback;
}

async function take(key: string, limit: number, windowMs: number): Promise<{ allowed: boolean; retryAfter: number }> {
  const shared = await redisRateLimit(key, limit, windowMs);
  if (shared) return shared;
  return rateLimit('all', { prefix: key, limit, windowMs, applyMultiplier: false });
}

/**
 * Take one unit from the feature's minute and day allowance. The minute goes first, so a burst that is turned away
 * spends none of the day.
 */
export async function takeGlobalAiUnit(caps: GlobalAiCaps): Promise<{ allowed: boolean; retryAfter: number }> {
  const minute = await take(`${caps.prefix}:global:minute`, caps.perMinute, MINUTE_MS);
  if (!minute.allowed) return { allowed: false, retryAfter: minute.retryAfter };
  const day = await take(`${caps.prefix}:global:day`, caps.perDay, DAY_MS);
  if (!day.allowed) return { allowed: false, retryAfter: day.retryAfter };
  return { allowed: true, retryAfter: 0 };
}
