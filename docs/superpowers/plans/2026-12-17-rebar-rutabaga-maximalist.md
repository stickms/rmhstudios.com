# Rebar & Rutabaga maximalist redesign Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Rebuild the chrome and all eleven Rebar & Rutabaga pages as hand-built maximalist compositions, losing nothing
and adding real, sourced information.

**Architecture:** A foundation commit adds per-page font sheets, small pure shape helpers, one motion-loop guard, the
collage picture folders and the rewritten design gates. Each page is then rebuilt in its own files (component, CSS
sheet, pictures, sources, tests) by its own implementer, in parallel where files do not overlap. The orchestrator
commits each page, runs `pnpm i18n:extract` once at the end, and does a final measured review.

**Tech Stack:** React 19 + TanStack Start, react-i18next, plain CSS sheets per page (CSS scroll-driven animations first,
GSAP ScrollTrigger where needed), SVG, the `scripts/shelf-images` picture pipeline, Fontsource vendored fonts, Vitest,
Playwright for screenshots and frame timing.

**Spec:** `docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md`

## Global Constraints

- Node 26 (`/opt/node26/bin` on PATH in this container); pnpm 10.
- Every string through `t('key', { defaultValue })` in `c-rebar-rutabaga`; changed wording gets a new key; no computed keys.
- Text holds 4.5:1 at its worst point; text sits on its own flat organic field, never on a picture or moving matter.
- No visible straight lines, rectangles, arcs, circles, ellipses or simple bezier curves: SVG uses `path`/`polygon`
  built from many points (`L` commands only); CSS boxes that show are clipped with `clip-path: polygon(...)` or
  `path(...)` of many points; no `border-radius` used as a shape; no `<circle>`, `<ellipse>`, `<rect>`, `<line>`.
- No tiled or repeating backgrounds (`repeat`, `repeating-*-gradient`), no field of identical copies.
- Under `motionStill()`: nothing moves and nothing is hidden. Loops pause when hidden, off screen or Still.
- Weak device or data saver (`isLowEndCapability()`): the lite tier (Still composition + compositor-only drifts, small images).
- Server HTML holds all content; scripts add only motion. Existing `pages.test.tsx` contracts stay true.
- Focus ring `outline: 2px solid` with 2px offset visible everywhere; touch targets 44 x 44px; logical properties for Arabic.
- Pictures only from shelf sources via `pnpm shelf:search/fetch/build`, under `public/rebar-rutabaga/collage/<page>/`,
  each with a recipe and a `CREDITS.md` row; WebP; first-screen picture near 120 KB at 1280.
- Real facts (transit, history, sunsets, moon, name days, Latin names, museum objects) carry a source line in
  `components/rebar-rutabaga/SOURCES.md`; restaurant-internal facts may be invented but must not contradict
  `lib/rebar-rutabaga/*`.
- Budgets: desktop 60fps scroll, no long task > 50 ms after load; phone (390px, 4x CPU throttle) no frame > 32 ms in a
  typical scroll; first screen < 1.5 MB; page < 4 MB after lazy loads.

## Review Focus

1. Arabic (`/ar/` or `dir=rtl`): collage layers positioned with physical `left/right` break mirroring — each page test
   renders under `dir="rtl"` and the screenshot pass checks Arabic.
2. Still setting toggled while a page is open: loops must stop at once, not on next navigation — each page's loop uses
   the shared guard, which subscribes to the setting.
3. A 390px phone: absolutely positioned collage pieces overflowing sideways create horizontal scroll — each page
   screenshot pass checks `scrollWidth <= innerWidth`.
4. Text over moving or busy matter dropping below 4.5:1 — every text block sits on a flat field; the screenshot pass
   samples contrast on each page.
5. Keyboard users: decorative layers stealing focus or covering focused controls — pictures are `aria-hidden`,
   `pointer-events: none`, and controls sit above collage in stacking order.

---

