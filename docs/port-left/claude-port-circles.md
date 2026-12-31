
## games-pages

- Left to React: `/games/$gameId` (reviews, guides, replays, achievements, AI panel: its data is a server function with no endpoint), guides and guide history, `/games/hub/$gameId` and threads, `/games/inventory` (gems, unpack, craft, sell), `/games/market/$gameId/$cardIndex` (sell, buy orders), `/games/trades/new/$id`, `/games/profile/$id`, `/games/store` and `/games/store/$gameId`, `/games/slice-it`. None has a Rust page, so their money actions are React's as before.
- `/games/groups/$slug` is only a redirect route (not touched).
- New endpoints `GET /api/games/market` and `GET /api/games/trades` have no tests and are not in the site-reference docs (`pnpm docs:site` not run).
- Steam frame in Rust: the offers badge is the number of incoming offers from `/api/games/trades` (React counts the rows; the list reads at most 60). Sidebar links are plain document links.
- `/games/:id/updates`: Load more takes the next notes from the page drawn at `?cursor=`; new notes do not fade in. The RSS `alternate` link and share-picture alt are the frame's defaults.
- Shop: coin count is grouped with commas in every language.
- Not looked at in Arabic, Day, 390px, Firefox; buttons that move coins or cards not compared row by row with React under two requests at once (they post to the same endpoints, one at a time per item); no `page-moves.mjs` entries.
- TypeScript fault: `KIND_LABELS` and rarity names in the Steam shop are not translated.

## react-keeps

- /kaikaidebtcounter is not ported: a whole app (counter, credit model, analytics with three canvas renderers, synthesised sound, live stream, endless log; about 270 KB of TypeScript in the stats panel and its libraries alone). It needs a writer of its own.
- /news/:slug without island widgets stays React's: the image build makes the islands before `web-rs:bridge`, so it does not happen in production.
- /c, /thread and /u/:userid/post with something that is no post (`Post::can_draw`) still go to React: those endpoints return posts alone, so it does not happen.
- /daily?tab=connections: port-g-daily's hub leaves this tab out of its game (`reactQuery`), and the request then finds this page. Its entry in `bridge.ts` (`/daily/`, app tier) has to be kept beside that branch's `APP_SHEETS`. Not tried with the two joined, nor in Arabic, at 390px or in Firefox.
- /compete and /wager/:id: a member's exclusion is read from /api/settings/play-limits (now asked on every member view); when that answer fails the page is React's. The date is written in UTC.
- A `/:` page whose first answer is 404 now says nothing is at the address, in the shared words, and not the React page's own words for it. Such a 404 is kept by nobody.
- /compete at a member's address (`view=mine`, `scope=friends`, `status=yours`) shows a visitor a sign-in button.

## study

- /study/:deckId/edit and the deck page's card forms now have the mask editor and the sound recorder in Rust. Only a failed API answer goes to React.
- Mask editor and recorder tried in Chromium with a fake microphone only: not Firefox, Safari, touch, a real microphone, the 15 second stop or a refused microphone.
- Not looked at in Night, Arabic or at length on a phone; `rust-pages.mjs` and `page-moves.mjs` not run on these pages.
- A non-owner editor's form not pressed in a browser: it sends no sound fields, and the server strips and keeps them anyway.
- The mask editor's picture keeps its old description as alt text until the picture or a mask changes (React follows each key).
- TypeScript fault: `CardForm` sends `frontSound: null` and `backSound: null` for an editor, who has no sound fields (the server ignores them).

## deeplink-homes

- Not ported: every /deeplink route (a microsite of about 15,000 lines of TSX with its own layout, data and figures) and every /homes route (about 7,000 lines: map, forms, uploads). Each needs writers of its own.
- Not ported: /discord, /discord/lights-out, /discord/rmhbox are Discord Activities: the Discord SDK handshake and then an embedded React game, with no page of their own.
- /controller/:code: pressed in no browser against a live hub (this machine has no VITE_SOCKET_URL, so it stays on "Connecting"); a build without that variable connects nowhere, where React uses the same origin. React also sets user-scalable=no in the viewport; the Rust document does not. No controller:leave is sent: closing the page drops the socket.
- /im/join and /im/join/:code: Chromium at 390px only; not Night, Arabic, Firefox or 1280px; no page-moves entries. The copy button shows a toast but not the check mark.
- The unit test in web-rs/crates/ui/src/calc/dh_codes.rs has not run: the site-ui test build was killed for memory (SIGKILL) both times. The needless-borrow clippy warning in pages/dh_rooms.rs is mended, clippy not run again after it.
