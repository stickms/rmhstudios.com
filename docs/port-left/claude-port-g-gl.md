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
