# The Source engine in Rust

The crates that the Source-engine games share: TF2 first ([tf2-game.md](tf2-game.md) says what the engine is and what
it follows), then Half-Life 2, Portal and CS:GO. The TypeScript in `lib/tf2-game` is what they are ported from.

```
web-rs/crates/
  source-formats/   math, Valve formats and the data they give    depends on libm
  source-sim/       the simulation, server and client alike       depends on formats
  source-render/    what is drawn                                 depends on formats, sim
  source-client/    the player's side                             depends on formats, sim, render
```

Nothing points back. A native game server links `source-sim` and `source-formats`, and neither of them may take a
browser crate. All four check for `wasm32-unknown-unknown` and natively.

## Who owns what

| Module                                                                                   | From                            | Owner |
| ---------------------------------------------------------------------------------------- | ------------------------------- | ----- |
| `source_formats::{binary,bsp,displacement,keyvalues,lzma,zip,vpk,vtf,vmt,mdl,phy,model}` | `formats/`                      | tf2-a |
| `source_formats::fs`                                                                     | `GameFileSystem`                | tf2-a |
| `source_formats::math`                                                                   | `core/vec.ts` (ported)          | tf2-a |
| `source_sim::collision`                                                                  | `core/types.ts`, `world/`       | tf2-a |
| `source_sim::{constants,types,random}`                                                   | `core/` (ported)                | both  |
| `source_sim::events`                                                                     | `sim/events.ts`                 | tf2-b |
| `source_sim::{game,net}`                                                                 | `sim/`, `data/`, `net/`         | tf2-b |
| a server binary, in a crate of its own                                                   | `server/`, `socket-server/tf2/` | tf2-b |
| `source_render` (with `particles`)                                                       | `render/`                       | tf2-a |
| `source_client::audio`                                                                   | `audio/`                        | tf2-a |
| the rest of `source_client`                                                              | `client/`, `console/`, `bots/`  | tf2-c |

A module marked "To be written" is a place kept for its owner. In a file that two batches share, add; do not reshape
what another reads without saying so.

## The types between the parts

- **Math** (`source_sim::{Vec3, QAngle}`, `math::*`): `f64`, Source units, Z up, angles in degrees as pitch, yaw, roll.
- **Map**: `bsp::BspFile`, struct-of-arrays as the TypeScript has it; `keyvalues::BspEntity` for the entity lump.
- **Files**: everything reads through `fs::AssetSource` (synchronous). A server uses `DirSource` or a VPK; the browser
  fetches first and fills a `MemorySource`.
- **Traces**: movement, weapons and bots take `&dyn collision::CollisionWorld`; the game takes the map as
  `collision::MapWorld` (which moves brush entities) and adds the entities' boxes in its own `CollisionWorld`.
  Contents and masks are `u32`, entity ids `i32` (`NO_ENTITY`, `WORLD_ENTITY`).
- **Input**: `types::UserCmd`.
- **Out of a tick**: `events::SimEvent`. `SoundEvent` and `EffectEvent` are whole; the other kinds of `sim/events.ts`
  are added with the game, as variants.
- **To the screen**: `source_client::GameFeed` fills a `source_render::scene::Scene`, which a `Renderer` draws. The
  feed is either prediction over the network or a world run in the page. The renderer never sees the game world.
- **Sound**: the mixer in `source_client::audio` decides `Voice`s; an `AudioBackend` plays them.

Drawing goes on `web-rs/games/gl`: `source-render` makes a map into a `gl::Scene`, which builds and tests without a
browser, and a `gl::Renderer` in the page puts it on a canvas.

## Equal to the TypeScript

- Call `math::js` for `sin`, `cos`, `tan`, `atan2`, `round`, `min`, `max`, `sign`, `hypot`, `| 0` and `fround`, never
  the `f64` methods. Keep the order of the operations.
- `sin`, `cos`, `atan2`, `hypot` and the random streams give the TypeScript's bits. `sin` and `cos` are fdlibm's, as
  V8's are (`source-formats/src/math/fdlibm.rs`; `tests/trig.rs` compares 200,000 arguments with Node); the crate
  `libm`'s are not the same, so do not call them.
- Tests compare with numbers recorded from the TypeScript under Node (`crates/source-*/tests/`).

```bash
cd web-rs && cargo test -p source-formats -p source-sim -p source-render -p source-client
```

A test that needs real game files reads a Steam install from `TF2_ROOT` and skips without it, as
`vitest.tf2.config.ts`'s do. No game content is committed.

## The game: what is written (tf2-b)

| Written, and compared with the TypeScript on recorded inputs                                        | Not yet written                                                         |
| --------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------- |
| `game::movement` (movement and class speeds), `game::conditions`                                    | weapons, projectiles, buildings, items and loadouts                     |
| `game::rules` (the round state machine and respawn waves), `game::damage_push`, `game::damage_info` | the damage pipeline, players, the entity world, map entities and I/O    |
| `net::{bitbuf,usercmd_codec,event_codec,protocol,schema,snapshot,string_table}`                     | game modes and objectives, world capture, prediction, the game data     |
| `net::clock`                                                                                        | the server's match host and runner, lag compensation, the server binary |

Until the right column is written, matches run on the TypeScript; nothing switches to Rust.

`sim::events` is not yet `events::SimEvent`'s variants: the codec takes `net::event_codec::WireEvent`, a type and
its keys in the order written, which is what the bytes are made of.

The recordings are made by `crates/source-sim/traces/*.ts` and committed under `tests/fixtures/`. After a change to
the TypeScript they cover, record again (`crates/source-sim/traces/run.sh movement`, and `net`, `rules`,
`gen-schema`, which writes `src/net/schema_tables.rs`) and mend the Rust until the tests pass.
