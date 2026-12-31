# The RMHTube hub in Rust

`web-rs/crates/tube` (`rmh-tube`) is [`server/rmhtube`](../server/CLAUDE.md) again: the same port, path, health route,
Engine.IO and Socket.IO messages to the same client, limits, schemas, database writes, Redis channels and flush on the way
down. **It is on**: compose starts it, and Node's hub is the way back.

## Switching

To return to Node, in the env file:

```sh
RMHTUBE_COMMAND="node dist-server/server/rmhtube/index.cjs"
```

then `docker compose up -d rmhtube`. Take the line out and run it again to return to Rust. Neither needs a new image.
Rooms are read back from the database on either side. What lives only in the hub's memory (bans, invites, votes, pins,
party points, slow mode) is lost on the switch, as on any restart of Node's.

The binary refuses to start, saying why, where it could not be as strict as Node's: `CORS_ORIGIN` or `DATABASE_URL`
unset, a TLS setting it cannot follow (below), or `REALTIME_REDIS_ADAPTER=1` (it has no Redis adapter, so a second
replica is Node's alone).

## TLS

An address is read as Node's libraries read it (`tls.rs`), and the chain and host name are always verified.

| Address                                                      | What is spoken                            |
| ------------------------------------------------------------ | ----------------------------------------- |
| `sslmode=prefer`, `require`, `verify-ca`, `verify-full`      | TLS, verified in full (as `pg` 8 does)    |
| `sslrootcert=<file>`                                         | TLS, and that file is the only trust      |
| `ssl=true` or `1`; `PGSSLMODE` when the address says nothing | TLS                                       |
| `sslmode=disable`, `ssl=0`, nothing                          | none                                      |
| `rediss://`                                                  | TLS, verified in full (as `ioredis` does) |

The public roots are Mozilla's, as Node's are, and `NODE_EXTRA_CA_CERTS` adds to them. It refuses to start on
`no-verify`, any other `sslmode` or `ssl` value (`ssl=false` turns TLS **on** in `pg`), `sslcert`, `sslkey`,
`sslnegotiation`, `uselibpqcompat`, a `host` or `port` in the query of a TLS address, a `tls` query or a query on
`rediss://`, and a CA file holding anything but self-signed CA certificates with no path length or extended key usage.

One thing Node accepts and this does not: a server whose certificate is itself the self-signed CA. Sign the server's
certificate with the CA.

It reads the same variables as Node's (`server/rmhtube/config.ts`, `SOCKET_PROTOCOL_STRICT`, `INTERNAL_METRICS_TOKEN`,
`LOG_LEVEL`). Its one database pool has the size of Node's two (`SERVER_DB_POOL_SIZE` + `AUTH_DB_POOL_SIZE`), so
[the connection budget](../scripts/db-connection-budget.mjs) holds. No statement is prepared, so PgBouncer is fine.

## A change goes to both

While Node's hub is kept, a change to `server/rmhtube`, or to what it imports from `lib/rmhtube`, `server/shared`
and `lib/safety`, has to be made in the crate too. Where each is:

| TypeScript                                                       | Rust (`web-rs/crates/tube/src`)        |
| ---------------------------------------------------------------- | -------------------------------------- |
| `index.ts`, `auth.ts`, `shared/session-auth.ts`, `protocol.ts`   | `hub.rs`, `auth.rs`                    |
| socket.io itself                                                 | `sio.rs`, `server.rs`                  |
| `lib/rmhtube/schemas.ts`, `party.ts` schemas                     | `schema.rs`                            |
| `config.ts`, `rate-limit.ts`, `room-password.ts`                 | `config.rs`, `pure/limit.rs`           |
| `room-manager.ts`, `reconnection.ts`                             | `rooms.rs`, `store.rs`                 |
| `media-queue.ts`, `sync-engine.ts`, `chat-handler.ts`            | `queue.rs`, `playback.rs`, `chat.rs`   |
| `party-handler.ts`, `subtitle-handler.ts`, `stats-recorder.ts`   | `party.rs`, `subtitles.rs`, `stats.rs` |
| `media.ts`, `sync-math.ts`, `bingo.ts`, `playlist-queue.ts`, ... | `pure/`                                |
| `probe.server.ts`, `lib/ssrf-guard.server.ts`                    | `probe.rs`, `ssrf.rs`                  |

## Where it differs, on purpose

Each is the stricter of the two.

- **A member banned or kicked while disconnected** is not put back into the room's broadcasts by connection state
  recovery. Node restores the socket's rooms as they were, so such a member hears the room's chat again.
- Recovery is only for the member who held the socket, and missed messages are sent after the session is checked.
- The password guard and the invite limit count over their whole window. Node's sweep forgets a counter after two
  minutes, so five guesses come back every two minutes and not every five.
- A chat line, a probed link or a playlist that the database or the host answered late is dropped when the member has
  left the room in the meantime, and the host's "members may not queue" is looked at again after a probe.
- A link to a port browsers refuse, or with a name and password in it, is not probed (Node's `fetch` refuses both too).
- Writes nothing waits for are made one after another, in the order they were asked for.

Two more that are not about strictness: text cut inside an emoji holds `U+FFFD` where JavaScript holds half a surrogate
pair (the database stores `U+FFFD` for both), and `/internal/metrics` reports counters and gauges only.

## Checking it

```sh
cd web-rs && cargo test -p site-tube && cargo build -p site-tube
pnpm exec tsx scripts/web-rs/tube-traces.ts          # the pure rules and every schema, beside the TypeScript
pnpm exec tsx testing/integration/rust-tube/compare.ts   # both hubs, the same events, what each sends and writes
```

The second needs `DATABASE_URL` and `REDIS_URL`, and a database of its own: it deletes every watch room in it. It does
not run in CI. Neither does `cargo test -p site-tube real_servers -- --ignored`, which connects to a Postgres and a
Redis that speak TLS (its variables are beside it in `tls.rs`).

Not covered by either: a probe of a real host (the guard refuses every local address, so only its refusals and its HTTP
client are tested), a probe over TLS, a run under load, and the hub behind Apache.
