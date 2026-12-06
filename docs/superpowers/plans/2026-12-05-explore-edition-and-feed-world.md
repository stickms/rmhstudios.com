# Explore as the edition's web, and the feeds in 3D: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The feed-like pages open in the 3D world (Back remembered per page) and keep loading posts there, and
Explore's landing view becomes the reference edition's base page: a hero with a navy node-link web that zooms into each
section as the page scrolls.

**Architecture:** Where the world opens moves out of `WorldHost` into a pure module (`lib/world/where.ts`). The engine
gains `extend()` so the overlay can append posts that a feed loads when its `[data-world-more]` control is triggered.
Explore's existing index (`lib/explore-index.ts`, `components/explore/ExploreIndex.tsx`) grows into the hero, with a
lazily loaded 2D canvas (`components/explore/web/`) drawing the web in a scoped navy palette, followed by one section
per hub that replaces `ExploreRecommendations` on the Top tab.

**Tech Stack:** React 19, TanStack Start/Router, three.js (the world), Canvas 2D, CSS (no Tailwind in the new
stylesheets), Vitest.

**Spec:** `docs/superpowers/specs/2026-12-05-explore-edition-and-feed-world-design.md`

## Global Constraints

- World routes: `/`, `/u/$userid` (not `/u/$userid/post/...`), `/c/$slug`, `/tag/$tag`, `/feeds/$id`, `/lists/$id`,
  `/news`, `/saves`. Explore no longer opens in the world by itself.
- The world opens by itself only at `min-width: 1024px`, with motion on (not `data-flyover='off'`, not
  `prefers-reduced-motion: reduce`), unless the path is marked flat this session.
- Only Back, Escape or `~` marks a path flat. Following a link out of the world marks nothing. "Open in 3D" clears it.
- The page, bar, site index, section titles and cards keep the reader's theme (`--site-*`, `--ed-*`). Only the web
  panel uses the edition palette: navy panel, blue hubs and spokes, green on the lit cluster, white mono labels.
- The palette is `--xw-*` custom properties in `oklch()` in `components/explore/explore-index.css`, scoped to
  `.xi-map`/`.xw-*`. No hex literal anywhere (`lib/__tests__/design-consistency.test.ts` counts CSS hex).
- Every new string: `t('key', { defaultValue: '…' })` in the `site` namespace (Explore) or `feed` (world), then
  `pnpm i18n:extract`. Arabic mirrors.
- Nothing animates at rest. A new frame loop gets a row with its stop condition in
  `lib/__tests__/raf-loop-allowlist.test.ts`.
- On `html.ios-webkit` and below 1024px: no sticky full-window canvas; sections draw their cluster still.
- Explore renders complete without script: hero, index, SVG web and every link.
- Stat cards and hub counts show real numbers only.
- Before every commit: stage the files, `pnpm check:consistency`. `tsc -b` is killed for memory in the cloud
  container; if it is the only failing step, commit with `RMH_SKIP_COMMIT_GATE=1` and name the step and signal in the
  message. CI's typecheck is then the check.
- Tests run as `TZ=UTC pnpm test <path>`.

## Review Focus

1. **A world route with almost nothing on it** (an empty profile, a new list): the world must not auto-open onto an
   empty sheet or the "could not open" panel; the page stays flat. Test in Task 2.
2. **A path the reader reaches with a trailing slash or a query** (`/u/alice/`, `/u/alice?tab=media`): it is the same
   page for both the route rule and the flat mark. Test in Task 1.
3. **"Load more" when the feed is already loading, disabled, or out of posts**: the world stops asking and does not
   loop. Test in Task 4.
4. **Signed out, or a hub with nothing in it**: Explore shows only the hubs it has, the index and sections agree, and
   no stat card shows a zero it does not know. Test in Task 5.
5. **Leaving the world by following a link, then browser Back**: the feed opens in the world again. Test in Task 1
   (the mark is only written by `markFlat`) and Task 2 (the follow path never calls it).

