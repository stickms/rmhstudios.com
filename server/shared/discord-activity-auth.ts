/**
 * Discord Activity token verification, shared by the hubs that take one (the games hub and RMHbox).
 *
 * A token is verified against Discord's `/oauth2/@me`, server-side, and accepted only when it was issued
 * for OUR Activity application (`DISCORD_ACTIVITY_CLIENT_ID`) and has not expired. `/users/@me` cannot
 * tell an RMH token from a token minted for anybody else's app, so a hub that called it seated whoever
 * presented any Discord token with `identify` (RMHbox did, until this module).
 *
 * The abuse protections live here once: a refused token is remembered for 60 s (keyed by sha256 of the
 * token, never the raw bearer), concurrent verifications of one token share one outbound call, unseen
 * tokens are limited per handshake IP before any call is made, transient failures (network, 5xx, 429)
 * are never remembered, and a positive verdict never outlives the token's own expiry.
 *
 * What a hub does with the identity (a guest with no user id on the games hub, a transient
 * `discord:<id>` identity on RMHbox) stays in the hub.
 *
 * NOTE: server code imports `lib/` RELATIVELY — server/CLAUDE.md gotcha 7.
 */

import { createHash } from 'node:crypto';
import { createAuthCache } from './session-auth';
import { createRateLimiter } from './rate-limit';
import { createSingleFlight } from '../../lib/single-flight';

/** The linked-account lookup's row. */
export interface LinkedAccountRow {
  userId: string;
  name: string | null;
  image: string | null;
}

/** What the hub provides: the application id, the auth pool for the linked-account lookup, a logger. */
export interface DiscordActivityDeps {
  appId: string;
  getPool: () => {
    query(
      sql: string,
      params: unknown[],
    ): Promise<{
      rows: LinkedAccountRow[];
    }>;
  } | null;
  logger: {
    warn(entry: Record<string, unknown>): void;
  };
}

/**
 * What a verified Discord Activity token resolves to.
 *
 * `userId` is a real site user id when the Discord account is linked, and `null` otherwise. The name and
 * avatar URL live in memory only.
 */
export interface DiscordIdentity {
  /** The Discord user id Discord returned for the token (never client-supplied). */
  discordId: string;
  userId: string | null;
  name: string;
  avatarUrl: string | null;
  /** Absolute epoch-ms at which the Discord token itself stops being valid. */
  expiresAt: number;
}

const DISCORD_API = 'https://discord.com/api/v10';
const DISCORD_VERIFY_TIMEOUT_MS = 5_000;

export const discordTokenKey = (token: string) => `d:${createHash('sha256').update(token).digest('hex')}`;

/**
 * The client address of a handshake: Cloudflare's header when present, else the entry the proxy
 * appended to X-Forwarded-For (the rightmost, never the client-controlled leftmost), else the
 * socket peer.
 */
export function handshakeIp(socket: import('socket.io').Socket): string {
  const h = socket.handshake.headers;
  const one = (v: string | string[] | undefined) => (Array.isArray(v) ? v[0] : v)?.trim() ?? '';
  const cf = one(h['cf-connecting-ip']);
  if (cf) return cf;
  const xff = one(h['x-forwarded-for'])
    .split(',')
    .map((p) => p.trim())
    .filter(Boolean);
  return xff[xff.length - 1] ?? socket.handshake.address ?? 'unknown';
}

/** Discord's own default-avatar formula, mirrored from `lib/discord-sdk.ts`. */
function discordAvatarUrl(id: string, avatar: string | null, discriminator: string): string {
  if (avatar) return `https://cdn.discordapp.com/avatars/${id}/${avatar}.png?size=128`;
  const index = discriminator === '0' || !discriminator ? Number(BigInt(id) >> 22n) % 6 : Number(discriminator) % 5;
  return `https://cdn.discordapp.com/embed/avatars/${index}.png`;
}

/**
 * Verify a Discord Activity access token and resolve who it belongs to.
 *
 * Uses `/oauth2/@me` rather than `/users/@me` for one reason that matters: its response carries the
 * **application** the token was issued for, so the check below can refuse a perfectly valid Discord
 * token minted for somebody else's app. It also returns the token's own absolute expiry and the user in
 * the same round trip, so this is one outbound call, not two.
 *
 * Returns null when Discord (or our audience/expiry rules) refuses the token. Throws on a transient
 * failure (network, timeout, 5xx, 429, the linked-account lookup failing): that says nothing about the
 * token and must not be remembered as a refusal.
 *
 * No client secret is involved: the code→token exchange stays in `lib/api/routes/discord.token.server.ts`
 * on the web tier. Verification is Bearer-only.
 */
