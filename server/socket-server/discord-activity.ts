/**
 * Discord Activity identity for the games hub: verify an Activity access token against Discord,
 * resolve it to a linked site account or a guest, and keep the verified Discord user id on
 * `socket.data.discordId` (see the vibe room's instance check).
 *
 * The verification itself (audience and expiry checks, the 60 s memo of refused tokens keyed by
 * sha256 of the token, single-flight, the per-handshake-IP budget, transient failures never
 * remembered) is shared with RMHbox: `server/shared/discord-activity-auth.ts`. This file is the
 * games hub's policy: over budget or refused, the socket is simply anonymous; an unlinked Discord
 * user is a guest with no user id.
 *
 * Split out of `index.ts` (which boots a server on import) so it is testable.
 *
 * NOTE: server code imports `lib/` RELATIVELY — server/CLAUDE.md gotcha 7.
 */

import {
  createDiscordTokenResolver,
  type DiscordActivityDeps,
  type DiscordIdentity,
} from '../shared/discord-activity-auth';

export type { DiscordActivityDeps, LinkedAccountRow } from '../shared/discord-activity-auth';
export { watchDiscordLinkedSocket } from '../shared/discord-activity-auth';

// ─── Discord Activity identity (X10) ─────────────────────────────
//
// An Activity is served from Discord's proxy origin (https://<app-id>
// .discordsays.com), so a cookie scoped to rmhstudios.com is never sent with
// its requests and Better Auth has no session there — for linked accounts as
// much as for anyone else. Without a second identity path, every `slice:*`
// handler answers `auth_required` inside a Discord call.
//
// The token is verified against Discord, server-side, every time. A
// client-supplied Discord user id is never read from anywhere: the id used
// below is the one Discord itself returns for the bearer token.
//
// A guest's name and avatar URL live in memory, for at most the shared
// auth-cache TTL (60 s) plus the life of the socket. They are never written to
// a table, and the avatar is referenced at Discord's CDN rather than copied
// into our storage.

const resolver = createDiscordTokenResolver();

/** Verified Discord identity → `socket.data`. Returns true when it authenticated. */
export async function applyDiscordActivityToken(
  socket: import('socket.io').Socket,
  token: string,
  deps: DiscordActivityDeps,
): Promise<boolean> {
  // Throws on a transient failure (soft auth leaves the socket anonymous). A refused or rate-limited token,
  // and a token whose linked site account is under a site ban (`banned`), leave it anonymous too: no user id,
  // no guest identity, exactly what the session check gives that account.
  const verdict = await resolver.resolve(socket, token, deps);
  if (verdict.kind !== 'ok') return false;
  attachDiscordIdentity(socket, verdict.identity);
  return true;
}

function attachDiscordIdentity(socket: import('socket.io').Socket, identity: DiscordIdentity): void {
  // Verified by Discord, never client-supplied: the vibe room checks it against the Activity instance.
  socket.data.discordId = identity.discordId;
  if (identity.userId) {
    // Linked account → a real site identity, indistinguishable downstream from a
    // session login: their scores count and their seat gets the reconnect grace.
    socket.data.userId = identity.userId;
    socket.data.userName = identity.name;
    socket.data.avatarUrl = identity.avatarUrl;
    // What `watchDiscordLinkedSocket` re-checks while the socket is open (a ban, or the link removed).
    socket.data.discordLinkedUserId = identity.userId;
  } else {
    // The ONLY place a guest identity exists. `socket.data.userId` stays unset,
    // which is what keeps every persistence path (leaderboards, runs, the
    // `User` table) from having anything to write. Deliberately NOT given a
    // synthetic id: an id is the thing every persistence path keys on.
    socket.data.discordGuest = {
      name: identity.name,
      avatarUrl: identity.avatarUrl,
    };
  }
}

/** Test seam: forget every cached verdict, the per-IP budget and in-flight lookups. */
export function resetDiscordActivityForTests(): void {
  resolver.reset();
}
