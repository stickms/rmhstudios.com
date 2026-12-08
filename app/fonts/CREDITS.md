# Font records

Faces self-hosted under `app/fonts/vendor/` (Fontsource packages, vendored by `pnpm fonts:vendor`, rewritten into the
`app/fonts/*.css` sheets by `pnpm fonts:generate`). Each family's licence text sits beside its files as `LICENSE`, and
`VERSION` names the package version taken. This file is the record SR4 asks for; it starts with the faces added for the
redesign of RMH Elections on 2026-12-07. Faces vendored earlier have no row here yet: they are unchecked, not cleared.

## RMH Elections (display faces: one page each, programme registry `faces.md`)

| Family      | Package                            | Version | Licence                            | Used by (loaded only there)                                       | Subset shipped                          | Taken on   | Note                                                                             |
| ----------- | ---------------------------------- | ------- | ---------------------------------- | ----------------------------------------------------------------- | --------------------------------------- | ---------- | -------------------------------------------------------------------------------- |
| Alumni Sans | `@fontsource-variable/alumni-sans` | 5.3.1   | OFL-1.1 (Google Fonts, Fontsource) | `/elections` overview: scoreboard display, wght 800-900           | Latin preloaded; others `unicode-range` | 2026-12-07 | Licence read in the package `LICENSE`; the OFL text ships beside the files.      |
| Epilogue    | `@fontsource-variable/epilogue`    | 5.3.1   | OFL-1.1 (Google Fonts, Fontsource) | `/elections/map`: postal codes in tiles and the plate title       | Latin preloaded; others `unicode-range` | 2026-12-07 | Replaces Anybody from the first design doc (Anybody stays on Datacenter campus). |
| Domine      | `@fontsource-variable/domine`      | 5.3.1   | OFL-1.1 (Google Fonts, Fontsource) | `/elections/races`: returns-table running head and race names     | Latin preloaded; others `unicode-range` | 2026-12-07 | Replaces Old Standard TT (vendored copy removed with Deeplink's lapis revision).                       |
| Overpass    | `@fontsource-variable/overpass`    | 5.3.1   | OFL-1.1 (Google Fonts, Fontsource) | `/elections/calendar`: Highway Gothic descendant, tabular figures | Latin preloaded; others `unicode-range` | 2026-12-07 | Overpass Mono is not used: the page uses `tabular-nums` of Overpass itself.      |
| Libre Franklin | `@fontsource-variable/libre-franklin` | 5.3.1 | OFL-1.1 (Google Fonts, Fontsource) | `/elections/ballot`: contest heads in caps, wght 800-900 | Latin preloaded; others `unicode-range` | 2026-12-07 | Licence read in the package (`LICENSE` beside the files). |
| Inconsolata | `@fontsource-variable/inconsolata` | 5.3.1 | OFL-1.1 (Google Fonts, Fontsource) | `/elections/ballot` (typed entries) and `/elections/newswire` (the whole roll) | `wght` axis only, Latin; others `unicode-range` | 2026-12-07 | Clean mono from the programme registry; replaces Courier Prime and Special Elite. |
| Alfa Slab One | `@fontsource/alfa-slab-one` | 5.3.1 | OFL-1.1 (Google Fonts, Fontsource) | `/elections/forecast`: the poster title, numerals and button codes | Latin preloaded; others `unicode-range` | 2026-12-07 | One weight (400). |
| Podkova | `@fontsource-variable/podkova` | 5.3.1 | OFL-1.1 (Google Fonts, Fontsource) | `/elections/leagues`: programme slab for headings, table head and position numerals | Latin preloaded; others `unicode-range` | 2026-12-07 | Replaces Space Mono flap from the first design. |
| Oswald | `@fontsource-variable/oswald` | 5.3.1 | OFL-1.1 (Google Fonts, Fontsource) | `/elections/watch`: lower thirds, tally words and the rail headings | Latin preloaded; others `unicode-range` | 2026-12-07 | Replaces Barlow Semi Condensed. |
| Noticia Text | `@fontsource/noticia-text` | 5.3.1 | OFL-1.1 (Google Fonts, Fontsource) | `/elections/methodology`: the title, step heads and clause heads (400, 700, 700 italic) | Latin only; Latin file preloaded | 2026-12-07 | Licence read in the package `LICENSE`, vendored beside it. |
| PT Serif | `@fontsource/pt-serif` | 5.3.1 | OFL-1.1 (Google Fonts, Fontsource) | `/elections/methodology`: the reading text (400, 400 italic, 700) | Latin only | 2026-12-07 | Reading serif for Elections per the face registry. |

Chrome and body faces of the same site (Space Grotesk, Space Mono) were vendored before this record and are OFL-1.1.
Rozha One was removed in Elections chunk 3, when the last page that set type in it was redesigned; the 404 and error
pages use the chrome face (Space Grotesk) and Space Mono.

## RMH Deeplink (the lapis thread: one display face, one text face; programme registry `faces.md`)

| Family | Source | Version | Licence | Used by (loaded only there) | Subset shipped | Taken on | Note |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Deeplink Garamond (EB Garamond, upstream) | Google Fonts repository, `ofl/ebgaramond` (Georg Duffner and Octavio Pardo; no Reserved Font Name) | v1.003, sha256 in `app/fonts/vendor/upstream/deeplink-garamond/VERSION` | OFL-1.1 (`OFL.txt` beside the files) | every `/deeplink` route: text and real small capitals (`smcp`, `c2sc`, `onum`, `lnum`) | Latin, variable `wght`, roman and italic; rebuilt by `scripts/fonts/subset-deeplink-garamond.sh` | 2026-12-07 | The Fontsource build of EB Garamond strips these features. Named "Deeplink Garamond" so it never collides with the shared "EB Garamond" face (a choice, not a licence duty). |
| IM Fell English | `@fontsource/im-fell-english` | 5.3.0 | OFL-1.1 with Reserved Font Name (`LICENSE` beside the files) | every `/deeplink` route: titles, numerals, wordmark | Latin, 400 roman and italic, the Fontsource files as they are | 2026-12-07 | Used unmodified, so the reserved name stands. Never subset or edited here without a rename. Also re-wrapped as TTF, outlines and name unchanged (`public/fonts/og/ImFellEnglish-400*.ttf`, `scripts/gen-og-fonts.py`), for the Deeplink link-preview card only. |
| IM Fell French Canon | `@fontsource/im-fell-french-canon` | 5.3.1 | OFL-1.1 with Reserved Font Name (`LICENSE` beside the files) | `/deeplink` index only: the hero, 57.6px and up | Latin, 400 roman and italic, as they are | 2026-12-07 | The large-size cut of the Fell types. |
| JetBrains Mono | `@fontsource-variable/jetbrains-mono` | vendored earlier | OFL-1.1 | every `/deeplink` route: figures, readouts and axes only | per `unicode-range` | 2026-12-07 | Fenced to measurements; no mono eyebrows or nav. |
| STIX Two Math | `@fontsource/stix-two-math` (STIX Fonts Project) | 5.3.1, sha256 in `app/fonts/vendor/upstream/stix-two-math/VERSION` | OFL-1.1 (`OFL.txt` beside the file) | `/deeplink` capability folios, Instrument, Methods and Co-scientist: every MathML formula (the one face with an OpenType MATH table, so radicals, fraction bars and script shifts draw right) | ASCII, Latin-1, Greek, math operators, arrows, math alphanumerics; features `ssty`, `dtls`, `flac`, `kern`, `rtlm`; MATH table kept; 86 KB; `pyftsubset` | 2026-12-07 | Used under its own name; preloaded on the four routes that set formulas. |

Retired from Deeplink in the lapis revision and removed from `app/fonts/vendor/`: DM Serif Display, Cardo, Old Standard TT, Bellefair, STIX Two Text and Brygada 1918 (chunk A). Antonio, Fira Sans, Zilla Slab, Michroma, Share Tech Mono, Oxanium and League Gothic left with chunk B (the pages that set type in them were redesigned); Public Sans stays vendored because `choice-rules.css` uses it.