export async function verifyDiscordActivityToken(
  token: string,
  deps: DiscordActivityDeps,
): Promise<DiscordIdentity | null> {
  const appId = deps.appId;
  // Fail closed: with no application id there is nothing to bind the token to,
  // and accepting it would mean trusting any Discord app's token.
  if (!appId) return null;

  const res = await fetch(`${DISCORD_API}/oauth2/@me`, {
    headers: {
      Authorization: `Bearer ${token}`,
    },
    signal: AbortSignal.timeout(DISCORD_VERIFY_TIMEOUT_MS),
  });
  // Transient (rate limited / Discord down): throw so the caller does NOT remember it as a bad token.
  if (res.status === 429 || res.status >= 500) throw new Error(`discord_verify_${res.status}`);
  if (!res.ok) return null;

  const info = (await res.json()) as {
    application?: {
      id?: string;
    };
    expires?: string;
    user?: {
      id?: string;
      username?: string;
      global_name?: string | null;
      avatar?: string | null;
      discriminator?: string;
    };
  };

  if (info?.application?.id !== appId) return null;

  const expiresAt = Date.parse(info?.expires ?? '');
  if (!Number.isFinite(expiresAt) || expiresAt <= Date.now()) return null;

  const user = info?.user;
  if (!user?.id || typeof user.id !== 'string') return null;

  const name = user.global_name || user.username || 'Guest';
  const avatarUrl = discordAvatarUrl(user.id, user.avatar ?? null, user.discriminator ?? '0');

  // Linked account → a real site identity, indistinguishable downstream from a session login.
  const pool = deps.getPool();
  if (pool) {
    const result = await pool.query(
      `SELECT a."userId", u."name", u."image"
       FROM "account" a
       JOIN "user" u ON u."id" = a."userId"
       WHERE a."providerId" = 'discord' AND a."accountId" = $1
       LIMIT 1`,
      [user.id],
    );
    if (result.rows.length > 0) {
      const row = result.rows[0];
      return {
        discordId: user.id,
        userId: row.userId,
        name: row.name || name,
        avatarUrl: row.image || avatarUrl,
        expiresAt,
      };
    }
  }

  // No linked account. Deliberately NOT given a synthetic id here: each hub decides what an unlinked
  // Discord user is (the games hub keeps it a guest with no id at all).
  return {
    discordId: user.id,
    userId: null,
    name,
    avatarUrl,
    expiresAt,
  };
}

/** One verification's outcome. `rate_limited` means no call was made: the caller's IP is over budget. */
export type DiscordTokenVerdict =
  | {
      kind: 'ok';
      identity: DiscordIdentity;
    }
  | {
      kind: 'denied';
    }
  | {
      kind: 'rate_limited';
    };

export interface DiscordTokenResolver {
  /** Throws on a transient failure (not remembered); see {@link verifyDiscordActivityToken}. */
  resolve(socket: import('socket.io').Socket, token: string, deps: DiscordActivityDeps): Promise<DiscordTokenVerdict>;
  /** Test seam: forget every cached verdict, the per-IP budget and in-flight lookups. */
  reset(): void;
}

/** A resolver with its own caches (one per hub process). */
export function createDiscordTokenResolver(): DiscordTokenResolver {
  // Positive results, bounded by the shared auth TTL AND the token's own expiry.
  const accepted = createAuthCache<DiscordIdentity>();
  // Tokens Discord refused, remembered for the cache TTL (60 s) so spraying random tokens costs one
  // outbound call each at most. Keys are sha256(token): no raw bearer token is ever a key.
  const denied = createAuthCache<true>();
  // Throttles the over-limit log line to once per IP per cache TTL.
  const limitLogged = createAuthCache<true>();
  // Unseen-token verifications (one outbound Discord call each) per handshake IP.
  const limiter = createRateLimiter({
    'discord:verify': {
      max: 30,
      windowMs: 60_000,
    },
  });
  const flight = createSingleFlight<DiscordIdentity | null>();

  return {
    async resolve(socket, token, deps) {
      const key = discordTokenKey(token);
      const cached = accepted.get(key);
      if (cached)
        return {
          kind: 'ok',
          identity: cached,
        };
      if (denied.get(key))
        return {
          kind: 'denied',
        };

      // Per-IP budget BEFORE the outbound call.
      const ip = handshakeIp(socket);
      if (!limiter.check(ip, 'discord:verify')) {
        if (!limitLogged.get(ip)) {
          limitLogged.set(ip, true, Number.POSITIVE_INFINITY);
          deps.logger.warn({
            event: 'discord_verify_rate_limited',
            ip,
          });
        }
        return {
          kind: 'rate_limited',
        };
      }

      // Throws on a transient failure (not remembered); null means Discord refused the token.
      const identity = await flight(key, () => verifyDiscordActivityToken(token, deps));
      if (!identity) {
        denied.set(key, true, Number.POSITIVE_INFINITY);
        return {
          kind: 'denied',
        };
      }
      // The cache never outlives the Discord token's own expiry.
      accepted.set(key, identity, identity.expiresAt);
      return {
        kind: 'ok',
        identity,
      };
    },
    reset() {
      accepted.clear();
      denied.clear();
      limitLogged.clear();
      limiter.reset();
    },
  };
}