---

### Task 1: Where the world opens

**Files:**
- Create: `lib/world/where.ts`
- Test: `lib/world/__tests__/where.test.ts`

**Interfaces:**
- Produces: `isWorldRoute(pathname: string): boolean`, `isMarkedFlat(pathname: string): boolean`,
  `markFlat(pathname: string): void`, `clearFlat(pathname: string): void`, `pageKey(pathname: string): string`.
  Storage: one session key `rmh-world-flat`, a JSON array of page keys, through `readJson`/`writeJson` from
  `lib/core/persist.ts` with `{ storage: 'session' }`.

- [ ] **Step 1: Write the failing tests**

```ts
describe('isWorldRoute', () => {
  it.each(['/', '/u/alice', '/c/makers', '/tag/art', '/feeds/abc', '/lists/xyz', '/news', '/saves'])('%s opens', (p) =>
    expect(isWorldRoute(p)).toBe(true));
  it.each(['/explore', '/u/alice/post/123', '/settings', '/news/some-story', '/c/makers/wiki', '/games'])(
    '%s stays flat', (p) => expect(isWorldRoute(p)).toBe(false));
  it('ignores a trailing slash', () => expect(isWorldRoute('/u/alice/')).toBe(true));
});
describe('flat marks', () => {
  beforeEach(() => sessionStorage.clear());
  it('marks one page only', () => {
    markFlat('/u/alice');
    expect(isMarkedFlat('/u/alice')).toBe(true);
    expect(isMarkedFlat('/u/bob')).toBe(false);
  });
  it('treats a trailing slash as the same page', () => {
    markFlat('/u/alice/');
    expect(isMarkedFlat('/u/alice')).toBe(true);
  });
  it('clears', () => {
    markFlat('/');
    clearFlat('/');
    expect(isMarkedFlat('/')).toBe(false);
  });
  it('nothing is marked until markFlat is called', () => expect(isMarkedFlat('/')).toBe(false));
});
```

- [ ] **Step 2: Run** `TZ=UTC pnpm test lib/world/__tests__/where.test.ts`. Expected: FAIL, module not found.
- [ ] **Step 3: Implement `lib/world/where.ts`.** `pageKey` strips a trailing slash (but keeps `/`), takes the
  pathname only. Routes as anchored regexes over the key. No imports beyond `lib/core/persist`.
- [ ] **Step 4: Run** the same command. Expected: PASS.
- [ ] **Step 5: Commit** `lib/world/where.ts` and its test: "World: where it opens, and which pages are read flat".

### Task 2: Open the world on the feeds

**Files:**
- Modify: `components/world/WorldHost.tsx` (the arrival effect, `closed`)
- Modify: `components/world/WorldOverlay.tsx` (props; `follow`)
- Modify: `components/world/WorldButton.tsx` (clear the mark)
- Modify: `components/feed/PageLayout.tsx` (render `WorldButton` on world routes)
- Modify: `app/routes/_site/explore.tsx` (drop `WorldButton`: Explore keeps `~`, no default world)
- Test: `components/world/__tests__/world-host.test.tsx`

**Interfaces:**
- Consumes: Task 1's `isWorldRoute`, `isMarkedFlat`, `markFlat`, `clearFlat`.
- Produces: `WorldOverlay` props become `{ leaving: boolean; auto: boolean; onLeave(): void; onClosed(): void;
  onFollowed(): void }`. `onClosed` is the Back/Escape/`~` path (marks flat); `onFollowed` closes without marking.
  `auto` is true when the world opened on arrival; an auto-opened world whose `collectPage()` returns `null` calls
  `onFollowed()` at once instead of showing the failure panel.

