# RMH PMC award pass Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give every RMH PMC picture slot its own picture (26 stock, 10 AI) and add six signature motion moments.

**Architecture:** Pictures live in `public/rmh-pmc/media/` and are addressed through one slot table in
`components/rmh-pmc/media.ts`. Motion lives in `components/rmh-pmc/motion/`; every WebGL effect is a lazily imported
module (raw three.js) mounted only on the client, only near the viewport, with a still/no-motion fallback rendered in
the server HTML.

**Tech Stack:** TanStack Start, React 19, GSAP 3 (ScrollTrigger, already in `motion/gsap.ts`), three.js 0.187, sharp
(for resizing pictures), Vitest.

**Spec:** `docs/superpowers/specs/2026-12-05-rmh-pmc-award-pass-design.md`

## Global Constraints

- Worktree `C:\Users\alexp_mqejalg\code\rmh-pmc-award`, branch `claude/rmh-pmc-award`. Never touch the main checkout.
- pnpm cannot launch here. Run tools directly: `node node_modules/vitest/vitest.mjs run <path>`,
  `node node_modules/tsx/dist/cli.mjs <script>`, `node node_modules/oxlint/bin/oxlint <files>`,
  `node --max-old-space-size=14000 node_modules/typescript/bin/tsc -b`.
- At most 10 AI pictures; every other slot is a Pexels or Unsplash photo, its page URL recorded in
  `public/rmh-pmc/media/SOURCES.md`.
- No picture file is used by two slots (the article fallback is its own slot, so none at all).
- Nothing new in the site-wide entry bundle: no new top-level imports in `app/routes/rmh-pmc/**`; three.js only via
  `import()` inside an effect hook. `scripts/check-bundle-budget.ts` must pass with its current lines.
- Every effect: reduced motion (`prefersReducedMotion()` in `motion/prefers.ts`) and no-WebGL show the still picture;
  frame loops stop off screen and when `document.hidden`.
- Strings through `t()` in namespace `c-rmh-pmc`, then `node node_modules/tsx/dist/cli.mjs scripts/i18n-extract.ts`
  (or the script `pnpm i18n:extract` names in package.json).
- Pictures: JPEG, 2400px on the long edge (or the source's size if smaller), quality 80, progressive, via sharp.

## Review Focus

- Touch phone with vertical scroll over the cylinder: the page must still scroll (`touch-action: pan-y`).
- WebGL context lost or unavailable (old iPhone, blocked GPU): the still is visible, no blank box.
- Arabic (`dir="rtl"`): cylinder direction reverses; flip cards and tunnel text mirror correctly.
- Navigating between PMC pages quickly: every effect disposes its renderer, textures and listeners (no leaked
  WebGL contexts; Chrome caps them at 16).
- Reduced motion: no frame loop starts at all.

## Slot table (exact ids, used by every task)

| Id | Source | Notes |
| --- | --- | --- |
| `pg-home-hero` | stock | poster for `hero.mp4` (city at night from the air) |
| `pg-home-band` | stock | |
| `pg-capabilities` | stock | |
| `pg-operations` | stock | poster for `operations.mp4` |
| `pg-newsroom` | stock | |
| `pg-careers`, `pg-careers-band` | stock | |
| `pg-command`, `pg-command-band` | stock | |
| `pg-contact`, `pg-contact-band` | stock | |
| `pg-article` | stock | article fallback |
| `um-special-operations` | stock | poster for `special-operations.mp4` |
| `um-intelligence` | stock | poster for `intelligence.mp4` |
| `um-influence` | AI | |
| `um-protective-services` | stock | |
| `um-sovereign-solutions` | AI | poster for `sovereign.mp4` |
| `u-1st-sor` … `u-3rd-sor` | stock | |
| `u-4th-sor` | stock | aviation; poster for `aviation.mp4` |
| `u-5th-sor` | stock | maritime; poster for `maritime.mp4` |
| `u-special-reconnaissance`, `u-counter-surveillance` | stock | |
| `u-all-source-analysis` | AI | |
| `u-information-operations`, `u-civil-affairs` | AI | |
| `u-close-protection`, `u-critical-site-security`, `u-expeditionary-logistics` | stock | |
| `u-unconventional-warfare`, `u-strategic-advisory` | AI | |
| `u-foreign-internal-defense` | stock | |
| `op-overdrive`, `op-no-reservations` | AI | |
| `op-exodus` | AI | poster for `exodus.mp4` |

File name = id + `.jpg`. 26 stock, 10 AI.

---

### Task 1: Stock pictures (all 36 slots tried; owner's rule: AI only where stock has no right picture)

**Files:** Create `public/rmh-pmc/media/<id>.jpg` for each stock id; create `public/rmh-pmc/media/SOURCES.md`.

- [ ] For EVERY slot id (including the ones marked AI in the table, which are only a guess), find one Pexels or Unsplash photo that fits the spec's art direction (night or practical
  light, cold base with warm light, reportage framing, no readable faces, no real-force insignia or text) and the
  unit's line in `components/rmh-pmc/capabilities.ts`. Download only image files from `images.pexels.com` or
  `images.unsplash.com`, into a scratch folder first.
