# Hosted worlds and Sign in with RMH Studios

How a game signs players in with their RMH Studios account, and how its worlds stay open without a server of their own.
First user: [Industrial Messiah](https://github.com/rmhstudios/industrial-messiah). This page is the contract between
the site and a game. Change both sides together.

## Who does what

| Part     | Where                               | Job                                                                                     |
| -------- | ----------------------------------- | --------------------------------------------------------------------------------------- |
| Accounts | `lib/auth/oauth-provider.server.ts` | OAuth 2.1 authorization server at `/api/auth/oauth2/*`                                  |
| Worlds   | `lib/worlds/`, `/api/worlds/*`      | The list, join codes, passwords, who hosts now, the saves                               |
| Crossing | `web-rs/crates/crossing`, UDP 24600 | Carries the packets between host and guests, so that no player learns another's address |
| The game | its own repo                        | Runs the world on the machine of whoever hosts                                          |

A world runs only while somebody is in it. The site keeps its last save and decides who hosts. The first player in
becomes the host, everybody after that joins them, and when the host leaves another player takes over. The site and the
crossing never run a world: the host's machine is the authority for all that happens in it.

**No player ever gets another's address**, before or after the right code and password. All packets go through the
crossing, and neither it nor the site says where the other side is.

## Sign in

Authorization code with PKCE (S256), public client, no secret. The game listens on
`http://127.0.0.1:<any free port>/callback` and opens the system browser (RFC 8252).

- Authorize:
  `GET /api/auth/oauth2/authorize?response_type=code&client_id=industrial-messiah&redirect_uri=…&scope=openid profile offline_access worlds&state=…&code_challenge=…&code_challenge_method=S256`
- Token: `POST /api/auth/oauth2/token` (form encoded), `grant_type=authorization_code` with `code`, `redirect_uri`,
  `client_id`, `code_verifier`; or `grant_type=refresh_token` with `refresh_token`, `client_id`. A refresh token is
  replaced on every use: store the new one before using the access token.
- Revoke: `POST /api/auth/oauth2/revoke` with `token`, `client_id`.
- API calls carry `Authorization: Bearer <access token>`. 401 means refresh once, then sign in again.
- An access token lasts an hour and a refresh token 60 days. A refresh token sent a second time within 30 s is answered
  again, for a game whose first answer was lost.

The endpoints exist only where `BETTER_AUTH_URL` is set.

## Worlds API

JSON in and out, except the save. Errors are `{ "error": "<text for a player>", "code": "<one of the codes below>" }`.
All need a bearer token with the scope `worlds`, or the site's own session. Only `code/$code` answers without either.
`World` never holds an address, and a join code is only in what the owner and members get:

```ts
type World = {
  id: string;
  game: string; // the `client_id` it signs in with
  name: string;
  owner: { id: string; name: string; handle: string | null };
  visibility: 'public' | 'unlisted';
  locked: boolean; // locked: has a password
  running: boolean;
  players: number;
  maxPlayers: number; // players: 0 when nobody is in it
  version: string | null; // of the running game, else of the last save
  playedSeconds: number;
  lastPlayedAt: string | null;
  createdAt: string;
  mine: boolean;
  member: boolean;
  code?: string; // code: "ABCD-EFGH", for owner and members
};
```

| Call                                                        | Body or query                                                                 | Answer                                                                                                                                                                                                   |
| ----------------------------------------------------------- | ----------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `GET /api/worlds/me`                                        |                                                                               | `{ user: { id, name, handle, who } }`. `who`: 16 hex letters, the same person in every world                                                                                                             |
| `GET /api/worlds`                                           | `game`, `q?`, `cursor?`                                                       | `{ worlds: World[], nextCursor }`: public ones played in the last 60 days, running first, 40 at a time                                                                                                   |
| `GET /api/worlds/mine`                                      | `game`                                                                        | `{ worlds: World[] }`: own, then those one is a member of                                                                                                                                                |
| `POST /api/worlds`                                          | `{ game, name, visibility, password?, maxPlayers }`                           | `{ world }`                                                                                                                                                                                              |
| `GET /api/worlds/code/$code`                                |                                                                               | `{ world }`                                                                                                                                                                                              |
| `POST /api/worlds/enter`                                    | `{ code, password? }`                                                         | `{ world }`: become a member without playing. The invite page does this                                                                                                                                  |
| `POST /api/worlds/join`                                     | `{ game, id or code, password?, version, build, format, lost? }`              | `Join`, below                                                                                                                                                                                            |
| `PATCH /api/worlds/$id`                                     | `{ name?, visibility?, password?, newCode? }`, `password: null` takes it away | `{ world }`, owner only                                                                                                                                                                                  |
| `DELETE /api/worlds/$id`                                    |                                                                               | `{ ok }`, owner or a site admin                                                                                                                                                                          |
| `POST /api/worlds/$id/leave`                                |                                                                               | `{ ok }`: no longer a member                                                                                                                                                                             |
| `POST /api/worlds/$id/ban`                                  | `{ userId, banned }`                                                          | `{ ok }`, owner only                                                                                                                                                                                     |
| `POST /api/worlds/$id/beat`                                 | `{ epoch, players: userId[], seconds }`                                       | `{ ok, banned: userId[], crossing }`                                                                                                                                                                     |
| `PUT /api/worlds/$id/save?epoch=N`                          | the bytes, at most 16 MB                                                      | `{ ok, saveId }`                                                                                                                                                                                         |
| `GET /api/worlds/$id/save?epoch=N`                          |                                                                               | the bytes. The host, or without `epoch` the owner and every member. 204 for a new world                                                                                                                  |
| `GET /api/worlds/$id/saves`, `POST /api/worlds/$id/restore` | `{ saveId }`                                                                  | `{ saves: { id, createdAt, playedSeconds, size, version, by }[] }`, newest first, closer together the newer they are, and going back to one (`{ ok }`). Owner only, `restore` only while nobody is in it |
| `POST /api/worlds/$id/pass`                                 | `{ epoch, to: userId }`                                                       | `{ ok }`: only `to` can take over during the next 30 s                                                                                                                                                   |
| `POST /api/worlds/$id/rest`                                 | `{ epoch }`                                                                   | `{ ok }`: the host is out and nobody took over                                                                                                                                                           |

```ts
type Join =
  | { role: 'host'; world: World; epoch: number; hostKey: string; hasSave: boolean; crossing: Crossing | null }
  | { role: 'guest'; world: World; epoch: number; ticket: string; crossing: Crossing | null }
  | { role: 'wait'; world: World; retryMs: number }; // it is changing hands just now
type Crossing = { host: string; port: number; token: string }; // token: base64url
```

A 429 from the site's own limits has no `code`. Read the status. Codes: `sign_in`, `not_found`, `password_needed`,
`wrong_password`, `full`, `banned`, `other_build`, `newer_save`, `not_host` (the epoch is over: stop hosting),
`too_many`, `bad_input`.

**Who may join.** A public world by `id`, any world by `code`. With a password, that too. Whoever got in is a member and
needs neither again until the password changes. A person has ten guesses at a world's password in ten minutes, and
everybody together 200; then `too_many`. An invite link is `https://rmhstudios.com/join/ABCD-EFGH` in every game: the
code says which world, and the world which game. The page and its preview take that game's name, picture and download
from `lib/worlds/games.ts`, where a new game gets its row. `/im/join/…` in older invites leads there too.

**Shut out.** `ban` takes the id of anybody with an account, also of somebody who has left the world or was never in it.

**Who may take a copy.** The owner and every member who could go in just now. Somebody who was shut out reads `banned`,
and one who has not given a changed password yet `password_needed`. Any member may host and has the whole save then, so
a copy shows them nothing new. Only the owner sees older saves.

**Who hosts.** One host holds the lease, numbered by `epoch`. `beat` every 10 s renews it for 30 s. `join` answers
`host` when no lease is held, with an epoch one higher. Everything a host writes names its epoch, and an old one gets
409 `not_host`. So two hosts can never both save. `pass` keeps the lease for one named player, whose next `join` answers
`host`.

**`crossing`** is `null` where none is configured. Then nobody can join a world that somebody else hosts, and the game
says so.

**`ticket`** proves to the host who is there, without asking the site. `base64url(payload) + "." + base64url(mac)`,
payload is the JSON `{ w: worldId, e: epoch, u: userId, i: who, n: name, x: expiry in unix seconds }`, and `mac` is
HMAC-SHA256 of the base64url payload text with `hostKey` (its UTF-8 bytes) as key. The host checks mac, world, epoch and
expiry. It lasts two minutes.

## Who is turned away

Every refusal with a code from the worlds, harbour and [cloud save](cloud-saves.md) APIs is counted by API, code and
game version (`lib/perf/refusals.server.ts`), and `/admin/performance?tab=processes` shows the sums. No person, world,
address or token is counted. The counts live in each web process and start anew with a deploy.

The version comes from the User-Agent, which a game sends as `IndustrialMessiah/0.6.3`. Godot's own (`GodotEngine/…`,
the releases before that) counts as `older`, a browser as `site`, anything else as `other`. The header proves nothing,
so a process counts the first five numbered versions it hears of and the rest as `other`. A 429 of the site's own limits
has no code and is not counted here.

