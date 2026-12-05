# Static articles with a reading island

A Log (`/blog/$slug`) read by an anonymous, default-language visitor is served as a **static document**: server-rendered
markup, no router, no route table, no React Query client of the app. The reading features (toolbar, outline, glossary,
footnotes, highlights, ruler, copy link, listen) hydrate as a small **island** that is built separately from the app.

On by default since 2026-12-01. `STATIC_ARTICLES=0` in the server's environment turns it off, and the page is the app, unchanged.

## Measured (2026-12-01, local, slow 4G 150 ms / 1.6 Mbit, CPU 4x, cold cache, median of 3)

| Variant                       | First contentful paint | Usable (reading controls hydrated) | Blocking time | Transferred | Requests |
| ----------------------------- | ---------------------: | ---------------------------------: | ------------: | ----------: | -------: |
| App (`rmh-lang` cookie forces it) |               1,128 ms |                           4,088 ms |        619 ms |      764 KB |      155 |
| Static article + island       |               1,116 ms |                           1,898 ms |        159 ms |      343 KB |       42 |

The proxy used for the numbers ignores HTTP/2 stream priorities, so treat them as upper bounds.

## Who gets it (`lib/blog/static-article.ts`)

Every condition protects something the island or the edge cache cannot provide; a request failing any gets the app:

- `STATIC_ARTICLES` is not `0`.
- No render-changing cookie: a session, `rmh-lang`, `rmh-fonts`, `rmh-data-saver`, `rmh-css`. (The same list the Cloudflare
  cache rules bypass on, so the cached copy is always the anonymous one.)
- No `Save-Data: on`, and the resolved locale is the default one (the island ships English strings only).
- No ads configured (`ADSENSE_CLIENT_ID` empty). Ads and consent are client-only; turning ads on turns this off by itself.
- A published, non-announcement Log, with no `?p=` linked passage (announcements have a discussion thread, the passage link
  needs the app's scroll handling).
- The island's build output exists in this deploy (`readingIslandHead()` is not null).

## How it works

- `app/routes/_site/blog/$slug.tsx`: `staticData.staticDocument: 'by-loader'`. The server function computes the decision and
  returns it with the post; `head()` adds the island's tags only when it is true.
- `components/blog/ArticleContent.tsx` is the article markup, shared by both variants, so the server markup is the same
  either way. Follow buttons, the ad slot and the discussion arrive as slots, because they pull in the whole `Providers`.
- The wrapper `<div id="rmh-reading-island" style="display:contents">` holds the markup; the post rides in a
  `<script type="application/json" id="rmh-reading-island-data">` (`components/reading/island-data.ts`, escaped so a post
  can never end the element).
- `components/reading/island.tsx` hydrates only that wrapper. It is a **widget island**: `vite.islands.config.ts`
  (`WIDGET_ISLANDS`) builds it in a second run (`ISLAND_BUILD=widgets`, which the config starts itself after the feature islands, so `pnpm build:islands` and the Dockerfile need nothing extra) into
  the same `dist-islands/` with its own `widgets-manifest.json`, loaded as `/islands/assets/reading-*.js`. The manifest is
  inlined into the server bundle (`lib/islands/document.server.ts`), so `pnpm build` is needed after `pnpm build:islands`.
  It is a separate run because in one build the bundler hoists what entries share into common chunks: adding the reading
  entry grew the vega island by 2.8 KB brotli, past its budget, without a line of vega changing.
- `components/island/router-shim.tsx` replaces `@tanstack/react-router` **in the widget build only** (feature islands keep the real package): `Link` is an anchor,
  `useNavigate` is a page load, `useRouter` returns `undefined` (which `hooks/useSiteNavigate` already reads as "leave with a
  page load"). A component the island reaches that needs more of the router fails the island build.
- If React cannot hydrate the island it unmounts it, which would empty the article. `island.tsx` restores the server's markup
  and reports the error, so the page degrades to a readable document.
- The island's `modulepreload`s are `fetchPriority="low"` like the app's. At the default priority they competed with the
  stylesheets and font and pushed first paint back by about 280 ms.

## What is different from the app variant

Pixel-compared after hydration at 390 px and 1280 px: identical except

1. **No cookie notice.** A page with no app loads no ads or analytics, so there is nothing to consent to (owner-approved
   2026-12-01; the static legal pages do the same).
2. **The margin lists are there**, mounted by the island (`components/reading/margin-island.tsx`) the way the app mounts
   them: only at 1280 px or wider, after the browser is idle, from the same Explore request, fading in. They are a separate
   chunk (`MarginLists`), so a phone downloads none of it. Checked at 1280 px: same lists, same rows, same links.
3. Follow buttons, the discussion thread and ads are absent, because the variant is only for requests that could not use them.

## Checking it after a deploy

1. Deploy. Nothing to set.
2. Check a Log signed out (`curl -s https://rmhstudios.com/blog/<slug> | grep -c rmh-reading-island`: 2 or more) and signed
   in (0).
3. Watch the real-user readout (`scripts/ci/rum-slo-report.mjs`) for the blog route's INP and LCP.

Turn it off with `STATIC_ARTICLES=0`. There is nothing else to undo.
