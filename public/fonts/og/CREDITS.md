# Fonts for the Open Graph card renderers (satori reads TTF, OTF and WOFF, not WOFF2)

Built by `scripts/gen-og-fonts.py`. Which family each face serves is in `lib/og/fonts.server.ts`.

| File | Source | Author | Licence | URL | Taken | What changed |
| ---- | ------ | ------ | ------- | --- | ----- | ------------ |
| `ImFellEnglish-400.ttf`, `ImFellEnglish-400-italic.ttf` | `@fontsource/im-fell-english` 5.3.0, the Latin 400 roman and italic files vendored under `app/fonts/vendor/@fontsource/im-fell-english` | Igino Marini (the IM Fell types, from the Fell types of Oxford) | OFL-1.1 with Reserved Font Name (`LICENSE` beside the vendored files) | https://iginomarini.com/fell/ | 2026-12-07 | WOFF2 decoded to TTF with fontTools. Outlines, tables and name untouched, so the reserved name stands. Used for the RMH Deeplink card only. |
| `Inter-400.ttf`, `Inter-600.ttf` | `@fontsource-variable/inter` 5.3.0 (Inter 4.001), the Latin variable file vendored under `app/fonts/vendor/@fontsource-variable/inter` | The Inter Project Authors (Rasmus Andersson) | OFL-1.1 (`LICENSE` beside the vendored files) | https://github.com/rsms/inter | 2026-12-13 | WOFF2 decoded with fontTools and pinned to static instances at wght 400 and 600 (`fontTools.varLib.instancer`, the same step as the Geist jobs in `scripts/gen-og-fonts.py`, which does not yet list Inter); outlines and name otherwise untouched. About 66 KB each. Used for the Adaptive Intelligence cards only (`lib/og/ai-card.server.tsx`). |

Not yet checked here: `Geist-*.ttf` and `GeistMono-*.ttf` (instances of `@fontsource-variable/geist` and `geist-mono`, OFL-1.1) and
`DMSans-*.ttf` (an instance of `@fontsource-variable/dm-sans`, OFL-1.1). Their packages' licences are in `node_modules`; rows are owed.
