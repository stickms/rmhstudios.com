# Rebar & Rutabaga: site scheme (2026-12-07)

Status: chunk A built (index, menu, nine course pages, kitchen, cellar). Chunk B (house, rooms, private dining,
reservations, visit) keeps its page identities until its pass; it still renders on the new chrome.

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
retired for chunk A and deleted from the vendor folder. Bitter, Gabarito, Josefin Sans and Baskervville remain for
chunk B until it is redone.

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
- Chunk B is untouched.
