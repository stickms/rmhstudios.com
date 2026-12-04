# Brief 01 — The flyover engine: lifecycle, scheduler, planes, layers, margins

You are a fresh implementer with no other context. This brief and the files it names are everything you need. Build the
feature completely — engine code, UI, styles and tests as specified — commit it on your feature branch, and report back.

|                |                                                                            |
| -------------- | -------------------------------------------------------------------------- |
| Specification  | `docs/autonomous/sprint-16/features/01-engine-core.md` |
| Wave           | 1 (slot A) |
| Branch         | `autonomous/s16-engine-core` (from `claude/autonomous-sprint-16`) |
| Worktree       | `/home/user/wt/s16-engine-core` |
| i18n namespace | `flyover` (keys `engine-…`) |
| Schema         | none |
| Client build   | required (every feature this sprint; §Checks) |
| Browser case   | `testing/e2e/flyover.mjs --case engine-core` (first URL: `/?flyover=on`) |

## Who else is working

Built at the same time in other worktrees (do not edit their files; if you find you need to, stop and report it): 02 The ribbon and the camera (`ribbon-camera`), 03 Flyover: On / Off, before the first paint (`flyover-setting`).

Merged before your wave: Wave 0 only (the frozen contract `lib/flyover/types.ts`, `constants.ts`, `curves.ts`, `bridge.ts`, the stubs, the registries and anchors, the host and markers, the namespaces, the browser harness; see `plan.md` §Wave 0).

## Read first (in this order)

1. The specification: `docs/autonomous/sprint-16/features/01-engine-core.md`. It is the contract; its acceptance criteria are what review checks.
2. `docs/autonomous/sprint-16/plan.md` §Architecture (P-1 to P-7, the module layout, the plane model, the ribbon, the
   drivers, the layers, the margins, the scheduler, the globe, accessibility) and **§Engine API** — the frozen contract
   in `lib/flyover/types.ts` you code against — then §Waves and §Shared files. `docs/autonomous/sprint-16/README.md`
   for the owner decisions O-16-1 to O-16-9 and the decisions already taken. Do not reopen them.
3. The reference analysis `docs/autonomous/sprint-16/reference/expo-mode-analysis.md`, the sections your specification
   cites (REF ids, E numbers). Its screenshots are in the scratchpad and are Shopify's: never copy any into the repo.
4. `CLAUDE.md` at the repo root (commit gate, conventions), then `lib/CLAUDE.md`, `components/CLAUDE.md` and
   `app/CLAUDE.md` (and `server/CLAUDE.md` if you touch `server/`).
5. `design.md`, `docs/page-consistency.md` §3, and in `docs/plans/2026-11-11-steel-design-implementation.md` §2
   (tokens), §3 (type), §9 (layout L1–L8), §11 (motion M1–M9), §12 (A1–A6), §13 (B1–B6), §17 and §18, plus the
   "Flyover (owner, 2026-12-01)" section Wave 0 added. Values are exact. Do not resolve a §18 open decision (D1, D3,
   D6, D10, D12, D13); if your work seems to need one, stop and say so in your report.

## Repo essentials you must follow