## Crossing

UDP. Every packet to it starts with the four bytes `RMHX`, then one byte for the kind. Anything else on a line's port is
game traffic and is passed on unread. Integers are big endian, tokens are their base64url text as ASCII.

A **line** is one guest and one host. It has a UDP port of its own on the crossing (24601 to 25000), so that the host
sees every guest under another address, as it would without a crossing.

| From, to                          | Packet after `RMHX` | When                                                                                   |
| --------------------------------- | ------------------- | -------------------------------------------------------------------------------------- |
| host's control socket, main port  | `H` + token         | every second until the first `h`, then every 5 s                                       |
| main port, host's control socket  | `h`                 | answer                                                                                 |
| guest's socket, main port         | `G` + token         | every 500 ms until `g` or `w`                                                          |
| main port, guest                  | `g` + u16 line port | the line is there                                                                      |
| main port, guest                  | `w`                 | the host has not called yet or no line is free, ask again                              |
| main port, host's control socket  | `l` + u16 line port | every 500 ms until `L`, at most ten times                                              |
| host's control socket, main port  | `L` + u16 line port | heard                                                                                  |
| host's **game socket**, line port | `B` + token         | three times on `l`, then every 15 s while the guest is there, and after 2 s of silence |
| guest's socket, line port         | `B` + token         | three times before it connects, and after 2 s of silence                               |

