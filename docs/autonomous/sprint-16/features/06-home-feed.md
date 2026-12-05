# 06 — The home feed in the flyover

Surface: `/` (For you and Following, signed in and signed out). Wave 2 (slot C). Namespace `flyover-feed`. Depends on
01, 02, 03 (and is screenshotted with 04 and 05 from the same wave once merged).

## User story

As a member opening RMH Studios, I want my home feed to be the flyover by default — my posts on a ribbon that curls
away behind me, grouped into "the last hour", "today", "yesterday" and older as I fly back through them — while
everything the feed already does (the first page streaming in, new posts arriving live, the next page loading as I
reach the end, the For you / Following tabs, the composer, the question of the day) keeps working exactly as it does.

## Requirements elicitation

- **What exists (verified):** `app/routes/_site/index.tsx` renders `HomeFeed` (`components/feed/HomeFeed.tsx`): an
  `h1` "Today" (`lg:sr-only`), the `Tabs` "For you / Following", then a `Spine` (Wave 0 gives it `flyover="feed"`)
  holding `SitewideAnnouncementRow`, `HomeComposer`, `ResumeRail`, and the posts as `FeedRow`s
  (`components/feed/FeedRow.tsx`, a `SpineItem` per post with `data-feed-post` and a `RelativeTime` that renders
  `<time dateTime>`), with `CaughtUpDivider` before the first post of the last visit, `QotdCardLazy` after the third
  post and `FortuneCardLazy` after the sixth. The first page is streamed from the loader and hydrates in place
  (`shouldUseStreamedPage`, pinned by `lib/__tests__/feed-first-paint.test.ts`); live posts and counts arrive by SSE
  (`useFeedSSE`); the next page loads from a sentinel with an 800 px root margin; a page switch builds the first four
  rows in the click's commit and the rest after (`useDeferOnNavigate`, with a 100vh `defer-placeholder`); arrivals
  fade (`useArrival`, `useArrivingKeys`, M9). The row in `FLYOVER_SURFACES` for `/` is `enabled: false` (Wave 0).
- **Reference (traced):** REF-F19 and E5 (section bands, adapted to time bands), F13 (live content), F01; the home
  feed is the owner's named first surface.
- **Owner decisions:** O-16-1 (default on the home feed first), O-16-8 (everything that works flat works here), O-16-9
  (no critical-path change).
- **Decisions:**
  - **Time bands** are the home feed's sections: "Last hour", "Today", "Yesterday", "This week", "Earlier", computed in
    the reader's time zone (`lib/calendar/tz.ts`'s `dayOf`) from each row's `<time dateTime>` on the client only
    (never on the server, so no hydration difference), and "Since your last visit" starts at the caught-up divider
    when it is present. They feed the floor's tones (05), the rulers' names (08), the station graphs (15) and the
    standing band words (10). Bands come from a band source registered for the `feed` kind (`BAND_SOURCES`, Wave 0).
  - **Signed-out home** stays whatever D6 decides; the flyover applies to the page as rendered and resolves nothing.
  - **Nothing on the server changes.** The only markup change on `/` is Wave 0's marker; this feature adds client code
    and one `data-fly` attribute (below).

## Functional requirements

- FR-1 Flip `/`'s row in `FLYOVER_SURFACES` to `enabled: true`. Wave 0 marked both of `HomeFeed`'s `Spine`s (the feed's and `FeedSkeleton`'s) with
  `flyover="feed"` (V-25: on a cold load the installer may check while the skeleton is showing); the render test holds
  both.
- FR-2 `lib/flyover/bands/time-bands.ts` (pure): `timeBands(planes, now, zone): Band[]` from plane times (`meta.time`)
  and the caught-up station; band ids `last-hour`, `today`, `yesterday`, `this-week`, `earlier`, `since-last-visit`;
  registered as `BAND_SOURCES.feed` under `// s16-06 home-feed` in `lib/flyover/band-sources.ts`.
