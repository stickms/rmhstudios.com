/**
 * Short-lived tokens for the private channels of the RMexcHange WebSocket (`orders`, `fills`, `account`), minted
 * here and verified by rmx-server (spec "Architecture").
 *
 * Format, which rmx-server must match byte for byte:
 *   token   = base64url(payload) + "." + base64url(HMAC-SHA256(key = RMX_INTERNAL_SECRET, msg = base64url(payload)))
 *   payload = UTF-8 JSON `{"userId":"<id>","exp":<unix seconds>,"colo":<bool>}`
 * base64url has no padding. A token is valid while `now < exp`.
 *
 * `colo: true` entitles the WebSocket connection to colocated order entry (`order` / `cancel` / `cancel_all` ops
 * straight to the engine). Mint it only for members whose subscription tier qualifies; rmx-server trusts the claim.
 * Tokens without the field (the original format) verify as `colo: false`.
 */
import { createHmac, timingSafeEqual } from 'node:crypto';

export const STREAM_TOKEN_TTL_SECONDS = 5 * 60;

function sign(secret: string, payloadB64: string): string {
  return createHmac('sha256', secret).update(payloadB64).digest('base64url');
}

export function mintStreamToken(
  userId: string,
  secret: string,
  nowMs: number = Date.now(),
  colo = false,
): { token: string; exp: number } {
  if (!secret) throw new Error('RMX_INTERNAL_SECRET is not set');
  const exp = Math.floor(nowMs / 1000) + STREAM_TOKEN_TTL_SECONDS;
  const payload = Buffer.from(JSON.stringify({ userId, exp, colo })).toString('base64url');
  return { token: `${payload}.${sign(secret, payload)}`, exp };
}

/** The member a token names, or null when it is malformed, forged or expired. */
export function verifyStreamToken(token: string, secret: string, nowMs: number = Date.now()): string | null {
  if (!secret) return null;
  const [payload, mac, extra] = token.split('.');
  if (!payload || !mac || extra !== undefined) return null;
  const want = Buffer.from(sign(secret, payload));
  const got = Buffer.from(mac);
  if (want.length !== got.length || !timingSafeEqual(want, got)) return null;
  try {
    const claims = JSON.parse(Buffer.from(payload, 'base64url').toString('utf8')) as { userId?: unknown; exp?: unknown };
    if (typeof claims.userId !== 'string' || typeof claims.exp !== 'number') return null;
    return nowMs / 1000 < claims.exp ? claims.userId : null;
  } catch {
    return null;
  }
}
