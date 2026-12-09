# Font records

Faces self-hosted under `app/fonts/vendor/` (Fontsource packages, vendored by `pnpm fonts:vendor`, rewritten into the
`app/fonts/*.css` sheets by `pnpm fonts:generate`). Each family's licence text sits beside its files as `LICENSE`, and
`VERSION` names the package version taken. This file is the record SR4 asks for; it starts with the faces added for the
redesign of RMH Elections on 2026-12-07. Faces vendored earlier have no row here yet: they are unchecked, not cleared.

## RMH Elections (the returns edition: three faces for the whole site, `/elections` and every page under it)

| Family         | Package                               | Version | Licence                            | Used by (site-wide, `app/fonts/elections.css`)                                          | Subset shipped                                          | Taken on   | Note                                                                                                                      |
| -------------- | ------------------------------------- | ------- | ---------------------------------- | --------------------------------------------------------------------------------------- | ------------------------------------------------------- | ---------- | ------------------------------------------------------------------------------------------------------------------------- |
| Libre Franklin | `@fontsource-variable/libre-franklin` | 5.3.1   | OFL-1.1 (Google Fonts, Fontsource) | headline and UI face, wght 400-900; Latin file preloaded by `app/routes/elections.tsx` | Latin, Latin-ext, Vietnamese by `unicode-range`          | 2026-12-07 | Licence read in the package (`LICENSE` beside the files). Replaces Space Grotesk as the bar and body face.                 |
| PT Serif       | `@fontsource/pt-serif`                | 5.3.1   | OFL-1.1 (Google Fonts, Fontsource) | reading face: dispatches, bulletin, methodology clauses (400, 400 italic, 700)           | Latin only                                              | 2026-12-07 | OFL text beside the files.                                                                                                 |
| Space Mono     | `@fontsource/space-mono`              | 5.3.0   | OFL-1.1 (Google Fonts, Fontsource) | data face: counts, times, datelines (400, 700)                                           | Latin, Latin-ext, Vietnamese by `unicode-range`          | 2026-12-07 | Vendored before this record; kept.                                                                                          |

Removed from the Elections routes on 2026-12-07 (scheme pass, `docs/superpowers/specs/2026-12-07-elections-site-scheme.md`):
Space Grotesk, Alumni Sans, Epilogue, Domine, Overpass, Inconsolata, Alfa Slab One, Podkova, Oswald and Noticia Text.
No other route used them, so their vendor folders were deleted. Rozha One was removed earlier, in Elections chunk 3.

## RMH Rebar & Rutabaga (site scheme, 2026-12-07)

| Family | Package                        | Version      | Licence | Used by (loaded only there)                                                    | Subset shipped | Taken on   | Note                                                                                                         |
| ------ | ------------------------------ | ------------ | ------- | ------------------------------------------------------------------------------ | -------------- | ---------- | ------------------------------------------------------------------------------------------------------------ |
| Besley | `@fontsource-variable/besley`  | see `VERSION` | OFL-1.1 | Rebar display (index, menu, course, kitchen, cellar), preloaded by the shell   | Latin          | 2026-12-07 | Moved from Cars, whose vendor folder stays because Cars still loads it. Replaces Noto Serif Display, Kode Mono, Bricolage Grotesque, Anonymous Pro and Gilda Display on chunk-A pages; those folders are deleted. |

## RMH Deeplink (the lapis thread: one display face, one text face; programme registry `faces.md`)