- FR-3 `components/flyover/labels-feed.ts`: `feedLabels(t)` with the band names (literal keys in `flyover-feed`,
  prefixed `feed-`), loaded by `boot.ts` with the other labels.
- FR-4 Planes on `/`: the tab strip is a `row`; the hidden `h1` is not a plane (an element whose painted box is empty
  or clipped by `.sr-only` is skipped — 01's discovery rule, tested here on the real markup); the composer is a
  `composer` plane (`HomeComposer`'s row gets `data-fly="composer"`); the skeleton rows are `row` planes; the
  `defer-placeholder` and the sentinel paint nothing and are not planes; `CaughtUpDivider` is a `station`.
- FR-5 Live behaviour: a post prepended by SSE, a page appended by the sentinel, a tab switch (store reset, skeleton,
  arrival), the deferred rest of a page switch and a lazy card mounting each trigger one throttled re-measure through
  01's `ResizeObserver`, and the new rows are posed settled in the next frame (the M9 fade still plays on them).
- FR-6 The run-out hook: when the store reports `hasMore === false` the list root carries `data-fly-end` (a client-only
  attribute set after hydration by a `useEffect` in `HomeFeed`), which 19 reads to open the run-out.
- FR-7 The browser case `home-feed` in `testing/e2e/flyover.mjs`: signed in and signed out, both tabs, live insert
  (a post created through the API mid-test), next page, tab switch, the caught-up divider, at 390 and 1280, Day and
  Night, `ar`, with the setting On and Off (`--compare-off`: Off equals the base branch pixel for pixel).
- FR-8 Document the home feed's surface in `docs/flyover.md` under `<!-- s16-06 home-feed -->`.

## Non-functional requirements

- **First paint unchanged:** the server HTML of `/` differs from the base only by Wave 0's markers;
  `feed-first-paint.test.ts` and the LCP element are unchanged; no flyover byte on the critical path beyond 01 and 03's.
- **Time zones:** bands are computed only after mount, in the viewer's zone; a test pins the band of a post at 23:30
  local in Los Angeles and in Tokyo.
- **Frame time on `/`** (settled, scripted 6000 px scroll through 60 posts, tier 3 at 1280×800 and tier 1 at 390×844):
  p95 ≤ 16.7 ms at 1280, ≤ 20 ms at 390.
- **Rest:** after the idle timeout on `/`, nothing pending (the steel-rest flyover pass runs here).
- **Accessibility:** the accessibility tree of `/` is identical On and Off (the harness's `a11ySnapshot`: `ariaSnapshot()` plus the CDP AX tree), and Tab
  visits the same elements in the same order.

## Testing requirements

- Product suite `lib/flyover/__tests__/time-bands.product.test.ts`: every band boundary, the caught-up station,
  empty feeds, a single post, zones (Los Angeles, Tokyo, a DST change day).
- Render test `components/feed/__tests__/home-feed-flyover.test.tsx` (`react-dom/server`): the server markup of
  `HomeFeed` carries `data-flyover-surface="feed"` (in the skeleton state too, V-25) and `data-fly="composer"` and
  nothing else new; `data-fly-end` is absent on the server.
- Main suite `lib/flyover/__tests__/surfaces.test.ts` (Wave 0's, extended): `/` is enabled and owned by `s16-06`.
- `lib/__tests__/feed-first-paint.test.ts`, `components/feed/__tests__/HomeComposer.test.tsx`,
  `components/feed/__tests__/feed-nav.test.tsx` stay green.
- Browser: FR-7, plus the frame-time and rest probes and the accessibility-tree comparison.

## Acceptance criteria

- [ ] `/` opens as the flyover by default, lifting from the flat page once it is ready.
- [ ] Posts are grouped by time on the floor, and the caught-up divider starts "Since your last visit".
- [ ] Live posts, the next page, the tabs, the composer and the cards behave exactly as on the flat page.
- [ ] With the setting Off, `/` is pixel-identical to the base branch.

## Out of scope

Lifting the announcement and cards (11), the composer's typing lift (12), the run-out itself (19), the surface map
(15).
