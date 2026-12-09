/**
 * Request caps for a paid model route that spends on a member's behalf (security audit, lib n-z).
 *
 * The persona chat, the study tutor and the calculator were limited only per IP, in memory, per process: a handful
 * of accounts behind rotating addresses could call the model continuously, with no ceiling on the day. This is the
 * shape `/api/vibe/ai` and the VerseCraft routes already use, in one place:
 *
 * - a per-account bucket, shared across processes through Redis (in memory when Redis is not configured), and
 * - two site-wide buckets, a minute and a day, so no number of accounts can run the bill up past a known ceiling.
 *
 * It caps the rate; `assertAiBudget` (`lib/ai/budget.server.ts`) caps the member's month, which works because the
 * route runs its model call inside `withAiUser` (`lib/ai/metered-fetch.server.ts`) and the spend is attributed.
 */
import { rateLimit } from '@/lib/rate-limit';
import { redisRateLimit } from '@/lib/redis.server';

export interface AiQuota {
  /** The bucket family, e.g. `persona-chat`. */
  prefix: string;
  perUserPerMinute: number;
  globalPerMinute: number;
  globalPerDay: number;
}

/** A positive cap from the environment, or `fallback` when it is unset or not a positive number. */
export function envCap(name: string, fallback: number): number {
  const raw = process.env[name];
  const value = raw === undefined || raw === '' ? NaN : Number(raw);
  return Number.isFinite(value) && value > 0 ? Math.floor(value) : fallback;
}

/**
 * Consume one request from each bucket. Returns null when the call may go ahead, or the seconds to wait when any
 * bucket is spent. All three are consumed together (one round trip), as the VerseCraft routes do.
 */
export async function aiQuotaExceeded(userId: string, q: AiQuota): Promise<{ retryAfter: number } | null> {
  const [user, minute, day] = await Promise.all([
    redisRateLimit(`${q.prefix}:user:${userId}`, q.perUserPerMinute, 60_000),
    redisRateLimit(`${q.prefix}:global:minute`, q.globalPerMinute, 60_000),
    redisRateLimit(`${q.prefix}:global:day`, q.globalPerDay, 86_400_000),
  ]);
  const own =
    user ??
    rateLimit(userId, {
      limit: q.perUserPerMinute,
      windowMs: 60_000,
      prefix: `${q.prefix}-user`,
      // Keyed by account, not by a shared address, so the NAT multiplier does not apply.
      applyMultiplier: false,
    });
  if (own.allowed && minute?.allowed !== false && day?.allowed !== false) return null;
  return {
    retryAfter: Math.max(
      own.allowed ? 0 : own.retryAfter,
      minute?.allowed === false ? minute.retryAfter : 0,
      day?.allowed === false ? day.retryAfter : 0,
      1,
    ),
  };
}
