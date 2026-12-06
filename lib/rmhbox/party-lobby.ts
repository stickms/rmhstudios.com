/**
 * RMHBox party lobbies (sprint 17 13): what the socket hub and the RMHBox process agree on.
 *
 * RMHBox runs as its own process, so a party cannot be seated by calling a function. The socket hub makes an internal
 * HTTP call (`POST /internal/party-lobby`, secret in `x-internal-secret`) and RMHBox answers with the lobby code. The
 * routes live under `/internal/`, never under `/rmhbox-ws/`: Apache publishes only `/rmhbox-ws/health` and
 * `/rmhbox-ws/` (deploy/apache/rmhstudios.conf), so these are reachable on the compose network alone.
 *
 * Plain module (zod only, no node imports), shared by `server/rmhbox/internal-party.ts` and
 * `server/socket-server/handlers/rmhbox-party.ts`. It is never imported from client code.
 */

import { z } from 'zod';

/** The internal path prefix. Must never sit under the published `/rmhbox-ws/` prefix. */
export const INTERNAL_PARTY_PREFIX = '/internal/';
export const INTERNAL_PARTY_LOBBY_PATH = '/internal/party-lobby';
export const INTERNAL_PARTY_REAP_PATH = '/internal/party-lobby/reap';
/** Same header every other server-to-server call uses (`lib/internal-auth.ts`). */
export const INTERNAL_SECRET_HEADER = 'x-internal-secret';

/** The game id the party hub knows RMHBox by (its route, `registerPartyGame` and the ticket's `game`). */
export const RMHBOX_PARTY_GAME_ID = 'rmhbox';

/** Largest party one RMHBox lobby seats: the default lobby size (`DEFAULT_MAX_PLAYERS`, 8). */
export const RMHBOX_PARTY_MAX_SIZE = 8;

/** The socket hub never waits longer than this on the RMHBox process. */
export const RMHBOX_CALL_TIMEOUT_MS = 5_000;

const partyMember = z.object({
  userId: z.string().min(1).max(128),
  name: z.string().max(100).default(''),
});

export const PartyLobbyBodySchema = z.object({
  leader: partyMember,
  members: z.array(partyMember).min(1).max(RMHBOX_PARTY_MAX_SIZE),
});
export type PartyLobbyBody = z.infer<typeof PartyLobbyBodySchema>;

export const PartyReapBodySchema = z.object({
  roomId: z
    .string()
    .min(1)
    .max(64)
    .regex(/^[A-Za-z0-9]+$/),
});
export type PartyReapBody = z.infer<typeof PartyReapBodySchema>;

/** What `POST /internal/party-lobby` answers. `refused` lists members whose seat was not reserved (a ban). */
export interface PartyLobbyResponse {
  roomId: string;
  refused: string[];
}
