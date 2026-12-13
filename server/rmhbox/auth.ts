import { config } from './config';
import { logger } from './logger';
import { readVoiceClaim } from './discord-voice';
import { TRANSIENT_DISCORD_ID_PREFIX } from '../../lib/rmhbox/utils';
import { createSessionAuth, watchSocketSession } from '../shared/session-auth';
import {
  createDiscordTokenResolver,
  watchDiscordLinkedSocket,
  type DiscordActivityDeps,
} from '../shared/discord-activity-auth';
import type { Socket } from 'socket.io';
import type { ExtendedError } from 'socket.io';

// The Better Auth session check (token -> session JOIN user, expiry, cache) is
// shared by every hub: server/shared/session-auth.ts. The Discord Activity path
// below is a different credential and stays here.
const sessionAuth = createSessionAuth({
  service: 'rmhbox',
  databaseUrl: config.DATABASE_URL,
  defaultName: 'Player',
});

// ─── Discord Activity identity ───────────────────────────────────
//
// The token is verified by the shared hub verifier (server/shared/discord-activity-auth.ts):
// Discord's `/oauth2/@me`, the token must have been issued for OUR Activity application
// (DISCORD_ACTIVITY_CLIENT_ID, fail closed when unset) and must not have expired. This hub used
// to call `/users/@me`, which any Discord OAuth token in the world passes, and then seated the
// holder as the RMH account linked to that Discord user. Refused tokens are remembered 60 s by
// sha256 (never the raw bearer), unseen tokens are limited per handshake IP, and a positive
// verdict never outlives the token's own expiry.

/**
 * A failure that says nothing about the credential (Discord rate-limited us or
 * is down, the request timed out, the database is unreachable, or this IP is
 * over the verification budget). It is reported as SERVICE_UNAVAILABLE, not
 * AUTH_FAILED: the shared realtime client stops reconnecting for good on
 * anything that looks like an auth error, so one Discord 429 used to leave an
 * Activity player disconnected until they found the Retry button.
 */
class TransientAuthError extends Error {}

const discordResolver = createDiscordTokenResolver();

const discordDeps: DiscordActivityDeps = {
  appId: config.DISCORD_ACTIVITY_CLIENT_ID,
  getPool: () => {
    const db = sessionAuth.getPool();
    if (!db) throw new TransientAuthError('DATABASE_URL is not configured');
    return db;
  },
  logger,
};

/**
 * Test-only: clear the in-process auth caches. They are module-level
 * singletons, so unit tests that exercise the DB path must reset them between
 * cases (otherwise a prior test's cached success short-circuits the DB call).
 */
export function __resetAuthCache(): void {
  discordResolver.reset();
  sessionAuth.resetCache();
}

// ─── Socket.io middleware ────────────────────────────────────────

export async function authMiddleware(socket: Socket, next: (err?: ExtendedError) => void): Promise<void> {
  const { discordToken } = socket.handshake.auth ?? {};

  try {
    // Discord Activity path: validate the OAuth2 access token from the Discord SDK
    if (discordToken && typeof discordToken === 'string') {
      let verdict;
      try {
        verdict = await discordResolver.resolve(socket, discordToken, discordDeps);
      } catch (err) {
        throw new TransientAuthError(`discord_verify_failed: ${String(err)}`);
      }
      if (verdict.kind === 'rate_limited') throw new TransientAuthError('discord_verify_rate_limited');
      // `banned`: the linked site account is under a site ban. Refused like its session would be, and never
      // seated as the transient `discord:<id>` identity instead.
      if (verdict.kind !== 'ok') return next(new Error('AUTH_FAILED'));

      const identity = verdict.identity;
      // No linked account — use the Discord identity directly. This ID has no row
      // in `user`, so anything persisting per-user data must skip it
      // (`isTransientDiscordIdentity` in lib/rmhbox/utils).
      socket.data.userId = identity.userId ?? `${TRANSIENT_DISCORD_ID_PREFIX}${identity.discordId}`;
      // A linked site account is re-checked while the socket is open (`watchSession`).
      if (identity.userId) socket.data.discordLinkedUserId = identity.userId;
      else delete socket.data.discordLinkedUserId;
      socket.data.userName = identity.name;
      socket.data.avatarUrl = identity.avatarUrl;
      // Verified by Discord, never client-supplied.
      socket.data.discordId = identity.discordId;
      // Voice-channel auto-join: only the Activity instance id is taken from the
      // client, and `verifiedVoiceChannel` asks Discord where it runs and whether
      // this user is in it. The handshake's channelId/guildId are not trusted.
      socket.data.discordVoiceClaim = readVoiceClaim(socket.handshake.auth);
      return next();
    }

    // Better Auth session token path (site-login users)
    const result = await sessionAuth.resolveSocketSession(socket.handshake);
    if (result.status === 'no_token') return next(new Error('AUTH_REQUIRED'));
    if (result.status === 'expired') return next(new Error('SESSION_EXPIRED'));
    if (result.status !== 'ok') return next(new Error('AUTH_FAILED'));

    // A socket recovered after a Discord login keeps its old data; this one is a session login.
    delete socket.data.discordLinkedUserId;
    socket.data.userId = result.session.userId;
    socket.data.userName = result.session.name;
    socket.data.avatarUrl = result.session.image;
    socket.data.sessionToken = result.session.token;
    next();
  } catch (err) {
    console.error(
      JSON.stringify({
        level: 'error',
        timestamp: new Date().toISOString(),
        event: 'auth_validation_error',
        error: String(err),
      }),
    );
    next(new Error(err instanceof TransientAuthError ? 'SERVICE_UNAVAILABLE' : 'AUTH_FAILED'));
  }
}

// ─── Long-lived sockets ─────────────────────────────────────────

/**
 * Disconnect this socket once its session stops being valid (ban, sign-out
 * everywhere, account deletion), or once the site account its Discord Activity
 * token resolved to is banned or unlinked. Checked lazily on the socket's own
 * events, at most once per auth-cache TTL: server/shared/session-auth.ts
 * `watchSocketSession`, server/shared/discord-activity-auth.ts `watchDiscordLinkedSocket`.
 */
export function watchSession(socket: Socket): void {
  const revoked = (event: string) => (status: string) => {
    console.warn(
      JSON.stringify({
        level: 'warn',
        service: 'rmhbox',
        timestamp: new Date().toISOString(),
        event,
        userId: socket.data.userId,
        status,
      }),
    );
    socket.disconnect(true);
  };
  watchSocketSession(socket, sessionAuth, revoked('session_revoked_disconnect'));
  // A site account reached through a Discord Activity token has no session to watch: its link and ban are.
  watchDiscordLinkedSocket(socket, discordDeps, revoked('discord_link_revoked_disconnect'));
}

// ─── Cleanup ─────────────────────────────────────────────────────

export async function closePool(): Promise<void> {
  await sessionAuth.close();
}
