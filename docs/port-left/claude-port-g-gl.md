## Half-Life 2 and Portal engine

`web-rs/crates/source-sp` against `lib/sp-game`. Its recorders are `traces/run.sh <physics|files|world|console>`.

Unproven:

- No real map has run in Rust: `tests/maps.rs` passes without looking until `HL2_ROOT` and `PORTAL_ROOT` name installs.
- No recorded run has displacements, static props or water in a whole world; the physics recording has the first two.
- Scenes, captions and models come from made-up files in the tests, never from the game's own.
- `SpWorld::snapshot` is compiled and has no test against the TypeScript's, though the state it copies is compared.
- `SpWorldInit::from_save` and `SpWorld::trace_map` are new here and have no test.
- Nothing has run in a browser: the crate only checks for `wasm32-unknown-unknown`.
- The test of a sloped portal's cut hull (`portal-passage.test.ts`) is not ported.
- The speed of a tick in the browser is not measured.

Differs from the TypeScript on purpose, each where that one fails:

- KillHierarchy on entities that are each other's parent, and a filter_multi that leads to itself, end; there the stack
  runs out.
- What is done to a body already removed is ignored; there Rapier stops for good.
- The numbers in the names a point_template makes begin again with every world; there they go on for the page's life.

Left out: `client/` but for `sp-save.ts`, and `components/`. They are the host's (`crates/sp-client`).

## CS:GO rules

`web-rs/crates/source-cs` against `lib/csgo-game` without its client. Its recorders are
`traces/run.sh <match|combat|client|host>`.

Unproven:

- No real map has run, de_dust2 included: the recordings use made-up rooms with brush doors, zones, triggers and props.
- The host's recording is 6 matches of 2,500 ticks. Events in it are compared by what they say, not by their bytes.
- A checkpoint is compared with the TypeScript only by the match that goes on from it; its bytes are Rust's own.
- `BotDriver` has run with a made-up driver only, never with a brain that uses the navigation mesh.
- `CsMatchHost::timescale` is only handed out: no clock has used it.
- Nothing has run in a browser: the crate only checks for `wasm32-unknown-unknown`.

Not written:

- The rest of the engine's `sim/entities/effects.ts` (sounds, sprites, particles, fog and screen effects of a map). The
  props are here, in `props.rs`, because the engine has none yet; TF2 needs them too.
- A dedicated server for Counter-Strike: `source-server`'s binary and door run TF2 only.
- The console's half for TF2 (`tf2-server.ts`): `server_console.rs` has the limits and permissions with Counter-Strike's
  commands and can be the pattern for it.

TF2's bouncing projectiles: read against the TypeScript, no second touch in one tick is lost, because a pipe or sticky
answers its own collision on both sides and the others go where they touch. No recording was made for it. The default
bounce in `Class::resolve_fly_collision` would lose one for a class that lives through its touch; its comment says so.