| Family | Source | Version | Licence | Used by (loaded only there) | Subset shipped | Taken on | Note |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Deeplink Garamond (EB Garamond, upstream) | Google Fonts repository, `ofl/ebgaramond` (Georg Duffner and Octavio Pardo; no Reserved Font Name) | v1.003, sha256 in `app/fonts/vendor/upstream/deeplink-garamond/VERSION` | OFL-1.1 (`OFL.txt` beside the files) | every `/deeplink` route: text and real small capitals (`smcp`, `c2sc`, `onum`, `lnum`) | Latin, variable `wght`, roman and italic; rebuilt by `scripts/fonts/subset-deeplink-garamond.sh` | 2026-12-07 | The Fontsource build of EB Garamond strips these features. Named "Deeplink Garamond" so it never collides with the shared "EB Garamond" face (a choice, not a licence duty). |
| IM Fell English | `@fontsource/im-fell-english` | 5.3.0 | OFL-1.1 with Reserved Font Name (`LICENSE` beside the files) | every `/deeplink` route: titles, numerals, wordmark | Latin, 400 roman and italic, the Fontsource files as they are | 2026-12-07 | Used unmodified, so the reserved name stands. Never subset or edited here without a rename. Also re-wrapped as TTF, outlines and name unchanged (`public/fonts/og/ImFellEnglish-400*.ttf`, `scripts/gen-og-fonts.py`), for the Deeplink link-preview card only. |
| IM Fell French Canon | `@fontsource/im-fell-french-canon` | 5.3.1 | OFL-1.1 with Reserved Font Name (`LICENSE` beside the files) | `/deeplink` index only: the hero, 57.6px and up | Latin, 400 roman and italic, as they are | 2026-12-07 | The large-size cut of the Fell types. |
| JetBrains Mono | `@fontsource-variable/jetbrains-mono` | vendored earlier | OFL-1.1 | every `/deeplink` route: figures, readouts and axes only | per `unicode-range` | 2026-12-07 | Fenced to measurements; no mono eyebrows or nav. |
| STIX Two Math | `@fontsource/stix-two-math` (STIX Fonts Project) | 5.3.1, sha256 in `app/fonts/vendor/upstream/stix-two-math/VERSION` | OFL-1.1 (`OFL.txt` beside the file) | `/deeplink` capability folios, Instrument, Methods and Co-scientist: every MathML formula (the one face with an OpenType MATH table, so radicals, fraction bars and script shifts draw right) | ASCII, Latin-1, Greek, math operators, arrows, math alphanumerics; features `ssty`, `dtls`, `flac`, `kern`, `rtlm`; MATH table kept; 86 KB; `pyftsubset` | 2026-12-07 | Used under its own name; preloaded on the four routes that set formulas. |

Retired from Deeplink in the lapis revision and removed from `app/fonts/vendor/`: DM Serif Display, Cardo, Old Standard TT, Bellefair, STIX Two Text and Brygada 1918 (chunk A). Antonio, Fira Sans, Zilla Slab, Michroma, Share Tech Mono, Oxanium and League Gothic left with chunk B (the pages that set type in them were redesigned); Public Sans stays vendored because `choice-rules.css` uses it.

Fashion scheme (2026-12-07, `docs/superpowers/specs/2026-12-07-fashion-site-scheme.md`): the site now uses two faces,
loaded once by `app/fonts/rmh-fashion.css`. Instrument Serif (`@fontsource/instrument-serif`, OFL-1.1; 400 and 400
italic, Latin) is the display face, and Newsreader (`@fontsource-variable/newsreader`, OFL-1.1; wght axis, roman and
italic) is the text face, the 600 capitals and the tabular figures. Removed from the Fashion routes: Italiana, Tenor
Sans, Prata, Yeseva One, Rufina, Lustria, Urbanist and DM Mono. No other route used Italiana, Tenor Sans, Prata, Yeseva
One, Rufina, Lustria or Urbanist, so their vendor folders were deleted; Great Vibes (`covid.css`) and Archivo
(`rmh-pmc.css`) stay. Newsreader has `tnum` and `pnum` and no `lnum` (its default figures are lining).

## RMH Capital (one family for the whole microsite, `/rmh-capital` and every page under it)

| Family    | Package                          | Version | Licence                                                       | Used by (loaded only there, `app/fonts/rmh-capital.css`)                                                                  | Subset shipped                                 | Taken on   | Note                                                                                                                                             |
| --------- | -------------------------------- | ------- | ------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------- | ---------- | ------------------------------------------------------------------------------------------------------------------------------------------------ |
| Mona Sans | `@fontsource-variable/mona-sans` | 5.3.1   | OFL-1.1 with Reserved Font Name "Mona" (`LICENSE` beside the files) | every `/rmh-capital` route: all text and figures, `wght` 200-900 and `wdth` at three steps (100%, 112.5%, 125%); Latin file preloaded by `app/routes/rmh-capital.tsx` | Latin, Latin-ext, Vietnamese by `unicode-range` | 2026-12-08 | Vendored before this record; licence read in the package on 2026-12-08. Used unmodified, so the reserved name stands. Never subset or edit it here without a rename. |
