# features/ — one folder per game or app (redesign audit A1)

> Scope: guidance for `features/<id>/`. Repo-wide context: [`/CLAUDE.md`](../CLAUDE.md). Imported as
> `@features/<id>/...` (alias in `tsconfig.json`, which every project config extends, `tsconfig.server.json`,
> `vitest*.config.ts`; Vite reads `tsconfig.json` paths).

A feature is everything one game or app owns, in one folder, instead of four to six roots (`lib/<x>`, `components/<x>`,
`server/socket-server/handlers/<x>.ts`, ...).

```
features/<id>/
  feature.ts     manifest: defineFeature({ id, kind, basePath, delivery, routes, namespaces, catalog, listed })
  catalog.ts     the game/app card (`GameInfo`/`AppInfo`, incl. `scoring` rules); composed into lib/catalog
  engine/        non-React logic (was lib/<id>/) — must not import components or features/<id>/ui
  ui/            React components (was components/<id>/)
  net/           client realtime/API wrappers, if split out of engine
  server/        socket handlers; registered by server/socket-server/features.ts
  api/           registered API endpoints (`route = apiRoute(…)`, served by app/routes/api/$.ts; see app/CLAUDE.md)
```

Rules:

- **Routes stay thin and in `app/routes/`** (`app/routes/<id>.tsx`, `app/routes/api/<id>/**`): they import from
  `@features/<id>/...`. `routeTree.gen.ts` is unchanged by a move.
- **Manifest.** `feature.ts` default-exports `defineFeature({...})` from `@/lib/core/feature`. It imports zod, so client
  code never imports a manifest; `lib/__tests__/feature-manifests.test.ts` checks every manifest (the id is the folder,
  route files exist, namespaces registered in `lib/i18n/config.ts`).
- **Catalog.** A feature with a card owns it: `features/<id>/catalog.ts` default-exports the entry and the manifest's
  `catalog` names that path. `lib/catalog/index.ts` imports it in its static feature list (no generator: the list is
  checked in both directions by `feature-manifests.test.ts` and `catalog.test.ts`, and `catalog-contract.test.ts`
  snapshots the composed catalog). Moving a feature that has a card in `lib/catalog/{games,apps}/` means moving that
  file, repointing `catalog`, and swapping its import line. Scoring rules ride on the entry (`scoring`);
  `lib/game/registry.ts` derives from them.
- **Server handlers** live in `features/<id>/server/` and are registered by the hub's `server/socket-server/features.ts`
  list (its order is the order of registration). A feature whose handlers sat between other hand-written calls sets
  `slot` and the hub calls `registerFeatureHandlers(io, socket, '<slot>')` at that spot. The esbuild server bundle
  follows the imports; the Dockerfile `server-builder` stage copies `features/`.
- **Tier exemptions follow the id.** `features/<id>/ui` is held to the same design tier as the old `components/<id>`
  (`FULLSCREEN_TIER_DIRS` in `eslint-local-rules/design-scope.js`).
- **Boundary rules.** Shared code (`components/ui`, `hooks`, `stores`, `lib/shared`, `lib/utils`) must not import
  `@features/*` (`.oxlintrc.boundaries.json`, written by `scripts/gen-oxlintrc.mjs`).
- **A game to download** (Industrial Messiah) is made in a repository of its own and has only a card here, in
  `lib/catalog/games/`, with `downloads` naming its systems. `lib/games/downloads.server.ts` names the repository it is
  released from. Its buttons lead to `/api/games/<id>/download`, which answers with the newest file itself.
- **i18n catalogs stay in `locales/<lng>/<ns>.json`** (the loader reads them there); the manifest only names the
  namespaces.
- Moving a feature: `git mv` (history follows), rewrite specifiers repo-wide, move the matching `@source not` lines in
  `app/site-tier.css`, update test excludes in `vitest.config.ts` and workflow path filters that named the old
  directories.
- **Site-sheet exclusions are per part, never the whole folder:** a full-screen feature gets
  `@source not "../features/<id>/engine"` (and `/ui`, `/server`), so `features/<id>/catalog.ts` (the card, with its
  gradient classes, that site pages render) stays scanned. `lib/__tests__/style-tiers.test.ts` checks both directions at
  that granularity.