### Task 0: Foundation

**Files:**
- Create: `lib/rebar-rutabaga/organic.ts`, `lib/rebar-rutabaga/__tests__/organic.test.ts`
- Create: `components/rebar-rutabaga/motion/useLiveLoop.ts`
- Create: `components/rebar-rutabaga/SOURCES.md`, `public/rebar-rutabaga/collage/` (per-page folders)
- Create: `components/rebar-rutabaga/__tests__/maximal.test.ts`
- Modify: `scripts/gen-self-hosted-fonts.ts` (one `app/fonts/rr-<page>.css` per page), `app/fonts/CREDITS.md`,
  `components/rebar-rutabaga/__tests__/site-scheme.test.ts`

**Interfaces (Produces):**
- `rng(seed: number): () => number` — mulberry32.
- `blobPath(opts: { seed: number; cx: number; cy: number; r: number; points?: number; roughness?: number; spikes?: number; t?: number }): string` —
  closed `M…L…Z` path, ≥ 96 points, radius modulated by 3+ octaves of seeded noise, never a circle; `t` animates.
- `tornRectPath(opts: { seed: number; w: number; h: number; tear?: number; step?: number }): string` — a torn-paper
  outline of a w×h box with ≥ 40 points per side.
- `wobbleLine(opts: { seed: number; x1: number; y1: number; x2: number; y2: number; amp?: number; step?: number }): string` — open jittered stroke.
- `clipPolygon(path points) → string` helper `polygonCss(seed, opts)` returning a CSS `polygon(...)` with ≥ 60 vertices.
- `useLiveLoop(ref: RefObject<Element>, tick: (t: number, dt: number) => void, opts?: { lite?: boolean }): 'still' | 'lite' | 'full'` —
  rAF loop that runs only when Still is off, the tab is visible and the element intersects; returns the tier.

- [ ] Step 1: Write `organic.test.ts`: same seed → same path; different seeds differ; `blobPath` has ≥ 96 `L`
      commands and contains no `A|C|Q|S|T|H|V` command; radius spread between min and max point ≥ 8% of `r`;
      `polygonCss` has ≥ 60 vertices.
- [ ] Step 2: Run `pnpm test lib/rebar-rutabaga/__tests__/organic.test.ts` — FAIL (module missing).
- [ ] Step 3: Implement `organic.ts`; run — PASS.
- [ ] Step 4: Write `maximal.test.ts` guarding page files listed as redesigned (a `REDESIGNED` array that each page
      task appends to): no `<circle|<ellipse|<rect|<line` JSX, no SVG `d` literal with arc/bezier commands, no
      `repeating-…-gradient` or `background-repeat: repeat` in that page's sheet, no `border-radius` except `0`.
- [ ] Step 5: Vendor fonts: `pnpm add -D` the 33 `@fontsource/*` packages named in the font table below, add a
      `rr-<page>` entry per page (latinOnly, `optional`), run `pnpm fonts:vendor && pnpm fonts:generate`, remove the
      packages, add rows to `app/fonts/CREDITS.md`; run `pnpm fonts:check` — PASS.
- [ ] Step 6: Rewrite the `site-scheme.test.ts` gate "no per-page face" into "each page's faces are vendored, OFL and
      linked only by that page's route"; drop the single-ground rule; keep the ratio checks for the chrome tokens.
- [ ] Step 7: `pnpm test components/rebar-rutabaga lib/rebar-rutabaga && pnpm typecheck`; commit.

Font table: chrome Bagel Fat One · home Bungee Shade, Rubik Wet Paint, Gloock · menu Shrikhand, Major Mono Display,
Bodoni Moda · course Rampart One, Syne Mono, Climate Crisis · house Monoton, VT323, Abril Fatface · kitchen Rye, Bowlby
One, Courier Prime · rooms Cinzel Decorative, Syncopate, Codystar · cellar Pirata One, Rubik Glitch, Nabla · visit Rubik
Mono One, Lobster, Limelight · reservations Ewert, Sancreek, Smokum · private dining Pinyon Script, UnifrakturCook,
Rubik Beastly · status Bungee Spice, Rubik Puddles, Rubik Maze. Body text stays Alegreya (all scripts).