- **TanStack Start + Vite 8 + React 19, not Next.js.** `_site/` pages get the Steel shell (`components/shell/SiteShell.tsx`);
  top-level routes are full-screen and keep their own look (L8). No route and no endpoint is added this sprint (03 adds
  one field to an existing contract; 23 adds an optional field to `/api/rum`'s schema).
- **Server-only code** is `*.server.ts` and never imported from client code. The flyover is client code: `lib/flyover/**`
  is framework-free TypeScript (no React, no `components/` import — `lib/` never imports `components/`), and
  `components/flyover/**` is its React and stylesheet half.
- **Steel, on the site tier and in everything the flyover draws:** only `--site-*` tokens (in CSS through `var()`, in
  canvas through the engine's `Ink`, never a literal colour; `local/no-raw-palette-color` and
  `local/no-hardcoded-radius` apply), type through the `t-*` metrics, weights 400/500/600, no letterspaced capitals,
  **no gradient, blur, glow, shadow, translucency (`opacity` for fades only), `filter`, `backdrop-filter`, `mask` or
  `mix-blend-mode`** (B2; hatching is SVG `<pattern>` lines, a fade-to-distance is a token step), one ink primary per
  view (R4), lucide icons, `components/ui/` primitives taking translated strings as props.
- **Existing Tailwind utilities only, and only in React parts** (B5: the site-tier CSS must stay byte-identical). The
  flyover's own DOM uses `fly-*` class names defined in your feature's stylesheet under `components/flyover/`, imported
  by `components/flyover/boot.ts` under your anchor (so it ships in the lazy boot chunk's sheet) — never by a `lib/`
  module (`lib/` never imports `components/`, CSS included) and never by `app/site-tier.css` or any site sheet.
- **i18n:** every user-facing string is `t('key', { defaultValue: 'English' })` with a literal key and default, in a file
  under `components/` (the extractor scans `app/**`, `components/**`, `features/**` only). The flyover's strings live in
  a labels module (`components/flyover/labels-<feature>.ts`, a function `(t: TFunction) => Record<string, string>`,
  the pattern of `components/admin/email/labels.ts`), loaded by `components/flyover/boot.ts` and handed to the engine;
  `lib/flyover` code reads `ctx.labels[...]`. Your namespace is given above; prefix every key with your feature's
  prefix (the plan's §Wave 0 item 1). Never put a `{/* … */}` JSX comment immediately before a `t()` call. Do not edit
  `lib/i18n/config.ts`. Numbers and units go through `ctx.format.number` (Intl, the page's locale).
- **Member text** (names, headings copied from the page) drawn by the flyover is shown with its own direction
  (`dir="auto"` on HTML, the first strong character's direction on SVG text), proven in your own product test.
  `lib/__tests__/user-text-direction.test.ts` scans only `components/**/*.tsx` and requires a listed file to contain
  the literal `dir="auto"` or `<bdi`: a `.tsx` component of yours that renders member text is listed in
  `USER_TEXT_RENDERERS` (`lib/i18n/user-text.ts`); a `lib/flyover/**/*.ts` drawing is outside that scan and is **not**
  listed (listing a file without the literal fails the test; validation V-14).
- **Accessibility:** the four drawing layers (`floor`, `under`, `margin`, `over`) are `aria-hidden` and `inert` (01
  does this); the host and the tail are not, and the tail's `hud` layer and live region stay exposed (an `aria-hidden`
  or `inert` ancestor cannot be undone by a descendant; plan §Accessibility, V-2); nothing you add may change
  the page's accessibility tree, tab order, focus ring (K10) or a control's name; a real control you add (03's dock
  button, 22's hud) is a labelled `button` with the global focus ring, 36 px high (44 px on touch).
- **Browser storage:** a new key gets a line in `lib/device-data/registry.ts` and every access is wrapped in try/catch
  (`lib/core/persist` for stored JSON).
- **No native dialogs** (`window.confirm`, `prompt`, `alert`); never `requestAnimationFrame` to move focus.
- **Tests:** mission-critical logic is a plain `*.test.ts` in the main suite; pure logic is `*.product.test.ts` (the
  product suite, `vitest.product.config.ts`). **jsdom is not installed:** test pure functions, or render with
  `react-dom/server` and assert on the markup. Geometry and families are tested on synthetic planes in node; what
  needs a browser is in your browser case.

## Sprint 16 rules (the flyover)

- **P-1 The flat page is the truth.** You never change layout: no reflow, no reparenting, no size or position change
  in flow. You write only through the engine's own writers (`transform`, `transform-origin`, `transform-style`,
  `content-visibility`, `cursor`, `pointer-events`), which save and restore; you add nodes only through
  `ctx.plane(...)` inside the host. The setting Off must leave the page pixel-identical to the base branch on every
  surface you touch (`testing/e2e/flyover.mjs --compare-off`).
- **P-3 No GPU context.** Never `getContext('webgl' | 'webgl2' | 'webgpu')`, never a Worker, never a
  `MutationObserver`; no new `ResizeObserver` or `IntersectionObserver` (01 owns the flyover's only ones).
- **P-4 One clock.** Never call `requestAnimationFrame`, `setInterval` or a timer loop: ask the scheduler with
  `ctx.request(channel)` and return `true` from `frame()` only while you need the next frame. Ambient motion uses
  `FrameContext.time` and `ambient` (frozen and false when ambient is not permitted). `lib/flyover/__tests__/one-clock.test.ts`
  fails any other `requestAnimationFrame` under `lib/flyover/**` or `components/flyover/**`.
- **P-5 Everything is a plane.** Draw only into drawing planes (`ctx.plane({ layer, kind, rect, pose })`) posed by the
  engine; do not position anything in screen space except the game's hud. Use `geometry.project` for points.
- **P-6 Ink only.** Colours from `FrameContext.ink`, re-read on the `theme` event; hairlines 1px
  (`vector-effect: non-scaling-stroke` on SVG; whole device pixels on canvas).
- **P-7 Chrome stays chrome.** Never draw into a keep-out; reserve margin space with `ctx.margins.reserve` and skip a
  drawing that gets `null`. Never draw over a row's text.
- **No `@keyframes`** in a flyover stylesheet (motion is the scheduler's or WAAPI's); if you prove you need one, add it
  to `SANCTIONED` in `lib/__tests__/keyframes-sanctioned.test.ts` under the "Sprint 16 flyover (O-16-4)" anchor with
  its reason, and say so.
- **Tiers:** declare your family's `minTier` and keep within the caps your specification states; the engine mounts
  and unmounts you as the tier changes, so `unmount()` must remove everything you made.
- **Registries you write to are anchored:** add your line under your own `// s16-NN slug` anchor and touch no other
  line (`lib/flyover/families/index.ts`, `lib/flyover/band-sources.ts`, `testing/e2e/flyover.mjs`, `docs/flyover.md`).
  `lib/flyover/types.ts`, `constants.ts`, `curves.ts` and `bridge.ts` are frozen: if you need a change, stop and report
  it (integration decides and records it in the plan).
- **Strict island:** `lib/flyover/**/*.ts` is in `tsconfig.strict.json` (`noUncheckedIndexedAccess`,
  `exactOptionalPropertyTypes`, …). Import into it from outside `lib/flyover` only what you must; no `any`,
  `@ts-ignore` or `@ts-nocheck` (`lib/__tests__/ts-escape-hatch-ratchet.test.ts`).

## Worktree (run exactly this, once)

```bash
cd /home/user/rmhstudios.com
git worktree add /home/user/wt/s16-engine-core -b autonomous/s16-engine-core claude/autonomous-sprint-16
cd /home/user/wt/s16-engine-core
pnpm install --frozen-lockfile --offline   # ~40 s; hard-links from the store, runs prisma generate
```

Work only in `/home/user/wt/s16-engine-core`; never edit `/home/user/rmhstudios.com`. Every Bash call starts in a fresh shell: use absolute
paths or `cd /home/user/wt/s16-engine-core && …`.

## What you are building

The engine every other feature plugs into: the critical-path installer and the lazy boot, `startFlyover()` and its
state machine, the one scheduler that sleeps, plane discovery and measuring, the host's five layers and drawing planes,
margin lanes with keep-outs, hit regions with cursors, ink, static quality tiers, exact teardown, failure fallback, the
live region, the debug hook, `useFlyoverOverscan`, and the gate changes (`raf-loop-allowlist`, steel-rest's flyover
pass). Until 02 merges it runs on Wave 0's flat stub geometry; build and test against `Geometry`, never against 02's
code.

Your namespace is **`flyover`** (Wave 0 registered it and created `locales/en/flyover.json`); prefix every key with `engine-`. If another feature of your wave writes the same file, integration merges it by union; your prefix keeps the keys apart.

## The engine interfaces you consume

Wave 0 only: `types.ts`, `constants.ts`, `curves.ts`, `bridge.ts` (`onFlyover('theme' | 'globe' | 'setting' | 'route' |
'invalidate' | 'toggle-page')`, and you raise `state` and `transition`), the stub `geometry` (`flatGeometry`), the stub
`resolveFlyover` (03 replaces it in the same wave: call it, do not reimplement it), `FAMILIES` (empty), the host
`[data-flyover-host]` (before the frame: the four drawing layers) and the tail `[data-flyover-tail]` (after `FabLane`:
the `hud`, the live region, 19's spacer) in `SiteShell` (plan §Layers, V-2/V-3), the `data-flyover-surface` marker, `FLYOVER_SURFACES` (`/` disabled; honour
`?flyover=on`).

Wave 0 as built (integration, 2026-12-02): `surfaces.ts` also exports `surfaceFor(pathname)` (the row, enabled or not;
boot's first check) and `matchPattern`; `eligibility.ts` fixes the input's shape (`EligibilityInput`) and exports the
stub `readEligibilityInput(document, window)`, so call `resolveFlyover(readEligibilityInput(document, window))` and let
03 fill both; the `engine.ts` stub already takes `startFlyover(opts?: { labels? })`; the failure flag's key is
`FLYOVER_FAILED_KEY` in `constants.ts` (its `lib/device-data/registry.ts` line is in, and its "no dead lines" check needs
that constant to exist); `boot.ts` exports `labelSources` (each feature pushes its labels function under its anchor) and
an empty `bootFlyover()` for you to fill; `install.ts` exports the `FlyoverRouterLike` type `app/router.tsx` passes.

The frozen contract is `lib/flyover/types.ts` (plan.md §Engine API). The parts you use most:

```ts
interface DrawingFamily { id: string; minTier: QualityTier; ambient?: boolean;
  mount(ctx: FamilyContext): void; layout?(f: FrameContext): void; frame(f: FrameContext): boolean; unmount(): void }
interface FamilyContext { plane(spec: DrawingPlaneSpec): DrawingPlane; margins: { reserve(r: MarginRequest): MarginSlot | null };
  hit: { add(r: HitRegion): () => void }; keepOut: { add(id: string, rect: () => DOMRect | null): () => void };
  request(ch: Channel): void; labels: Readonly<Record<string, string>>; format: { number(n: number, unit?: 'px' | 'meter' | 'degree'): string };
  on(ev: 'layout' | 'theme' | 'tier' | 'state' | 'pointer' | 'sheet-click', fn): () => void;
  share<T>(key: string, value: T): void; read<T>(key: string): T | undefined; state(): FlyoverState;
  measure(fn: () => void): void; child(el: HTMLElement, parent: Plane): ChildPlane | null }  // V-5
interface FrameContext { now; dt; time; vp: Viewport; cam: Camera; geometry: Geometry; strip: Strip;
  planes: readonly Plane[]; bands: readonly Band[]; ink: Ink; tier: QualityTier; ambient: boolean }
interface Geometry { camera(vp, progress): Camera; ribbonAt(y, cam, vp); project(x, y, lift, cam, vp): Projection;
  planeMatrix(rect, pose, cam, vp): string }
```

Register a family with one line under your anchor in `lib/flyover/families/index.ts`:
`<id>: () => import('./<id>'),` (the module exports `family: DrawingFamily`).

## Files

Create:

- `lib/flyover/engine.ts` (replaces the Wave 0 stub)
- `lib/flyover/scheduler.ts`
- `lib/flyover/planes.ts`
- `lib/flyover/layers.ts`
- `lib/flyover/margins.ts`
- `lib/flyover/hit.ts`
- `lib/flyover/ink.ts`
- `lib/flyover/quality.ts`
- `components/flyover/install.ts` (replaces the stub)
- `components/flyover/boot.ts` (fills the stub; keep every `// s16-NN` anchor line exactly where Wave 0 put it)
- `components/flyover/labels.ts`
- `components/flyover/flyover.css`
- `components/flyover/useFlyoverOverscan.ts` (replaces the stub)
- `lib/flyover/__tests__/scheduler.test.ts`
- `lib/flyover/__tests__/engine.test.ts`
- `lib/flyover/__tests__/planes.product.test.ts`
- `lib/flyover/__tests__/margins.product.test.ts`
- `lib/flyover/__tests__/hit.product.test.ts`
- `lib/flyover/__tests__/layers.test.ts` (V-2, V-5: hidden layers, exposed tail, `child()`, `measure()`)
- `lib/flyover/__tests__/one-clock.test.ts`
- `components/flyover/__tests__/install.test.ts`

Modify:

- `lib/__tests__/raf-loop-allowlist.test.ts` (add `lib/flyover/scheduler.ts` to `ALLOW` with its settle note, and amend
  the header's "exactly ONE exception" and the unlisted-file message to name the owner's second IDLE-WHEN-UNSEEN
  exception, O-16-4; plan §Gates)
- `testing/e2e/steel-rest.mjs` (the original checks with `rmh-flyover` = off; the flyover pass)
- `locales/en/flyover.json` (your keys)

## Anchored shared files

Wave 0 put one comment line per feature in these files:

- `testing/e2e/flyover.mjs` (`// s16-01 engine-core`)
- `docs/flyover.md` (`<!-- s16-01 engine-core -->`)
- `components/flyover/boot.ts` (`// s16-01 engine-core`: your stylesheet import and your labels import and call, if you have them)

Find the line `s16-01 engine-core` (as `// s16-01 engine-core` or `<!-- s16-01 engine-core -->`), keep it, and add your code
directly below it, before the blank line that separates it from the next anchor. Touch no other line of those files.
If your anchor is missing, stop and report it — do not invent one. `lib/flyover/surfaces.ts` has one block per surface
family headed by its owner's anchor: change only your block's rows.

## Patterns to copy

- `lib/chrome/install.ts` (`installChrome`, `atIdle`): the idle loader on the critical path; `app/router.tsx` already calls yours (Wave 0)
- `lib/globe/view.ts`: a framework-free loop that sleeps, with `visibilitychange` handling; its rest proof in `lib/globe/__tests__/engine.test.ts`
- `components/ui/anchored-menu.tsx`: a one-shot rAF throttle that coalesces scroll bursts (the pattern for coalescing, not for looping)
- `components/admin/email/labels.ts`: a labels function taking a `TFunction`
- `testing/e2e/steel-rest.mjs` `instrument()`: wrap `ResizeObserver`, `MutationObserver` and `IntersectionObserver` the same way it wraps `getContext` and `Worker`

## Gotchas

- Validation corrections you implement (README §Corrections from the independent validation): V-2 (hide the layers,
  never the host or tail), V-3 (paint order without negative `z-index` and without making `.site-shell` positioned or a
  stacking context), V-4 (raised chrome paints the ground and the wash, no patch), V-5 (`measure`, `child`), V-6
  (window-level capture listeners, cursor on `<html>`), V-9 (the allowlist header), V-17 (lanes past the document's
  width).

- The installer is on the critical path of every page: no imports but `bridge.ts` (the surfaces table is checked in `boot.ts`, V-24); measure it in the build (≤ 700 B minified).
- V-18 opaque faces (`data-fly-face` and its zero-specificity rule), V-19 the spine's line (hidden while active; 05 redraws it), V-20 content wins over hit regions: plan §The plane model and §Hit regions.
- Read layout only in the read phase: clear your own transform on a plane before `getBoundingClientRect` inside one batched read, never between writes (a test spies on it).
- `content-visibility: auto` (`feed-card-cv`) skips rows whose flat box is off screen; set `content-visibility: visible` while posed and restore it.
- Raise the sidebar and margin column above the scene only while active (`html[data-flyover-active]` selectors in `flyover.css`), with `background: var(--site-bg)`; check the globe's z-order is untouched (`--z-floating`).
- `.site-shell` gets `overflow: clip` only while active, so posed planes beyond the viewport add no scrollbar; `position: sticky` elements still work under `clip`.
- Teardown must restore inline styles that existed before (save the old value, not just remove yours).
- The ambient gate needs an `IntersectionObserver` on the host against the viewport: that is your one IO.
- `one-clock.test.ts` must allow `scheduler.ts` only, and must strip comments before scanning.

## Tests to write

- `lib/flyover/__tests__/scheduler.test.ts`
- `lib/flyover/__tests__/engine.test.ts`
- `lib/flyover/__tests__/planes.product.test.ts`
- `lib/flyover/__tests__/margins.product.test.ts`
- `lib/flyover/__tests__/hit.product.test.ts`
- `lib/flyover/__tests__/layers.test.ts` (V-2, V-5: hidden layers, exposed tail, `child()`, `measure()`)
- `lib/flyover/__tests__/one-clock.test.ts`
- `components/flyover/__tests__/install.test.ts`

What each must cover is in the specification's "Testing requirements". Pure logic in node; components rendered with
`react-dom/server`; no jsdom. Your browser case goes in `testing/e2e/flyover.mjs` under your anchor and uses the
harness's helpers (`openSurface`, `editions`, `viewports`, `shoot`, `frameTimes`, `rest`, `compareOff`, `a11ySnapshot`).
As built in Wave 0: a case is `'<slug>': { routes: ['/?flyover=on'], async run(h) { … } },` under your anchor; `h` also
carries `matrix()` (Day/Night × 1280/390, then `ar`), `newContext({ edition, vp, locale, flyover, signedIn })` and
`member`; `--compare-off` checks the case's `routes` against a baseline recorded once from a base-branch build with
`--compare-off --record-base` (a case body may call `h.compareOff(route)`); `--case harness` is Wave 0's own check.

## Checks (and only these — memory is shared with two other implementers)

Do **not** run `pnpm typecheck`, a whole-project `tsc`, `pnpm test`, `pnpm dev` or `vite` dev. Do **not** run prettier
over files that existed before you started; new files may be formatted.

```bash
cd /home/user/wt/s16-engine-core
# your tests
pnpm -s exec vitest run lib/flyover/__tests__/scheduler.test.ts lib/flyover/__tests__/engine.test.ts \
  lib/flyover/__tests__/one-clock.test.ts components/flyover/__tests__/install.test.ts
pnpm -s exec vitest run -c vitest.product.config.ts lib/flyover/__tests__/planes.product.test.ts lib/flyover/__tests__/margins.product.test.ts \
  lib/flyover/__tests__/hit.product.test.ts
# the flyover and site gates your files can trip
pnpm -s exec vitest run lib/flyover/__tests__/one-clock.test.ts lib/flyover/__tests__/surfaces.test.ts \
  lib/flyover/__tests__/curves.product.test.ts lib/__tests__/steel-flat.test.ts lib/__tests__/steel-tokens.test.ts \
  lib/__tests__/steel-rules.test.ts lib/__tests__/design-consistency.test.ts lib/__tests__/ios-edge-contract.test.ts \
  lib/__tests__/arrival-coverage.test.ts lib/__tests__/raf-loop-allowlist.test.ts \
  lib/__tests__/keyframes-sanctioned.test.ts lib/__tests__/site-infinite-animation.test.ts \
  lib/__tests__/style-tiers.test.ts lib/__tests__/islands.test.ts lib/__tests__/i18n-catalogs.test.ts \
  lib/__tests__/i18n-default-drift.test.ts lib/__tests__/i18n-computed-key-ratchet.test.ts \
  lib/__tests__/user-text-direction.test.ts lib/__tests__/shortcut-registry.test.ts \
  lib/__tests__/fouc-contract.test.ts lib/__tests__/server-stub-exports.test.ts \
  lib/__tests__/ts-escape-hatch-ratchet.test.ts lib/__tests__/tsconfig-projects.test.ts \
  lib/__tests__/field-names.test.ts lib/__tests__/native-dialog-ratchet.test.ts \
  lib/__tests__/useeffect-fetch-ratchet.test.ts lib/__tests__/raw-api-fetch-ratchet.test.ts \
  lib/__tests__/zod-off-hot-routes.test.ts lib/__tests__/test-discovery.test.ts \
  lib/__tests__/cosmetic-gradients.test.ts lib/__tests__/audio-context-ratchet.test.ts \
  components/shell/__tests__/shell.test.tsx lib/__tests__/feed-first-paint.test.ts
# oxlint on what you changed (no errors), then the lint ratchets (no new warning, import cycle, layer-boundary
# crossing or jsx-a11y finding). ESLint was replaced by oxlint on 2026-11-27 (4c3091502); there is no eslint config.
changed=$( { git diff --name-only --diff-filter=ACMR claude/autonomous-sprint-16 -- '*.ts' '*.tsx'; git ls-files --others --exclude-standard -- '*.ts' '*.tsx'; } \
  | sort -u | grep -v routeTree.gen.ts )
echo "$changed" | xargs -r node node_modules/oxlint/bin/oxlint -c .oxlintrc.json --quiet
pnpm -s lint:ratchet && pnpm -s a11y:ratchet
```

Type-check the files you touched (mandatory before each commit; 0 errors), then the strict island:

```bash
cd /home/user/wt/s16-engine-core
changed=$( { git diff --name-only --diff-filter=ACMR claude/autonomous-sprint-16 -- '*.ts' '*.tsx'; git ls-files --others --exclude-standard -- '*.ts' '*.tsx'; } \
  | sort -u | grep -v routeTree.gen.ts )
mkdir -p .cache
{ echo '{ "extends": "../tsconfig.json", "compilerOptions": { "incremental": false, "noEmit": true }, "files": ['
  printf '"../%s",\n' lib/framer-motion-internal.d.ts lib/vite-worker-modules.d.ts components/feed/qrcode-generator.d.ts \
    lib/tf2-game/vite-env.d.ts
  echo "$changed" | grep -v '^$' | sed 's|.*|"../&",|'
  echo '"../lib/utils.ts"] }'; } > .cache/tsc-touched.json
node --max-old-space-size=6000 node_modules/typescript/bin/tsc -p .cache/tsc-touched.json
pnpm -s typecheck:strict   # fails only on errors in island files (scripts/typecheck-strict.mjs); a raw tsc -p would also fail on imported non-island debt
```

A touched test that imports an `app/routes/**` route module fails with TS2345 / TS2353 on `createFileRoute` (the route
tree's `Register` augmentation is not in the program): leave it out when your change to it is a marker, and say so.

The client build, the bundle budget and your browser case, **alone, under the shared lock** (the build needs about
8 GB; the browser case needs the built server and a throwaway Postgres, `docs/testing.md` §8):

```bash
cd /home/user/wt/s16-engine-core
flock /home/user/wt/.s16-build.lock sh -c '
  pnpm build:frontend &&
  pnpm -s exec tsx scripts/check-bundle-budget.ts &&
  (PORT=7105 node .output/server/index.mjs & echo $! > .cache/server.pid; sleep 8;
   BASE_URL=http://localhost:7105 node testing/e2e/flyover.mjs --case engine-core;
   BASE_URL=http://localhost:7105 node testing/e2e/flyover.mjs --case engine-core --compare-off;
   kill $(cat .cache/server.pid))'
git status --short   # delete any build output the build left; the tree must be clean
```

The budget must show the critical path unchanged (beyond 01's installer and 03's pre-paint step, by their budgets) and
the site-tier CSS **byte-identical** to the base. Screenshots land in `/home/user/wt/.s16-shots/engine-core/`: look at every
one (Day and Night, 390 and 1280, `ar`) and name the files in your report; attach the frame-time and rest numbers.

Strings, after your UI is written:

```bash
cd /home/user/wt/s16-engine-core
pnpm i18n:extract
git diff --name-only -- locales | grep -v -E '^locales/en/(flyover)\.json$' | xargs -r git checkout --
git ls-files --others --exclude-standard locales | xargs -r rm -f
```

If the extractor's output is unusable, add your keys by hand (sorted as the file is). **Never stage
`app/routeTree.gen.ts`, `lib/prepaint/generated.ts`, `docs/_generated/**` or `docs/site-reference/*`.** Do not edit
`lib/i18n/config.ts`, `lib/flyover/types.ts`, `constants.ts`, `curves.ts` or `bridge.ts`.

## Committing

- Stage explicitly (`git add <paths>`), then commit in a separate command — never `git add -A && git commit` or
  `git commit -a`. Never stage `.cache/` or build output.
- The commit gate (`pnpm check:consistency --fast`) runs on `git commit`. If it fails, fix the cause and commit again.
  **Never bypass it** (`--no-verify`, `RMH_SKIP_COMMIT_GATE=1`). If a step is killed (a `☠` line, exit 3), wait and
  retry; report it if it persists.
- If a rule is genuinely wrong for your change, do not work around it: stop and describe it in your report.
- Small, focused commits are welcome; each passes the gate. The message says _why_, and ends with exactly the commit
  attribution lines your session's instructions give.
- Commit only on `autonomous/s16-engine-core`. Never push, merge, rebase or touch the sprint branch or another worktree. No secrets, no
  personal names or e-mail addresses beyond the attribution lines.

## Done means

- Every functional requirement and acceptance criterion in the specification is implemented (or explicitly reported
  as not done, with the reason).
- With the setting Off, every surface you touched is pixel-identical to the base branch (`--compare-off`).
- The checks above pass — the touched-files and strict type checks with 0 errors, the client build and the budget, the
  browser case — and `git status` in the worktree is clean.
- Your final report lists: commits (hash and subject), files added and changed, tests added and their results, code
  lines added (TS/TSX/CSS/SQL) separately from docs, the type checks' file counts and results, the build and budget
  numbers (critical path, site CSS bytes, your lazy chunk's size), the browser case's screenshots (paths), frame times
  (p50/p95 at 1280 and 390) and rest result, every snapshot you updated and why, anything not done or uncertain, and
  anything integration must do.

- For integration: the steel-rest flyover pass must run in CI after this merges; record the installer's size in the ledger.
