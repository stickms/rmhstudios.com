/**
 * Socket Server Configuration
 *
 * All tunable values for the unified WebSocket server.
 * Environment variables override defaults for production flexibility.
 */

import { envInt } from '../shared/config';

function envString(key: string, fallback: string): string {
  return process.env[key] ?? fallback;
}

export const config = {
  // ─── Network ───
  PORT: envInt('SOCKET_PORT', 7001, 1, 65_535),
  SOCKET_PATH: envString('SOCKET_PATH', '/socket/'),
  CORS_ORIGIN: envString('SOCKET_CORS_ORIGIN', ''),

  // ─── Socket.io Tuning ───
  MAX_HTTP_BUFFER_SIZE: envInt('SOCKET_MAX_BUFFER', 1_048_576),
  PING_INTERVAL_MS: envInt('SOCKET_PING_INTERVAL', 25_000),
  PING_TIMEOUT_MS: envInt('SOCKET_PING_TIMEOUT', 20_000),

  // ─── Shared Room Constants ───
  ROOM_CODE_LENGTH: 6,
  ROOM_CODE_ALPHABET: 'ABCDEFGHJKLMNPQRSTUVWXYZ23456789',
  MAX_LOBBY_ID_LENGTH: 64,
  MAX_USER_NAME_LENGTH: 32,
  CHAT_MAX_LENGTH: 300,
  CHAT_HISTORY_LENGTH: 200,

  // ─── Rate Limits ───
  SOCKET_RATE_LIMITS: {
    // Live Spaces (§4) + Party (§5)
    'space:join': { max: 20, windowMs: 60_000 },
    'space:leave': { max: 30, windowMs: 60_000 },
    'space:chat': { max: 30, windowMs: 60_000 },
    'space:react': { max: 60, windowMs: 60_000 },
    'space:pin': { max: 20, windowMs: 60_000 },
    'space:end': { max: 10, windowMs: 60_000 },
    'safety:slowmode:space:set': { max: 20, windowMs: 60_000 },
    'safety:slowmode:music:set': { max: 20, windowMs: 60_000 },
    // Phone-as-controller (E3): input is a few events/second per held button
    'controller:host': { max: 10, windowMs: 60_000 },
    'controller:join': { max: 20, windowMs: 60_000 },
    'controller:input': { max: 400, windowMs: 10_000 },
    'party:create': { max: 10, windowMs: 60_000 },
    'party:invite': { max: 20, windowMs: 60_000 },
    'party:accept': { max: 20, windowMs: 60_000 },
    'party:leave': { max: 30, windowMs: 60_000 },
    'party:kick': { max: 20, windowMs: 60_000 },
    'party:transfer': { max: 20, windowMs: 60_000 },
    'party:queue': { max: 20, windowMs: 60_000 },

    // Keelsong: poses at 15 Hz with headroom for a burst after a stall; actions are key presses.
    'ks:join': { max: 20, windowMs: 60_000 },
    'ks:list': { max: 30, windowMs: 60_000 },
    'ks:pose': { max: 300, windowMs: 10_000 },
    'ks:act': { max: 80, windowMs: 10_000 },

    // Matchmaking (P2). Prefixed `queue:`, NOT `mm:` — Massive March already
    // owns `mm:` (see its block below, including its own `mm:join`), and the
    // socket server isolates games by event-name prefix alone. Two games
    // sharing one would each receive the other's traffic.
    'queue:join': { max: 20, windowMs: 60_000 },
    'queue:leave': { max: 30, windowMs: 60_000 },
    'queue:peek': { max: 60, windowMs: 60_000 },
    // Voice calls. ICE is chatty by nature — a single negotiation emits dozens
    // of candidates — so it gets a much higher ceiling than the lifecycle
    // events, which a human presses at most a few times a minute.
    'call:invite': { max: 20, windowMs: 60_000 },
    'call:accept': { max: 30, windowMs: 60_000 },
    'call:decline': { max: 30, windowMs: 60_000 },
    'call:cancel': { max: 30, windowMs: 60_000 },
    'call:hangup': { max: 30, windowMs: 60_000 },
    'call:signal': { max: 60, windowMs: 60_000 },
    'call:ice': { max: 600, windowMs: 60_000 },
    'call:mute': { max: 60, windowMs: 60_000 },
    // Group voice calls (`gcall:*`). Sized from the `call:*` rules above and
    // then multiplied where the mesh multiplies: a room of eight is seven peer
    // connections per participant, so one person joining trickles ICE seven
    // times over and renegotiates seven times over. The lifecycle events do not
    // scale that way — a human presses join once however many people are in the
    // room — so they keep the 1:1 numbers.
    //   signal: 60 (the 1:1 ceiling, per leg) × 7 legs = 420.
    //   ice:    1800, i.e. ~257 candidates per leg per minute. Not the literal
    //           600 × 7 = 4200, which as an ABUSE ceiling is far too generous:
    //           a real negotiation trickles tens of candidates per leg, and
    //           `mm:voice:signal` covers an eleven-peer mesh's signal AND ice
    //           in 900. 1800 leaves room for the whole room reconnecting after
    //           a network change without leaving a socket a usable flood pipe.
    'gcall:start': { max: 20, windowMs: 60_000 },
    'gcall:invite': { max: 20, windowMs: 60_000 },
    'gcall:join': { max: 30, windowMs: 60_000 },
    'gcall:decline': { max: 30, windowMs: 60_000 },
    'gcall:leave': { max: 30, windowMs: 60_000 },
    'gcall:end': { max: 20, windowMs: 60_000 },
    'gcall:signal': { max: 420, windowMs: 60_000 },
    'gcall:ice': { max: 1800, windowMs: 60_000 },
    // One broadcast per press, not one per leg — mute is a fact about a person.
    'gcall:state': { max: 60, windowMs: 60_000 },
    // Presence is pushed, not polled; this covers a client moving between
    // communities, plus a reconnect re-asking for each one it has on screen.
    'gcall:lookup': { max: 30, windowMs: 60_000 },
    // Studio live jam (F13): ops are whole-track replacements, ~10/s per member.
    'studio:jam:create': { max: 5, windowMs: 60_000 },
    'studio:jam:join': { max: 20, windowMs: 60_000 },
    'studio:jam:lock': { max: 120, windowMs: 60_000 },
    'studio:jam:unlock': { max: 120, windowMs: 60_000 },
    'studio:jam:track_set': { max: 600, windowMs: 60_000 },
    'studio:jam:track_remove': { max: 60, windowMs: 60_000 },
    'studio:jam:pattern_set': { max: 300, windowMs: 60_000 },
    'studio:jam:meta': { max: 60, windowMs: 60_000 },
    'rmhtype:room:create': { max: 3, windowMs: 60_000 },
    'rmhtype:room:join': { max: 10, windowMs: 60_000 },
    'rmhtype:room:chat': { max: 30, windowMs: 60_000 },
    'rmhtype:game:progress': { max: 600, windowMs: 60_000 },
    'rmhtype:game:start': { max: 10, windowMs: 60_000 },
    'rmhtype:solo:start': { max: 10, windowMs: 60_000 },
    // Not a wire event: a second bucket the solo:start handler charges only when
    // the request carries a topic, because that path costs a DeepSeek call while
    // a plain solo start costs an array lookup.
    'rmhtype:solo:ai': { max: 4, windowMs: 60_000 },
    // Not a wire event either: one ceiling on topic passages for the whole hub
    // process (charged under the key 'global'), so many accounts together cannot
    // run up the DeepSeek bill either.
    'rmhtype:solo:ai:global': { max: 60, windowMs: 60_000 },
    'rmhstudy:room:create': { max: 3, windowMs: 60_000 },
    'rmhstudy:room:join': { max: 10, windowMs: 60_000 },
    'rmhstudy:room:chat': { max: 30, windowMs: 60_000 },
    'rmhstudy:timer:start': { max: 10, windowMs: 60_000 },
    'rmhstudy:task:add': { max: 30, windowMs: 60_000 },
    'rmhstudy:chat:react': { max: 30, windowMs: 60_000 },
    // Each of these re-sends the whole room state to every member (broadcastRoomState).
    'rmhstudy:room:status': { max: 30, windowMs: 60_000 },
    'rmhstudy:room:settings': { max: 60, windowMs: 60_000 },
    'rmhstudy:task:toggle': { max: 60, windowMs: 60_000 },
    'rmhstudy:task:delete': { max: 60, windowMs: 60_000 },
    'rmhstudy:quiz:start': { max: 5, windowMs: 60_000 },
    'rmhstudy:quiz:answer': { max: 60, windowMs: 60_000 },
    'rmhstudy:quiz:stop': { max: 10, windowMs: 60_000 },
    'altair:lobby:create': { max: 3, windowMs: 60_000 },
    'altair:lobby:join': { max: 10, windowMs: 60_000 },
    'altair:lobby:browse': { max: 20, windowMs: 60_000 },
    'altair:lobby:update_settings': { max: 30, windowMs: 60_000 },
    'altair:class:select': { max: 60, windowMs: 60_000 },
    'altair:class:ready': { max: 60, windowMs: 60_000 },
    'altair:game:start': { max: 10, windowMs: 60_000 },
    'altair:lobby:chat': { max: 30, windowMs: 60_000 },
    // 20 Hz is exactly 1200/min, so the caps leave headroom for jitter.
    'altair:game:input': { max: 1500, windowMs: 60_000 },
    'altair:game:state_snapshot': { max: 1500, windowMs: 60_000 },
    'altair:game:end': { max: 5, windowMs: 60_000 },
    // A level-up is a few a minute per player; these were missing, so the events were silently dropped.
    'altair:game:level_up_choice': { max: 120, windowMs: 60_000 },
    'altair:game:level_up_offer': { max: 120, windowMs: 60_000 },
    'altair:game:ping': { max: 30, windowMs: 60_000 },
    'altair:game:quick_chat': { max: 20, windowMs: 60_000 },
    'bj:join_table': { max: 30, windowMs: 60_000 },
    'bj:leave_table': { max: 30, windowMs: 60_000 },
    'bj:place_bet': { max: 200, windowMs: 60_000 },
    'bj:hit': { max: 300, windowMs: 60_000 },
    'bj:stand': { max: 300, windowMs: 60_000 },
    'bj:double_down': { max: 200, windowMs: 60_000 },
    'bacc:create_room': { max: 15, windowMs: 60_000 },
    'bacc:join_room': { max: 30, windowMs: 60_000 },
    'bacc:place_bet': { max: 300, windowMs: 60_000 },
    'rl:create_room': { max: 15, windowMs: 60_000 },
    'rl:join_room': { max: 30, windowMs: 60_000 },
    'rl:place_bet': { max: 300, windowMs: 60_000 },
    'rl:clear_bets': { max: 200, windowMs: 60_000 },
    'lights-out:join': { max: 5, windowMs: 60_000 },
    'lights-out:ready': { max: 30, windowMs: 60_000 },
    'lights-out:start': { max: 10, windowMs: 60_000 },
    'lights-out:update': { max: 120, windowMs: 60_000 },
    'lights-out:leave': { max: 10, windowMs: 60_000 },
    'lights-out:return': { max: 10, windowMs: 60_000 },
    'holdem:list_rooms': { max: 60, windowMs: 60_000 },
    'holdem:create_room': { max: 15, windowMs: 60_000 },
    'holdem:join_room': { max: 30, windowMs: 60_000 },
    'holdem:leave_room': { max: 30, windowMs: 60_000 },
    'holdem:update_room': { max: 60, windowMs: 60_000 },
    'holdem:fold': { max: 300, windowMs: 60_000 },
    'holdem:check': { max: 300, windowMs: 60_000 },
    'holdem:call': { max: 300, windowMs: 60_000 },
    'holdem:raise': { max: 300, windowMs: 60_000 },
    'holdem:all_in': { max: 200, windowMs: 60_000 },
    'holdem:sit_in': { max: 60, windowMs: 60_000 },
    'holdem:sit_out': { max: 60, windowMs: 60_000 },
    'holdem:rebuy': { max: 60, windowMs: 60_000 },
    'holdem:show_cards': { max: 100, windowMs: 60_000 },
    // Slice It.
    //
    // These were originally sized against how often a *person* would press each
    // control, which is the wrong unit for a lobby: the settings panel is a
    // cluster of toggles, four difficulty buttons and a speed slider, and a
    // player configuring a match works through all of them in one sitting. A
    // single drag of the speed slider is ten `slice:mods` on its own. At the old
    // caps a host who opened the panel and actually used it ran out of budget
    // partway through and got "Slow down a moment" on every remaining press —
    // and because a rate-limited event answers with `S2C.ERROR`, that reads to
    // the player as the whole lobby being broken rather than one control.
    //
    // So the lobby-control events are now sized against a *burst* — the way the
    // panel is really used — not an average. They are all cheap in-memory
    // mutations followed by one room broadcast; the ones that read a song row
    // from the database (`song`, `nominate`, `queue`) stay lower than their
    // neighbours for that reason, but still well above a human working quickly.
    // `slice:score` remains the only genuinely high-frequency one — clients
    // publish on a ~500ms timer, so 480/min leaves headroom for a reconnect
    // burst without letting a socket flood the room.
    'slice:create': { max: 30, windowMs: 60_000 },
    'slice:join': { max: 60, windowMs: 60_000 },
    'slice:quickplay': { max: 40, windowMs: 60_000 },
    'slice:browse': { max: 120, windowMs: 60_000 },
    // Spectating is a join that takes no seat, so it gets a join's budget.
    'slice:spectate': { max: 60, windowMs: 60_000 },
    'slice:leave': { max: 60, windowMs: 60_000 },
    'slice:ready': { max: 240, windowMs: 60_000 },
    'slice:song': { max: 120, windowMs: 60_000 },
    // Teams (N2): picking a side is a toggle a player flips while making up
    // their mind, so it gets a modifier-sized budget; balancing is a host
    // control and a rarer one.
    'slice:team': { max: 240, windowMs: 60_000 },
    'slice:balance': { max: 120, windowMs: 60_000 },
    // Song voting (N7). One nomination per seat per ballot and one (changeable)
    // vote — but changing your mind is the point of a ballot, so the ceiling is
    // a flood guard, not a budget. `slice:nominate` reads a song row, which is
    // why it is the tighter of the two.
    'slice:nominate': { max: 120, windowMs: 60_000 },
    'slice:vote': { max: 240, windowMs: 60_000 },
    // The two the settings panel drives. `slice:mods` is the highest of the
    // lobby events because the speed slider emits one per step of a drag.
    'slice:settings': { max: 600, windowMs: 60_000 },
    'slice:mods': { max: 900, windowMs: 60_000 },
    'slice:start': { max: 60, windowMs: 60_000 },
    'slice:loaded': { max: 60, windowMs: 60_000 },
    'slice:score': { max: 480, windowMs: 60_000 },
    'slice:finish': { max: 60, windowMs: 60_000 },
    'slice:rematch': { max: 120, windowMs: 60_000 },
    'slice:chat': { max: 60, windowMs: 60_000 },
    'slice:kick': { max: 60, windowMs: 60_000 },
    // Attack mode (N4). Charges cap at 3 and are earned at combo milestones, so
    // the server's own tally is the real limit — this is the flood guard for a
    // client that spams the event without any, which costs a lookup per call.
    'slice:attack': { max: 240, windowMs: 60_000 },
    // The session queue (N8). `slice:queue` reads a song row, so it is the
    // tighter of the pair, exactly as `slice:nominate` is.
    'slice:queue': { max: 120, windowMs: 60_000 },
    'slice:unqueue': { max: 240, windowMs: 60_000 },
    // Rejoin (N12) is a join, and a client in a reconnect loop is the failure
    // mode this bounds.
    'slice:rejoin': { max: 60, windowMs: 60_000 },
    'dr:create': { max: 10, windowMs: 60_000 },
    'dr:join': { max: 30, windowMs: 60_000 },
    'dr:quickplay': { max: 20, windowMs: 60_000 },
    'dr:browse': { max: 30, windowMs: 60_000 },
    'dr:resume': { max: 10, windowMs: 60_000 },
    // Laundry Sort versus. `ls:score` is the only high-frequency one — clients
    // publish on a 400ms timer, so 200/min leaves headroom for a reconnect
    // burst without letting a socket flood the room.
    'ls:create': { max: 10, windowMs: 60_000 },
    'ls:join': { max: 30, windowMs: 60_000 },
    'ls:quickplay': { max: 20, windowMs: 60_000 },
    'ls:browse': { max: 30, windowMs: 60_000 },
    'ls:leave': { max: 30, windowMs: 60_000 },
    'ls:ready': { max: 60, windowMs: 60_000 },
    'ls:settings': { max: 60, windowMs: 60_000 },
    'ls:start': { max: 20, windowMs: 60_000 },
    'ls:kick': { max: 20, windowMs: 60_000 },
    'ls:score': { max: 240, windowMs: 60_000 },
    'ls:finish': { max: 20, windowMs: 60_000 },
    'ls:rematch': { max: 30, windowMs: 60_000 },
    'ls:ticket': { max: 20, windowMs: 60_000 },
    // Gabriel's Horn. Turn-based, so every one of these is a deliberate human
    // action a second or more apart — the caps are set well above a fast player
    // spamming a button through a laggy round, and nowhere near a flood.
    'gh:create': { max: 10, windowMs: 60_000 },
    'gh:join': { max: 30, windowMs: 60_000 },
    'gh:quickplay': { max: 20, windowMs: 60_000 },
    'gh:browse': { max: 30, windowMs: 60_000 },
    'gh:leave': { max: 30, windowMs: 60_000 },
    'gh:ready': { max: 60, windowMs: 60_000 },
    'gh:settings': { max: 60, windowMs: 60_000 },
    'gh:start': { max: 20, windowMs: 60_000 },
    'gh:kick': { max: 20, windowMs: 60_000 },
    'gh:add-bot': { max: 20, windowMs: 60_000 },
    'gh:remove-bot': { max: 20, windowMs: 60_000 },
    'gh:play': { max: 120, windowMs: 60_000 },
    'gh:roll': { max: 120, windowMs: 60_000 },
    'gh:claim': { max: 120, windowMs: 60_000 },
    'gh:call': { max: 120, windowMs: 60_000 },
    'gh:end': { max: 30, windowMs: 60_000 },
    'gh:pass': { max: 60, windowMs: 60_000 },
    'gh:chat': { max: 30, windowMs: 60_000 },
    'gh:rematch': { max: 30, windowMs: 60_000 },
    // House-rule amendments. Low, because each one is preceded by an AI call on
    // the web tier (which has its own `ai` limit) and because a table whose
    // rules change twenty times a minute is not a table.
    'gh:houseRules': { max: 20, windowMs: 60_000 },
    'gh:ticket': { max: 20, windowMs: 60_000 },
    // Vibes Discord Activity room (server/socket-server/handlers/vibe-room.ts).
    // `send` is the relay for multiplayer vibes; the rest are a person at a menu.
    'vibe:room:join': { max: 20, windowMs: 60_000 },
    'vibe:room:leave': { max: 30, windowMs: 60_000 },
    'vibe:room:select': { max: 30, windowMs: 60_000 },
    'vibe:room:away': { max: 60, windowMs: 60_000 },
    'vibe:room:active': { max: 60, windowMs: 60_000 },
    'vibe:room:send': { max: 120, windowMs: 10_000 },
    // RMH TF2 (docs/tf2-game.md). Every match runs in a browser; the hub lists
    // the P2P rooms, answers the browser's pings and keeps a host's door.
    'tf2:rooms:list': { max: 30, windowMs: 60_000 },
    'tf2:ping': { max: 240, windowMs: 60_000 },
    // The server browser's details pane: a click per room, plus its refresh.
    'tf2:room:details': { max: 60, windowMs: 60_000 },
    // A P2P host's door (lock, password): a person at a menu.
    'tf2:room:admin': { max: 30, windowMs: 60_000 },
    // Peer-to-peer play (docs/tf2-game.md "Peer-to-peer play"): the hub only
    // signals. `update` is the host's digest every couple of seconds. `admit`
    // and `signal` scale with members (a host answers up to 11 joins, each a
    // trickle of ICE candidates), like `gcall:ice`. `relay` is the fallback hot
    // path: a host relaying 4 members sends ~100 packets/s for each; the byte
    // budget per relayed member (32 KB/s, p2p/signal.ts) is the real limit.
    'tf2:p2p:host': { max: 6, windowMs: 60_000 },
    'tf2:p2p:update': { max: 90, windowMs: 60_000 },
    'tf2:p2p:close': { max: 10, windowMs: 60_000 },
    'tf2:p2p:join': { max: 20, windowMs: 60_000 },
    'tf2:p2p:leave': { max: 20, windowMs: 60_000 },
    'tf2:p2p:admit': { max: 120, windowMs: 60_000 },
    'tf2:p2p:kick': { max: 30, windowMs: 60_000 },
    'tf2:p2p:signal': { max: 600, windowMs: 60_000 },
    'tf2:p2p:relay:start': { max: 30, windowMs: 60_000 },
    'tf2:p2p:relay': { max: 30_000, windowMs: 60_000 },
    // Host migration: the host names its successor when the best candidate changes (a few a minute).
    'tf2:p2p:successor': { max: 30, windowMs: 60_000 },
    // Balatro multiplayer (docs/balatro-mp.md; contract features/balatro/engine/net/events.ts):
    // the hub signals, relays as a fallback and keeps the seat directory.
    // `host` includes resumes after a socket blip. `admit`, `signal` and
    // `state` scale with a 16-seat lobby (a host answers 15 players and 8
    // spectators, each a trickle of ICE candidates, and re-admits everyone on a
    // migration; `state` follows every lobby change). `relay` is the fallback
    // hot path — a host relaying several members' pings and messages; the byte
    // budget per relayed member (8 KB/s, BALATRO_RELAY_LIMITS) is the real limit.
    'balatro:p2p:host': { max: 10, windowMs: 60_000 },
    'balatro:p2p:join': { max: 20, windowMs: 60_000 },
    'balatro:p2p:admit': { max: 240, windowMs: 60_000 },
    'balatro:p2p:signal': { max: 1200, windowMs: 60_000 },
    'balatro:p2p:relay:start': { max: 20, windowMs: 60_000 },
    'balatro:p2p:relay': { max: 12_000, windowMs: 60_000 },
    'balatro:p2p:state': { max: 240, windowMs: 60_000 },
    'balatro:p2p:kick': { max: 30, windowMs: 60_000 },
    'balatro:p2p:forfeit-seat': { max: 60, windowMs: 60_000 },
    'balatro:p2p:leave': { max: 20, windowMs: 60_000 },
    'balatro:p2p:close': { max: 10, windowMs: 60_000 },
    'balatro:seat:query': { max: 30, windowMs: 60_000 },
    // HUD-24 late results: one report per finished run (host), one ask per page connect.
    'balatro:match:result': { max: 10, windowMs: 60_000 },
    'balatro:match:pending': { max: 20, windowMs: 60_000 },
    // Matchmaking, party, invites, spectate list (WS12; server/queue.ts).
    'balatro:queue:join': { max: 20, windowMs: 60_000 },
    'balatro:queue:leave': { max: 30, windowMs: 60_000 },
    'balatro:party:queue': { max: 10, windowMs: 60_000 },
    'balatro:invite': { max: 20, windowMs: 60_000 },
    'balatro:spectate:list': { max: 30, windowMs: 60_000 },
    // Find Game's live counts (A12): Lua polls every 5 s while the page is open (12/min).
    'balatro:queue:counts': { max: 30, windowMs: 60_000 },
    // Hearthworks multiplayer (features/hearthworks/engine/net/events.ts): the hub signals, lists rooms, relays as a
    // fallback and promotes a successor; the world itself runs in the host's browser. `admit` and `signal`
    // scale with an 8-player room (a host answers 7 joins, each a trickle of ICE candidates, and
    // re-admits everyone on a migration). `relay` is the fallback hot path — the byte budget per relayed
    // member (48 KB/s, HW_RELAY_LIMITS) is the real limit.
    'hearthworks:p2p:host': { max: 10, windowMs: 60_000 },
    'hearthworks:p2p:list': { max: 30, windowMs: 60_000 },
    'hearthworks:p2p:join': { max: 20, windowMs: 60_000 },
    'hearthworks:p2p:admit': { max: 120, windowMs: 60_000 },
    'hearthworks:p2p:signal': { max: 900, windowMs: 60_000 },
    'hearthworks:p2p:relay:start': { max: 20, windowMs: 60_000 },
    'hearthworks:p2p:relay': { max: 12_000, windowMs: 60_000 },
    'hearthworks:p2p:successor': { max: 60, windowMs: 60_000 },
    'hearthworks:p2p:kick': { max: 30, windowMs: 60_000 },
    'hearthworks:p2p:leave': { max: 20, windowMs: 60_000 },
    'hearthworks:p2p:host-silent': { max: 6, windowMs: 60_000 },
    // ─── High-frequency relay / movement events ───
    // Movement + per-frame update events were previously unmetered (the rate
    // limiter returns true for events with no rule), so a single socket could
    // flood the relay path unbounded. Caps are deliberately generous — well
    // above any plausible legitimate client send rate — so they bound abuse
    // without dropping real gameplay traffic. Only wired where the handler
    // actually calls checkRateLimit (rfs:move, ndw:playerUpdate).
    'rfs:move': { max: 2400, windowMs: 60_000 },
    'ndw:playerUpdate': { max: 3600, windowMs: 60_000 },
    'ndw:scoreUpdate': { max: 1200, windowMs: 60_000 },
    // GlobeSet. Lobby/lifecycle events are the same small, deliberate budget
    // every other lobby game gets. `globeset:submit` is the hot path — a
    // player submits ~20 times over a race plus misses, so it gets a
    // generous ceiling rather than the lobby-control budget.
    'globeset:create': { max: 10, windowMs: 60_000 },
    'globeset:join': { max: 30, windowMs: 60_000 },
    'globeset:quickplay': { max: 20, windowMs: 60_000 },
    'globeset:browse': { max: 30, windowMs: 60_000 },
    'globeset:leave': { max: 30, windowMs: 60_000 },
    'globeset:ready': { max: 60, windowMs: 60_000 },
    'globeset:settings': { max: 60, windowMs: 60_000 },
    'globeset:start': { max: 20, windowMs: 60_000 },
    'globeset:rematch': { max: 30, windowMs: 60_000 },
    'globeset:ticket': { max: 20, windowMs: 60_000 },
    'globeset:submit': { max: 400, windowMs: 60_000 },
    'globeset:forfeit': { max: 10, windowMs: 60_000 },
  } as Record<string, { max: number; windowMs: number }>,

  // ─── Shutdown ───
  SHUTDOWN_TIMEOUT_MS: envInt('SOCKET_SHUTDOWN_TIMEOUT', 10_000),

  // ─── Database ───
  DATABASE_URL: envString('DATABASE_URL', ''),

  // ─── Discord Activity auth ───
  //
  // The *same* application id `lib/api/routes/discord.token.server.ts` exchanges codes
  // for. The hub needs only the id, never the secret: the code→token exchange
  // (the one operation that requires the secret) happens on the web tier, and
  // the hub only ever *verifies* an already-issued token. Leaving this unset
  // disables the Discord auth path entirely rather than accepting tokens the
  // hub cannot check the audience of — see `softAuthMiddleware`.
  DISCORD_ACTIVITY_CLIENT_ID: envString('DISCORD_ACTIVITY_CLIENT_ID', ''),
  // The Activity application's bot token (also read by the jobs worker's bot). Used only to ask
  // Discord who is in an Activity instance (`GET /applications/{id}/activity-instances/{id}`), so a
  // socket can join only an instance it is in. Unset: that check is skipped (dev keeps working).
  DISCORD_ACTIVITY_BOT_TOKEN: envString('DISCORD_ACTIVITY_BOT_TOKEN', ''),

  // ─── Disconnect Grace Period ───
  DISCONNECT_GRACE_PERIOD_MS: envInt('SOCKET_GRACE_MS', 120_000),
} as const;
