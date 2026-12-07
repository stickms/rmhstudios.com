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
