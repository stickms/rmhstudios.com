# 20 — Posts and threads in the flyover

Surface: a post's page (`/u/$userid/post/$postid`), a thread (`/thread/$rootId`), a custom feed (`/feeds/$id`), a
series (`/series/$id`). Wave 7 (slot B). Namespace `flyover-feed` (keys prefixed `posts-`). Depends on 01–12 and 06's
pattern (bands, `data-fly-end`), 19 (run-out).

## User story

As a member reading a post and its replies, a thread, a custom feed or a series, I want those pages to be the flyover
too — the post I opened standing as the reading slab, its replies running back along the ribbon with their own
sections — so that the experience does not stop at the home page.

## Requirements elicitation

- **What exists (verified):** `components/feed/PostDetail.tsx` (a `Spine` with the post's `PostArticle`, the
  `ReplyComposer` and the `ReplyList`, whose nested replies are the one nested spine, P2); `components/feed/ThreadView.tsx`
  (a `Spine` of the thread's posts); `components/discovery/FeedPage.tsx` (a `Spine` with a header row, rows and a "Load
  more" button); `components/posts-plus/SeriesPage.tsx` (a `Spine` with `SpineStation`s per part); their routes
  `app/routes/_site/u/$userid/post/$postid.tsx`, `app/routes/_site/thread/$rootId.tsx`, `app/routes/_site/feeds.$id.tsx`,
  `app/routes/_site/series.$id.tsx`. The rows are `SpineItem`s; replies carry `RelativeTime`.
- **Reference (traced):** applies the whole scene (REF-F13..F38) to these surfaces; F19/E5 bands adapted.
- **Owner decisions:** O-16-1 (every scrolling content surface; phased; this is the posts family), O-16-8.
- **Decisions:**
  - **Bands per surface:** a post page has two: "Post" (the opened post) and "Replies" (with "Hidden replies" as a
    third when `HiddenReplies` is shown); a thread is one band per author turn when the thread alternates authors, else
    time bands; a custom feed uses 06's time bands; a series uses its existing `SpineStation`s (parts). Band sources
    are registered for `thread` under `// s16-20 posts-threads` in `lib/flyover/band-sources.ts`, the custom feed
    under `feed` (already 06's).
  - **The opened post** is the page's reading slab: on load the camera's focus row is the post (not the page top) so
    it is raised and legible at once; its replies lie toward the reader below it.
  - **The nested replies** (the one nested spine) are planes inside their parent row's plane only if the parent is
    shorter than `PLANE_MAX_H`; otherwise the nested items are planes of their own (01's partition already does this;
    tested here on the real markup).
  - **The reply composer** is a `composer` plane (12's typing lift).
  - **End:** each list sets `data-fly-end` (client-only, after hydration) when it has no more to load, for 19.

## Functional requirements

- FR-1 Markers: `flyover="thread"` on the spines of `PostDetail`, `ThreadView` and `SeriesPage` (a series reads as one
  long thread), `flyover="feed"` on `FeedPage`'s; `data-fly="composer"` on `ReplyComposer`'s row; `data-fly-end` per
  surface as above.
  The marker is present in every state the route renders, its loading skeleton or Suspense fallback included
  (V-25, plan §How a surface opts in); the render test checks the loading state too.
- FR-2 Flip the four routes' rows in `FLYOVER_SURFACES` (owner `s16-20`).
- FR-3 Band sources for `thread` (post page, thread, series) in `lib/flyover/bands/thread-bands.ts`, with labels in
  `components/flyover/labels-posts.ts` (`posts-band-post`, `posts-band-replies`, `posts-band-hidden`).
- FR-4 Initial focus on the opened post (`PostDetail` only): the engine's camera starts with the post's plane at the
  reading row (no scroll is performed; the page opens at the top as today, and the post is at the top, so this is the
  natural focus; tested).
- FR-5 Browser cases and `docs/flyover.md` section.

## Non-functional requirements

- **Server markup:** only the markers change; every characterization snapshot touched
  (`components/feed/__tests__/PostDetail.characterization.test.tsx` and others) is updated for the attributes only.
- **Frame time** on a 200-reply thread (seeded): p95 ≤ 16.7 ms at 1280, ≤ 20 ms at 390.
- **Accessibility:** the a11y snapshot equal On and Off on each surface; reply focus order unchanged.
- **Setting Off:** pixel-identical to the base branch on all four surfaces.

## Testing requirements

- Product suite `lib/flyover/__tests__/thread-bands.product.test.ts`: post and replies bands, hidden replies,
  alternating authors, series parts.
- Render tests (`react-dom/server`): each component's markup carries its marker and nothing else new.
- `lib/flyover/__tests__/surfaces.test.ts`: the four rows enabled, owned by `s16-20`.
- Browser (`--case posts-threads`): each surface at 390 and 1280, Day and Night, `ar`, On and Off (`--compare-off`);
  reply with the composer (typing lift); open a nested reply thread; the run-out at the end of a short thread; frame
  times and rest on the 200-reply thread; a11y snapshot comparison.

## Acceptance criteria

- [ ] A post's page, a thread, a custom feed and a series open in the flyover, with their own sections on the floor.
- [ ] Replying works with the composer facing the reader.
- [ ] With the setting Off each page is pixel-identical to before.

## Out of scope

Profiles, search, explore, tags and communities (21); the inbox and collections (24); articles (26).