### Tasks 1–12: one per surface

Each task is one implementer, briefed with the spec section for its page, design.md sections 1, 3, 6 and 8, and the
Global Constraints. Each owns only its files; shared files (`copy.ts`, `rr-base.css`, `pages.test.tsx`) take additive
edits only. Each task:

- [ ] Fetch ≥ 15 pictures (course: ≥ 6 per course) from ≥ 4 unrelated worlds, write the recipe with `cutout`/print
      steps, `pnpm shelf:build --recipe …`, `pnpm shelf:check`.
- [ ] Write the page's test `__tests__/<page>.max.test.tsx`: server HTML holds every existing fact (the existing
      assertions) plus each new information block by its heading; no element has `hidden`/`opacity:0` inline before
      scripts; renders under `dir="rtl"`; the page is added to `REDESIGNED` in `maximal.test.ts`.
- [ ] Run it — FAIL. Build the page. Run it — PASS.
- [ ] Screenshot at 390 and 1280 (Playwright against `pnpm dev`), with Still on and off, and Arabic; check contrast,
      overflow, focus ring, empty space; fix.
- [ ] Measure frame timing on scroll (desktop and 4x throttle); fix until the budget holds.
- [ ] Hand back the file list; the orchestrator commits.

| Task | Surface | Owns |
| --- | --- | --- |
| 1 | Chrome | `Chrome.tsx`, `Layout.tsx`, `rr-chrome.css`, `lib/rebar-rutabaga/pages.ts`, `rebar-rutabaga.css` |
| 2 | Home | `HomePage.tsx`, `Panorama.tsx`, `pages/rr-index.css`, `app/routes/rebar-rutabaga/index.tsx` |
| 3 | Menu | `MenuPage.tsx`, `Plate.tsx`, `pages/rr-menu.css`, `menu/index.tsx` route |
| 4 | Course | `CoursePage.tsx`, `Specimen.tsx`, `pages/rr-course.css`, `menu/$course.tsx` route, `lib/rebar-rutabaga/theme.ts` |
| 5 | House | `HousePage.tsx`, `pages/rr-house.css`, `house.tsx` route |
| 6 | Kitchen | `KitchenPage.tsx`, `pages/rr-kitchen.css`, `kitchen.tsx` route |
| 7 | Rooms | `RoomsPage.tsx`, `pages/rr-rooms.css`, `rooms.tsx` route |
| 8 | Cellar | `CellarPage.tsx`, `pages/rr-cellar.css`, `cellar.tsx` route |
| 9 | Visit | `VisitPage.tsx`, `pages/rr-visit.css`, `visit.tsx` route |
| 10 | Reservations | `ReservationsPage.tsx`, `BookingLedger.tsx` (look only), `pages/rr-reservations.css`, route |
| 11 | Private dining | `PrivateDiningPage.tsx`, `pages/rr-private.css`, route |
| 12 | Status | `StatusPage.tsx`, its CSS (new `pages/rr-status.css`, linked from the layout route) |

### Task 13: Integration

- [ ] `pnpm i18n:extract`; `pnpm gen`; `pnpm api:routes` unchanged.
- [ ] `pnpm typecheck`, `pnpm lint`, `pnpm test components/rebar-rutabaga lib/rebar-rutabaga`, `pnpm shelf:check`,
      `pnpm fonts:check`, `pnpm check:consistency --base main`.
- [ ] Production build (`pnpm build`), bundle budget, per-page bytes and frame timings recorded in
      `docs/superpowers/specs/…-design.md` under "Measured".
- [ ] Final whole-branch review by a fresh reviewer; fix; push.
