# Games and full-screen apps in Rust

How a full-screen page moves to Rust, and what was learned on the first two: `/signal-forge` and `/cursed-logic`. For
the site's own pages read [rust-port.md](./rust-port.md). A game keeps its own look and its own rules; it gets none of
the site's globe, grounds or sheets.

## How it works

```
web-rs/games/<id>/          one crate, one game
  page.json                 ground and ink colours, faces to ask for early, `most` (KB) if it may weigh over 200
  js/                       libraries it keeps in JavaScript, built into a script of its own (`chunk` in page.json)
  game.css                  imports the React page's sheet; Tailwind if it begins with @import 'tailwindcss'
  cover.html                what stands there before the script runs (a test writes it)
  tables.ts  → data/*.json  → build.rs → `static`s
  trace.ts   → tests/traces.jsonl
  src/engine/               the rules, with no page in them
  src/ui/                   the screens: state, messages, markup, sounds
  tests/traces.rs, page.rs
  e2e.mjs                   what only a browser can say
web-rs/games/kit/           what all of them share
web-rs/games/gl/            the 3D renderer, and its proof beside three.js
```

- **Its own document.** `rmh-web` draws it (`web-rs/crates/server/src/play.rs`): the head Node's page has, the game's
  sheet inside it, its faces and WebAssembly asked for at once, the reader, their words, the cover, and what it says
  when the script is slow (after 10 s, by CSS alone) or broken. `scripts/web-rs/play.ts` gathers all that from the
  feature's `feature.ts` and the catalog into `.output/server/play/`.
- **Its own WebAssembly.** `scripts/web-rs/games.mjs` builds one file for each game, which only its page names. No other
  page gets a byte more. Over 200 KB compressed the build fails.
- **A page under a feature** (the chart editor, `/slice-it/edit/*`) is a crate of its own. Its `page.json` names the
  `feature`, the `path` (a last step of `*` is any one step), the `title` and `noindex`; its `e2e.mjs` says what
  `rust-games.mjs` cannot guess: `where`, `back`, `refused`.
- **React stays.** A game with no `page.json`, or whose WebAssembly was not built, or with Rust turned off, is React's.
  `"unfinished": true` in `page.json` keeps a game out of what ships: it is built only when it is named
  (`machine.sh game <id>`). Take it out when the game can be played. So a change to a rule goes into both until the
  React version is deleted; the traces fail when only one has it.

### More addresses than one, and apps

`page.json` says what no `feature.ts` does. `scripts/web-rs/play.ts` describes each field; the ones for a page that is
not one game at one address:

| Field                 | What it says                                                                                                                                  |
| --------------------- | --------------------------------------------------------------------------------------------------------------------------------------------- |
| `app`                 | `path`, `namespaces` and `back` (where its way out leads) of an app with no `feature.ts`. `namespaces` beside it adds catalogs to a feature's |
| `pages`               | The addresses one crate draws, `$x` standing for any one part. The game reads its own with `Start::path()`; one not listed is React's         |
| Head of a page        | `head`: what its React route gives `buildMeta`. `noindex`: the title of one kept out of the index. `crumbs`: the pages above it               |
| `layout`              | The pages stand inside a layout route: their heads add to the listed one                                                                      |
| `members`, `unless`   | A visitor gets React's page, which sends them to sign in; `unless` names a share link that opens it. A page may differ from its game          |
| `react`, `reactQuery` | An address a `$` one would take, and a `name=value` in the address, that stay React's                                                         |
| `waits`               | Why an address is React's for now, though it is written. `WEB_RS_WAITING=1` draws it, on a machine of one's own                               |
| `hub`, `siteHub`      | The variable with the address of a hub of the game's own, and a page that is on the site's all the same                                       |
| `chunk`, `shim`       | Its own JavaScript, for libraries that stay in it: loaded when first asked for, or run before the game                                        |

What several crates share, and is no game's, is a crate in `web-rs/crates/`: `tf2-hud` and `tf2-loadout` have the logic
of the TF2 tools with no page in it, `tf2-stage` their 3D, `tf2-ui` the controls of their pages: buttons, menus,
dialogs, tabs, notes. `tf2-ui/src/page.rs` lists the `data-` attributes that its part in the browser works by.

### Why a crate each

A crate is what Cargo builds again after an edit. With one for each game, an edit builds that game alone (about 2 s, 10
s until it is on the page), a game cannot use another's code by accident, and WebAssembly has only what the game calls.
What is shared is in `kit`, which changes seldom.

