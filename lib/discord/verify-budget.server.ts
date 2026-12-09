/**
 * The spend on Discord's invalid-request budget, shared by every verifier of a Discord Activity token: the web
 * tier's `lib/discord/verify-activity-token.server.ts` and the hubs' `server/shared/discord-activity-auth.ts`.
 *
 * Discord counts the 401, 403 and 429 answers it gives each source address (10,000 per 10 minutes) and blocks
 * the address past that. The web tier, the hubs and the Discord bot all leave from one address, so a block stops
 * the bot, Discord sign-in and every Activity at once. Verifying a token nobody has seen yet is one call to
 * `/oauth2/@me`, and a made-up token is one 401 on that budget. The per-token caches do nothing against random
 * tokens, so the budget is guarded here:
 *
 * - a token that cannot be a Discord access token is refused with no call ({@link plausibleDiscordToken});
 * - each verifier limits unseen tokens per client address, IPv6 grouped to its /64 (`rateLimitAddress`), so a
 *   host holding a whole /64 does not get a fresh budget for every address in it;
 * - refusals are counted across every process (through Redis when it is configured, else per process). Once more
 *   than {@link DISCORD_VERIFY_DENIED_PER_WINDOW} land in one window, every unseen-token verification in a process
 *   that saw it is refused with no call until the window ends: fail closed, the caller is simply anonymous. Only
 *   refusals are counted, so ordinary Activity sign-ins never close it.
 *
 * NOTE: the hubs import this file RELATIVELY (server/CLAUDE.md gotcha 7).
 */

import { checkRateLimit } from '@/lib/rate-limit.server';

/** Refused verifications allowed across every process per window, well under Discord's ~1,000 a minute. */
export const DISCORD_VERIFY_DENIED_PER_WINDOW = 300;
export const DISCORD_VERIFY_WINDOW_MS = 60_000;

/** Discord access tokens are about 30 characters; anything this long is not one. */
const TOKEN_MAX_LENGTH = 128;
/** RFC 6750 `b64token`: the only characters a bearer token can hold. */
const TOKEN_SHAPE = /^[A-Za-z0-9._~+/-]+=*$/;

/** False for a value that cannot be a Discord OAuth access token, so it is refused without asking Discord. */
export function plausibleDiscordToken(token: unknown): token is string {
  return typeof token === 'string' && token.length > 0 && token.length <= TOKEN_MAX_LENGTH && TOKEN_SHAPE.test(token);
}

// Per process: the end of the window in which the shared refusal count went over the cap.
let closedUntil = 0;
let lastClosedLog = 0;

/** True while the refusal budget is spent: make no unseen-token call to Discord. */
export function discordVerifyClosed(now: number = Date.now()): boolean {
  return now < closedUntil;
}

/**
 * Count one token Discord refused. Over the cap, close unseen-token verification in this process until the
 * window ends, and log that at most once a minute.
 */
export async function recordDiscordVerifyDenied(): Promise<void> {
  const result = await checkRateLimit('all', {
    limit: DISCORD_VERIFY_DENIED_PER_WINDOW,
    windowMs: DISCORD_VERIFY_WINDOW_MS,
    prefix: 'discord-activity-verify-denied',
    applyMultiplier: false,
  });
  if (result.allowed) return;
  const now = Date.now();
  closedUntil = Math.max(closedUntil, result.reset > now ? result.reset : now + DISCORD_VERIFY_WINDOW_MS);
  if (now - lastClosedLog >= DISCORD_VERIFY_WINDOW_MS) {
    lastClosedLog = now;
    console.warn(
      `[discord-activity] more than ${DISCORD_VERIFY_DENIED_PER_WINDOW} refused tokens in a minute; ` +
        'new Activity tokens are not verified until the window ends',
    );
  }
}

/** Test seam: reopen verification in this process. */
export function resetDiscordVerifyBudgetForTests(): void {
  closedUntil = 0;
  lastClosedLog = 0;
}
