# Left over from claude/port-study

One line each: what is missing or not proven.

- /study/:deckId/edit stays React's for a deck with a picture-occlusion card or a card with a sound, and with `?tool=`: the mask editor and the sound recorder are not ported.
- Deck page and editor: rating averages are not written for the reader's locale; test history shows the time only once the script runs.
- Deck page and editor: import, pictures, suggestions, the updates dialog, invitations, pace and rating not pressed in a browser.
- Sign-in: two-step, passkeys, the emailed code, Turnstile, the picture crop and password managers not proven in a browser.
- Sign-in: real consent flow from another app not run end to end.
- Error pages: the Apache copy and the service worker not tried on the live setup; 403, 429 and after-frame failures not looked at.
- Error and sign-in pages in other languages are English until the catalogs are translated.
- /study/review: reading aloud and recorded sounds not heard in a browser.
- English "Study {{count}} due card" has no plural in `locales/en/feed.json` (React has the same).
- Calendar batch mends not re-checked in a browser (New York time, Japanese month names, the poll grid at 390px).
- /discord/lights-out has no Rust Discord mode; Slice It, Lights Out and Vibes are still React's from the Rust picker.
- /join, /join/:code: not opened in a browser (form, sign-in link, adding a world with and without a password, refusals, copy, Arabic, 390px); the Vite build's `/join` stylesheet lists in `bridge.ts` not built.
- /join/:code: the share picture's address has no `?v=` (as other Rust pages); "Copy the code" has no fallback where the Clipboard API is missing and no toast when it fails.
- /rmh-internal-affairs: headers read off the Node code, not compared with a running Node; the report-only nonce is new on each answer and on no script, as there.
- /rmh-internal-affairs/constructor (and other names of `Object`): React answers 200 with rubbish (`PAGES[params.page]`); Rust answers 404.
- `scripts/web-rs/__tests__/web-rs.test.ts` and typecheck not run for the new Dockerfile, CI and `bridge.ts` lines.
- /kaikaidebtcounter: not opened in a browser (no server): looks against React, both themes, 390px, Arabic, the three canvas views and their dragging, the stream of new lines, the streamed answer, sounds and the fast digits are unproven; it has no `e2e.mjs`.
- /kaikaidebtcounter: the Rust page draws the counter and log after asking `/api/kaikai-debt` (React has them in the first document); the views in space use a native select and range inputs, and toasts are the page's own, not sonner.
- /kaikaidebtcounter: the log's ask-ahead of 1200 px is a tall marker on the kit's `data-seen` (600 px), not pressed; in other languages "covers N years" takes the plain form, not the plural rule's.
- /kaikaidebtcounter (React, kept as it is): the log retries only once after it has caught up, and may read "nothing new" before its state update runs; a line the stream tells of before the POST answers is counted twice; `api()` gives up on an appraisal after 15 s though the line may still be added; the panel's score dial differs from the hero's until the stats have come.
- last-pages looked at once in Chromium, signed out only (join empty and unknown code, internal affairs, debt counter with no entries of members'): adding a world, adding a debt, the ask panel, stats and sounds not pressed.
- Discord mode (/discord, /discord/rmhbox) waits (`WEB_RS_WAITING=1`): nothing of it was tried inside Discord, only against `testing/e2e/discord-activity.mjs` (Chromium; its token endpoint and hub are stand-ins, Firefox not run, not run in CI).
- Discord mode: whether Discord's client answers a second handshake in one frame (picker to Slice It, Lights Out or Vibes, which reload) is unproven; so is the referrer restore (`keepDiscordParent`) on Discord's mobile apps.
- Discord mode: the proxy itself (`/.proxy` mappings, its CSP, /assets/rs/ and WebAssembly through it) and the real token exchange and hub with a `discordToken` are unproven.
- Discord mode: needs `VITE_DISCORD_ACTIVITY_CLIENT_ID` and the socket URLs where `bridge.ts` runs; not checked in the Dockerfile's build of the Rust pages.
- Discord mode: a root URL mapping to `/` lands on the Rust home page, which does not send a Discord frame to /discord as `__root.tsx` does.
- Discord mode: Back to games and the other leave of Slice It and Vibes return to React's picker; links to player and minigame pages do nothing (React sends them back to the picker).
- Discord mode: not compared picture by picture with React's, Arabic and 390px not looked at; playtime, recents and card drops of the kit are asked for without a session.
