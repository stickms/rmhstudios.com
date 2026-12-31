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

- A dedicated server for Counter-Strike: `source-server`'s binary and door run TF2 only.
- The console's half for TF2 (`tf2-server.ts`): `server_console.rs` has the limits and permissions with Counter-Strike's
  commands and can be the pattern for it.

TF2's bouncing projectiles: read against the TypeScript, no second touch in one tick is lost, because a pipe or sticky
answers its own collision on both sides and the others go where they touch. No recording was made for it. The default
bounce in `Class::resolve_fly_collision` would lose one for a class that lives through its touch; its comment says so.

## Map effects and props of the shared engine

`web-rs/crates/source-sim/src/game/entities/{effects,props}.rs` against `lib/tf2-game/sim/entities/effects.ts`. The
recorder is `web-rs/crates/source-sim/traces/run.sh effects`.

- Compared on 4 made-up maps of 400 ticks; no real map has run.
- No prop collides, in the TypeScript either: nothing there calls `setPropBoundsResolver` or `addMapPropCollision`.
- `soundlevel_for_radius` is also in `source-client`'s `audio/attenuation.rs`, which `source-sim` cannot use.
- Of what `registerMapEntities` makes, still missing: flags and capture zones, tracks, trains and the payload's watcher
  and dispenser. They are being written on `claude/port-q-tf2-b`.

## Half-Life 2 and Portal pages

`web-rs/games/{half-life-2,portal}` on `web-rs/crates/source-shell`, against `components/sp-game` and the shared parts of
`components/tf2-game`.

Unproven:

- No level has run in the page: this machine has no map or menu files. In Chromium the menus were seen with an empty menu
  index, and starting a map up to the client's own error. The HUD, the pause menu, the touch controls and the prompt to
  click were pressed only in `cargo test`, with a game that does nothing (`source_shell::still`).
- The pointer lock, Escape while it is locked, full screen, the Ctrl+W guard and rebinding a key in the browser.
- The game's own words for the options and keys (`web/real.rs`, `files`): only the site's own were seen.
- Firefox, Arabic, and `rust-games.mjs` were not run.
- The size: only the quick build was made, 2,483 KB. `most` is 2000 in both `page.json`, a guess until the real build.

Not written:

- The developer's console: no panel in Rust to put in. So no "Console" in the pause menu, no backquote key, no net graph,
  `?console=1` or binds to commands, though the options still offer to turn it on. `ClientEvent::Print` goes nowhere.
- TF2's parts of the touch controls and of the options (class buttons, chat, voice, name, the advanced list).
- The hint text and centre messages of a level (`hud.center`): React does not draw them for these games either.
- iOS Safari's own pinch (`gesturestart`) is held back by `touch-action` alone.

Different from React:

- The main menu is taken off the page while a game is on, so its entrance plays again on coming back.
- A game's own menu says Quit with a button; the plain one has a link to `/games`.

For others to change:

- `scripts/web-rs/__tests__/games.test.ts` wants more than ten words in a game's own `src` and does not read
  `source-shell`: it fails for both games (4 and 9 words). The 129 words of `source-shell` were compared with the English
  catalog by hand and are equal. The same test fails for the three `tf2-*` games, which have no `features/<id>/`.
- `cargo clippy -D warnings` stops at nine places in `crates/tf2-client`, none of them from this work.
- The catalog's cards are still in `lib/catalog/games/`; the two manifests name none.

## Play runtime

`web-rs/crates/source-play` and `web-rs/crates/sp-client`, against `lib/tf2-game/client/{loop,view,game-client}.ts`,
`lib/tf2-game/assets` and `lib/sp-game/client`. `crates/sp-client/tests/common` makes up a room (a BSP with light, a box,
a gun, a door, two portals, a way to a second map). `cargo test -p sp-client` plays it. It was looked at once in
Chromium on the pages of Portal and Half-Life 2.

Unproven, for want of a published map. A real one has to show:

- The loading of a large package: progress by bytes, the time to make the world, memory, and a file that is missing.
- 3D skybox, water, displacements, static props, fog and brush entities that begin hidden, through portals too.
- Real models with skeletons, the portal gun's animations, ragdolls, and entities seen through a portal. Entities are
  placed once a frame for the player's eye, not again for each portal.
- Scenes, captions, soundscapes and how things sound. In the browser one made-up tone was fetched and started.
- Suit, fades, shakes, zoom, camera entities, the credits, an autosave and a death in play.
- The frame rate: only a software renderer has drawn it. A portal's view costs the whole picture once more.
- `Continue` from a save that the React page wrote.
- The prediction's collision of a package (`Package::collision`) and the view after a death (`view::ViewController`):
  neither has a match client yet.
- Controllers, touch, Firefox and Safari, and the mouse without the system's acceleration.

Not written, or not joined yet:

- Of the quality plan only pixels, smoothing, portal depth and frame rate count. `max_texture_size`, `anisotropy`,
  `particles` and `prop_distance` (`PropDistanceCuller`) do nothing: `MapView` and `EntityView` have no say in them.
- The sun is not kept from static props by walls: `MapView::new` takes no `sun_visible`.
- `source_play` has no client for a match (TF2, CS:GO), only the pieces for one.
- Entities off screen are animated in full: `FrameInfo::visible` is not given.
- `Input`'s keyboard lock in full screen (`navigator.keyboard.lock`), and pages that share their keys with other controls
  (`keyScope`; the state is in `Keyboard::shares`).
- For the console: its panel, net graph and screenshot. `SpClient` has `position`, `entity_names`, `set_max_fps` and
  `draw_viewmodel` for it, and says prints and cvars as events.

Faults of the TypeScript that are kept:

- What is seen through a portal is darker than the room: the oval writes linear light to the canvas without encoding it.
- A new volume for a playing `ambient_generic` does nothing.
- `noportal` of the manifest is not read; Portal refuses portals by the names of materials.

Differs on purpose:

- A lost graphics card is waited for (8 seconds) and drawn anew, where the TypeScript ends the game at once.

Left out: the channels' builder versions, `storage.ts` and the served types and cache times of `paths.ts`: they are the
sync workflow's and the serving endpoint's, not the page's.

Changed in crates of others: `gl::Camera::begins` (a view that begins at a plane of the world); in `source-render` the
model and particle shaders' uniforms `uMap`, `uColor`, `uCutoff`, `uGlow` and `uSheen` were renamed, because `gl` sets
those names itself and every model was plain white; `source_sp::world::snapshot` is public.
