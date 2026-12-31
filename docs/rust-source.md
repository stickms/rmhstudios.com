# The Source engine in Rust

The crates that the Source-engine games share: TF2 first ([tf2-game.md](tf2-game.md) says what the engine is and what
it follows), then Half-Life 2, Portal and CS:GO. The TypeScript in `lib/tf2-game` is what they are ported from.

```
web-rs/crates/
  source-formats/   math, Valve formats and the data they give    depends on libm
  source-sim/       the simulation, server and client alike       depends on formats
  source-render/    what is drawn                                 depends on formats, sim
  source-client/    the player's side                             depends on formats, sim, render
  source-cs/        CS:GO's rules, on the shared world            depends on formats, sim
```

Nothing points back. A native game server links `source-sim` and `source-formats`, and neither of them may take a
browser crate. All four check for `wasm32-unknown-unknown` and natively.

## Who owns what

| Module                                                                                   | From                           | Owner |
| ---------------------------------------------------------------------------------------- | ------------------------------ | ----- |
| `source_formats::{binary,bsp,displacement,keyvalues,lzma,zip,vpk,vtf,vmt,mdl,phy,model}` | `formats/`                     | tf2-a |
| `source_formats::fs`                                                                     | `GameFileSystem`               | tf2-a |
| `source_formats::math`                                                                   | `core/vec.ts` (ported)         | tf2-a |
| `source_sim::collision`                                                                  | `core/types.ts`, `world/`      | tf2-a |
| `source_sim::{constants,types,random}`                                                   | `core/` (ported)               | both  |
| `source_sim::events`                                                                     | `sim/events.ts`                | tf2-b |
| `source_sim::{game,net}`                                                                 | `sim/`, `data/`, `net/`        | tf2-b |
| `source_server`: the match host, its clock, the door, the dedicated server               | `server/`, `net/p2p/`, the hub | tf2-b |
| `source_render` (with `particles`)                                                       | `render/`                      | tf2-a |
| `source_client::audio`                                                                   | `audio/`                       | tf2-a |
| the rest of `source_client`                                                              | `client/`, `console/`, `bots/` | tf2-c |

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
cd web-rs && cargo test -p source-formats -p source-sim -p source-render -p source-client -p source-server
```

A test that needs real game files reads a Steam install from `TF2_ROOT` and skips without it, as
`vitest.tf2.config.ts`'s do. No game content is committed.

## The game: what is written (tf2-b)

Written, and compared with the TypeScript on recorded inputs (`crates/source-sim/tests/`):

| Module                                                                          | From                                                                                                                                                                                                                                                                               |
| ------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `game::movement`, `game::conditions`, `game::damage_info`, `game::damage_push`  | movement, class speeds, conditions, knockback                                                                                                                                                                                                                                      |
| `game::rules`                                                                   | the round state machine and respawn waves                                                                                                                                                                                                                                          |
| `game::data`                                                                    | class, weapon, item and building tables; damage math                                                                                                                                                                                                                               |
| `game::{entity,io,world,text}`, `game::entities`                                | the entity list and tick, I/O, the logic entities                                                                                                                                                                                                                                  |
| `game::physics`                                                                 | toss physics, the projectile base, brush movers                                                                                                                                                                                                                                    |
| `game::{hitboxes,lagcomp}`                                                      | hitscan boxes, lag compensation                                                                                                                                                                                                                                                    |
| `game::{player,damage,weapon,spawn}`                                            | players with stock loadouts, the damage pipeline, the weapon base, spawn points                                                                                                                                                                                                    |
| `game::hitscan`                                                                 | bullets in the world, inside lag compensation                                                                                                                                                                                                                                      |
| `game::{weapons,projectiles}`                                                   | the TF weapon base and crits, the hitscan guns, revolver, rocket, grenade, sticky and syringe launchers, the melee weapons and knife, the minigun, the Sniper Rifle, the Medi Gun, the Spy's watch and kit, the Flame Thrower and its airblast; rockets, pipes, stickies, syringes |
| `game::{triggers,touch}`                                                        | trigger brushes, filters, respawn rooms and their walls, resupply and no-build volumes; the touch pass                                                                                                                                                                             |
| `game::entities` (movers, brushes)                                              | doors, linear movers, rotators; switched brushes and area portals                                                                                                                                                                                                                  |
| `game::{objectives,modes}`                                                      | control points, capture areas, mini-rounds, round timers, `game_round_win`; the CP, attack/defend, KOTH and arena modes                                                                                                                                                            |
| `game::items::attributes`, `game::pickups`                                      | the attribute hooks; health kits, ammo packs and the dropped ammo pack                                                                                                                                                                                                             |
| `game::entities::{effects,props}`                                               | what a map only shows and sounds: ambient sounds, sprites, particles, glows, sparks, shakes, fades, fog, spectator cameras, props                                                                                                                                                  |
| `net::{bitbuf,usercmd_codec,event_codec,protocol,schema,snapshot,string_table}` | the wire, byte for byte                                                                                                                                                                                                                                                            |
| `net::lobby`                                                                    | what a client may send (not `tf2:loadout`)                                                                                                                                                                                                                                         |
| `events`, `net::clock`                                                          | every simulation event                                                                                                                                                                                                                                                             |
| `source_server::{host,level,runner}`                                            | the match host (every packet as the TypeScript reads it), map packages and BSPs, the fixed-step clock                                                                                                                                                                              |

Also written: `game::buildings` with the Engineer's PDAs, the builder and the sapper, `game::flags` (CTF),
`game::train` (payload path, train, watcher and cart dispenser) and `game::items` (the item schema, loadouts beyond
stock set by a host, stuns, bleeds, rage, charges, feign death, item damage rules) with the unlocks' weapons and their
projectiles. The
server plays ctf, cp, attack/defend, pl, KOTH and arena maps. What is not written is listed in
[port-left](port-left/claude-port-q-tf2-b.md). Matches on the site run on the TypeScript and nothing switches to Rust.

## Checkpoints

`World::checkpoint` and `restore` (`game::checkpoint`) write a match down between ticks, and `Tf2MatchHost` adds the
seats and bots. The bytes are postcard, this crate's own: only a Rust host restores them. The players, modes, movers
and world recordings are each restored into a new world every 97 ticks and stay equal to the TypeScript. A new entity
class gets a number in the list at the end of `game/checkpoint.rs` (100 to 119 are the map's effects and props, 128 and up another game's), and a change to any state written moves
`VERSION`.

## The dedicated server

`cargo run --release -p source-server -- --assets <asset tree> --map cp_dustbowl --room ABCDEF` (or
`--bsp <file> --mode cp`), with `RMH_TF2_SECRET` set (32 bytes or more). It plays every mode's maps
over plain `ws://` on 127.0.0.1:27015; put a proxy in front that ends TLS. The messages are
`net/p2p/wire.ts`'s tag and body, one to a WebSocket message (a snapshot without the sequence header).

