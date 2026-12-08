# Rebar & Rutabaga: site scheme (2026-12-07)

Status: chunks A and B built. All ten pages are on the scheme. Chunk B: house, rooms, private dining, reservations,
visit.

## The scheme: blackened steel, one candle

One restaurant, one scheme. Tokens live on `.rr-root` in `components/rebar-rutabaga/rebar-rutabaga.css`.

| Token                | Value     | Role                                              |
| -------------------- | --------- | ------------------------------------------------- |
| `--rr-steel`         | `#161220` | Tempered steel, violet-black ground, every page   |
| `--rr-plate`         | `#221c2c` | Raised plate: rails, glyph tiles, wipe edge       |
| `--rr-card`          | `#eeebf2` | Lilac card: menu sheet, dockets                   |
| `--rr-violet`        | violet    | The accent: focus, selected state, hover          |
| `--rr-candle`        | warm      | Light only: the pearl, lit salt ticks, lit bottles |
| Faces                | Besley, Alegreya, DM Mono | Display, text, readouts           |

Rules the pages follow:

- The candle is drawn as light only; it never fills a control or a text colour. `site-scheme.test.ts` checks it.
- Kitchen clock digits are ink on near-black, not candle.
- The course stage is the only food-tinted surface; the food palette maps to `--c-*` and then `--p-*` on `.rp-stage`.
- Pictures are silver: `scripts/rebar-images.mjs` (luminance, black point 4%, gamma 0.9, steel to #d9d3c7).
- `.rp-rule` is the ribbed rule (pure CSS gradient). `.rp-card` remaps `--p-*` to the card tokens. `.rp-head` is the
  head recipe. `.rp-page.rp-site` puts a page on the scheme; chunk-B pages leave it off.
- The pearl wipe is always steel. The menu overlay carries a per-page glyph, not a per-page colour.
- Course titles scale by sphere diameter, 48 to 96 px, weight 400 + 5 x temperature capped at 900. This replaces the
  184 px cap and width axis in the scheme text, which overflowed at 390 px.

Distinct from Cars (red lacquer), Datacenter (graphite) and Fashion (rose): the ground is violet-black, the card is
lilac, and the display face is Besley, which moves here from Cars (Cars' vendor folder stays).

## Programme row (program-v2) folded in

Rebar: Besley display, Alegreya text, DM Mono readouts; steel ground; one candle. Per-page display faces from the
earlier identities document (Noto Serif Display, Kode Mono, Bricolage Grotesque, Anonymous Pro, Gilda Display) are
retired for chunk A and deleted from the vendor folder. Bitter, Gabarito, Josefin Sans, Baskervville and Barlow Condensed went with chunk B; their font sheets and vendor folders
are deleted (git grep found no other user).

## References (SR1)

Awwwards MCP search ("restaurant"), ideas and measurements only, no code or assets taken:

- Onyx Restaurant Paris (restaurantonyx.com): one oversized display word as the poster, a picture cutting through it.
  Taken: the index poster scale and its overlap with the hall picture.
- Njord restaurant (restonjord.site, Honorable Mention): a dark, quiet ground with a single warm note. Taken: restraint
  with the accent, and one lit element per screen.
- LaListe (laliste.com): clean list rows with hairlines. Taken: the ledger rows on the menu sheet.
- Existing galleries in `docs/design-sources.md` (menu-as-printed-card and industrial type specimens) for the card
  and the ribbed rule.

Assets: Poly Haven CC0 (HDRI and slab), re-baked silver; rows in `public/images/rebar-rutabaga/CREDITS.md`. Besley row
in `app/fonts/CREDITS.md`.

## Verified

Real browser at 1280, 390 and Arabic RTL at 390; reduced motion on index and cellar; keyboard focus ring (one violet
rule); mobile audit at 390 and 360 clean; no horizontal overflow outside the intentional scrollers (menu plate, kitchen
rails, index rail).

## Known gaps

- Dev database unavailable, so `/api/delight/config` returns 500 in the console; not a Rebar fault.
- `audit_url` could not fetch localhost HTML (perf read 0) and `analyze_accessibility` needs Playwright, which is not
  installed; neither produced numbers. Contrast is covered by the token-ratio tests instead.
- Rooms: the plan's SVG labels are sized in plan units, so a computed-style audit reads them as under 11 px; on the phone
  the plan is 1400 px wide inside a pan region and they render at about 13 px. Unchanged from before.
- Reservations: the dev database is unavailable, so the nights list is empty in local shots; the booking flow was
  exercised against a mocked availability response.

## Chunk B (house, rooms, private dining, reservations, visit)

One restaurant, five different tables, no shared figure:

| Page | Grammar | Figure | Display |
| --- | --- | --- | --- |
| House | crane ride, horizontal | years hung from the hook as lilac cards on cables; the ribbed rule is the rail; A-A wipe in silver, violet handle | Besley 900 years, italic for the kept things |
| Rooms | drawing sheet and schedule | ink drawing on the plate `#221c2c` inside its frame on the steel (ink, muted hairlines, no blue), candle flames, violet dimension lines and chosen room | Besley 600 capitals, +0.06em |
| Private dining | tablescape on plate beside one card letter | table from above, ink dishes, candles | Besley 600 total, 400 heads |
| Reservations | the book on one card, margin on steel | tally ledger | Besley 700 dates |
| Visit | board of card and plate panels, 4 px gutters | lit sign lamp (candle as background), hatched weighbridge apron, violet chevrons | Besley 900 capitals |

Decisions: the five house photographs are re-baked to the silver recipe in `scripts/rebar-images.mjs` (the sepia half of
the wipe is gone); `linen-512.webp` is deleted; the candle lights the Visit lamp as a background only (the test now covers
all ten sheets); Besley has `tnum` but no `lnum`, its figures are lining by default, so tabular figures are used for
counters and prices and not for the big years (the tabular one-glyph widened the gaps).

References (SR1, ideas and measurements only): the Chunk A list above, plus Swedish roadside wayfinding and Otl Aicher's
pictogram grid for the Visit board (panel proportions, pictogram stroke), and the engineering title block of an A1
drawing sheet for the Rooms frame.
