# app/ — TanStack Start routes

> Scope: this file guides work inside `app/` (routes, router, global CSS).
> Repo-wide context: [`/CLAUDE.md`](../CLAUDE.md). Page look-and-feel:
> [`docs/design-language.md`](../docs/design-language.md) and
> [`docs/page-consistency.md`](../docs/page-consistency.md).

This is a **TanStack Start** app (file-based routing) on Vite 8 + React 19 +
Nitro SSR. It is **not Next.js** — ignore any Next.js idioms you know.

**In production many `_site` pages are drawn by Rust**, not from here. If a page is in `PAGES`
(`web-rs/crates/pages/registry/src/lib.rs`), its route here answers only what Rust leaves to it, and `pnpm dev`. Change both:
[the Rust web server](../docs/web-rs.md#what-react-still-draws).

## Contents

```
app/
  routes/            all page + API routes (counts: docs/_generated/facts/routes.json)
    __root.tsx       root document (see below)
    _site.tsx        pathless layout: the shell of standard pages (globe, page column, margin)
    _site/           standard site pages (feed, profiles, wallet, admin, …)
    api/             server routes that are files, and `$.ts`, the dispatcher for the registered ones
    <game>.tsx       full-screen games/apps (top level, no shell)
    sitemap[.]xml.ts /sitemap.xml ([.]= escaped literal dot)
  globals.css        what every page shares; imports globals/ (tokens-themes.css: the themes as .style-* classes)
  styles/            Site sheets: steel-surfaces (surface role names), steel-type, steel-chrome, steel-overlay (file names kept)
  site-tier.css      entry sheet for _site pages: Tailwind + globals.css, minus game/app-only sources
  app-tier.css       entry sheet for full-screen routes: the superset (lib/style-tier.ts picks)
  router.tsx         router config: intent preloading, pending component timings
  routeTree.gen.ts   GENERATED — never edit by hand
  client.tsx         browser entry
  server.ts          server entry (critical CSS around Start's own)
  icon.svg
```

There is **no `app/lib/`** — shared code is at repo root `lib/`, imported as
`@/lib/...` (aliases: `@/lib`, `@/components`, `@/hooks`, `@/app`, and `@features/<id>/...` for
the feature-sliced games in `features/`; a feature's route file stays here and stays thin).

## File-naming rules (get these exactly right)

| Pattern        | Meaning                                                                      | Example                                                                 |
| -------------- | ---------------------------------------------------------------------------- | ----------------------------------------------------------------------- |
| `foo.tsx`      | `/foo`                                                                       | `wallet.tsx`                                                            |
| `foo.$bar.tsx` | dot = path separator, `$bar` = param                                         | `blog.$slug.tsx` → `/blog/$slug`                                        |
| `$.ts`         | catch-all splat                                                              | `api/auth/$.ts`                                                         |
| leading `_`    | pathless layout (no URL segment)                                             | `_site.tsx`, `_site/…`                                                  |
| `index.tsx`    | directory index route                                                        | `_site/index.tsx` = `/` (the feed)                                      |
| `route.tsx`    | layout route for a directory (renders `<Outlet/>`, holds `beforeLoad` gates) | `_site/admin/route.tsx`                                                 |
| trailing `_`   | opt out of parent layout nesting                                             | `$gameId_.guides.$guideId.tsx` → `/games/$gameId/guides/$guideId`, not nested under the `$gameId` route |
| `[.]`          | escaped literal character                                                    | `sitemap[.]xml.ts`                                                      |

**Placement decides chrome:** files under `_site/` get the site shell;
top-level files render full-screen. Games, `/login` and `discord/*`
are intentionally top-level — don't move them. The legal pages (`terms`, `privacy`,
`cookies`, `copyright`, `security`) live under `_site/` and render through `LegalLayout`.

After adding/renaming a route file, run `pnpm gen:routes`. It writes `routeTree.gen.ts`, as the dev server and a build
do.

## Adding a page route

```tsx
export const Route = createFileRoute('/_site/example')({
  head: () => ({
    meta: buildMeta({ title: 'Example | RMH Studios', description: 'What the page is.', path: '/example' }),
    links: [buildCanonical('/example')],
  }),
  loader: ({ params }) => getExample({ data: params.id }), // optional
  component: ExamplePage,
});
```

- **head/SEO:** static/marketing pages use `buildMeta({title, description,
path, image})` + `buildCanonical(path)` from `@/lib/seo` (see
  `_site/museum.tsx`). Dynamic pages build it
  from `loaderData` (see `_site/blog/$slug.tsx`). JSON-LD goes in
  `head().scripts` via `jsonLdScript(articleSchema({...}))` from
  `@/lib/schema` — never hand-serialize a JSON-LD `<script>`
  (`jsonLdScript` escapes `<`). Site-wide Organization/WebSite JSON-LD is
  already emitted from `__root.tsx`.
- **Loaders:** call a `createServerFn({ method: "GET" })
.validator(...).handler(...)` from `@tanstack/react-start`; read with
  `Route.useLoaderData()` / `Route.useParams()`.
- **404:** `throw notFound()` in the loader (renders
  `components/errors/NotFound`). **Auth gate:** `throw redirect({ to:
"/login", search: { callbackURL } })` in `beforeLoad`/loader.
- **Errors:** `errorComponent`/`notFoundComponent` are set on `__root` and
  `_site` — leaf pages usually inherit; only override for special shells.

## Adding an API route

**First decide where it lives (third-pass audit AR3).** An endpoint whose handlers
all go through the wrapper is **not a file here**: it is a registered module in its
domain's `api/` folder, served by the one dispatcher `app/routes/api/$.ts`. A new
endpoint binds a typed contract with `implement()`:

```ts
// lib/widgets/api/widgets.$id.server.ts   (path /api/widgets/$id, slashes written as dots)
import { apiRoute } from '@/lib/api/route.server';
import { implement } from '@/lib/api/implement.server';
import { getWidgetApi, updateWidgetApi } from '@/lib/widgets/widgets.contract';

export const route = apiRoute('/api/widgets/$id', {
  GET: implement(getWidgetApi, { auth: 'optional' }, async ({ params }) => loadWidget(params.id)),
  PATCH: implement(updateWidgetApi, { rateLimit: 'write', body: widgetBody }, async ({ params, body }) => …),
});
```

Then `pnpm api:routes` (regenerates `lib/api/route-table.server.ts`, the static list
the dispatcher reads; `lib/api/__tests__/route-table.test.ts` fails if it is stale). No
route tree change, nothing added to the client entry. A feature's handlers go in
`features/<id>/api/`; an endpoint no domain owns uses `lib/api/routes/`.

A registered handler may also be a bare `defineHandler(options, handler)` with no
contract. About a third of the handlers still are. Such a module sits in the `api/`
folder of the feature or `lib/` domain its path names or its code calls. Do not add
new ones; give a new endpoint a contract. A wrapped handler that reads a multipart
body, or answers with a file, an image or a redirect, is registered like any other:
the dispatcher passes the same `Request` and returns the handler's `Response` untouched.

It **stays a route file** when a handler is written without the wrapper (a webhook
that verifies a raw body, an internal hook, an image or file route with its own
caching), and when it is a splat, a stream or SSE response, `/api/auth/$` or
`/api/v1/**`. It also stays a file while a `$param` route file beside it would answer
its path (`/api/spaces/live` beside the raw `/api/spaces/$id`): the router prefers
any route file to the dispatcher's splat, so the two move together. The table test
names the pair.

The dispatcher keeps what a route file did: the handler gets `{ request, params }`;
HEAD falls back to GET; a method the endpoint does not handle, and a path nothing
answers, fall through to the app render exactly as before (an HTML shell, or the
site 404).

Route files are `.ts` files with `server.handlers` keyed by HTTP method
(GET/POST/PUT/PATCH/DELETE/OPTIONS). Every handler, in a route file or a registered
module, goes through **`defineHandler`** from `@/lib/api/handler.server` (`implement`
is `defineHandler` bound to a contract), which runs the canonical
auth → rate limit → validate → act order and catches anything that throws:

```ts
import { createFileRoute } from '@tanstack/react-router';
import { z } from 'zod';
import { defineHandler } from '@/lib/api/handler.server';

const schema = z.object({ text: z.string().min(1).max(1000) });

export const Route = createFileRoute('/api/example')({
  server: {
    handlers: {
      POST: defineHandler(
        { rateLimit: 'ai', body: schema },
        async ({ userId, body }) => {
          // session already checked, body already validated
          return Response.json({ ok: true });
        },
      ),
    },
  },
});
```

Options: `auth` (`'required'` default → 401 · `'admin'` → 401/403 · `'optional'`
· `'none'`), `rateLimit` (a named policy, or `{ limit, windowMs, prefix }` for a
bespoke bucket), `body` / `query` (zod schemas → 400 on failure), `label` (the
name used in the 500-path log). The handler receives `{ request, params,
session, user, userId, isAdmin, body, query }`.

Do **not** re-implement the preamble by hand: each copy is a chance to invert the order, drop the `Retry-After`
header, or let a database error message reach the client. Handlers that throw
become a bare `{ error: 'Internal Server Error' }` 500 — never echo the caught
error to the caller.

`/api/v1/**` (the public developer API) uses `withDeveloperApi` instead: a
different error envelope, API-key auth, scopes, idempotency and quotas.

Conventions:

- **Responses:** `Response.json(data)` on success; `Response.json({ error },
{ status })` on failure. Statuses in use: 400 invalid input, 401
  unauthorized, 403, 404, 429 rate-limited, 500, 502/503 upstream. Non-JSON
  (images/XML) uses `new Response(body, { headers })` with explicit
  `Content-Type`/`Cache-Control`.
- **Admin gating:** `defineHandler({ auth: 'admin' }, …)` — anonymous gets 401,
  a signed-in non-admin gets 403. (`isAdmin` is a Better Auth custom user
  field, typed by `ApiUser`.)
- **Rate limiting:** pass `rateLimit` to `defineHandler`. Under the hood it is
  `withRateLimit(request, policy)` from `@/lib/rate-limit`, which derives the
  key via `getClientIp` internally so no route can key on the wrong request
  field. Named policies: `read`/`write`/`ai`/`upload`/`auth`; pass
  `{ scope: 'user' }` for a per-user bucket (keyed on the member, not the address), or
  `{ limit, windowMs, prefix }` for a bespoke one.
- **Rate limiter caveat:** `lib/rate-limit.ts` is in-memory and per-process,
  and every limit is multiplied by `RATE_LIMIT_MULTIPLIER` (default 4). It
  neither survives restarts nor spans instances.
- **User-supplied URLs:** fetch through `safeFetch` from
  `@/lib/ssrf-guard.server` (see `lib/api/routes/oembed.server.ts`), never bare `fetch`.
- **Server-to-server:** internal endpoints authorize via
  `authorizeInternalRequest` (`@/lib/internal-auth`).
- **Auth endpoint:** `/api/auth/$` is a single splat delegating everything to
  Better Auth — don't add sibling auth routes.

## __root.tsx / _site.tsx (don't duplicate what they already do)

`__root.tsx`: resolves session + locale server-side (signed-in shell on first
paint), emits the ONE generated pre-paint script (`lib/prepaint/`: theme, locale,
access, delight, platform, consent, media-reveal — plus its `rmh-prepaint` JSON
data block; never hand-edit `lib/prepaint/generated.ts`, run `pnpm prepaint:build`;
see `docs/fouc.md`), the faces of the reader's fonts, site-wide JSON-LD, error/404 boundaries, client-error reporting
(`lib/client-errors.ts` → `/api/client-error`), Core Web Vitals RUM
(`lib/rum.ts` → `/api/rum`), and service-worker registration. It special-cases
`/discord/*` routes with a **minimal head** (no preconnects, no JSON-LD; it still carries the
pre-paint script with `discord: true`) — replicate that if adding Discord Activity routes.

`_site.tsx`: the shell (`components/shell/SiteShell.tsx`: skip link, the globe, the ground behind the page,
`<main id="main-content">`, the margin), the site's overlays, and its own error/404 components so failures keep the
shell.

`router.tsx`: `defaultPreload: "intent"` (50ms delay, 30s preload stale
time), `scrollRestoration`, `RoutePending` as the default pending component
(400ms delay, no minimum display — under 400ms the old page stays and the new
one replaces it directly; see `docs/archive/2026/performance-audit-2026-10-21.md` §Instant
navigation). A page whose main content is fetched by a component after mount
can start that GET from its route's `beforeLoad` with `lib/route/intent-fetch`
(see the post and profile routes) instead of waiting a round trip after mount.
A move between the site and a game or app, or between two of those, is a page load (`lib/worlds.ts`,
[FOUC](../docs/fouc.md)).

## Before you commit a route

`pnpm check:consistency` is the gate (repo `CLAUDE.md` → "Verify the edit"); it
runs automatically before `git commit` through `.claude/hooks/commit-gate.sh`
and `.githooks/pre-commit`. For routes it checks the mechanical part — an API
route that never mentions `defineHandler`, a page with no `head()`, a stale
generated docs/site reference, a hand-edited `routeTree.gen.ts`. Confirm the
rest yourself:

- [ ] **Placement decides chrome.** `_site/` for a standard page (the site shell,
      `PageLayout`), top level for a full-screen experience. Games, `/login`,
      and `discord/*` are intentionally top-level.
- [ ] **`head()` on every page**, with a title, a description and a picture no
      other page has: `buildMeta()` + `buildCanonical()`, or `noindexHead()` for
      a page kept out of the index
      ([rule](../docs/open-graph.md#0-the-rule-every-page-has-its-own-title-description-and-picture)).
      Content pages add JSON-LD via `jsonLdScript()`.
- [ ] **A page Rust draws too was changed in both**, and
      [its checks](../docs/web-rs.md#tests) were run.
- [ ] **A contract-only endpoint is a registered module**, not a new file under
      `app/routes/api` (see "Adding an API route"), and `pnpm api:routes` was run.
- [ ] **Every handler is a `defineHandler`** with the right `auth` and a
      `rateLimit` wherever it writes, uploads or costs money — and never echoes
      a caught error to the caller. `/api/v1/**` uses `withDeveloperApi`.
      (`lib/__tests__/api-handler-adoption.test.ts` holds the line; its
      backlog list only ever shrinks.)
- [ ] **Loading, empty, error and signed-out states exist** — `RoutePending`
      covers router-level pending, but a page still needs its `<Skeleton>` /
      `<EmptyState>` / `notFound()` / sign-in prompt.
- [ ] **Strings through `t()`** (namespace `site` for standard pages) with
      `pnpm i18n:extract` run afterwards.
- [ ] **`pnpm gen:routes` was run** after adding or renaming a route file.
- [ ] Walked [`docs/page-consistency.md`](../docs/page-consistency.md) §3
      against the finished diff.

## Gotchas

1. **Never edit `routeTree.gen.ts`.** `pnpm gen:routes` writes it.
2. `robots.txt` / `manifest.webmanifest` are static files in `public/`, not routes.
3. API routes are `.ts` + `server.handlers`; pages are `.tsx` + `component`.
   Don't mix.
4. Server-only modules use the `*.server.ts` suffix and live in `lib/` — a
   Vite plugin stubs them out of the client bundle. Never import one from
   client component code (see `lib/CLAUDE.md`).
5. Adding a new game or app directory? `lib/__tests__/style-tiers.test.ts`
   will ask you to add it to `site-tier.css`'s skip list (one line), so its
   utilities stay off every site page. Importing game code into a site page
   fails the same test — that page would be missing its utilities.
6. `globals/tokens-themes.css` is the single theme source — new UI must use the `--site-*`
   token utilities, not hardcoded colors (see `docs/design-language.md`).
