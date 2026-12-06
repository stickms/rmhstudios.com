/**
 * RMHBox — internal party endpoints (sprint 17 13).
 *
 * `POST /internal/party-lobby` makes a private lobby for a party (leader as host, a seat held for each member) and
 * `POST /internal/party-lobby/reap` releases one nobody took up. Only the socket hub calls them, over the compose
 * network, with the shared secret in `x-internal-secret`.
 *
 *  - The secret is checked BEFORE the body is read: 503 when `INTERNAL_API_SECRET` is unset (the internal API is off),
 *    401 when the header is missing or wrong (`authorizeInternalRequest`, constant time). A request without it never
 *    costs a parse.
 *  - The routes live under `/internal/`, never under `/rmhbox-ws/`: Apache publishes only `/rmhbox-ws/health` and
 *    `/rmhbox-ws/`, so these are not reachable from outside (held by `__tests__/internal-party.test.ts`).
 *  - The hub is trusted to say who is in the party, not to have checked it: a banned member's seat is refused here
 *    too (a banned leader refuses the whole lobby).
 *  - No secret, ticket or error text goes into a response or a log line.
 */

import type { IncomingMessage, ServerResponse } from 'http';
import { authorizeInternalRequest } from '../../lib/internal-auth';
import {
  INTERNAL_PARTY_LOBBY_PATH,
  INTERNAL_PARTY_REAP_PATH,
  INTERNAL_SECRET_HEADER,
  PartyLobbyBodySchema,
  PartyReapBodySchema,
  type PartyLobbyResponse,
} from '../../lib/rmhbox/party-lobby';
import { PARTY_ROOM_GRACE_MS } from '../socket-server/party-contract';
import type { LobbyManager } from './lobby-manager';
import { logger } from './logger';
import { getPrismaClient } from './prisma-client';

/** A party body is a handful of ids and names; anything near this is not one. */
const MAX_BODY_BYTES = 16 * 1024;

export interface InternalPartyDeps {
  lobbyManager: Pick<LobbyManager, 'createPartyLobby' | 'releasePartyLobby'>;
  /** The configured shared secret. Read per request so a test can change it. */
  secret?: () => string | undefined;
  /** Which of these members are banned right now. Rejects when it cannot tell (the request then fails closed). */
  findBanned: (userIds: string[]) => Promise<Set<string>>;
  /** How long a reservation holds. Defaults to the party hub's room grace. */
  graceMs?: number;
}

/**
 * Which of these accounts are banned right now (`User.bannedUntil` in the future). Rejects when the read fails, so a
 * caller can fail closed. Transient Discord identities have no row and are never banned here.
 */
export async function findBannedMembers(
  userIds: string[],
  db: Pick<ReturnType<typeof getPrismaClient>, 'user'> = getPrismaClient(),
): Promise<Set<string>> {
  if (userIds.length === 0) return new Set();
  const rows = await db.user.findMany({
    where: { id: { in: userIds }, bannedUntil: { gt: new Date() } },
    select: { id: true },
    take: userIds.length,
  });
  return new Set(rows.map((r) => r.id));
}

function send(res: ServerResponse, status: number, body: unknown): void {
  const text = JSON.stringify(body);
  res.writeHead(status, { 'Content-Type': 'application/json', 'Content-Length': Buffer.byteLength(text) });
  res.end(text);
}

function readBody(req: IncomingMessage): Promise<string | null> {
  return new Promise((resolve) => {
    const chunks: Buffer[] = [];
    let size = 0;
    let done = false;
    const finish = (value: string | null): void => {
      if (done) return;
      done = true;
      resolve(value);
    };
    req.on('data', (chunk: Buffer) => {
      size += chunk.length;
      if (size > MAX_BODY_BYTES) {
        finish(null);
        req.destroy();
        return;
      }
      chunks.push(chunk);
    });
    req.on('end', () => finish(Buffer.concat(chunks).toString('utf8')));
    req.on('error', () => finish(null));
  });
}

