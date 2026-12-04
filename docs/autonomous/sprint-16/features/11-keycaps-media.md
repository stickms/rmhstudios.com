# 11 — Keycaps, propped pictures and featured objects

Surface: the buttons and pictures inside rows on every flyover surface; the sitewide announcement, the question of
the day and the fortune on `/`. Wave 4 (slot B). Namespace `flyover-marks` (keys prefixed `keycaps-`). Families
`keycaps`, `media`, `featured`. Depends on 01, 02, 04, 06, 07 (`slabWalls`).

## User story

As a member flying over the feed, I want a post's buttons to stand off it like keys I can press, its pictures to prop
up off the page like photos stood on a desk, and the day's special cards — the announcement, the question of the day,
the fortune — to sit on turntables with measured rings around them, so that every kind of thing on the page has its
own physical form.

## Requirements elicitation

- **What exists (verified):** a post's action words are `RMHarkActions` (`components/feed/RMHarkActions.tsx`, buttons
  using the `Button` primitive, `data-slot="button"`); its media is `FeedMedia` (`components/feed/FeedMedia.tsx`:
  images, video, GIF embeds); the cards are `SitewideAnnouncementRow` (`components/feed/SitewideAnnouncementRow.tsx`),
  `QotdCard` (`components/posts-plus/QotdCard.tsx`) and `FortuneCard` (`components/delight/FortuneCard.tsx`). Buttons
  and media are inside the row's plane; 02's `pose` composes with the row's (a child plane's matrix is relative to the
  sheet, so a child posed separately must not also inherit its row's transform: the engine poses a child plane by
  giving the row `transform-style: preserve-3d` while the child is posed — the only `preserve-3d` the flyover writes,
  and only on rows with posed children, which never have `overflow` other than visible (checked in discovery; a row
  that has one keeps its children flat).
- **Reference (traced):** REF-F22 and E8 (pill buttons stand off the surface 22 px, tilted 42°, 7 px thick, with a
  shadow: a keycap; pressing pushes it down with a spring, stiffness 900, damping e^(−22 t)), F23 and E9 (images
  recognised as phones tilt up 35° with 14 px depth, rounded corner 0.18, inset 0.02), F24 and E10 (the merch 3D
  object lifted out as real geometry with a dashed ring, ticks and connector stubs around it on the floor), F48 (live
  media keeps playing), §5 (press feedback on `pointerdown` of a link or button).
- **Owner decisions:** O-16-6, O-16-7, O-16-8 (buttons still work: they are the same buttons).
- **Decisions:**
  - **Keycaps:** every `[data-slot='button']` and `a[data-slot='button']` inside a row plane, and the action words of
    `RMHarkActions` (marked `data-fly="key"`, one attribute on its button group; no visual change), stand off the row
    by `KEY_LIFT` × rise and tilt `KEY_TILT_DEG` toward the camera, with `KEY_DEPTH` walls drawn by 07's `slabWalls`
    (hatched on the shaded side, no shadow). `pointerdown` pushes the key to lift 0 with a spring
    (`PRESS_STIFFNESS`, `PRESS_DAMPING`); `pointerup` or `pointercancel` releases. The click is the button's own. At most
    12 keycaps in the window (nearest the focus row first).
  - **Propped pictures:** media blocks in a row (`FeedMedia`'s root, marked `data-fly="media"`) stand up
    `MEDIA_TILT_DEG` about their bottom edge with a `MEDIA_DEPTH` frame drawn as walls; a portrait picture (height ≥
    1.6 × width) gets a device frame (an inset hairline at 2 % and an 18 % corner radius on the frame drawing only, never
    on the picture). Videos and GIFs keep playing exactly as the site's media rules say (F48's "pause until raised" is
    dropped: autoplay is already governed by the media and data-saver rules).
  - **Featured objects:** the three cards (marked `data-fly="feature"`) become taller slabs (lift 28 px) on a
    **turntable** drawing on the sheet around them: a dashed ring (`--site-text-muted`, dash 6/4) of radius 0.6 × the
    card's diagonal, degree ticks every 10° (longer every 30°), and three connector stubs from the ring out to the
    margin ending in `t-meta` labels: the card's kind ("Announcement", "Question of the day", "Fortune") and, for the
    question of the day, the answer count if the card shows one. The ring turns with the ambient clock at 2°/s
    (`ambient: true`).

## Functional requirements

- FR-1 `components/feed/RMHarkActions.tsx`: `data-fly="key"` on the action group; `components/feed/FeedMedia.tsx`:
  `data-fly="media"` on its root; `SitewideAnnouncementRow`, `QotdCard`, `FortuneCard`: `data-fly="feature"` on their
  roots. Attributes only; every characterization snapshot that includes them is updated deliberately (named in the
  report).
- FR-2 `lib/flyover/families/keycaps.ts` (`minTier` 2): child-plane posing through `ctx.child(el, row)` (the frozen
  contract's child API, V-5: the engine owns the `preserve-3d` write, its save and restore, and the overflow refusal;
  the local matrix is the key's lift and tilt about its own base in the row's untransformed coordinates, with no
  perspective, because the row's matrix already projects), walls, press spring on 01's `pointer` events
  (`pointerdown` / `pointerup` / `pointercancel` whose target is inside the key).
- FR-3 `lib/flyover/families/media.ts` (`minTier` 1): propping through `ctx.child`, frames, device frames.
- FR-4 `lib/flyover/families/featured.ts` (`minTier` 1, `ambient: true`): the turntable, ticks, stubs, labels.
- FR-5 `components/flyover/labels-keycaps.ts`: the featured labels (`keycaps-feature-announcement`,
  `keycaps-feature-qotd`, `keycaps-feature-fortune`).
- FR-6 Register under `// s16-11 keycaps-media`; stylesheet `components/flyover/keycaps.css`.

## Non-functional requirements

- **Buttons still work:** every action word, menu trigger and link in a posed row is clickable at its drawn position,
  keyboard-activatable, and its focus ring is drawn on the posed key (K10).
- **Media still plays:** a video in a propped frame plays and its controls work.
- **Cost:** ≤ 12 keycaps, ≤ 6 propped pictures, ≤ 3 featured turntables in the window; the press spring runs only while
  moving.
- **Ink only;** no shadow; the device frame's radius is on the drawing only (no hard-coded radius on site elements:
  the drawing is SVG geometry).

## Testing requirements

- Product suite `lib/flyover/__tests__/keycaps.product.test.ts`: selection and the cap; the press spring settles; the
  `preserve-3d` rule (never on a row with non-visible overflow).
- Product suite `lib/flyover/__tests__/featured.product.test.ts`: ring radius, tick spacing, stubs into reserved slots.
- Render tests: the four components carry their `data-fly` attribute and render otherwise identically (snapshots).
- Browser (`--case keycaps-media`): a post with a picture, one with a video, the announcement and the question of the
  day on `/`, Day and Night, 390 and 1280, `ar`; press a like (the count changes, the key springs); play a video; Tab to
  a key and see the ring on it.

## Acceptance criteria

- [ ] Buttons in posts stand off as keys that push down when pressed and still do what they did.
- [ ] Pictures prop up with drawn frames; videos keep playing.
- [ ] The announcement, the question of the day and the fortune sit on turning, measured turntables.

## Out of scope

Raising whole posts (12), the inspector (13).
