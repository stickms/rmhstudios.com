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
- /discord, /discord/lights-out, /discord/rmhbox stay React's: each mounts React games inside the Discord Activity with the Discord SDK, so it can move only when the Rust crates of RMHbox, Slice It, Lights Out and Vibes have a Discord mode.
