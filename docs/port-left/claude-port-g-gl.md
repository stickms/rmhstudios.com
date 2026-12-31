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

`web-rs/games/{half-life-2,portal}` on `web-rs/crates/source-shell`, against `components/sp-game` and the shared parts
of `components/tf2-game`.

Unproven:

- No level has run in the page: this machine has no map or menu files. In Chromium the menus were seen with an empty
  menu index, and starting a map up to the client's own error. The HUD, the pause menu, the touch controls and the
  prompt to click were pressed only in `cargo test`, with a game that does nothing (`source_shell::still`).
- The pointer lock, Escape while it is locked, full screen, the Ctrl+W guard and rebinding a key in the browser.
- The game's own words for the options and keys (`web/real.rs`, `files`): only the site's own were seen.
- Firefox, Arabic, and `rust-games.mjs` were not run.
- The size: only the quick build was made, 2,483 KB. `most` is 2000 in both `page.json`, a guess until the real build.

Not written:

- The developer's console: no panel in Rust to put in. So no "Console" in the pause menu, no backquote key, no net
  graph, `?console=1` or binds to commands, though the options still offer to turn it on. `ClientEvent::Print` goes
  nowhere.
- TF2's parts of the touch controls and of the options (class buttons, chat, voice, name, the advanced list).
- The hint text and centre messages of a level (`hud.center`): React does not draw them for these games either.
- iOS Safari's own pinch (`gesturestart`) is held back by `touch-action` alone.

Different from React:

- The main menu is taken off the page while a game is on, so its entrance plays again on coming back.
- A game's own menu says Quit with a button; the plain one has a link to `/games`.

For others to change:

- `scripts/web-rs/__tests__/games.test.ts` wants more than ten words in a game's own `src` and does not read
  `source-shell`: it fails for both games (4 and 9 words). The 129 words of `source-shell` were compared with the
  English catalog by hand and are equal. The same test fails for the three `tf2-*` games, which have no
  `features/<id>/`.
- `cargo clippy -D warnings` stops at nine places in `crates/tf2-client`, none of them from this work.
- The catalog's cards are still in `lib/catalog/games/`; the two manifests name none.

## Play runtime

`web-rs/crates/source-play` and `web-rs/crates/sp-client`, against `lib/tf2-game/client/{loop,view,game-client}.ts`,
`lib/tf2-game/assets` and `lib/sp-game/client`. `crates/sp-client/tests/common` makes up a room (a BSP with light, a
box, a gun, a door, two portals, a way to a second map). `cargo test -p sp-client` plays it. It was looked at once in
Chromium on the pages of Portal and Half-Life 2.

All nine published levels were loaded once in Chromium with the site's files by `crates/sp-client/proof/look.mjs`, which
photographs a few places in each: no error, and nothing plainly broken in the pictures. They were not laid beside
React's.

Measured once, a quick build and no graphics card: a tick takes 0.20 ms in `testchmb_a_00`, 0.18 in
`d1_trainstation_01`, 0.63 in `d1_trainstation_02`; the script of a frame 2 to 10 ms; loading from the disk 2 to 8
seconds. React's were not measured. The module's memory is 250 to 264 MB in Half-Life 2 and 26 MB in Portal's first
level.

Unproven:

- A level played through. On a real map no level change, save, death or `Continue` was tried, only on the made-up one.
- Why Half-Life 2 needs so much memory, and the frame rate and size of the real build.
- 3D skybox, water, displacements, static props, fog and brush entities that begin hidden, through portals too.
- Real models with skeletons, the portal gun's animations, ragdolls, and entities seen through a portal. Entities are
  placed once a frame for the player's eye, not again for each portal.
- Scenes, captions, soundscapes and how things sound. In the browser one made-up tone was fetched and started.
- Suit, fades, shakes, zoom, camera entities, the credits, an autosave and a death in play.
- A portal's view costs the whole picture once more.
- `Continue` from a save that the React page wrote.
- The prediction's collision of a package (`Package::collision`) and the view after a death (`view::ViewController`):
  neither has a match client yet.
- Controllers, touch, Firefox and Safari, and the mouse without the system's acceleration.

Not written, or not joined yet:

- `source_render::Detail` is set from the quality plan. Seen on this machine alone, which counts as a laptop.
- `source_play` has no client for a match (TF2, CS:GO), only the pieces for one.
- Entities off screen are animated in full: `FrameInfo::visible` is not given.
- `Input`'s keyboard lock in full screen (`navigator.keyboard.lock`), and pages that share their keys with other
  controls (`keyScope`; the state is in `Keyboard::shares`).
- For the console: its panel, net graph and screenshot. `SpClient` has `position`, `entity_names`, `set_max_fps` and
  `draw_viewmodel` for it, and says prints and cvars as events.

Faults of the TypeScript that are kept:

- What is seen through a portal is darker than the room: the oval writes linear light to the canvas without encoding it.
- A new volume for a playing `ambient_generic` does nothing.
- No static prop has any sun, in any of the games: `sunVisible` is asked before `this.world` is set.
- No lamp's light on a model is held back by a wall (`lineOfSight` is never given), and in one player's games the sun is
  not either.
- In Half-Life 2's opening the G-Man stands with his back to the player, and captions come twice.
- `noportal` of the manifest is not read; Portal refuses portals by the names of materials.

Differs on purpose:

- A lost graphics card is waited for (8 seconds) and drawn anew, where the TypeScript ends the game at once.

Left out: the channels' builder versions, `storage.ts` and the served types and cache times of `paths.ts`: they are the
sync workflow's and the serving endpoint's, not the page's.

