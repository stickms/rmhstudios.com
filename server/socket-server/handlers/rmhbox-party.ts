/**
 * RMHBox in the party system (sprint 17 13).
 *
 * RMHBox runs as its own process (port 7676), so this registration cannot make a room by calling a function: it asks
 * the RMHBox process over HTTP (`POST /internal/party-lobby`, `server/rmhbox/internal-party.ts`) for a private lobby
 * with the leader as host and a seat held for every member, and answers with the lobby code. Each member then joins
 * that lobby from the RMHBox page with the ticket the party hub mints (`party-contract.ts`); the RMHBox process
 * verifies it itself, with the same key, and spends it once.
 *
 * Failure is the hub's ordinary one: this throws, `party:queue` tells the leader "Could not create the game room" (or,
 * when the leader is already in an RMHBox lobby, to leave it first), and nothing was made on this side (no state is
 * kept here at all). The hub never waits more than {@link RMHBOX_CALL_TIMEOUT_MS} on RMHBox, however the other process
 * misbehaves.
 *
 * Importing this module registers the game; `index.ts` imports it for that.
 */

import {
  INTERNAL_PARTY_LOBBY_PATH,
  INTERNAL_PARTY_REAP_PATH,
  INTERNAL_SECRET_HEADER,
  RMHBOX_CALL_TIMEOUT_MS,
  RMHBOX_PARTY_GAME_ID,
  RMHBOX_PARTY_MAX_SIZE,
} from '../../../lib/rmhbox/party-lobby';
import { logger } from '../logger';
import {
  PartyQueueRefusal,
  registerPartyGame,
  ticketSecretConfigured,
  type PartyMember,
  type RoomRef,
} from '../party-contract';

/** Where the RMHBox process listens: `RMHBOX_INTERNAL_URL` on the compose network, else the local dev port. */
function rmhboxBase(): string {
  const explicit = process.env.RMHBOX_INTERNAL_URL;
  if (explicit) return explicit.replace(/\/+$/, '');
  return `http://127.0.0.1:${process.env.RMHBOX_PORT || '7676'}`;
}

const warned = new Set<string>();
/** Log a configuration problem once per process, not once per queue. */
function warnOnce(event: string): void {
  if (warned.has(event)) return;
  warned.add(event);
  logger.warn({ event });
}

/** Test hook: forget which configuration problems were already logged. */
export function __resetRmhboxPartyWarnings(): void {
  warned.clear();
}

/**
 * POST JSON to the RMHBox process, never waiting longer than the timeout. The timer races the request itself, so a
 * peer that ignores the abort signal cannot hold the party either.
 */
async function callRmhbox(path: string, body: unknown, secret: string): Promise<{ status: number; json: unknown }> {
  const controller = new AbortController();
  let timer: ReturnType<typeof setTimeout> | undefined;
  const timeout = new Promise<never>((_resolve, reject) => {
    timer = setTimeout(() => {
      controller.abort();
      reject(new Error('rmhbox call timed out'));
    }, RMHBOX_CALL_TIMEOUT_MS);
    timer.unref?.();
  });
  const request = (async () => {
    const res = await fetch(`${rmhboxBase()}${path}`, {
      method: 'POST',
      headers: { 'content-type': 'application/json', [INTERNAL_SECRET_HEADER]: secret },
      body: JSON.stringify(body),
      signal: controller.signal,
    });
    const json: unknown = await res.json().catch(() => null);
    return { status: res.status, json };
  })();
  // `race` subscribes to both, so the request's later rejection (the abort) after the timeout wins is not unhandled.
  try {
    return await Promise.race([request, timeout]);
  } finally {
    if (timer) clearTimeout(timer);
  }
}

registerPartyGame('rmhbox', {
  maxPartySize: RMHBOX_PARTY_MAX_SIZE,

  async createRoomForParty(members: PartyMember[]): Promise<RoomRef> {
    // A ticket minted here can only be verified over there when both processes derive the same key.
    if (!ticketSecretConfigured()) {
      warnOnce('rmhbox_party_no_ticket_secret');
      throw new Error('party ticket secret is not configured');
    }
    const secret = process.env.INTERNAL_API_SECRET;
    if (!secret) {
      warnOnce('rmhbox_party_no_internal_secret');
      throw new Error('internal api secret is not configured');
    }

    const leader = members.find((m) => m.isLeader) ?? members[0];
    if (!leader) throw new Error('empty party');
    const asSeat = (m: PartyMember) => ({ userId: m.userId, name: m.name ?? '' });

    const { status, json } = await callRmhbox(
      INTERNAL_PARTY_LOBBY_PATH,
      { leader: asSeat(leader), members: members.map(asSeat) },
      secret,
    );
    // The one refusal the leader can act on: RMHBox seats a player in one lobby at a time, and they are in one.
    if (status === 409) throw new PartyQueueRefusal('Leave your RMHBox lobby first, then queue again');
    const roomId = (json as { roomId?: unknown } | null)?.roomId;
    if (status !== 200 || typeof roomId !== 'string' || roomId === '') {
      throw new Error(`rmhbox refused the party lobby (${status})`);
    }
    return { game: RMHBOX_PARTY_GAME_ID, roomId };
  },

  /**
   * Called once, PARTY_ROOM_GRACE_MS after the room was made. RMHBox releases a lobby nobody took a seat in and
   * leaves one with a player in it alone (idempotent on its side). Fire and forget: RMHBox also releases the
   * reservation on its own timer, so a lost call only delays the cleanup it was already going to do.
   */
  reapIfEmpty(roomId: string): void {
    const secret = process.env.INTERNAL_API_SECRET;
    if (!secret) return;
    callRmhbox(INTERNAL_PARTY_REAP_PATH, { roomId }, secret).catch((err: unknown) => {
      logger.warn({ event: 'rmhbox_party_reap_failed', roomId, error: String(err) });
    });
  },
});
