# 21 — People and discovery in the flyover

Surface: a profile (`/u/$userid`), Explore with its search results (`/explore`; `/search` redirects there), a tag
(`/tag/$tag`), a community (`/c/$slug`) and a community read view (`/c/$slug/read/$id`), follows (`/follows`). Wave 7
(slot C). Namespace `flyover-feed` (keys prefixed `people-`). Depends on 01–12, 06's pattern, 19.

## User story

As a member browsing someone's profile, exploring, searching, following a tag or reading a community, I want those
lists to be the flyover too, with the profile's own sections (posts, likes) and the search's groups standing on the
floor, so that finding people and things feels like the same place as reading them.

## Requirements elicitation

- **What exists (verified):** the profile renders `ProfileColumn` (`components/feed/ProfileColumn.tsx`) whose posts tab
  is `ProfilePostsPanel` (`components/feed/profile-column/ProfilePostsPanel.tsx`: a `Spine` with `SpineStation`s, rows
  as `MemoRMHarkCard`, and a sentinel); `ExploreColumn` (`components/feed/ExploreColumn.tsx`, a `Spine`; search hits are
  `SearchHitRow`s with `SpineStation` group headings, `components/search/SearchHitRow.tsx`); `TagColumn`
  (`components/feed/TagColumn.tsx`) renders `VirtualPostList` (`components/feed/VirtualPostList.tsx`, window-scroll
  windowing with absolutely positioned `[data-index]` wrappers carrying `translateY`, overscan 6 rows, a
  `ResizeObserver` of its own, and `feed-nav` registration) and a "Load more" button; communities render
  `CommunityColumn` with `CommunityPlusBody` and `HallOfFamePanel`, both on `VirtualPostList`;
  `components/follows/FollowManager.tsx` lists follows with "Load more". `/search` is a redirect to `/explore`
  (`app/routes/_site/search.tsx`).
- **Reference (traced):** the whole scene on these surfaces; F19/E5 bands adapted.
- **Owner decisions:** O-16-1 (every scrolling content surface, phased), O-16-8.
- **Decisions:**
  - **Windowed lists widen while active:** `VirtualPostList` reads `useFlyoverOverscan()` (01; 0 when the flyover is
    off) and adds that many pixels above the viewport to its range (a `rangeExtractor` that includes rows whose start
    lies within `scrollY − overscan`), so the wall is never empty; its row wrappers keep their `translateY`, and each
    inner card box gets `data-fly="row"` (the plane, untransformed). Off, the list is exactly as today (overscan 0, one
    extra attribute).
  - **Bands:** a profile's stations (posts, pinned, likes) as they are; Explore's `SpineStation` groups; a tag and a
    community feed use 06's time bands (`BAND_SOURCES.discovery` → `timeBands`); follows has one band per letter of
    the alphabet when sorted by name, else none.
  - **`/search`** is not listed (a redirect).

## Functional requirements

- FR-1 Markers: `flyover="profile"` on `ProfilePostsPanel`'s spine; `flyover="discovery"` on `ExploreColumn`'s spine;
  `VirtualPostList` takes an optional `flyover?: SurfaceKind` prop and renders it as `data-flyover-surface` on its root
  (`TagColumn`, `CommunityPlusBody`, `HallOfFamePanel` pass `"discovery"`); `FollowManager`'s list root wrapped in
  `FlyoverSurface kind="profile"`; `data-fly-end` per list when it has no more.
  The marker is present in every state the route renders, its loading skeleton or Suspense fallback included
  (V-25, plan §How a surface opts in); the render test checks the loading state too.
- FR-2 `VirtualPostList`: the overscan hook and `rangeExtractor`, `data-fly="row"` on the inner card box; the windowed
  list's `feed-nav` registration and `pendingFocusId` behaviour unchanged; while the flyover is active (the bridge's
  `state`), an effect keyed on the rendered rows' keys raises `emitFlyover('invalidate')` when the range changes (V-8:
  mounting a row inside the fixed-height container changes no observed size, so 01's `ResizeObserver` cannot see it;
  without this a newly mounted row stays flat). Off, the effect does nothing.
- FR-3 Flip the rows in `FLYOVER_SURFACES` for `/u/$userid`, `/explore`, `/tag/$tag`, `/c/$slug`, `/c/$slug/read/$id`,
  `/follows` (owner `s16-21`).
- FR-4 Band sources for `profile` and `discovery` under `// s16-21 people-discovery` in `lib/flyover/band-sources.ts`
  (`discovery` reuses 06's `timeBands`; `profile` uses stations, with time bands inside the posts station);
  `components/flyover/labels-people.ts` for any new band words (`people-band-letter` "{{letter}}").
- FR-5 Browser cases and the `docs/flyover.md` section.

## Non-functional requirements

- **VirtualPostList Off is unchanged:** `components/feed/__tests__/feed-nav.test.tsx` and
  `components/feed/__tests__/ProfileColumn.characterization.test.tsx` stay green (snapshots updated only for the new
  attributes, said so).
- **Memory:** the widened window adds at most `WINDOW_ABOVE · H` of mounted rows (≈ 10 cards at 1280); measured.
- **Frame time:** a 300-post tag (seeded) p95 ≤ 16.7 ms at 1280, ≤ 20 ms at 390.
- **Accessibility:** a11y snapshots equal On and Off on each surface.
- **Setting Off:** pixel-identical to the base branch on every surface.

## Testing requirements

- Product suite `components/feed/__tests__/virtual-post-list-overscan.test.ts` (pure `rangeExtractor`): with overscan
  0 the range equals today's; with overscan it includes the rows above; the range-change predicate that raises
  `invalidate` fires on a new key set and not on an equal one.
- Render tests: markers on each component's server markup and nothing else new.
- `lib/flyover/__tests__/surfaces.test.ts`: the rows enabled, owned by `s16-21`.
- Browser (`--case people-discovery`): each surface at 390 and 1280, Day and Night, `ar`, On and Off; scroll a long tag
  fast (the wall stays filled: no blank planes in the window, sampled); `j`/`k` through a tag (feed-nav works); the
  profile's run-out; frame times; a11y snapshots.

## Acceptance criteria

- [ ] Profiles, Explore and its search, tags, communities and follows open in the flyover.
- [ ] Windowed lists keep the wall filled while flying and are unchanged when the flyover is off.
- [ ] Each page is pixel-identical to before with the setting Off.

## Out of scope

Posts and threads (20), the inbox and collections (24), articles (26).
