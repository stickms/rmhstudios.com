# 26 — Articles, news and the library in the flyover

Surface: a blog article (`/blog/$slug`), the news front (`/news`) and a news article (`/news/$slug`), the library
(`/library`), reading (`/reading`), the site's history (`/site-history`). Wave 9 (slot B). Namespace `flyover-feed`
(keys prefixed `reading-`). Depends on 01–12, 06's pattern, 10 (headings), 19, 21.

## User story

As a member reading a long article or browsing the news and the library, I want the flyover to treat the article as
the long scroll it is — paragraphs laid on the ribbon, chapter headings standing up as I pass them, the ruler measuring
my way through — while the text stays as easy to read, select and quote as it is on the flat page.

## Requirements elicitation

- **What exists (verified):** `app/routes/_site/blog/$slug.tsx` renders `ArticleContent`
  (`components/blog/ArticleContent.tsx`, which renders the body with `ArticleBody`, `components/reading/ArticleBody.tsx`)
  inside `PageLayout`; `app/routes/_site/news/$slug.tsx` renders `ArticleBody` directly; news is `NewsFront`, `NewsStoryRow`, `NewsSummary`,
  `NewsDiscussion` (`components/news/`) on `/news` and `/news/$slug`; the library index is
  `app/routes/_site/library/index.tsx` with `components/library/*` (shelves of rows and a collections grid);
  `/reading` renders `MyReadingView` (`components/reading/MyReadingView.tsx`); `/site-history` renders
  `SiteHistoryTimeline` (`components/site-history/SiteHistoryTimeline.tsx`, a spine). Article prose is `t-prose` blocks
  with `h2`/`h3`; the library index uses a `requestAnimationFrame` (listed in the rAF allowlist).
- **Reference (traced):** the whole scene on long reading pages: F13, F21 (headings), F25 (rulers), F43 (hash links in
  the flyover), E5 bands adapted.
- **Owner decisions:** O-16-1 (blog/news/library readers named as scrolling content), O-16-8 (selection, find-in-page,
  hash links).
- **Decisions:**
  - **Prose planes:** an article's body is partitioned by 01's rule into `prose` planes — each paragraph, list, quote,
    figure and code block is a plane; a run of short paragraphs under 0.25 H each is grouped into one plane up to
    `PLANE_MAX_H` so the strip is not a confetti of planes (`data-fly-group` on nothing: the grouping is the engine's,
    driven by a `prose` surface kind flag). Headings (`h2`, `h3`) are `heading` planes and stand up (10).
  - **Bands** are the article's `h2` sections (labels from the heading text), the news front's sections, the library's
    shelves, the site history's years.
  - **Selection across planes:** selecting from one paragraph into the next works natively (the DOM is continuous); a
    test selects across three prose planes and compares the copied text with Off.
  - **Hash links** (an article's table of contents, footnotes) need nothing (layout unchanged); 19's glide makes them
    glide on desktop.
  - **The library's collections grid** is a tile grid and stays out (plan §Surfaces); its index page's rows are in.
  - **Islands:** if any of these routes is served as an island document (`delivery: 'island'`), the flyover does not
    run there this sprint (islands never reach the site shell, `lib/__tests__/islands.test.ts`); the design pass found
    none of these six is an island at `d047c192b`, and a test holds the list.

## Functional requirements

- FR-1 Markers: `FlyoverSurface kind="reading"` around `ArticleBody`'s root and the news article body,
  `flyover="reading"` on `SiteHistoryTimeline`'s spine, `FlyoverSurface kind="reading"` on the news front's and the
  library index's list roots and on `MyReadingView`'s; `data-fly-end` at each page's end.
  Where the root is an element this feature renders, the attribute goes on that element
  (`data-flyover-surface="reading"`), not a new wrapper; a `FlyoverSurface` wrapper is used only where there is no
  single root, adds no class and no box style, and is proven layout-neutral by a render test and by `--compare-off`
  (a wrapper changes `>` and `:first-child` selectors and a flex or grid parent's items, so each one is checked against
  the stylesheets that target its parent; V-27, as 24 FR-1). The marker is present in the loading state too (V-25).
- FR-2 Prose grouping in `lib/flyover/planes.ts` behind the `reading` kind (an additive branch in 01's discovery, owned
  here: the only edit to `planes.ts` after Wave 1, recorded in the plan).
- FR-3 Band sources for `reading` under `// s16-26 reading-surfaces` in `lib/flyover/band-sources.ts`
  (`lib/flyover/bands/section-bands.ts`: `h2` sections, shelves, years).
- FR-4 Flip the rows for `/blog/$slug`, `/news`, `/news/$slug`, `/library`, `/reading`, `/site-history` (owner `s16-26`).
- FR-5 Browser cases and the `docs/flyover.md` section.

## Non-functional requirements

- **Reading comfort:** the paragraph at the reading row is foreshortened ≤ 18 % (02) and its line length unchanged;
  `t-prose` text at 16 px stays ≥ 14 px tall on screen at the reading row at 390.
- **Frame time** on the longest seeded article (12 000 words, 40 headings, 12 figures): p95 ≤ 16.7 ms at 1280, ≤ 20 ms
  at 390; posed planes ≤ 120 / 60.
- **Setting Off:** pixel-identical to the base branch.
- **Accessibility:** a11y snapshots equal On and Off; the heading outline unchanged.

## Testing requirements

- Product suite `lib/flyover/__tests__/prose-planes.product.test.ts`: grouping of short paragraphs, the cap, figures
  and code blocks alone, headings as heading planes.
- Product suite `lib/flyover/__tests__/section-bands.product.test.ts`.
- Main suite: the six routes are not islands (`FeatureManifestSchema` scan) and their rows are enabled.
- Browser (`--case reading-surfaces`): each surface at 390 and 1280, Day and Night, `ar`, On and Off; select across
  three paragraphs and copy (equal to Off); follow a table-of-contents link; `window.find` a phrase near the end; frame
  times on the long article; a11y snapshots.

## Acceptance criteria

- [ ] Articles, the news, the library index, reading and the site's history open in the flyover, with chapter
      headings standing up and the ruler measuring the article.
- [ ] Selecting, copying, finding and following links in an article behave as on the flat page.
- [ ] Each page is pixel-identical to before with the setting Off.

## Out of scope

The library's collections grid and other tile grids (a follow-up), editors.
