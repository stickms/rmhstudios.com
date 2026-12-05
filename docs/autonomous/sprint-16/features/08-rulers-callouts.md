# 08 — Rulers, section names, callouts and the scroll hint

Surface: every flyover surface's margins. Wave 3 (slot B). Namespace `flyover-marks` (keys prefixed `rulers-`).
Families `rulers`, `callouts`, `scroll-hint`. Depends on 01, 02, 05 (bands).

## User story

As a member flying over the feed, I want the margins to read like a technical drawing of the page — rulers down both
edges measuring how far I have come, the name of each section where it starts, and every post named by a leader line
out to the margin — so that I always know where I am, and the margins are worth looking at.

## Requirements elicitation

- **What exists (verified):** 01's `ctx.margins.reserve()` (lanes, keep-outs, RTL, the phone edge band) and
  `ctx.plane()`; `Plane.meta.label` (the row's author name or heading text, read by 01's discovery from the row's
  author element or first heading) and `meta.time`; `FrameContext.bands` (stations and 06's time bands); `t-meta` is DM
  Mono 12/1.3 400 muted, `t-label` 13/1.3 600 muted (`app/styles/steel-type.css`); the content warning's covered state
  hides a post's text (`useAppliedContentWarning`, `CoveredLine`).
- **Reference (traced):** REF-F25 (rulers at both strip edges: small ticks, a label every 500 px, alpha 0.53, following
  the bend; at each section start the section's name replaces a tick label on both sides), F26 (callouts: a leader line
  from a small circle at the card's corner, angled out to the margin, then a horizontal underline under the card's
  title in white ~15–17 px semibold; left cards call left, right call right; several leaders may fan from a cluster),
  F36 (mono labels), E11, E12, E22, E24 (a double chevron below the hero while at the top).
- **Owner decisions:** O-16-6 (the margins are a hairline technical drawing in Steel ink; content stays solid), O-16-7.
- **Decisions:**
  - **Contrast first** (A1; the reference's 0.53-alpha labels fail 4.5:1): ruler numerals are `t-meta` in
    `--site-text-muted` (which passes 4.5:1 on `--site-bg` in both editions, pinned by `steel-tokens.test.ts`); tick
    marks are `--site-border`; section names on the rulers are `t-label` in `--site-text`.
  - **What a callout says:** the post's author's display name and its relative time (`t-label` name, `t-meta` time),
    never the post's text — so a content warning, a muted word or a locked post can never leak through the margin. A
    platform announcement (a game, an app, an article) is named by its kind and title, which are not member text. Names
    are member text: each label is drawn with `dir="auto"` and a `<bdi>`-equivalent (an SVG `<text>` with
    `direction` from the string's first strong character). The drawing is `lib/flyover/families/callouts.ts`, outside
    `user-text-direction.test.ts`'s scan (it reads `components/**/*.tsx` only and needs a literal `dir="auto"`), so
    it is not listed in `USER_TEXT_RENDERERS`; its direction handling is proven in its own product test (V-14).
  - **Side:** in the reading column there is one column of posts, so posts alternate sides by index, except that a post
    whose callout would collide (a `reserve` returning `null`) tries the other side, then is skipped; consecutive posts
    by the same author fan from one label (the reference's cluster).
  - **Phone** (Q8): the rulers sit in the 18 px gutters as ticks only, with labels every 1000 px inside the edge band;
    callouts are drawn only for the post at the reading row and the next one, inside the edge band, never over text.
  - **The scroll hint** (E24): a double chevron drawn on the sheet under the surface's head (below the tab strip on
    `/`) while `scrollY < 0.25 H`, fading out with scroll; decorative.

## Functional requirements

- FR-1 `lib/flyover/families/rulers.ts` (`minTier` 1): two lying drawing planes per band of 2 H (left and right of the
  strip, mirrored in RTL), ticks every 50 px, a label every `RULER_STEP` (500 px) formatted with `ctx.format.number`
  (the page's locale digits; `ar` uses Arabic-Indic digits if the site's formatter does), and at each band start the
  band's label replacing the tick label on both sides. Labels follow the bend because their planes do.
- FR-2 `lib/flyover/families/callouts.ts` (`minTier` 1): for each row plane in the window with `meta.label`, reserve a
  margin slot near the row's projected top corner, draw (in one lying drawing plane per callout) a 3 px ring at the
  row's corner, a leader angled 30° out to the slot, and a horizontal underline under the label; labels rise with
  `cam.rise` (drawn from 280 ms of the lift); release the slot when the row leaves the window.
- FR-3 `lib/flyover/families/scroll-hint.ts` (`minTier` 0): the chevron pair below the surface's head plane.
- FR-4 `components/flyover/labels-rulers.ts`: the strings (`rulers-px-unit` for the unit if shown, `rulers-since-top`
  for the 0 label, `rulers-scroll-hint` for the debug name), literal keys in `flyover-marks`.
- FR-5 Register under `// s16-08 rulers-callouts`; stylesheet `components/flyover/rulers.css` (text classes reuse the
  `t-meta` and `t-label` metrics by referencing the same custom properties, not by copying values).

## Non-functional requirements

- **Never over text:** no ruler, tick or callout pixel lands on a row's text box (a browser check samples the text
  boxes' screenshots On versus a crop of the row rendered alone).
- **Keep-outs respected:** nothing in the sidebar, the margin column's lists or dock, the globe's lane or the pill's.
- **Contrast:** every label passes 4.5:1 against `--site-bg` in Day and Night and two bought themes (computed in the
  browser case).
- **Cost:** callouts and ruler planes are created on `layout` and reused; settled, they cost nothing per frame.
- **RTL:** rulers and callouts mirror; numerals read left to right inside a right-to-left label.

## Testing requirements

- Product suite `lib/flyover/__tests__/callouts.product.test.ts`: side alternation, collision fallback, the cluster
  fan, skip when no slot, release on leaving the window; never a post's text in a label (fed a covered post).
- Product suite `lib/flyover/__tests__/rulers.product.test.ts`: tick and label positions, band names replacing labels,
  phone spacing, locale digits.
- `lib/flyover/__tests__/callouts.product.test.ts` (or the rulers suite): an Arabic name in an English page and an
  English name in `ar` are drawn with the direction of their first strong character;
  `lib/__tests__/user-text-direction.test.ts` stays green, unchanged.
- Browser (`--case rulers-callouts`): settled screenshots at the top, mid-feed and at a band boundary, Day and Night,
  390 and 1280, `ar`; contrast computation; the never-over-text sampling; a covered post's callout shows the name only.

## Acceptance criteria

- [ ] Both strip edges carry rulers in px with section names at section starts, following the bend.
- [ ] Posts are named in the margins by leader lines with the author and time, never the post's text.
- [ ] Nothing is drawn over text or into the sidebar, the margin's lists, the globe's lane or the pill's lane.
- [ ] Labels pass 4.5:1 in both editions.

## Out of scope

Marks on slabs (13), formulas (14), graphs (15), the sidebar's journey lines (09).
