# The Rust web server

The site is moving from React to Rust, one section at a time (owner, 2026-12-28). `web-rs/` holds the result: a web
server, and the pages drawn with [Leptos](https://leptos.dev). How to move a page: [the port](rust-port.md).

| Crate                    | What it is                                                                                                               |
| ------------------------ | ------------------------------------------------------------------------------------------------------------------------ |
| `web-rs/crates/ui`       | What every page is drawn with: shell, navigation, words, icons, controls, and the islands. Leptos.                       |
| `web-rs/crates/pages`    | The pages, a crate for each part of the site ([below](#the-crates-of-pages-and-endpoints)).                              |
| `web-rs/crates/api`      | What every endpoint stands on: the database, sessions, limits, files ([moving one](rust-api.md)).                        |
| `web-rs/crates/endpoints` | The endpoints that have moved from Node, a crate for each part of the site.                                             |
| `web-rs/crates/server`   | `rmh-web`, the server in front of Node: draws pages, passes on what it does not draw.                                    |
| `web-rs/crates/client`   | What the browser runs: the islands of `ui`, as WebAssembly.                                                              |
| `web-rs/crates/crossing` | `rmh-crossing`, a service of its own: the UDP way between players ([hosted worlds](hosted-worlds.md)).                   |
| `web-rs/crates/live-hub` | `rmh-live`: calls, group calls and live rooms over Socket.IO, off until `LIVE_HUB_RS=1` ([server](../server/CLAUDE.md)). |
| `web-rs/crates/med`      | RMH Med Schools (`/med`), its pages for both sides ([below](#med-schools)).                                              |

## The crates of pages and endpoints

Cargo compiles a crate as one piece, so the pages and the endpoints are divided by part of the site. Those of one kind
compile side by side, and an edit to one page compiles its area, the list and the server, not the rest.

| Folder in `crates/pages/` | Its pages                                                                                        |
| ------------------------- | ------------------------------------------------------------------------------------------------ |
| `admin`                   | The admin desk                                                                                   |
| `company`                 | The brand sites, RMH Research, elections, the legal pages                                        |
| `people`                  | Home, Explore, posts, profiles, messages, communities; the library, news and the blog            |
| `play`                    | Games and the arcade, Deadlock, cards, tournaments, predictions, the wallet                      |
| `member`                  | Signing in, settings, the store, study; the studio, builds, the developer pages and the tools    |
| `registry`                | `PAGES`, the list of them all, what sends an old address on, and the tests that walk every page  |
| `sheets`                  | The pages' stylesheets. Those on every page (`ground.css`, `astray.css`) are in `crates/ui/sheets` |

`crates/endpoints/` has `admin` (with the developer API), `member` (with Med Schools and reading), `people`, `play` and
`registry` (`all()`, and `UNPROVEN`).

- **A new page or endpoint** is a file in an area, a `pub mod` in that area's `lib.rs`, and its entry in the registry.
- **An area sees `ui` or `api`, and no other area.** Its `lib.rs` brings their modules in under their own names, so
  `crate::dates` is the shared one. What two areas need goes down into `ui` or `api`. `super::own_words()` gives a page
  its own entry, which the registry has and an area cannot see.
- **Few and large areas.** Each crate compiles the generic code it uses again, about 20 s of processor time. With nine
  areas of each kind a whole build took 302 s, so there are five and four.
- **`ui` and `api` are what other builds wait for**: the browser's part is built from `ui` and the queue's worker from
  `api`. An edit to a page or an endpoint leaves those stages of the image as they were.
- Here and in comments, `pages/news.rs` is the file of that name in whichever area has it.

Measured on 2027-01-02, four cores, the release build, everything from outside the repository compiled already:

| Changed                            | One crate of each kind | Now    |
| ---------------------------------- | ---------------------- | ------ |
| Everything (`rmh-web`)             | 267 s                  | 265 s  |
| One page                           | 196 s                  | 47 s   |
| One endpoint                       | 185 s                  | 69 s   |
| The services, after an endpoint    | 199 s                  | cached |
| The services, after `api`          | 199 s                  | 61 s   |

## Med Schools

Every page under `/med` is drawn by Rust from `web-rs/crates/med`; `features/medschools/` has the React version, which
has to say the same, so change both. The app is not hydrated island by island. The server draws one component tree from
the API's answers and writes those answers into the page; the browser mounts the same tree over it, and from then on a
filter or a tab is a signal and a request. A component therefore reads nothing of the window while it is drawn
(`src/web.rs`). Each page's browser code is a part of its own, fetched by that page only, so a visitor gets none of the
member's pages. A page is Rust's once its module says `READY`.

The whole site is built with `--cfg erase_components` (`web-rs/.cargo/config.toml`, and `scripts/web-rs/client.mjs`):
without it these parts are twice the size.

## How a request is answered

`server/web-cluster.mjs` starts `rmh-web` on the web container's port, and the Node workers on `PORT + 10000`, on the
loopback only. If `rmh-web` dies it is started again, like a worker.

1. A `GET` or `HEAD` for a page in `PAGES` (`crates/pages/registry/src/lib.rs`) is drawn by Rust, signed in or not.
2. `/assets/rs/…`, what those pages load, is answered by Rust from memory.
3. `/api/rs/…`, what they ask for once they are open, is Rust's too: a part of a page (`PARTS`, in the same file as
   `PAGES`) or [the words of a refusal](#what-a-refused-request-says).
4. An address that has moved is sent on (`redirect`, same file).
5. A request to an [endpoint that has moved](rust-api.md) is Rust's, before any of these.
6. Anything else goes to Node, unchanged: other pages, the rest of the API, other assets.

A page that has moved still has its React version, for two uses: `WEB_RS_MEMBERS=0` and `WEB_RS=0` fall back to it, and
it answers [what the Rust page leaves to it](#what-react-still-draws). The parity test below fails when the two differ.
A page with a sheet of its own is the exception: it is drawn new in Rust, and its React version is only kept working.

Some sites have no React version left: `RUST_ONLY` in `lib/rust-only/roots.ts` lists them, and `is_rust_only` in the
server. For these the two switches change nothing, an unexpected answer is a 503 and never Node's turn, and `pnpm dev`
without Rust gives a 404. Their stylesheets and faces are named in `lib/rust-only/sheets.ts`, because there is no route
to read them from. To take a site's React version away, see that every address of it is drawn or redirected by Rust for
every visitor, add it to both lists and to the sheets, and delete its routes.

A Rust page has no nonce. Its inline scripts are the same for everybody, and the security header names them by hash
(`hashes` in `lib/csp/policy.server.ts`). One document therefore answers every visitor to a page that asks for nothing
(`asks`), in each language: it is drawn once, kept in memory, and sent with an `ETag`. It is drawn again when the year
changes. If drawing a page panics, the reader gets a page saying so (503).

A page for one reader is drawn on each request and never kept. `rmh-web` first finds out who they are and what they
chose (`GET /api/viewer`, in the process), and says it could not load the page if the answer takes longer than 6 s. That
is every signed-in reader, and one who chose fonts on this device. `WEB_RS_MEMBERS=0` gives signed-in readers React's
pages again, without a new build.

The ways in (`/login`, `/reset-password`, `/oauth/consent`, `/account/connect`) do nothing without a script. A browser
that has WebAssembly switched off, or lost a file of it on its way, loads `web-rs/crates/client/door.js` instead: plain
JavaScript that works the same document (`plainDoor` in `web-rs/crates/client/pages.js`). It leaves out passkeys, the
picture chosen at sign-up and the offer of two-step verification after it. A change to what a way in does is made in it
and in `web-rs/crates/ui/src/browser/door*.rs`.

A page that shows data names what it needs (`asks`): `GET`s of the site's own API, sent at once with the reader's
cookies, to Node or, for an endpoint Rust has, without HTTP. It is drawn from the answers. If one does not come in 6
seconds or the app fails, Rust says so (503); if one is not what the page expects, React draws the page. `member_asks`
are asked only for a reader with a session (the favourites on `/games`). For a page that is the same for every
signed-out reader (`kept`), the answers are kept for 30 seconds, and used for two minutes more while new ones are
fetched. A React loader and the endpoint for its Rust page call the same function (`lib/news-wire/front.server.ts`).

What a page shows from the repository itself, such as the list of works on `/credits`, is made at build time: the page's
`data` names an entry of `scripts/web-rs/data.ts`, which the bridge below carries. The browser can ask for an entry too,
at `/assets/rs/<name>.json`: the command palette's catalogue and the composer's emoji come that way.

A page that loads the script gets its styles inline on a first visit, as React's do ([critical CSS](critical-css.md)).
`INLINE_CRITICAL_CSS=0` turns it off here too.

A page with a design of its own ([sets](design/sets.md)) has its stylesheet in `crates/pages/sheets/`, named by
`Page::sheet`. It is sent inside the document, so it is never late and never older than the page.

What a page fetches of itself later (the next rows of a feed, another tab) is drawn by Rust too: an entry of `PARTS`, at
`/api/rs/<name>`, which `browser::api::part` asks for as HTML. Rows are then written once, not once for each side.

The idle takeover (`features/mjify/idle/`) is a piece of TypeScript such a page loads: a widget of the island build,
named to the server by `scripts/web-rs/bridge.ts`, 4 KB until a visitor has been still long enough. `/library` loads one
more when a book is picked for upload, the pdf.js reader of `components/library/analyze.widget.ts`.

A news story written for the site loads one more, `components/reading/rust-widget.ts`, so that highlights, passage
links, Listen and the reading clock are worked out by the same modules as on React's page. It draws nothing:
`browser/story/` draws the controls.

### What React still draws

`PAGES` and the games of `web-rs/games/` ([how they work](./rust-games.md)) are the whole list of what Rust draws: if a
path is in neither, React answers. That is every other full-screen game and app, `/search`, and the rest of
`app/routes/_site/`. They have not moved yet. The Discord Activity (`/discord`, `/discord/rmhbox`,
`/discord/lights-out`) needs Discord's embedded SDK (sign-in by its handshake, its URL mappings) and the games' Activity
clients, none of which Rust has.

Of RMHTube (`web-rs/games/rmhtube`) the landing, `/rmhtube`, and a party's page, `/rmhtube/party/<id>`, are Rust's, for
a member (Node sends anyone else to sign in). The watch room, `/rmhtube/<code>`, is **React's**: the crate's `page.json`
does not list it. The room is written in Rust too (`src/ui/room`, `shim/room.ts`, the watch-party games with it) and was
tried with two members in Chromium and Firefox on Node's hub. It stays React's for what is left:

| Left                                                                                        | What it takes                              |
| ------------------------------------------------------------------------------------------- | ------------------------------------------ |
| The pop-out window with video and chat (Document Picture-in-Picture); Rust opens video only | A second root for the kit to draw and hear |
| Vimeo and Twitch never seen playing (they play on neither side on the test machine)         | A machine that can play them               |

An address `/rmhtube/$code` among the `pages` of `page.json` turns it on. The reducer, the sync maths, the drift planner
and the link rules are held to the TypeScript by traces (`pnpm games:traces rmhtube`). A change to any of these pages is
made in both.

A reader Node does not name in 6 s, an answer that fails or is late, or a drawing that panics gets Rust's own page
saying so, with "Try again" (503, never kept). When Node answers a browser's page request with 404, `rmh-web` sends its
own "Nothing is at this address" page (`Documents::missing`) in its place.

A page in `PAGES` leaves some requests to React on purpose. The reply says which one drew it: only Rust's has
`server-timing: rust`.

| Page                                                         | Left to React                                                                                                                                                                                                                  | Decided in                            |
| ------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------- |
| `/admin/*`                                                   | Anyone who is not a site admin, whom React sends away (`Page::admin`); and the admin pages not yet in `PAGES`                                                                                                                  | `pages/mod.rs`                        |
| `/elections/*`                                               | The overview, map, races, ballot, forecast, leagues, newswire and watch; on a page Rust draws, any `?room=`: the Briefing Room opens over it                                                                                   | `pages/elections/`                    |
| `/adaptive-intelligence*`                                    | Every page but careers, contact, credits, ethics and open-problems: the overview, fly, lab, models, simulations, emulator, method, ledger, compute, neuromorphic and the 404                                                   | `pages/adaptive/`                     |
| `/deadlock` and under                                        | A player’s record, the stats page `/deadlock`, `/ask`, `/editor`, `/my-builds`, `/b/:slug`, which are not in `PAGES`; an admin on `/stack`; a list of game builds asked for no language by a reader whose language has its own | `pages/deadlock/`                     |
| `/blog/:slug`                                                | A member, `?p=`, a draft or a 404, a Log with glossary links, marked passages or public notes, any in a build with an `article-end` ad unit                                                                                    | `blog.rs`                             |
| `/spaces/:id`                                                | A site admin: moderating a room is there                                                                                                                                                                                       | `pages/spaces.rs`                     |
| `/compete`                                                   | A member who shut themselves out of money games, at `?tab=wagers`                                                                                                                                                              | `compete.rs`                          |
| `/wager/:id`                                                 | A member who shut themselves out of money games                                                                                                                                                                                | `wager.rs`                            |
| `/rmexchange/trade/:id`                                      | A card the reader may not read, which React answers as not found                                                                                                                                                               | `trade.rs`                            |
| `/news/:slug`                                                | A story written for the site, in a build without its island widgets (they anchor its highlights)                                                                                                                               | `news_article.rs`                     |
| `/rmh-research/*`                                            | A paper address that React sends on (an old title, a DOI the index knows by its own id), a search or paper whose answers fail; and the room, which no Rust page has                                                            | `pages/research/`                     |
| ------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------                                               | ------------------------------------- |
| `/games/inventory`, `/games/trades`, `/games/trades/new/:id` | A visitor, whom React sends to sign in                                                                                                                                                                                         | `card_inventory.rs`, `card_trades.rs` |
| `/games/trades/new/:id`                                      | A member who does not exist, a stranger or yourself: React says the page is not there                                                                                                                                          | `card_trades.rs`                      |
| `/games/market/:game/:card`                                  | A card that does not exist: React says so                                                                                                                                                                                      | `card_market.rs`                      |
| `/games/store/:id`                                           | A title the Store does not list, which React says is not there                                                                                                                                                                 | `games_store_title.rs`                |
| `/games/:id`                                                 | Nightrail (its trick board); a member with records in a scored game (the chart of their bests); what the library does not list; `/es/...` for a title with no pages per language                                               | `steam/title.rs`                      |
| `/games/:id/guides/:guide`                                   | `new`, and the guide's author (the editor, publishing, deleting, the history link); a guide that is not there                                                                                                                  | `steam/guide.rs`                      |
| `/games/:id/guides/:guide/history`                           | Whoever may not read it, and a guide that is not there, which React answers                                                                                                                                                    | `steam/history.rs`                    |
| `/slice-it/player/:handle`                                   | A handle or id nobody holds, which React answers as not found                                                                                                                                                                  | `slice_pages.rs`                      |

`draw` answers `None` to leave a request to React. Every post is drawn (`Post::can_draw` turns away only what is no
post): in a list such an item is left out or is a link to its own page, and a community with one is React's.

A post's own page is Rust's for every reader. What a post carries besides its words is asked for and worked on by a part
of its own (`browser/post_extras.rs`): a vote, a ranked ballot, a code snippet, a vibe and a trade card. A running vibe
talks to the site through the TypeScript bridge (`components/rmhvibe/feed-widget.ts`, a widget of the island build), and
a build without its islands shows the vibe's card with a Run that does nothing.

### When something is wrong

Not found, no access and a failure are one design: `ui/src/ui/astray.rs`, and `components/errors/Astray.tsx` for React,
with one sheet (`sheets/astray.css`) and one list of nearest places (`crates/ui/places.json`). A place is chosen by the
address's first part alone, and nothing of the address is written out.

Two pages need nothing else to load, and `rmh-web` writes them whole (`crates/server/src/standalone.rs`): `/offline`,
which the service worker keeps, and the page a browser gets with a 503 while Node is away. Apache sends the second in
English (`crates/server/pages/down.html`) when the whole container is away.

### What a refused request says

The site's API refuses in English beside a code (`lib/errors/codes.ts`), and React carries every sentence to the
browser. Here `browser::api` asks `rmh-web` for the one it needs, `/api/rs/refusal`, and the error a caller gets already
reads in the page's language, a day in the reader's own time zone included. In English the server's words are the
sentence and nothing is asked. A caller shows `ApiError::message` as it is and never compares it with English words.

### A page before its lists

The browser needs the frame, the title and the controls first, and none of them wait for a database. A page with
`early: true` in `PAGES` is sent in two parts when its answers take longer than 40 ms (`PATIENCE` in
`crates/server/src/main.rs`):

1. The document up to the inside of `<main>`, with the page drawn from no answers at all: its real title, tabs and
   search field, and still blocks (`layout::Waiting`) in the shape of the lists. The navigation comes before `<main>` in
   the document, so a reader can already leave.
2. The page itself, drawn when the answers are in. It follows the first drawing in `<main>`, and `.page-wait:has(+ *)`
   takes that one out of sight in the same frame. If the answers do not come, a message with "Try again" follows
   instead: React cannot take over a page that has been started.

So `draw` of such a page runs without answers: it asks `early()` before it reads any, and uses `Waiting` where a list
goes. A page whose title, status or colour comes from its answers cannot be early: a post, a profile, a community. A
page Cloudflare keeps for everyone is sent whole, since nobody but its first reader in half a minute waits for it.
`testing/e2e/early-page.mjs` slows every list to 3 s, then breaks them, and checks what is on screen.

What a page loads, in order: the document with its styles (a first visit) or a preloaded sheet, the body font, the
globe, the pictures in the first screen, and last, at low priority, the WebAssembly. Nothing on the page waits for it.

## What runs in the browser

Every page is a whole document on the server, and a link moves to the next one without loading it
([page moves](#page-moves)). What a reader operates on a page is an island (`#[island]`, in `crates/ui/src/islands/`):
the server draws it with the rest, and the same code takes it over in the browser. A page without `script: true` loads
this code for a member only, whose frame needs it.

Most of the frame is not an island. A behaviour (`crates/ui/src/browser/`) finds the server's markup and moves, measures
or marks it: the bar beside the globe, the margin's rows, the altimeter, the reports of errors and speed. It costs no
hydration, so use one wherever the markup stays, and an island where the content changes. `browser::attach()` lists
them. Arithmetic goes to `crates/ui/src/calc/`, where `cargo test` reaches it.

[The globe](design/navigation.md) is the exception: one TypeScript script (`lib/planet/`) that React and Rust pages both
run, built as a widget and loaded on every page, one with no other script included. It moves to Rust when React goes.
The names and the still tree are in the document already, from the same sums in Rust (`crates/ui/src/shell/tree.rs`,
`still.rs`).

Explore's sky is the other: the nebula's painter (`components/explore/nebula/`) stays TypeScript. The server draws the
stage and its links, and the `explore` part asks for the widget when the browser is idle, never under Still motion,
which keeps the CSS sky.

Every page with script loads the same main file, so `pnpm web-rs:client` fails when it is over 240 KB compressed. What
only some pages need, or only some readers open, is fetched when it is wanted: `crates/ui/src/browser/lazy.rs` names
each such part, and the build moves it, and all that nothing else uses, into a file of its own. A part must be reached
through `lazy.rs` alone, and by something: a direct call from elsewhere, or no caller, puts its code in the main file. A
page that always needs a part names it in `Page::parts`, and the server's page asks for it early.

While something must go on through a page change, such as a call, `browser/stay.rs` opens the next page in one
full-window frame over this document. Follow a link from code with `browser::go(path)` or `stay::go(url)`, never with
`location.assign`, so that it does.

- `pnpm web-rs:client` builds `web-rs/client/`: one JavaScript and one WebAssembly file, named by their content.
- An island draws the same thing on both sides the first time. What only the browser knows (storage, the window's size,
  the answer to a request) goes into a signal afterwards. Code for the browser alone is in `crates/ui/src/browser/`,
  built with the `hydrate` feature, and the server's with `ssr`.
- A page in another language carries the words its islands use, and no others, in `#rmh-words`. `crates/ui/build.rs`
  collects the keys from `src/islands/`, `src/browser/` and `src/calc/`, so keep keys literal there.

### Page moves

Owner, 2026-12-30: "its still not perfectly smooth through navigation/page changes (firefox) it needs to be seamless!"
Until then every link loaded a document. Firefox has no cross-document view transition and no speculation rules, so it
threw the page away with its canvas, compiled everything again and showed the gap: 300 to 380 ms.

`crates/client/pages.js` fetches the next page's HTML instead and puts its body, its own part of the head and its
stylesheets in place of this one's. The document, the shared sheets, the fonts, the compiled WebAssembly and the globe's
canvases stay. `crates/client/` holds the source and `web-rs/client/` the built file.

- **A page still starts as if it were loaded.** It gets a WebAssembly instance of its own, and everything that instance
  hangs on the window (listeners, timers, observers, sockets) goes through its `Realm`. So page code needs no clean-up,
  and hears `pagehide` and `pageshow` as it would from the browser's own back/forward cache. `scripts/web-rs/client.mjs`
  rewrites wasm-bindgen's glue to do this, and stops the build when the glue no longer has the shape it expects.
- **Back gives the page as it was left**, with its scrolled boxes and what was typed. Three pages are kept on hold; an
  older one is asked for again. A page is not kept with an open socket or stream after `pagehide`, before it has
  started, or with `[data-no-keep]` on it.
- **It is read ahead**: after 90 ms under a pointer, or as a finger goes down. A page whose lists are slow is shown
  [as far as it is](#a-page-before-its-lists) after 120 ms without a byte.
- **It writes first and measures once.** The swap touches the document in one go; whatever asks where something is
  (scroll, focus) comes after it. A second restyle of the new page was a third of the time in Firefox.
- **From a page React draws, none of this runs.** A link there to an address in `PAGES` loads the document
  (`lib/router/rust-pages.ts`), so nobody meets React's older version of a page that has its new design. Moves by code
  (`router.navigate`) and links during a call stay in React.
- **A document is loaded as ever** for anything not in `PAGES`, another language, a sign-in or sign-out, another build
  of the site, an answer that did not come from Rust, and during a call (`browser/stay.rs`).

A script that runs beside the pages (the globe, the space behind them, ads, the idle screen) listens on `document`:

| Event       | When                                                    | `detail`                                                     |
| ----------- | ------------------------------------------------------- | ------------------------------------------------------------ |
| `rmh:go`    | A move begins, before the next page is here             | `url`, `back`, and `top`, where a page that comes back stood |
| `rmh:out`   | The next page is here and this one is about to go       | `wait`: push a promise to finish a movement first            |
| `rmh:leave` | This page goes now                                      |                                                              |
| `rmh:page`  | The next page is in place, and again when its lists are | `filled`, the second time                                    |
| `rmh:gone`  | A page that went is not kept, or no longer              | Its nodes                                                    |

What such a script adds to `<body>` goes with the page, unless it has `data-rmh-stays`. From such a script follow a link
with `window.__rmhGo?.(url)`.

What is in the main file every reader loads, so watch three things. An entry of `browser/lazy.rs` that nothing calls
puts its whole part there (`client.mjs` stops the build on it). So does a direct call past `lazy.rs`. And a generic
function is there once for every type it is used with: `fetch` and `api::get` pass a boxed future on for that reason,
which took 40 KB out.

## What the build hands over

`pnpm web-rs:bridge` runs at the end of `build:frontend` and writes `.output/server/web-rs.json`: the stylesheets of
each route, the pre-paint script, JSON-LD, the security header and the translations of the namespaces in
`crates/ui/namespaces.json`. `rmh-web` reads it when it starts. English is in the Rust source, as `defaultValue` is in
React.

## Move a page

1. `node scripts/web-rs/tsx-to-leptos.mjs <file.tsx>` writes a first draft. Finish it by hand.
2. Add it to `PAGES`, and its namespace to `namespaces.json`. `pages/news.rs` is an example with data, tabs, a search
   and a head of its own. The new file goes in [the area it belongs to](#the-crates-of-pages-and-endpoints).
3. Give it [a ground](design/epoch.md): its set in `crates/ui/src/ground.rs`, that set's view in
   `lib/planet/space/views.json` and its colour in `crates/ui/sheets/ground.css`. `cargo test` names a page without one.
4. New icons: write `Icon::Name`, then `pnpm web-rs:icons`.
5. `testing/e2e/rust-pages.mjs` opens a path with `:param` through a link on the page above it. If no link is there,
   name the page that has one in its `PARENT`.
6. Run `cargo fmt`, `cargo clippy --all-targets`, `cargo clippy -p site-client --target wasm32-unknown-unknown` and
   `cargo test` in `web-rs/`, and `pnpm test scripts/web-rs/__tests__/web-rs.test.ts`.

## Run it

`pnpm dev` does not start Rust; React draws every page there. To run what production runs, with the database and Redis
settings of [testing](testing.md):

```bash
NITRO_PRESET=node-cluster pnpm build:frontend && pnpm web-rs:build && pnpm web-rs:client
```

```bash
WEB_RS_BIN=web-rs/target/release/rmh-web NODE_ENV=production node server/web-cluster.mjs
```

`pnpm web-rs:client` needs `wasm-bindgen` (`cargo install wasm-bindgen-cli`, at the version in `web-rs/Cargo.lock`),
`wasm-split-cli` (`cargo install wasm_split_cli_support --version 0.2.5 --features build-binary`) and `wasm-opt`
(binaryen).

`WEB_RS=0` turns Rust off: the workers answer on the port themselves and React draws every page. It is also the way back
in production: set it in the environment file and deploy again. `crates/server/src/main.rs` lists the other variables
`rmh-web` reads.

## Tests

- `testing/integration/web-rs-parity.test.ts` fetches the pages in every language from Rust and from React and compares
  head, body and headers. It runs against the candidate image on every pull request. A page with a sheet of its own is
  left out, since it is not meant to look like React's, and so is one with a `:param` in its path.
- `testing/e2e/rust-pages.mjs` opens every page of `PAGES` in Chromium and Firefox, in Night and Day, at desktop and
  phone width: no errors, nothing wider than the window, and the page's script answers ([testing](testing.md)). Run it
  before a pull request that changes `web-rs/`.
- `testing/e2e/page-moves.mjs` moves between pages in Chromium, Firefox and WebKit and compares each with the same page
  loaded; it also checks Back, the keyboard, and that nothing is left in memory. `lib/planet/__tests__/pages.test.ts`
  covers `Realm` and the choice of links.
- `testing/e2e/early-page.mjs` checks [a page before its lists](#a-page-before-its-lists) in both browsers.
- `scripts/web-rs/__tests__/web-rs.test.ts` holds the words, icons, addresses and compiler version to the site's own.
- `server/__tests__/web-cluster.test.ts` covers starting, replacing and stopping it.
- `testing/e2e/rust-games.mjs` and `games-kit.mjs` do the same for the games and what they share
  ([games](./rust-games.md#move-a-game)).
- The `web-rs` job in `ci-checks.yml` runs format, clippy and the crates' own tests.

## What was measured

**The build that ships.** The image compiles the server with Leptos's `erase_components` (one type for every element,
not a new one for each), sixteen units and nothing optimised across crates (`profile.release` in `web-rs/Cargo.toml`,
`ENV RUSTFLAGS` in the `Dockerfile`). Before, the same code took 39 minutes of the image build and grew with every page.
Now it takes a few, the binary is 19 MB in place of 94, and eight pages raced fifty times each are the same to the byte
and drawn as fast (`/news` 2.61 ms against 2.68, `/library` 6.19 against 6.31, `/` 3.17 against 3.33).

2026-12-28, one machine with four cores, the production build, two Node workers. The load came from the same machine.

|                                  | React on Node  | Rust                               |
| -------------------------------- | -------------- | ---------------------------------- |
| `/privacy`, one visitor          | 5.1 ms         | 0.07 ms                            |
| `/privacy`, 16 connections       | 406 a second   | 14,123 a second                    |
| `/games` (then drawn by Node)    | 10.6 ms        | 10.5 ms through Rust               |
| `/api/health`, one               | 0.8 ms         | 1.1 ms through Rust                |
| Memory after the integration run | 1.0 and 1.6 GB | 48 MB, beside the two Node workers |

The Rust figures are for a page already drawn and kept. Passing a request on costs about 0.3 ms.