### Why not Leptos

A game's screen is a function of its state, and all of it may change on a press. `Game::view` gives the whole markup
(`maud::html!`, checked as it compiles) and `kit::diff` touches what differs. The gains: a game's pages are drawn and
pressed in a plain `cargo test`, the same markup is what a server could send, and there are no signals to size. The
cost: markup is written anew for every message and, while something moves, for every frame. Cursed Logic's menu, 56 KB
of markup, took 0.7 ms for a press; a tab of Signal Forge's Codex, where most of the page is new, 2 ms. What moves every
frame in a large scene belongs on a canvas.

## The kit

| For                  | Use                                                                                                                                                                              |
| -------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| A game               | `Game`: `new`, `update(msg)`, `view`, and if wanted `key`, `moving` + `frame`, `away`, `playing`, `cover`                                                                        |
| A press              | `data-do=(act(&Msg::Buy(3)))` on a `button`; `data-down`, `data-up`, `data-over` for a finger or mouse                                                                           |
| A field              | `data-input`, `data-change` with `"$value"` where the text goes; a checkbox sends the message it is given                                                                        |
| Same element?        | `data-key`: kept while the key stays (focus, scroll, animation), made anew when it changes                                                                                       |
| A dialog             | `role="dialog" aria-modal="true"`: the keyboard goes in, stays in, and goes back. `key.dialog` is then set                                                                       |
| What a message does  | `cx.later`, `get`, `send`, `store_json`, `forget`, `play`, `focus`, `vibrate`, `go`, `random`, `now`                                                                             |
| Playing with others  | `cx.join("/socket/", Msg::Heard)`, `emit`, `leave`; `Live::{Connected, Lost, Event}`. The member's token is sent by itself                                                       |
| Drawing              | `const CANVAS`, `canvas data-canvas`, `draw(&Canvas)`: `flat()` for 2D, `gl(..)` for WebGL 2; `fresh` when it must begin again                                                   |
| A database           | `cx.db_read`, `db_write`, `db_write_then`: IndexedDB, one store at version 1. A test has `Stage::kept`                                                                           |
| Held keys, pointer   | `cx.hands` in a game with a canvas                                                                                                                                               |
| Fingers              | `data-touch="stick"` on an element: `hands.finger("stick")` is where the finger is from its middle, in px                                                                        |
| Looking around       | `data-look` on an element: `hands.turned`, with the pointer locked for a mouse. It lets go when the view has no `data-look`                                                      |
| Asking the hub       | `cx.call(name, &data)`: the answer comes as a `Live::Event` of the same name                                                                                                     |
| Some keys here       | `data-keys="Enter Alt+ArrowUp"` with `data-onkey` on or around a field; `"$value"` is the key. `*` is any that types                                                             |
| A typing test        | `data-typing` on a field: every key is `Game::key`'s. `data-nopaste`: nothing is pasted or copied                                                                                |
| What a field holds   | `value` on an `input`, `selected` on an `option`, `data-value` on a `textarea`                                                                                                   |
| Once it is shown     | `Game::shown(root)`: for what only the browser can measure                                                                                                                       |
| A tab strip          | `role="tablist"` and `role="tab"`: the arrows, Home and End go round it. Only the tab that is on has `tabindex="0"`                                                              |
| A picture that fails | `data-fallback` on an `img`: the address shown instead                                                                                                                           |
| Shaders              | `kit::data::shaders("src/…")` in `build.rs`, `kit::shader!("x.glsl")`: without comments and spaces                                                                               |
| A file of `public/`  | `start.asset("/music/x.mp3")`: its address, on the CDN where the build has one                                                                                                   |
| Several addresses    | `start.path()`, `query`; `cx.push(url, title)` goes to another, `Game::address` hears the way back, `cx.address(url)` rewrites it                                                |
| A link to one's own  | `a href="…" data-do=…`: the game answers a plain press, the browser one that asks for a new tab                                                                                  |
| The page around it   | `cx.copy(text, then)`, `cx.session`, `cx.gzip`, `cx.to_end(selector)`, `cx.reveal(selector)`                                                                                     |
| Recorded sound       | `cx.sample(url, volume)`, `cx.tracks(&urls, volume)`; `cx.tape` where the time has to be exact                                                                                   |
| What others wait on  | `cx.metronome(Some(50.0))` and `Game::beat`: a hidden tab does not slow it down                                                                                                  |
| What the kit lacks   | `cx.run(\|send\| …)`: the game's own browser code; `cx.attach` and `cx.command` for a part that stays (a microphone)                                                             |
| A page of forms      | `cx.stream` (an answer in pieces), `cx.edit` (into a `textarea` at its caret), and `data-track`, `data-size`, `data-caret`, `data-stick`, `data-keep-focus` (`browser/field.rs`) |
| Sharp or fast        | `Game::sharpness()`: how many of the screen's pixels the canvas has                                                                                                              |
| Sounds               | `kit::sound`: oscillators and noise, said as data                                                                                                                                |
| Words                | `use_t("c-<id>")`: `t.s(key, english)`, `.with(..)`, `.count(..)`; `number()`                                                                                                    |
| Tables               | `Text`, `List`, `Map`, `Ref`, `names!`, `table!`                                                                                                                                 |
| JSON                 | `kit::json`. Not `serde_json`: it is 90 KB in the browser                                                                                                                        |
| Sums                 | `kit::js`: `round`, `mulberry32`, `short` for a number in a style                                                                                                                |
| Tests                | `headless::Stage`: `press`, `key`, `wait`, `answer`, `hear`, `frame`, `hands`, `stored`, `sounds`                                                                                |
| Bytes over the hub   | `cx.emit_bytes(name, bytes, lossy)`; one that comes is a `Live::Event`, and `kit::bytes_of(&data)` reads it                                                                      |