After both `B` the crossing passes everything else on that port from one side to the other.

A player's address may change in the middle of a game (Wi-Fi to cable, a VPN, a router that binds anew). So a side that
has heard nothing for 2 s sends `B` again, once a second, from its game socket. The crossing then takes the new address,
and a pass that has run out still counts on a line it has opened, once nothing has come from the old address for 1 s.

A guest sends `G` and `B` from a plain UDP socket, closes it and gives its game socket the **same local port**, so the
router keeps the address. A line closes after 60 s without a packet. Tokens are `base64url(payload).base64url(mac)` as
above, payload `{ w, e, u, r: 'host' | 'guest', x }`, signed with the key `CROSSING_SECRET`, which only the site and the
crossing know. Where it is unset, the site and `deploy.sh` both derive it from `BETTER_AUTH_SECRET`. A guest's token
lasts two minutes, a host's seven days. After that it opens nothing and `H` and `G` are refused. Only `B` on a line that
the same side opened in time is still taken, for as long as that line lives, and it does not keep the line from closing.
Every answer to `beat` brings the host a new token in `crossing`. It calls with the newest, so it can host for as long as
it likes.

In production it runs once `CROSSING_HOST` is set and its ports are open
([enabling the crossing](../deploy/README.md#enabling-the-crossing-hosted-worlds)). `pnpm crossing:dev` runs it on your
own computer.

### Its numbers

Hosts, lines, free lines, bytes, packets and dropped packets. `rmh-crossing health` reads them on the machine. The jobs
worker asks once a minute over the main port (`lib/ops/crossing.server.ts`, at `host.docker.internal` unless
`CROSSING_INTERNAL_HOST` says otherwise), keeps them in the metrics history and `/admin/alarms` draws them. Alarms
[M04](runbooks/oncall/M04.md) and [M05](runbooks/oncall/M05.md) watch the free lines and the dropped packets.

| Packet after `RMHX`            | Answer                                                                 |
| ------------------------------ | ---------------------------------------------------------------------- |
| `S` + 8 bytes of nonce + token | `s` + the nonce + six u64: hosts, lines, free, bytes, packets, dropped |

The token is `{ w: '', e: 0, u: '', r: 'stats', x }`, signed with the crossing's key and good for a minute. The crossing
answers only an address on a private network or its own machine, and everything else gets silence.

## What must hold

Whoever changes sign-in, worlds or harbours keeps to this:

- Every route checks that the caller is the owner, the host of this epoch or a member, on the server and for each call.
  An id in the path proves nothing.
- Everything a person can create has a largest number and a largest size, per person and per world.
- Shutting somebody out holds for people who have left or never were in, and a changed password ends every sign-in,
  those of games too.
- Passwords of worlds, tickets and tokens never go into a log or an address.
- No answer and no message names the address of another player.
- A new rule brings an integration test that is refused without it.

## Limits

Three worlds per person and game, 32 places, 16 MB for a save and 64 MB for the saves of one world (the oldest go
first). A world's `seconds` in `beat` is all the time it has been played, not only this session. The crossing passes on
1 MB/s per line and 25 MB/s in all, for 400 guests at once. Deleting an account deletes the worlds it owns, for
everybody.

## Changing hosts

1. The host picks the guest with the best line, stops the world's clock, and calls `pass`.
2. It sends that guest the whole world over the line they already have, with where everybody stands and what they carry.
   It also puts the save on the site.
3. The guest calls `join`, gets `host` with the next epoch, opens its own socket and tells the old host, who tells
   everybody.
4. Everybody else calls `join`, gets a new `ticket`, and connects to the new host. The old host closes once they have
   gone.

A guest that hears nothing for 8 s calls `join`. Often only its own line broke, so it first asks without `lost` and, if
the same host still has the world, tries one new line to it for 5 s. Meanwhile, and after that, it asks with
`lost: <the epoch it was in>`, for the host may have crashed. The site answers `wait` while that host was heard in the
last 13 s, and gives the world to the first who asks after that. Without `lost` the lease runs out 30 s after the last
`beat`. A guest that has asked with `lost` for 20 s and still reads `wait` asks without it: the host is alive. The new
host opens the last save on the site, which is at most a minute old.

## Add a game

1. A row in `OAUTH_APPS` (`lib/auth/oauth-clients.ts`): its client id, its redirect address and its scopes. A game that
   people install is `native`.
2. Its id in `WORLD_GAMES` and in `worldGame` (`lib/worlds/schema.ts`).
3. An invite page with a prefix of its own, as `app/routes/im.join_.$code.tsx` is for Industrial Messiah.

`lib/worlds/__tests__/` covers the rules and the tickets, `web-rs/crates/crossing/src/crossing/tests.rs` the crossing.
