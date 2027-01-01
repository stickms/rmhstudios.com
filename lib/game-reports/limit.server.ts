/**
 * The rate limit of the game's two anonymous endpoints. In this process's memory only, never in Redis: the address is
 * used to count and is neither stored nor logged. Each web process counts by itself.
 */
import { rateLimitAddress } from '@/lib/api/ip-allowlist';
import { getClientIp, rateLimit } from '@/lib/rate-limit';

/** The 429 to answer, or null to go on. */
export function tooMany(request: Request, prefix: string, perHour: number): Response | null {
  const { allowed, retryAfter } = rateLimit(rateLimitAddress(getClientIp(request)), {
    limit: perHour,
    windowMs: 60 * 60_000,
    prefix,
    applyMultiplier: false,
  });
  if (allowed) return null;
  return Response.json(
    { error: 'Too many requests' },
    { status: 429, headers: { 'Retry-After': String(retryAfter) } },
  );
}