No TypeScript client speaks to it yet: the site's matches are peer to peer, and the Rust client is `tf2-c`'s. So
nothing issues tickets either. Who joins is decided by `source_server::door`, which is never looser than the
TypeScript: only a ticket signed with the secret, for this room and not run out (the account's id and name come from
it, never from the client); 12 humans at most; the hub's rate limits; commands checked against `net::lobby`; no
loadout and no console command. Only the operator, on the server's standard input, can lock it, set a password,
kick, change the map or `save <file>` (which `--restore <file>` starts from). `rmh-tf2-server ticket --room … --user … --name …` signs a ticket by hand.

`traces/match.ts` makes the matches of two recordings: `players.ts` (stock loadouts) and `unlocks.ts` (loadouts from
the TypeScript's test catalogs, a few runs for each area of the unlocks; `AREA=… RUNS=…` records more of one).
`traces/players.ts` registers only the stock weapons it lists and the Engineer's tools (`RUNS=60` records more games than the eight kept), and gives nobody `TF_COND_PHASE`. A building, a train or a watcher is never taken out of reach while its own method runs: a building as a player is, the train's state in `World::trains` as the objectives' is.

How the world is built, for whoever writes the rest: an entity is an `EntityCore` (read by everyone) and a `Class`
(its own state and virtual methods). The class is taken out of its slot while one of its methods runs, so a call back
into the same entity then gets the base behaviour; where the TypeScript relies on the override, keep that in mind.
The round rules are taken out of the world while entities run, and handed to them.

An objective's state is in `World::objectives`, not in its class, because points, areas, the master and the
timers call into one another during their own thinks. A volume that removes itself ends its touches first:
`World::remove` cannot reach a class that is running.

Players are the other exception: a player's class is never taken out. `game::player` and `game::damage` are functions of
(world, rules, id) that borrow the player only briefly, so damage, death and spawning can reach any player, the one
being run included. `World::apply_damage` and the rules' spawn go to them directly. Weapons stay in their owner's
slot for the same reason. Movement is the one place a copy is made: `MoveState` is taken for the move and written
back around each callback that reads the player.

`source-server`'s recording is `crates/source-server/traces/host.ts` (`traces/run.sh`): it compares what each client
decodes, not the bytes, since an event's keys are in another order on the wire.

The recordings are made by `crates/source-sim/traces/*.ts`. After a change to the TypeScript they cover, record again
(`crates/source-sim/traces/run.sh <name>`; `gen-schema` and `gen-data` write generated Rust and JSON) and mend the
Rust until the tests pass.

## CS:GO (`source-cs`)

`lib/csgo-game` without its client: players, weapons, grenades, the bomb, both modes, money, networking, prediction's
hold on a client, and the match's console. It runs in the shared `World`, which carries players of another game through
`PlayerGame` (`game/world.rs`); the head of `source-cs/src/lib.rs` says how. 70 made-up matches of 280,000 ticks and 200
runs of a host with a predicting client were equal tick by tick.

`source_cs::host::CsMatchHost` is its match host: the shared `Tf2MatchHost` over a Counter-Strike world, reached through
`source_server::host::HostGame`, with `server_console` (who may run which command, how often, with what) between a
player's commands and the game. The head of `source-cs/src/host.rs` shows how a page runs an offline match with it. What
thinks for the bots is given to it (`source_server::host::BotDriver`); without one they stand still. A checkpoint
carries Counter-Strike's classes by numbers of their own (`source-cs/src/checkpoint.rs`, from 128 up): a new class of
its gets one there, and a changed one moves `VERSION` in `source-sim`'s `game/checkpoint.rs`. The world's options
(friendly fire) are not in a world's checkpoint; `CsMatchHost` puts them back.

`tests/host_traces.rs` reads every packet of 6 matches on a map with brush doors, zones, triggers and props as the
TypeScript's clients do (`traces/run.sh host`); `tests/match_traces.rs` compares the bytes of snapshots and goes on from a
checkpoint every 97 ticks. What is not written or not proven is in
[the list](port-left/claude-port-g-gl.md#csgo-rules).