Changed in crates of others: `gl::Camera::begins` (a view that begins at a plane of the world); in `source-render` the
model and particle shaders' uniforms `uMap`, `uColor`, `uCutoff`, `uGlow` and `uSheen` were renamed, because `gl` sets
those names itself, so models would have had neither their picture nor their colour; `source_sp::world::snapshot` is
public; `WorldRenderer` says which lamps a place can see (`cluster_visible`) and falls back to the LDR lamps, and
`MapView::with` takes options.

## CS:GO page

`web-rs/games/csgo` and `web-rs/crates/cs-client`, against `components/csgo-game`, `lib/csgo-game/{client,bots}` and
what of `lib/tf2-game/client/tf2-client.ts` CS:GO runs through. The bots are held to the TypeScript bit by bit on 8
matches of 6,000 ticks (`cs-client/traces/run.sh bots`). The offline match was played once in Chromium on the real Dust
II: loading, buying, walking, shooting, reloading and the knife.

Unproven:

- Rooms (host, join by code, `?lobby=CODE`, kick, a match that goes on when its host leaves) ran only in `cargo test`,
  two pages with a hub and a browser made up between them. No real hub, no `RTCPeerConnection` (`cs-client/src/rtc.rs`)
  and no second player have been tried.
- On the real map: a death, corpses and the next round, grenades, smoke, fire, the bomb, the scope, a deathmatch. The
  sounds were not heard.
- The bots' recordings have one plant, no defusal and no explosion.
- Frame rate on a graphics card (7 a second in software at 640 by 400), memory, Firefox, Safari, touch in play and
  controllers.
- The size: only the quick build was made, 2,369 KB with the rooms. `most` is 2400, a guess until the real build.
- `rust-games.mjs` in Chromium, before the rooms: the match passes; six other checks fail here on `menu/index.json`
  alone, a 404 without the game's files.

Not written:

- The hub's relay for a player who has no path to the host, direct or by TURN: `crates/live` has no binary events. Such
  a player gets an error after a while, where React's plays on.
- Between the editions: a member in one cannot take over from a host in the other, since neither reads the other's
  checkpoint. The match ends with "the host left", as without a checkpoint.
- The notices about the connection, the list of players with their pings, and the console, with which a host kicks,
  locks or hands a room over. The kick itself is there (`tf2_net::host::Host::kick`), and only a host has it.
- Chat, and a change of map (the game has one).
- The figures that stand in for a player whose model is not published.
- The words of the menu's panels from the game's own files.

Different from React:

- The match runs on the page's own thread, not in a worker. A host's page in the background goes on by a timer of 100
  ms, which browsers slow down to one a second: the others will feel it.
- Models are white for the first moments, until their pictures are there.
- A death is played to its end before the body goes limp, where React's lets go after 0.2 seconds, and a headshot pushes
  the whole body and not the head: `Corpse` has neither.
- The prediction uses `run_player`, which also clears the push of what one stands on.
- "Quit" is a link to `/games`. The buy wheel's slices light up a little otherwise as pointer and keyboard take turns.
- Far props are not left out (`prop_distance`), as on the other pages.

Faults of the TypeScript that are kept:

- The scope hardly zooms: `profile.ts` gives `zoomRate` in degrees a second, and `FovState` takes it for seconds.
- A body is gone at once when its player comes back, not faded: `CsPlayerModel.ensure` throws the bodies away with the
  old model, after `fadeSoon` was asked for.

For others to change:

- The catalog's card is still in `lib/catalog/games/csgo.ts`, and `page.json` still says `unfinished`.
- `cargo clippy -D warnings` stops in `crates/tf2-client`; with `--no-deps` both of these crates pass.

## CS:GO's rooms

- Seen once each, on one machine, over the real hub: a room with a direct path, one through the hub's relay (direct
  paths forbidden), a kick, and the kicked player refused when they came back. Not seen: two machines, TURN, a match of
  CS:GO that another member takes over (TF2's was seen), and a page of React's in a room of Rust's.
- The list of players with its kick is in the pause menu, and a chip beside the invitation opens it; React has a popover
  there. "Make host" is not ported.

## TF2's rooms (`tf2-play/src/rooms.rs`, `games/tf2/src/rooms.rs`)

- Seen once with two browsers: host, join by `?lobby=`, and the match going on at the member when the host left. The hub
  was a copy that lets the test map in; a room on a published map has not been tried since the page plays those.
- A room whose host changes the map ends for its members, where React loads the next one.
- What the hub refuses is not said to a host, whose match goes on alone.
- Not there: passwords, private rooms, "make host", chat, the lobby's settings, loadouts of members.

## TF2's client (`tf2-play/src/{client,frame,predict,data,net}.rs`)

- Seen once in Chromium on the real Viaduct as a soldier with bots: the arms, walking, a rocket, sounds fetched, kills
  told. On 2Fort a heavy stood with the gun raised, and was not seen to shoot. Not
  looked at: the other eight maps, the sniper's scope, cloak, taunts from outside, watching others, buildings,
  bodies, and whether any of it sounds right.
- Setting the predicted player from the server's record is compared field by field for six classes on the test map; a
  whole predicted run is not compared with the TypeScript's.
- An unlock is drawn as the stock weapon of its slot and moves by its script's kind, not by the item's own `anim_slot`.
  Cosmetics, paints and killstreaks are not drawn (`held_item` and `cosmetics` of `GameData` are not answered).
- Only the bodies and the arms are asked for before the match; weapons come as they are seen, as in React.
- Footsteps, chat, MvM, the console and `thirdperson` are not there.