async function readJson(
  req: IncomingMessage,
): Promise<{ ok: true; value: unknown } | { ok: false; status: 400 | 413 }> {
  const raw = await readBody(req);
  if (raw === null) return { ok: false, status: 413 };
  try {
    return { ok: true, value: JSON.parse(raw) as unknown };
  } catch {
    return { ok: false, status: 400 };
  }
}

/**
 * Build the request hook for the RMHBox HTTP server. The returned function answers `true` when the URL is one of the
 * two internal party routes (it has taken over the response, finishing it asynchronously) and `false` for any other
 * URL, which the caller handles as before.
 */
export function createInternalPartyHandler(
  deps: InternalPartyDeps,
): (req: IncomingMessage, res: ServerResponse) => boolean {
  const graceMs = deps.graceMs ?? PARTY_ROOM_GRACE_MS;
  const secret = deps.secret ?? ((): string | undefined => process.env.INTERNAL_API_SECRET);

  async function createLobby(req: IncomingMessage, res: ServerResponse): Promise<void> {
    const json = await readJson(req);
    if (!json.ok) return send(res, json.status, { error: 'Invalid request' });
    const parsed = PartyLobbyBodySchema.safeParse(json.value);
    if (!parsed.success) return send(res, 400, { error: 'Invalid request' });
    const { leader, members } = parsed.data;

    // The seats are the listed members plus the leader, once each.
    const byId = new Map<string, { userId: string; name: string }>();
    for (const m of [leader, ...members]) if (!byId.has(m.userId)) byId.set(m.userId, m);
    const seats = [...byId.values()];

    let banned: Set<string>;
    try {
      banned = await deps.findBanned(seats.map((m) => m.userId));
    } catch (err) {
      // Cannot tell who is banned: do not seat anyone on a guess.
      logger.error({ event: 'party_lobby_ban_check_failed', error: String(err) });
      return send(res, 503, { error: 'Unavailable' });
    }
    if (banned.has(leader.userId)) return send(res, 403, { error: 'Refused' });

    const refused = seats.filter((m) => banned.has(m.userId)).map((m) => m.userId);
    const created = deps.lobbyManager.createPartyLobby({
      leader,
      seats: seats.filter((m) => !banned.has(m.userId)),
      refused,
      graceMs,
    });
    if (!created) return send(res, 409, { error: 'Leader is already in a lobby' });

    const body: PartyLobbyResponse = { roomId: created.lobbyId, refused };
    return send(res, 200, body);
  }

  async function reap(req: IncomingMessage, res: ServerResponse): Promise<void> {
    const json = await readJson(req);
    if (!json.ok) return send(res, json.status, { error: 'Invalid request' });
    const parsed = PartyReapBodySchema.safeParse(json.value);
    if (!parsed.success) return send(res, 400, { error: 'Invalid request' });
    // Idempotent: a lobby already gone answers like one just removed.
    const outcome = deps.lobbyManager.releasePartyLobby(parsed.data.roomId);
    return send(res, 200, { outcome });
  }

  return (req, res) => {
    const path = (req.url ?? '').split('?')[0];
    if (path !== INTERNAL_PARTY_LOBBY_PATH && path !== INTERNAL_PARTY_REAP_PATH) return false;

    // The secret first: nothing below runs, and no body is read, for a caller without it.
    const header = req.headers[INTERNAL_SECRET_HEADER];
    const provided = Array.isArray(header) ? (header[0] ?? null) : (header ?? null);
    const auth = authorizeInternalRequest(provided, secret());
    if (!auth.ok) {
      req.resume();
      send(res, auth.status, { error: auth.status === 503 ? 'Unavailable' : 'Unauthorized' });
      return true;
    }
    if (req.method !== 'POST') {
      req.resume();
      send(res, 405, { error: 'Method not allowed' });
      return true;
    }

    const work = path === INTERNAL_PARTY_LOBBY_PATH ? createLobby(req, res) : reap(req, res);
    work.catch((err: unknown) => {
      logger.error({ event: 'internal_party_failed', path, error: String(err) });
      if (!res.headersSent) send(res, 500, { error: 'Internal error' });
    });
    return true;
  };
}