- [ ] **Step 1: Write the failing tests** (Testing Library; mock `./WorldOverlay` with a stub that renders buttons
  calling `onClosed` and `onFollowed`, and mock `useRenderedPathname`, `lib/network-quality` and `matchMedia` for a
  wide window):
  - `opens on arrival at '/'` (the stub is rendered after timers flush).
  - `does not open on '/explore'`.
  - `Back marks the page flat` (click the stub's close: `isMarkedFlat('/')` is true, and a re-render at `/` does not
    open).
  - `following a link does not mark` (click the stub's follow: `isMarkedFlat('/')` is false).
- [ ] **Step 2: Run** `TZ=UTC pnpm test components/world/__tests__/world-host.test.tsx`. Expected: FAIL.
- [ ] **Step 3: Implement.** In `WorldHost`, replace the Explore rule with
  `isWorldRoute(pathname) && !isMarkedFlat(pathname) && worldWelcome() && !params.get('q')`. Delete `EXPLORE_VIEW`.
  `closed` calls `markFlat(window.location.pathname)` only when the opening was not a follow. `WorldOverlay`'s
  `follow` calls `onFollowed`. In `WorldOverlay`, when `auto` and `collectPage()` is `null`, call `onFollowed()` and
  render nothing. `WorldButton` calls `clearFlat(location.pathname)` then `requestWorld('open')`. `PageLayout` renders
  `<WorldButton />` when `isWorldRoute(useRenderedPathname())`. Keep the idle warm-up; drop its Explore preload only if
  the home page no longer leads to Explore's world (it does not: keep the route preload, it still speeds Explore up).
- [ ] **Step 4: Run** the test above plus `components/shell/__tests__/shell.test.tsx` and
  `lib/__tests__/raf-loop-allowlist.test.ts`. Expected: PASS.
- [ ] **Step 5: Commit**: "World: open on the feed pages, Back reads one page flat".

### Task 3: The world can grow

**Files:**
- Modify: `components/world/engine.ts` (`World`, the block loop, `L`, `extentEnd`, `rowMax`)
- Modify: `components/world/collect.ts` (`collectPage`)
- Modify: `components/world/page.ts` (docs only, if the contract changes)

**Interfaces:**
- Produces: `World.extend(blocks: WorldBlock[], length: number): void` appends slabs, letters and labels for `blocks`
  (ids continuing the page's) and moves the page's end, its run-out, the floor and `rowMax` to `length`.
  `collectPage(doc?: Document, opts?: { seen?: WeakSet<Element>; maxLength?: number }): WorldPage | null`:
  every element it turns into a block is added to `seen`; an element already in `seen` is skipped (virtualised lists
  drop rows, so "new" is by identity, not by `y`). `maxLength` defaults to `MAX_LENGTH` (7000); the overlay passes
  `Infinity` on world routes.
- Memory: the engine holds at most 600 blocks' meshes. When over, dispose the meshes, textures and labels of the
  blocks furthest behind the camera (lowest rows) that are more than 4 windows behind it.

- [ ] **Step 1: Refactor** the per-block construction in `createWorld` into `addBlock(b: WorldBlock)` returning the
  disposables it created, so the initial build and `extend` share it. No behaviour change.
- [ ] **Step 2: Verify** with the standalone harness (build `engine.ts` with esbuild and render a mock page in
  headless Chromium with SwiftShader, as in PR #2051): the render matches before and after the refactor.
- [ ] **Step 3: Implement `extend` and the `seen`/`maxLength` options.**
- [ ] **Step 4: Verify** in the harness: call `world.extend()` with 20 more blocks after 2 s and scroll to the end;
  the new slabs are there and the run-out has moved. Then extend past 600 blocks and check the earliest are disposed
  (`renderer.info.memory.textures` falls).
- [ ] **Step 5: Commit**: "World: grow the sheet as a page loads more".

### Task 4: Feeds load more in the world

**Files:**
- Create: `components/world/more.ts`
- Test: `components/world/__tests__/more.test.ts`
- Modify: `components/world/WorldOverlay.tsx` (drive it from `onState`)
- Modify (add `data-world-more` to the load-more control): `components/feed/HomeFeed.tsx` (the sentinel `div`),
  `components/feed/profile-column/ProfilePostsPanel.tsx` (the sentinel), `components/feed/TagColumn.tsx`,
  `components/discovery/FeedPage.tsx`, `components/lists/ListDetailView.tsx`, `components/saves/SavesHub.tsx` (the
  "Load more" buttons)

**Interfaces:**
- Consumes: Task 3's `World.extend`, `collectPage(doc, { seen, maxLength })`.
- Produces: `requestMore(doc: Document, column: Element, timeoutMs = 8000): Promise<boolean>`. It finds
  `[data-world-more]` inside `column`. None, or a `button` that is `disabled` or `aria-busy="true"`: resolves `false`
  at once. A button: `click()`. Anything else: `window.scrollTo` so it is in view. Then resolves `true` when the
  column's `scrollHeight` grows (`ResizeObserver`), `false` at the timeout.
- `WorldState` gains `end: number` (the last row the camera can reach). The overlay asks for more when
  `end - row < innerHeight`, one request at a time; after a `false` it stops asking until the world reopens.

- [ ] **Step 1: Write the failing tests** (jsdom; stub `ResizeObserver` with a class that lets the test fire it):
  - `no marker → false`
  - `disabled button → false, not clicked`
  - `button → clicked, true when the column grows`
  - `no growth within the timeout → false` (fake timers)
- [ ] **Step 2: Run** `TZ=UTC pnpm test components/world/__tests__/more.test.ts`. Expected: FAIL.
- [ ] **Step 3: Implement `requestMore`**, the markers, and the overlay's driver: on `true`,
  `collectPage(document, { seen, maxLength: Infinity })` and `world.extend(page.blocks, page.length)`.
- [ ] **Step 4: Run** the test. Expected: PASS. Verify in the harness with a mock column whose button appends rows.
- [ ] **Step 5: Commit**: "World: a feed keeps loading while it is read in 3D".

### Task 5: Explore's numbers

**Files:**
- Create: `lib/explore-stats.server.ts`
- Modify: `lib/explore-index.ts` (`IndexHub.total`, `ExploreIndexModel.stats`)
- Modify: `lib/explore-index.server.ts` (`buildExploreIndex`)
- Modify: `app/routes/_site/explore.tsx` (the loader passes stats in)
- Test: `lib/__tests__/explore-index.test.ts` (extend if it exists, else create)

**Interfaces:**
- Produces: `IndexHub.total: number` (the hub's real size: catalog length for games and apps, `communities.length`
  and so on where only a sample is loaded, `count` otherwise). `ExploreIndexModel.stats: Array<{ id: 'people' |
  'posts' | 'games'; value: number }>`, only those whose value is known and above zero.
  `getExploreStats(): Promise<{ people: number | null; posts: number | null }>` in `lib/explore-stats.server.ts`:
  `cached('explore:stats', 10 * 60_000, …)` over `prisma.user.count()` and the count of `RMHark` rows with
  `deletedAt: null` created in the last 7 days; each `null` on failure (through `orFallback`).
  `buildExploreIndex(discovery, blogPosts, stats?)` adds `games` (listed games plus apps) itself.

- [ ] **Step 1: Write the failing tests** for `layoutExploreIndex` and the stats filter:
  `a hub with no leaves is left out of hubs`, `total falls back to count`,
  `stats drops a null or zero value`, `stats keeps the order people, posts, games`.
- [ ] **Step 2: Run** `TZ=UTC pnpm test lib/__tests__/explore-index.test.ts`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run.** Expected: PASS.
- [ ] **Step 5: Commit**: "Explore: real totals and stats for the edition's hero".

### Task 6: The hero

**Files:**
- Modify: `components/explore/ExploreIndex.tsx` (becomes the hero)
- Modify: `components/explore/explore-index.css`
- Modify: `components/feed/ExploreColumn.tsx` (render on Top only, as now)

**Interfaces:**
- Consumes: Task 5's `IndexHub.total`, `ExploreIndexModel.stats`.
- Produces: the markup Tasks 7 and 8 draw on: `.xi` (hero), `.xi-title` (vertical title), `.xi-index` (numbered
  list, each `li[data-hub]`), `.xi-stats` (cards), `.xi-map` (the panel) with `canvas.xi-canvas[data-xw-canvas="hero"]`
  replacing `data-fly-canvas="dust"`.

- [ ] **Step 1: Lay out the hero.** At 1024px and up, a grid: vertical title (the reference's proportion: full hero
  height, set sideways, in the theme ink), a column of the index and the stat cards, and the panel filling the rest.
  Below 1024px it stacks: title (horizontal), index, panel (tall layout), cards. Stat card: the number large, a mono
  caption (`t('explore-stat-people', { defaultValue: '{{count}} people on RMH' })` and the like for posts this week and
  games and apps), in the theme's `--ed-*` panel style.
- [ ] **Step 2: Restyle the panel** with the `--xw-*` palette: `--xw-panel` (navy), `--xw-hub` (blue square mark),
  `--xw-spoke` (blue hairline), `--xw-lit` (green), `--xw-label` (white). Labels are mono with the count as `sup`
  (`hub.total`). Leaves with a picture sit in a 1px outlined box; leaves without are dots. Hovering or focusing a hub,
  leaf or index row lights its cluster's spokes in `--xw-lit` (the existing `:has()` dimming, recoloured).
- [ ] **Step 3: Verify** with JS off (Playwright `javaScriptEnabled: false` against `pnpm dev` if it runs, else a
  static render of the component): the SVG web, labels and links all render.
- [ ] **Step 4: Run** `pnpm check:consistency` (design gate, flat test, hex count). Expected: pass.
- [ ] **Step 5: Commit**: "Explore: the edition's hero".

### Task 7: The web, drawn

**Files:**
- Create: `components/explore/web/ref.ts` (`webCanvas` ref callback, lazy)
- Create: `components/explore/web/draw.ts` (pure drawing)
- Create: `components/explore/web/stage.ts` (loop, camera, sizing)
- Modify: `components/explore/ExploreIndex.tsx` (use `webCanvas`)
- Modify: `lib/__tests__/raf-loop-allowlist.test.ts` (one row for `stage.ts`)

**Interfaces:**
- Consumes: Task 6's markup; the `ExploreIndexModel` the component already has, handed to `webCanvas` (no copy in
  the DOM).
- Produces: `webCanvas(model: ExploreIndexModel, mode: 'hero' | 'sections'): (canvas: HTMLCanvasElement | null) =>
  (() => void) | undefined`. `type Camera = { x: number; y: number; scale: number }` in model units (1000 × `WIDE_H`,
  or 1000 × `TALL_H` on a phone): the point at the box's centre and a zoom, mapped with one uniform scale
  (`projection(view, camera)`, the SVG's `xMidYMid meet` and the links' `--k`). `drawWeb(g: CanvasRenderingContext2D,
  model, camera: Camera, lit: ReadonlySet<HubId>, palette: Palette, view: View): void`, where `lit` is every hub lit by
  the pointer or by focus (empty: none), `View = { width; height; layout: 'wide' | 'tall' }` is the box in CSS pixels and
  the layout the stylesheet chose (the map's `--h`), and `Palette` is read once from the canvas's computed `--xw-*`
  values.
- The stage draws on: first sight, resize, a scroll that moves the camera, and pointer movement over the panel
  (`pointermove` on the panel only, passive). It stops 150 ms after the last of these. DPR clamped to 2.

- [ ] **Step 1: Implement `drawWeb`**: spokes from each hub to its leaves and dust (`dustPath`'s points), hub
  squares, the lit hub's spokes in `--xw-lit`, faint ties between hubs. Labels stay DOM (the links), so the canvas
  draws no text.
- [ ] **Step 2: Implement the stage and ref**, then switch the hero's canvas to `webCanvas(model, 'hero')`. The SVG
  stays underneath as the no-script fallback and is hidden once the canvas has drawn (`data-drawn` on `.xi-map`).
- [ ] **Step 3: Verify** in a browser: the web matches the reference capture's density and colours; nothing redraws
  at rest (Performance panel or a frame counter).
- [ ] **Step 4: Run** `TZ=UTC pnpm test lib/__tests__/raf-loop-allowlist.test.ts`. Expected: PASS.
- [ ] **Step 5: Commit**: "Explore: the web, drawn in the edition's colours".

### Task 8: Sections, zoom and rail

**Files:**
- Create: `components/explore/ExploreSections.tsx`
- Create: `components/explore/explore-sections.css`
- Modify: `components/feed/ExploreColumn.tsx` (on Top with no query: `ExploreIndex` then `ExploreSections`; no
  `ExploreRecommendations`)
- Modify: `components/explore/web/stage.ts` (the `sections` mode)

**Interfaces:**
- Consumes: Task 7's `webCanvas(model, 'sections')`, `Camera`; Task 6's `.xi-index li[data-hub]`; the discovery data
  `ExploreColumn` already has (`discovery`, `officialBuilds`, `userBuilds`, `blogPosts`).
- Produces: `<ExploreSections model discovery officialBuilds userBuilds blogPosts />`: one
  `<section data-hub={id} aria-labelledby>` per hub in `model.hubs` order, each with a giant outlined title (the hub
  label, `aria-hidden`; a real `h2` carries the name for assistive tech) and the hub's cards: art tiles for games and
  apps, people rows (avatar, name, follower count), communities, trending tags, books, writing, posts. Reuse the row
  pieces from `ExploreRecommendations` (extract the ones it uses into small components rather than copying them).

- [ ] **Step 1: Build the sections**, styled in the theme (`--ed-*` panels).
- [ ] **Step 2: Add the zoom.** At 1024px and up, not on `html.ios-webkit`, not with motion off: one
  `canvas[data-xw-canvas="sections"]` in a sticky, full-height layer behind the sections. As a section's top crosses
  the window's middle, the camera eases from the overview to the hub (`scale` about 3, centred on `hub.wide`), and
  that hub is lit. Elsewhere (phone, iOS, motion off): each section starts with a still drawing of its cluster (the
  existing `Lines` SVG for that hub, in the palette).
- [ ] **Step 3: Make the index the rail.** At 1024px and up, `.xi-index` sticks at the start of the column after the
  hero. An `IntersectionObserver` on the sections sets `data-current` on the matching `li`; CSS draws its marker and
  the hairline to the section. Arabic mirrors.
- [ ] **Step 4: Verify** Day, Night, Arabic at 390px and 1280px; JS off (sections and links render, no canvas); motion
  off (no zoom).
- [ ] **Step 5: Run** `pnpm check:consistency`. Commit: "Explore: a section per hub, zooming in as it arrives".

### Task 9: Record it

**Files:**
- Modify: `docs/plans/2026-11-11-steel-design-implementation.md` (an "Explore edition (owner, 2026-12-05)" section
  after "Editions": the palette's scope and the owner's words)
- Modify: `docs/world.md` (where it opens, Back per page, loading more, `extend`, memory bound)
- Modify: `locales/en/site.json`, `locales/en/feed.json` (via `pnpm i18n:extract`)

- [ ] **Step 1: Write the docs and run `pnpm i18n:extract`.**
- [ ] **Step 2: Run** `pnpm check:consistency --base main`. Expected: pass (or only `tsc -b` killed, see Global
  Constraints).
- [ ] **Step 3: Commit**: "Docs: Explore's edition and the feeds in 3D", push, and update PR #2052's description with
  what was built and screenshots.