An app of several addresses that keeps one connection (`/rmhstudy`) is one crate whose links change the address itself
(`web-rs/games/rmhstudy/src/ui/glue.rs`); it lists the addresses in `pages`. Left to React there: nothing by address;
the chat's searchable emoji picker and `:names:` are not in the Rust page, which has a short row of emoji.

It does by itself: Recents, playtime and card drops, crash reports, the screen that stays lit, moves to and from the
site.

It does not have yet, and the first game that needs one adds it: performance reports (RUM), WebRTC, files a player
gives, recorded sound, a controller, hubs of another origin (RMHbox, RMHTube).

A track of music is played by House Always Wins with an `audio` element of its own (`src/ui/dom.rs`): `page.json` names
the files under `media`, and the page's head says where each one is, the CDN where the site has one.

A thing two games need goes into the kit in a commit of its own.

## Move a game

The machine: [rust-port.md](./rust-port.md#the-machine). Then, in this order.

**1. Read all of it**: engine, screens, `net/`, saves, sounds, tests. List its storage keys, endpoints, keys, timings
and the hub events. A game not yet under `features/<id>/` with a `feature.ts` is moved there first
([features](../features/CLAUDE.md)): the page is made from that file.

**2. Tables.** `tables.ts` exports what the engine has as data. Do not type a table again, drawings and names included.

- Export what is private in the TypeScript. Keep a list a list of pairs where its order is drawn from: a `Map` is
  sorted.
- A React drawing with nothing that changes is taken as markup with `renderToStaticMarkup`, with a mark such as `@tint@`
  where a colour goes.
- Names and rule lines come from `locales/en/<ns>.json` by key.

`pnpm games:tables <id>` writes them. `src/engine/tables.rs` has their shapes with `deny_unknown_fields`, so that a new
field stops the build.

**3. The engine**, function for function, in the TypeScript's order of draws and of floating-point sums. Give it one
door: `after(&self, act) -> Option<Self>`, None for an act that is refused. State has the names the save has
(`#[serde(rename_all = "camelCase")]`); an optional field is left out when it is not there, `null` when the TypeScript
writes `null`.

**4. Prove it.** `trace.ts` plays seeded games with the TypeScript engine and yields each act and the state after it.
Use the balance simulation's player if there is one; begin some games strong, so that late rules come up; make one act
in ten a blind one, so that refusals are compared.

```bash
pnpm games:traces <id>         # writes the 12 games the tests keep, and compares them
pnpm games:traces <id> 4000    # plays that many now, on every core
```

What is no game but a function (a parser, a layout, a rule) is asked questions instead: `compare/<area>.ts` in the crate
makes them, with the TypeScript's answers, and `tests/<area>.rs` answers them again.

```bash
pnpm rs:compare tf2-hud scene          # writes the few cases the tests keep, and compares them
pnpm rs:compare tf2-hud scene 6000     # asks that many
pnpm rs:compare tf2-hud scene --why 7  # both answers to one
```

A trace whose engine uses sines imports `scripts/web-rs/sums.ts` first: V8's differ from Rust's in the last bit, and
`Math.sin` and `cos` are then the same sums.

A difference is shown as the act, the state before it and the fields that differ. Say in the commit how many games and
acts were equal. A game of physics has no equal states: hold it to recorded runs within a stated distance.

**5. The screens.** Same markup and classes as the React page, so its sheet serves both.

- Write every class as one string, `class={ "a " (b) }`, or every one as `.a[on]`. Both on one element write `class`
  twice, which `diff::check` refuses.
- An SVG element needs a body: `path d="…" {}`.
- An effect that plays once has a `data-key` with a counter in it.
- A wait is `cx.later(ms, Msg::Step(n))` with a counter: a message for an older step is late, and is dropped.
- A `React` dialog, icon or shared button is written out; nothing of `components/` comes along.
- `ms-`, `text-start` and the like, never `ml-` and `text-left`, where Arabic mirrors.
- Tailwind reads class names out of `./src`. Markup taken from a component needs that file as an `@source` too.
- What the reader could do by finger they can do by keyboard. Look at what `data-up` and small games need.

**6. The save.** Read what React wrote, write what React reads, and drop nothing that cannot be read. Test it with a
save made by the TypeScript (`e2e.mjs` carries a run from one page to the other and back).

**7. Tests** in `tests/page.rs`: a visitor, a member with a save, a finished run and its score, and one that presses
anything in any order and names each screen it must have seen.

**8. Look.** `bash scripts/web-rs/machine.sh game <id>` builds and serves it on 7431; React's is on 17431. Photograph
the same screens of both at 1280 and 390 and count the pixels that differ. Then:

```bash
bash scripts/web-rs/machine.sh games-check
bash scripts/web-rs/machine.sh e2e chromium rust-games.mjs --game <id>
bash scripts/web-rs/machine.sh e2e firefox rust-games.mjs --game <id>
pnpm web-rs:games <id>          # its real size
pnpm test scripts/web-rs/__tests__
pnpm check:consistency
```

`rust-games.mjs` asks the same of every game (drawn by Rust, starts, named controls, nothing wider than the window,
Arabic, moves to the site and back, a script that is late or broken) and then runs the game's `e2e.mjs`. What of the kit
no game uses yet is checked by `games-kit.mjs`.

/balatro's multiplayer is driven as the React page's is ([balatro-mp.md](balatro-mp.md), "Test builds"):
`BALATRO_MP_TEST=1 bash scripts/web-rs/machine.sh game balatro` turns on the crate's `mp-test` feature, which gives the
page `window.__balatroMp`, `__rmhBalatroOpenMp` and `__rmhBalatroTest`. `games.mjs` refuses it in a strict or full
build.

**Finished** means: whole engine, every screen, old saves open, sound, keyboard, touch, words, scores and achievements,
the traces' number, both browsers, the size, and what was not proven.

## What to watch in the size

Signal Forge began at 209 KB and is 136. In order of what they gave: tables compiled in and not read as JSON;
`kit::json`; no `serde_json::Value`; no `{}` of an `f64` (20 KB: `js::short`); no standard sort for a few items (5 KB
each). Look with `twiggy` or at the name section when a game is over 150 KB.

| Page                      | React, JavaScript for a visitor | Rust, WebAssembly and script |
| ------------------------- | ------------------------------- | ---------------------------- |
| `/signal-forge`           | 240 KB                          | 136 KB                       |
| `/cursed-logic`           | 228 KB                          | 103 KB                       |
| `/tf2`                    | 461 KB                          | 174 KB                       |
| `/keelsong`               | 345 KB                          | 204 KB                       |
| `/laundry-sort`           | 772 KB                          | 189 KB                       |
| `/dunesday`               | 534 KB                          | 400 KB                       |
| ------------------------- | ------------------------------- | ---------------------------- |
| `/half-life-2`, `/portal` | not measured                    | 1,123 KB                     |

Compressed with Brotli; React's is all the JavaScript the page loads in its first five seconds, at quality 9.

## Three dimensions

`web-rs/games/gl` is the renderer: WebGL 2, ours, with three.js's own formulas. The head of `src/lib.rs` has a scene in
ten lines. Keelsong's `src/ui/scene/` is the example to read.

| For                  | Use                                                                                                        |
| -------------------- | ---------------------------------------------------------------------------------------------------------- |
| What is there        | `Scene`: `geometry`, `material`, `texture`, `add(parent, Node::…)`. An `Id` names each                     |
| Many alike           | `Instances`: a place and a colour for each, in one draw                                                    |
| Materials            | `Material::standard` and `basic`, with three.js's numbers; sheen, maps, emissive; a game's own `Shader`    |
| Light                | `Light::{sun, lamp, spot}`, `Light::{Ambient, Sky}`, `Shadow` (soft), `Fog`, `Environment` for reflections |
| Models               | `gltf::read`: meshes, skins, clips; `Mixer` plays and blends them                                          |
| Dust, sparks         | `Particles`                                                                                                |
| What the mouse is on | `Ray`                                                                                                      |
| After the picture    | `Frame`: `tone`, `bloom`, and a game's own `Post`                                                          |
| Slow machines        | `Quality` and `Governor`, which gives way step by step and comes back                                      |
| Tests                | Everything but the drawing works in `cargo test`                                                           |

`bash scripts/web-rs/machine.sh e2e <browser> games-gl.mjs` draws the same scenes with three.js and with `gl`, lays them
over each other, and takes the graphics card away. Of 255 steps of colour the two differ by 0.1 or less on average, by
1.1 with an environment map. A change to a shader runs it in both browsers.

Not in it, as no file of ours needs them: meshes packed with Draco or meshopt, and KTX2 pictures. three.js's text in the
scene is not there either; words are the page's.

### Why our own

**The choice: a small WebGL 2 renderer of our own, `web-rs/games/gl`, and Rapier used straight from Rust.** Not three.js
behind Rust, not `three-d`, not `wgpu` yet.

One scene was drawn five ways: 600 turning meshes (boxes and balls, each its own draw), 4,000 instanced boxes, a ground,
physically based materials, one sun with a 2048 shadow map and soft edges, 1280 × 720. Each was built as small as its
tools make it (`opt-level = "z"`, `wasm-opt -Oz`; esbuild for three.js) and measured in Chromium 159, 30 December 2026.

| Drawn by                    | Compressed | Script a frame, median | 95th   | Start  |
| --------------------------- | ---------- | ---------------------- | ------ | ------ |
| three.js 0.187              | 109 KB     | 2.8 ms                 | 4.1 ms | 127 ms |
| **WebGL 2 from Rust, ours** | **18 KB**  | **0.6 ms**             | 1.0 ms | 31 ms  |
| `three-d` 0.19              | 75 KB      | 13.8 ms                | 16 ms  | 114 ms |
| `wgpu` 31 on WebGL 2        | 559 KB     | 1.7 ms                 | 2.3 ms | 173 ms |
| `wgpu` 31 on WebGPU alone   | 53 KB      | 0.6 ms, see below      | 0.7 ms | 34 ms  |

What this does and does not say:

- _Script a frame_ is the main thread's work, the part that depends on the language. The GPU's share could not be
  measured: this machine has none and draws in software. It should be close to equal, as the shaders do the same sums.
- The first four draw the same picture (looked at; their lights differ in strength). The WebGPU one showed nothing, and
  so did a plain red clear from JavaScript in that browser. Its size is real; its time and picture are not proven.
- 109 KB is three.js with what this scene uses. Pages that use it today load 345 to 1,290 KB of JavaScript, with React
  Three Fiber, `drei`, effects and the game.
- `three-d` makes its shadow map and its shaders' inputs anew each frame. It is not slow for a viewer; it is for a game.
- `wgpu` on WebGL 2 brings a shader compiler along. When WebGPU alone reaches the readers who play, it is worth another
  look: the scene code would move over, as only the renderer knows the API.

What the games use of it: instances and a sun with a shadow (all); a bloom pass (Keelsong, Nightrail, Neon Driftway,
Void Breaker, Velum 2099); an environment map for reflections (Nightrail, Neon Driftway, TF2); glTF meshes with skins
and blended clips (Hearthworks, Kowloon Knockout, TF2); a game's own shaders (all). It is some 6,000 lines with its
shaders and tests. Physics: `rapier3d` is a Rust crate, and Portal and Temple of Joy already use its WebAssembly.

## What is left

Lines are TypeScript without tests (`features/`, `components/`, `lib/` and `server/` under the id); the two that moved
were 7,000 and 5,400. _Load_ is a visitor's JavaScript today, compressed; a dash was not measured, or shows only the
sign-in page. Sizes: S under 8,000 lines, M to 15,000, L to 30,000, XL over.

| Order | Page                                         | Lines   | Load     | Size | What is particular                                                             |
| ----- | -------------------------------------------- | ------- | -------- | ---- | ------------------------------------------------------------------------------ |
| 1     | `/vega`                                      | 6,800   | 226 KB   | S    | Moved: 117 KB, the first with a canvas                                         |
| 3     | `/gabriels-horn`                             | 9,100   | 520 KB   | M    | The first on the hub                                                           |
| 4     | `/house-always-wins`                         | 8,600   | 503 KB   | M    | 2D canvas                                                                      |
| 5     | `/synapse-storm`                             | 10,700  | 535 KB   | M    | Hub                                                                            |
| 6     | `/nightrail`, `/neon-driftway`               | 16,300  | 361, 681 | M+M  | Two road games that draw alike, with code of their own each. Hub in the second |
| 7     | `/void-breaker`                              | 11,500  | 398 KB   | M    | 3D with bloom, 4 MB of pictures and sound                                      |
| 9     | `/rmexchange`                                | 6,800   | 558 KB   | S    | Coins: the server decides, as now                                              |
| 10    | `/dream-rift`                                | 13,600  | 557 KB   | M    | Hub                                                                            |
| 11    | `/deadlock`                                  | 13,800  | 467 KB   | M    | Data from outside, kept fresh                                                  |
| 12    | `/velum2099`                                 | 15,900  | 495 KB   | L    | 3D, hub                                                                        |
| 13    | `/versecraft`, `/temple-of-joy`              | 38,800  | 515, 525 | L+L  | Rapier in the second                                                           |
| 14    | `/balatro`, Casino                           | 39,400  | 514 KB   | L+L  | Large test suites to hold them to; coins, hub                                  |
| 15    | `/kowloon-knockout`                          | 17,500  | 740 KB   | L    | glTF with skins: that part of `games/gl`                                       |
| 16    | `/hearthworks`                               | 21,600  | 814 KB   | L    | Skins, players joined by WebRTC                                                |
| 17    | `/altair`                                    | 39,400  | 536 KB   | XL   | 2D canvas, hub                                                                 |
| 18    | `/rmhbox`                                    | 55,900  | —        | XL   | Many small games: one crate for each, by the same page. Another hub            |
| 19    | `/slice-it`                                  | 64,800  | 673 KB   | XL   | Sound analysis in workers, uploads, hub                                        |
| 20    | `/csgo`, `/half-life-2`, `/portal`, `/tf2/*` | 224,000 | 1,280 KB | XL   | One engine under them: maps, models, animation, physics. A project of its own  |

Apps, which are pages of forms and lists more than games. Where one looks like a page of the site, `site-ui`'s Leptos
may serve it better than the kit; decide on the first.

| Order | Page                   | Lines  | Load   | Size | What is particular                                             |
| ----- | ---------------------- | ------ | ------ | ---- | -------------------------------------------------------------- |
| 1     | `/strategies`          | 8,300  | —      | M    | Its code is in `features/doctrine`. Hub                        |
| 2     | `/rmhcalculator`       | 6,900  | —      | S    | Sums to prove with traces                                      |
| 3     | `/mjify`               | 10,600 | 596 KB | M    | Its core is Rust already ([rust-wasm.md](./rust-wasm.md))      |
| 4     | `/rmhtype`             | 14,400 | —      | M    | Hub                                                            |
| 5     | `/rmhstudy`            | 6,000  | —      | S    | Hub of its own origin                                          |
| 6     | `/homes`, `/elections` | 31,200 | —      | M+L  | A map in the first (`lib/maplibre.ts`), which stays JavaScript |
| 7     | `/dunesday`            | 31,500 | —      | XL   | Nearly all of it markup, no tests                              |
| 8     | `/rmhcharacters`       | 20,100 | 574 KB | L    |                                                                |
| 9     | `/rmhtube`             | 23,900 | —      | L    | Video, hub of its own origin                                   |
| 10    | `/rmhladder`           | 24,500 | 479 KB | L    |                                                                |
| 11    | `/daily`               | 23,500 | 510 KB | L    | Many small puzzles                                             |
| 12    | `/studio`, `/rmhmusic` | 72,300 | —      | XL   | An audio engine in worklets                                    |
| 13    | `/med`                 | 56,300 | 516 KB | XL   | Its own [guide](../features/medschools/CLAUDE.md)              |
| 14    | `/rmhcode`             | 2,100  | 466 KB | S    | Marketing pages: Leptos                                        |

The ventures' pages (`/rmh-capital`, `/rmh-research`, `/rebar-rutabaga`, `/deeplink` and the like, some 130,000 lines)
are sites of their own look with scenes behind them. They follow [rust-port.md](./rust-port.md) and take only `games/gl`
from here.
