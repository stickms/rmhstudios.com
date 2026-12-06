# 13 — Parties can queue RMHBox and Dream Rift co-op

Surface: the party bar (`components/party/PartyBar.tsx`): a party leader can pick RMHBox (the whole party lands in one
private RMHBox lobby with the leader as host) or Dream Rift co-op (the party's first two members in one co-op room).
Wave 3. Namespace `party-rmhbox`. Site tier for the bar; the games keep their app tier (L8).

**Who, how often, what before:** groups who form a party to play together every week can take it into RMHBox — the
site's biggest party game — with one click; before, parties could queue Laundry Sort, Gabriel's Horn, Synapse Storm,
Kowloon Knockout, Globeset and Hold'em but not RMHBox (it runs in its own process) or Dream Rift co-op, so the leader
read a room code aloud.

## User story

As a party leader, I want to choose RMHBox and have everyone in my party dropped into the same private lobby, so that we
start playing instead of copying codes.

## Requirements elicitation

- **What exists (verified):**
  - The party hub `server/socket-server/handlers/party.ts` (`QUEUE` looks the game up in `partyGames`, checks
    `maxPartySize`, calls `createRoomForParty(members)`, mints a ticket per member with `mintPartyTicket`, schedules
    `reapIfEmpty` after `PARTY_ROOM_GRACE_MS`) and the contract `server/socket-server/party-contract.ts`
    (`PartyJoinable`, `registerPartyGame`, `verifyPartyTicket`). Registered games call `registerPartyGame` in their
    handler files (`features/laundry-sort/server/handlers.ts`, `features/gabriels-horn/server/handlers.ts`,
    `features/synapse-storm/server/handlers.ts`, `server/socket-server/handlers/kowloon-knockout.ts`,
    `server/socket-server/handlers/globeset.ts`, `features/casino/server/holdem.ts`).
  - `lib/game-capabilities.ts` `partyCapable`, held by `lib/__tests__/game-capabilities.test.ts` (which reads the
    `registerPartyGame(...)` calls).
  - RMHBox runs as its own process (`server/rmhbox/index.ts`, an HTTP server with only `/health`, `LobbyManager`,
    port 7676); the web and socket tiers reach it at `RMHBOX_INTERNAL_URL` (`.env.example`, `docker-compose.yml`).
    Server-to-server calls are authorised with `authorizeInternalRequest` (`lib/internal-auth.ts`) and a shared secret
    (`INTERNAL_API_SECRET`).
  - Dream Rift's co-op lobby and relay live in the socket server (`features/dream-rift/server/index.ts`,
    `handlers.ts`), co-op is two players.
- **Decisions:**
  - **RMHBox:** a new internal endpoint on the RMHBox process, `POST /internal/party-lobby` (secret in the
    `x-internal-secret` header, checked with `authorizeInternalRequest`), body `{ leader: { userId, name }, members:
    [{ userId, name }] }` (zod), creates a **private** lobby with the leader as host and reserves seats for the listed
    members for `PARTY_ROOM_GRACE_MS`; answers `{ roomId: <lobby code> }`. A member joins with their party ticket; the
    lobby's existing join path verifies it with `verifyPartyTicket` (the RMHBox process imports the contract's verify
    function relatively, as hubs import `lib/`). An unclaimed reservation is released by `reapIfEmpty` (a second
    internal call, `POST /internal/party-lobby/reap`) — idempotent, never removing a lobby with a player in it.
  - **Party size:** RMHBox's lobby limit (the largest minigame maximum, 8 for most) as `maxPartySize`.
  - **Failures:** RMHBox unreachable or refusing → the party sees the hub's existing "could not start" error; nothing is
    half-created on the socket side.
  - **Dream Rift co-op:** `registerPartyGame('dream-rift', { maxPartySize: 2, … })` in `features/dream-rift/server/
    handlers.ts`, creating a co-op room for the two members.
  - **Banned members and blocks** are already refused by the party hub when a party forms; the endpoint repeats the ban
    check (a hub cannot trust a caller) and refuses a banned member's seat.

## Functional requirements

1. FR-1 `server/rmhbox/internal-party.ts` (the two handlers) wired into `server/rmhbox/index.ts`'s `requestHandler`;
   `LobbyManager` gains `createPartyLobby` and `releasePartyLobby`.
2. FR-2 `server/socket-server/handlers/rmhbox-party.ts` (new): `registerPartyGame('rmhbox', …)` whose
   `createRoomForParty` POSTs to the RMHBox process with a 5 s timeout; registered by the socket server's handler list.
3. FR-3 Dream Rift: `registerPartyGame('dream-rift', …)` with `seatWithTicket` for the co-op room.
4. FR-4 `lib/game-capabilities.ts`: `partyCapable: true` on RMHBox and Dream Rift; the party bar lists them from the
   capabilities (no hard-coded list).
5. FR-5 Clients: the RMHBox and Dream Rift co-op entry pages read the party ticket from **router state**, exactly as
   `features/laundry-sort/ui/LaundryGame.tsx` does (`useRouterState`, `partyTicket`) — a ticket is a bearer secret and
   never goes in a URL (`lib/party/events.ts`) — and present it on joining the room.

## Non-functional requirements

- **Secret handling:** no secret in logs or responses; 503 when `INTERNAL_API_SECRET` is unset (the helper's rule).
- **Ticket verification across processes (validation):** `verifyPartyTicket` signs with `PARTY_TICKET_SECRET`, else
  `INTERNAL_API_SECRET`, else `BETTER_AUTH_SECRET`, else a **random per-process key**. With the random fallback a ticket
  minted by the socket server can never verify in the RMHBox process. `party-contract.ts` gains an exported
  `ticketSecretConfigured()`; the RMHBox registration refuses to queue (the hub's "could not start" error, logged once)
  when it is false, and a test covers it. Production sets `BETTER_AUTH_SECRET` in the shared `env_file`, so both
  processes agree. A ticket is single-use per process: the RMHBox process keeps its own used-ticket set (bounded, pruned
  at expiry), and a test replays a ticket and is refused.
- **No open endpoint:** the internal routes answer only with the secret header; requests without it are refused before
  the body is read; they are not proxied by Apache: `deploy/apache/rmhstudios.conf` publishes only `/rmhbox-ws/health` and
  `/rmhbox-ws/` (lines 285–294 at validation), so the routes must stay at `/internal/…` and never under `/rmhbox-ws/`;
  a test asserts the path prefix.
- **Timeouts:** the socket hub never waits more than 5 s on RMHBox.
- **Rate limits:** the internal endpoints are not public (bound to the internal network as `/health` is not; reject
  requests without the header before parsing bodies).

## Testing requirements

- Main suite `server/rmhbox/__tests__/internal-party.test.ts`: 401 without the secret, 503 unset, a private lobby with
  the leader as host and reserved seats, a ticket for another lobby refused, a replayed ticket refused, reap idempotent
  and never removing a lobby with a player, a banned member's seat refused.
- Main suite `server/socket-server/handlers/__tests__/rmhbox-party.test.ts`: the HTTP call (faked) and the timeout path.
- Main suite for Dream Rift's registration (two members seated).
- `lib/__tests__/game-capabilities.test.ts`.

## Acceptance criteria

- [ ] A party of five picks RMHBox; all five land in one private lobby with the leader as host.
- [ ] A party of two picks Dream Rift co-op and starts a co-op run together.
- [ ] If RMHBox is down, the leader sees the error and nothing is left behind.

## Out of scope

Choosing the RMHBox minigame from the party bar, parties larger than a lobby, Dream Rift parties of more than two.