- [ ] Resize with sharp to the Global Constraints format and write `public/rmh-pmc/media/<id>.jpg`.
- [ ] Write `SOURCES.md`: one row per file — id, photo page URL, photographer, licence (Pexels/Unsplash).
- [ ] Check: 26 files, all distinct (`sha1sum` shows no duplicates), none matches an existing file in the folder.
- [ ] Commit: `RMH PMC: 26 stock pictures, one per slot`.

### Task 2: AI pictures (only the slots Task 1 could not fill well; at most 10)

**Files:** Create `public/rmh-pmc/media/<id>.jpg` for each AI id; append rows to `SOURCES.md` (source "AI, Grok via
rmhstudios.com").

- [ ] Controller-only (needs the owner's signed-in session in the built-in browser): POST to
  `/api/admin/email/ai/image` with `{ subject, body }`, the body carrying the art direction plus the slot's subject.
  One request per slot; at most 10 requests in total, no re-rolls beyond that.
- [ ] Download each returned URL, resize as Task 1, write the file.
- [ ] Commit: `RMH PMC: 10 AI pictures for the slots stock cannot show`.

### Task 3: Slot table and wiring

**Files:** Modify `components/rmh-pmc/media.ts`, `components/rmh-pmc/media-alt.ts` (if it holds alts),
`components/rmh-pmc/capabilities.ts`, every `components/rmh-pmc/*Page.tsx` that names a media id; delete unused old
stills; Test `components/rmh-pmc/__tests__/media.test.ts`.

**Interfaces:** Produces `PmcMediaId` = the slot ids above; `MEDIA[id]` = `{ poster, alt, video?, posterAlt? }` as
today.

- [ ] Write the test: every `MEDIA` poster is distinct; every poster and video file exists under `public/`; every
  `media:` in `capabilities.ts` and every page's media prop is a slot id; the count is 36.
- [ ] Run it; it fails.
- [ ] Rewrite `MEDIA` with one entry per slot (alt text written for the actual picture, through the existing alt
  keys pattern), point umbrellas, units, operations and pages at their slots, delete the old stills no slot uses.
- [ ] Run the PMC tests; they pass. Run `i18n:extract`.
- [ ] Commit.

### Task 4: Aperture reveal (clip-path)

**Files:** Create `components/rmh-pmc/motion/Aperture.tsx`; modify `motion/Still.tsx`, `PageHero` in `shared.tsx`,
`rmh-pmc.css`.

**Interfaces:** Produces `<Aperture>` wrapper: children are visible in the server HTML; on the client, when it enters
the viewport, `clip-path: inset(...)` animates from a narrow horizontal slit to full (GSAP ScrollTrigger, once,
~0.9s, `power4.inOut`), with the image inside scaling 1.15 → 1.

- [ ] Every Still and every PageHero picture opens through Aperture; remove the fade/rise on pictures.
- [ ] Reduced motion: no clip, no scale. The clip is set only after hydration, so no-JS shows the picture.
- [ ] Commit.

### Task 5: 3D flip unit cards

**Files:** Create `components/rmh-pmc/UnitCard.tsx`; modify `UmbrellaPage.tsx`, `rmh-pmc.css`.

- [ ] Front: picture + unit name. Back: the unit's line and summary as a "dossier" (both faces in the HTML).
  Flip on hover (fine pointer), focus-within, and tap (toggle `aria-pressed` on a button). `transform-style:
  preserve-3d`, `backface-visibility: hidden`, 0.8s with a slight overshoot. RTL flips the other way.
- [ ] Reduced motion: no rotation; the back shows below the front.
- [ ] Commit.

### Task 6: Cylinder carousel with momentum

**Files:** Create `components/rmh-pmc/motion/Cylinder.tsx`; modify `CapabilitiesPage.tsx`, `rmh-pmc.css`.

- [ ] The five umbrellas as faces of a CSS 3D cylinder (`rotateY(i*72deg) translateZ(r)`), each face a real `<Link>`.
  Horizontal pointer drag and horizontal wheel throw it with inertia (velocity decays, snaps to the nearest face);
  idle drift when not interacted with. `touch-action: pan-y`. Keyboard focus on a face rotates it front. RTL reverses.
- [ ] Reduced motion / no JS: the plain stacked list (today's markup).
- [ ] Commit.

### Task 7: Liquid thermal reveal (home hero)

**Files:** Create `components/rmh-pmc/motion/ThermalReveal.tsx` (hook + mount) and
`components/rmh-pmc/motion/webgl/thermal.ts` (three.js, imported with `import()`); modify `HomePage.tsx`.

- [ ] The hero video is the texture. A ping-pong render target holds a decaying pointer trail (fluid-like: advect
  slightly, blur, fade ~1.2s). The output shader mixes the plain frame and a thermal false-colour version (luma →
  palette black/indigo/magenta/orange/white) by the trail mask. Touch: the trail point drifts on a slow Lissajous path.
- [ ] Mount only on the client after the video plays; the `<video>` stays as the fallback underneath.
- [ ] Dispose renderer, targets, textures and listeners on unmount; pause off screen / hidden.
- [ ] Commit.

### Task 8: Particle disintegration (Operations)

**Files:** Create `components/rmh-pmc/motion/Disintegrate.tsx` and `motion/webgl/particles.ts`; modify
`OperationsPage.tsx`.

- [ ] A pinned section (ScrollTrigger) walks Overdrive → No Reservations → Exodus. Particles (≈ 40k desktop, 12k phone)
  sample 256px copies of the three pictures; scroll progress drives per-particle noise displacement out from picture A
  and back in to picture B. Copy for each operation scrolls beside it.
- [ ] Fallback: the three operations as stacked stills with the Aperture reveal.
- [ ] Commit.

### Task 9: Hyperspace tunnel (page foot)

**Files:** Create `components/rmh-pmc/motion/Tunnel.tsx`, `motion/webgl/tunnel.ts`, and a `ClosingBand` in
`shared.tsx` (or reuse the existing closing band); use it on every PMC page except Contact, articles and the status
pages.

- [ ] As the band scrolls into view, streaks accelerate toward the viewer (instanced lines in a cylinder, speed tied
  to scroll progress), then fade to black as the closing line and the Contact call to action arrive.
- [ ] Fallback: the closing band as it is today.
- [ ] Commit.

### Task 10: Verify and ship

- [ ] Build (`vite build -c vite.islands.config.ts`, then `vite build`, then `scripts/fix-ssr-css-hash.mjs`) and
  `scripts/check-bundle-budget.ts`: passes with unchanged lines.
- [ ] PMC tests, og-page-coverage, swallowed-catch ratchet, oxlint on changed files, tsc.
- [ ] Browser pass with the dev server on every PMC page at 390px and 1280px and in Arabic: no console errors, effects
  run, fallbacks with reduced motion.
- [ ] Contact sheet of all 36 pictures in the PR body; open the PR.