Moved so far: `hearthworks`, `casino`, `doctrine`, `balatro`, `altair`, `slice-it` (engine, ui, server), `void-breaker`
and `nightrail` (engine, ui), `vega`, `signal-forge` and `cursed-logic` (engine, ui, catalog; the former Vault games,
now listed library titles), `dream-rift`, `gabriels-horn`, `synapse-storm` and `laundry-sort` (engine, ui, server,
catalog); `medschools` (engine, ui, api, scrape; a Services-hub app with no catalog card, see
`features/medschools/CLAUDE.md`). `deadlock` (its own [guide](deadlock/CLAUDE.md)), `keelsong`, `mjify`, `rmexchange`
and `rmhcharacters` were written here. A feature whose disconnect handler was guarded by `if (!shuttingDown)` sets
`skipDisconnectOnShutdown` on its `FeatureSocketServer`, and the hub passes `shuttingDown` to
`handleFeatureDisconnects`. The A1 ledger line in `docs/plans/2026-11-09-ground-up-redesign-audit.md` tracks the rest.

## In Rust

The features with a crate of the same name in `web-rs/games/` are drawn by Rust, and their React version answers when it
is turned off (`page.json` says which addresses; of Slice It the chart editor, artist and player pages stay React's). A
change to their rules, words or tables goes into both: `pnpm games:tables`, then `pnpm games:traces <id>`.
[How it works, and how to move another](../docs/rust-games.md)

`house-always-wins` is drawn by Rust too. Only its manifest and card are here: its React code is still in
`lib/house-always-wins/` and `components/house-always-wins/`.

## Islands (redesign audit B1)

A feature with `features/<id>/island.tsx` is an **island**: built by `vite.islands.config.ts` (`pnpm build:islands`, run
by `pnpm build` and the Dockerfile before `vite build`) into `dist-islands/`, served from `/islands/` (Nitro
`publicAssets` in `vite.config.ts`), and mounted by a bare document instead of the router. Void Breaker was the first.

- **Route:** `app/routes/<id>.tsx` keeps its URL but has no component and no `head()`: `beforeLoad: islandBeforeLoad` (a
  client navigation becomes a document load) and a GET handler returning `renderIslandDocument('<id>', request)`
  (`lib/islands/document.server.ts`), which emits the site-wide head (`lib/root-head.ts`) under the catalog head for the
  manifest's `kind`, the pre-paint script, the session seed, the locale's catalogs for the manifest's `namespaces`, and
  a loading frame. A page the catalog does not describe (an unlisted game) or one nested under a parent route with a
  `head()` passes `heads` (outermost first) — e.g. an island nested under a layout route hands over that layout's head.
  A parent layout's frame is the island's to render; a link out to a site page is a plain `<a>`. Keep a page's one-off
  utilities out of `island.tsx` (put the page in `ui/`, as vega and signal-forge do): the site sheets skip
  `features/<id>/ui`, not the entry, so they would land in both site sheets.
- **Entry:** `island.tsx` calls `mountIsland(<tree />)` (`components/island/mount.tsx`); its providers
  (`IslandProviders`) are i18n, the session (`components/session/session-context.tsx`), the app-tier flag, motion,
  `ToastHost`, error/RUM reporting, Recents and the playtime heartbeat. No router: shared code leaves a game through
  `hooks/useSiteNavigate.ts`, never `useNavigate()`.
- **CSS:** `island.css` is `@import 'tailwindcss' source(none)` + `app/globals.css` + an `@source` per reached component
  file; the feature is excluded from both site sheets.
- `lib/__tests__/islands.test.ts` holds it together: manifest ↔ route, no site-shell import in the island graph, every
  reached component scanned by the island sheet.

A **widget** is a small island inside an ordinary page, not a game or app with a page of its own: an article's reading
tools, and for the pages Rust draws the globe, the idle screen, the ads and Explore's nebula. `WIDGET_ISLANDS` in
`vite.islands.config.ts` lists them, and a second run of the same config builds them.

Islands so far: `void-breaker`, `nightrail`, `vega`, `signal-forge`, `cursed-logic` and `keelsong`. The B1 ledger line
in `docs/plans/2026-11-09-ground-up-redesign-audit.md` tracks the rest.
