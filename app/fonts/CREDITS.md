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
| Domine      | `@fontsource-variable/domine`      | 5.3.1   | OFL-1.1 (Google Fonts, Fontsource) | `/elections/races`: returns-table running head and race names     | Latin preloaded; others `unicode-range` | 2026-12-07 | Replaces Old Standard TT (Deeplink region plates keep it).                       |
| Overpass    | `@fontsource-variable/overpass`    | 5.3.1   | OFL-1.1 (Google Fonts, Fontsource) | `/elections/calendar`: Highway Gothic descendant, tabular figures | Latin preloaded; others `unicode-range` | 2026-12-07 | Overpass Mono is not used: the page uses `tabular-nums` of Overpass itself.      |

Chrome and body faces of the same site (Space Grotesk, Space Mono) were vendored before this record and are OFL-1.1;
Rozha One stays only until the last Elections chunk retires the older pages that still set type in it.
