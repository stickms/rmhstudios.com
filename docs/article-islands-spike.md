# Spike: hydrate only an article's reading features

**Question:** an article page loads about 354 KB (brotli) of eager JavaScript and takes about 4.0 s to become usable on a
cold slow-4G phone. Most of that is the app around the article (router, route table, shell). Could the article ship as a
static document and hydrate only its reading features (the toolbar, outline, glossary, footnotes, highlights and ruler in
`components/reading/ArticleBody.tsx`) as a small island?

> **Superseded 2026-12-01 by [static-articles.md](static-articles.md):** the project was built (`STATIC_ARTICLES=0` turns it off)
> and measured end to end (usable 4.0 s to 1.9 s on slow 4G). The shell problem below was solved by the static-document
> shell work (`useIsBareDocument`), not by a second island. What follows is the original spike, kept for its numbers.

**Answer: not as a drop-in. The byte saving is real and large, but it is the shell's, and the shell cannot go without a
replacement.** Recorded 2026-12-01.

## What was measured

An esbuild production bundle (minified, code-split, `react-i18next` aliased to the site's own runtime) of the smallest
client entry that could drive the reading features: React, a `QueryClientProvider`, and `ArticleBody`. Sizes are brotli at
the default quality, the same measure as `scripts/ci/bundle-budget.ts` and the 354 KB figure.

| Build                                            | Eager JS (brotli) | Lazy chunks |
| ------------------------------------------------ | ----------------: | ----------: |
| Island, with the real `@tanstack/react-router`   |          125.5 KB |    137.5 KB |
| Island, `Link` replaced by a plain anchor        |          123.1 KB |    137.6 KB |
| The article page today (route + shell + app)     |            354 KB |           - |

Of the island's eager raw bytes: React DOM 46%, `@tanstack/query-core` 7%, `tailwind-merge` 7%, the markdown pipeline
about 16% (micromark, mdast, property-information), the reading components 2%. The lazy chunks (highlights, notes, the
ruler) load at idle today as well and are not part of the 354 KB.

So the reading features alone are about **229 KB (65%) lighter** than the whole page, and the router is only 2.4 KB of
that difference. At 200 KB/s that is about 1.1 s of download on a slow phone.

## Why it is not simply a win

1. **The 229 KB is the shell.** The router, the route table, the sidebar, the globe, the command palette, the language
   switcher and the cookie banner are what an island leaves out. Each is interactive, and on a page with no app they are
   dead. This is not hypothetical: it is what the static legal pages did (a banner that could not be dismissed, a menu that
   would not open; fixed in `lib/static-document.ts` `useIsBareDocument`). A navigation-less article is a worse page, not a
   faster one.
2. **The shell cannot be a second island.** It needs the router (active links, navigation, the globe's section state).
   Hydrating it later means a second React root over the same document, whose hydration would collide with the island's.
3. **`ReadingToolbar` imports the router's `Link`**, which throws outside a `RouterProvider`. An island needs that swapped
   for an anchor in a shared component.
4. **Ads and consent are client-only** (`docs/adsense.md`). Today ads are off, but an island page would need its own
   consent and ad plumbing before they could ever be turned on there.

## What this does not measure

Time to usable end to end (no server-rendered island markup was built), and CPU. The byte figure is the cleaner of the two:
download time dominates on a slow phone (about 2.4 s of the 3.7-4.0 s is network).

## What would change the answer

A shell that works without the router: a small server-rendered navigation (real links, a CSS-only menu) in place of the
globe and sidebar on article pages. That is a design change to the site's navigation, not a performance change, and is the
owner's call. Short of it, the cheaper wins on this page are the ones already taken (parse the markdown once: blocking
time 1,375 ms to about 380 ms) and first-visit critical CSS (`docs/critical-css.md`).
