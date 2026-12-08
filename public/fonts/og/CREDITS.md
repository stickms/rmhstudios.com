# Fonts for the Open Graph card renderers (satori reads TTF, OTF and WOFF, not WOFF2)

Built by `scripts/gen-og-fonts.py`. Which family each face serves is in `lib/og/fonts.server.ts`.

| File | Source | Author | Licence | URL | Taken | What changed |
| ---- | ------ | ------ | ------- | --- | ----- | ------------ |
| `ImFellEnglish-400.ttf`, `ImFellEnglish-400-italic.ttf` | `@fontsource/im-fell-english` 5.3.0, the Latin 400 roman and italic files vendored under `app/fonts/vendor/@fontsource/im-fell-english` | Igino Marini (the IM Fell types, from the Fell types of Oxford) | OFL-1.1 with Reserved Font Name (`LICENSE` beside the vendored files) | https://iginomarini.com/fell/ | 2026-12-07 | WOFF2 decoded to TTF with fontTools. Outlines, tables and name untouched, so the reserved name stands. Used for the RMH Deeplink card only. |

Not yet checked here: `Geist-*.ttf` and `GeistMono-*.ttf` (instances of `@fontsource-variable/geist` and `geist-mono`, OFL-1.1) and
`DMSans-*.ttf` (an instance of `@fontsource-variable/dm-sans`, OFL-1.1). Their packages' licences are in `node_modules`; rows are owed.
