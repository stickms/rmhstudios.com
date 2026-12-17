# Implementer brief: one surface of the Rebar & Rutabaga maximalist redesign

You are rebuilding ONE surface of the Rebar & Rutabaga restaurant site (`/rebar-rutabaga/*`) as a hand-built
maximalist composition. Other implementers are rebuilding the other pages at the same time, in the same working
tree. The owner approved the design and asked for the work to be finished fully and autonomously, without cutting
corners: make the best high-value choice wherever you must decide, and put real effort into the craft.

## Read first (yourself, not summaries)

1. The design: `docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md`. Read all of Intent, Goals,
   Anti-goals, Constraints, References, Decisions after review, the Chrome section, and your page's section.
2. `design.md` sections 1 (what every page owes), 3 (Type), 6 (Words) and 8 (Sources).
3. `docs/design-sources.md` section "Pictures from the web" (the picture pipeline) and the shelf rows under
   "Pictures, illustration and patterns".
4. `components/CLAUDE.md` (conventions) and the root `CLAUDE.md`.
5. Every file you own (below), whole, plus `components/rebar-rutabaga/copy.ts`, `shared.tsx`,
   `__tests__/pages.test.tsx`, and the `lib/rebar-rutabaga/*` modules your page reads.

## What "done" looks like

The page is unmistakably maximalist: clashing saturated colour everywhere, many cut-out pictures from unrelated
worlds, layers overlapping, almost no empty space, erratic organic outlines on everything, most of the visible area in
motion at rest, and several distinct scroll-driven effects. Yet one clear focus per view: a reader can always find
what to read and what to press. Everything that is on the page today is still there (every fact, figure, link,
control, behaviour), and the page carries the new information its spec section lists, real and sourced.

Not acceptable: a grid of cards, a tidy hero with breathing room, a wallpaper of one repeated motif, pictures that
are plain rectangles, borders or rules drawn as straight lines, circles (dots, spheres, rings), rounded boxes,
smooth curves, a page that is still at rest, text you cannot read.

## Shared pieces you must use

- `lib/rebar-rutabaga/organic.ts`: `blobPath`, `blobPoints`, `tornRectPath`, `tornPoints`, `wobbleLine`,
  `polygonCss` (a blob as a CSS clip-path), `jitterPolygonCss` (a torn sheet as a CSS clip-path, for text fields),
  `rng(seed)`. Every visible outline is built from these or from hand-written polygons of many points. Animate shapes
  by passing a changing `t`. Pure and deterministic, so server and client agree; give each piece its own seed so no
  two shapes match.
- `components/rebar-rutabaga/motion/useLiveLoop.ts`: `useLiveLoop(ref, tick, { onStill })` is the ONLY way to run a
  per-frame JS loop (never call `requestAnimationFrame` yourself: `lib/__tests__/raf-loop-allowlist.test.ts` will
  fail). `useMotionTier()` gives `'still' | 'lite' | 'full'`. Prefer CSS animations and CSS scroll-driven animations
  (`animation-timeline: view()` / `scroll()`, with an `@supports` fallback that leaves the finished pose) for most
  motion; they cost no main thread. GSAP + ScrollTrigger is installed if you need pinning or scrubbing it cannot do;
  import it lazily inside an effect.
- Still: under `html[data-jelly-motion='still']` nothing moves and nothing is hidden. In CSS gate motion with
  `html:not([data-jelly-motion='still']) …` or reset it under `html[data-jelly-motion='still'] …`. Server HTML renders
  the still composition; scripts only add motion. Never hide content before scripts run.
- Lite tier (`useMotionTier() === 'lite'`): keep the still composition plus a few compositor-only drifts; skip JS
  path morphing.
- Fonts: your page's sheet already exists at `app/fonts/rr-<key>.css` with its faces (see the font table in
  `docs/superpowers/plans/2026-12-17-rebar-rutabaga-maximalist.md`). Link it in your route's `head()` links as
  `{ rel: 'stylesheet', href: <import of '@/app/fonts/rr-<key>.css?url'> }` and preload the face your first screen is
  set in with `preloadFont(<woff2 ?url import>)` (see `app/routes/rebar-rutabaga/index.tsx`). Display faces are Latin
  only, so a display line must have a fallback stack ending in the body face (Alegreya) and must still read in Arabic
  and Cyrillic. Body and anything a reader must parse (prices, times, the form) stays Alegreya.
- Colour: your page defines its own palette as custom properties scoped to its root class in its own sheet. Every text
  pair holds 4.5:1 against what it sits on, at its worst point. Text never sits directly on a picture or on moving
  matter: give it a flat field with an organic outline (`jitterPolygonCss` clip-path on the field). Controls keep a
  3:1 boundary. The focus ring (`outline: 2px solid` on a colour that contrasts with its surroundings, offset 2px)
  shows on every focusable thing and is never hidden; a clip-path on a control would cut its ring, so put the
  clip-path on a decorative child or pseudo-element, not on the focusable element.
- Strings: every new string through `t('<page>.max.<name>', { defaultValue: '…' })` in the `c-rebar-rutabaga`
  namespace, literal key and literal default (no template keys). Never edit an existing key's `defaultValue`;
  existing strings stay as they are. Do NOT run `pnpm i18n:extract` (the orchestrator runs it once at the end).
- Layout: logical properties only (`inset-inline-start`, `margin-inline`, `padding-block`...), so Arabic mirrors.
  Nothing may overflow sideways at 390px (`document.documentElement.scrollWidth <= innerWidth`).
- Touch targets 44 x 44px. Decorative pictures `alt=""` with `aria-hidden="true"` on their wrapper and
  `pointer-events: none`; pictures that carry information get real alt text. Controls sit above the collage.

## Pictures

Find at least 15 pictures for your page (the course task: at least 6 per course) from at least four unrelated
worlds, using the shelf tool:

```bash
export PATH=/opt/node26/bin:$PATH
pnpm shelf:search --source met|cleveland|nasa|wikimedia|loc --q "<terms>" --limit 20
pnpm shelf:fetch --source <s> --id <id> --as public/rebar-rutabaga/collage/<key>/<name>.jpg
pnpm shelf:build --recipe public/rebar-rutabaga/collage/<key>/images.recipes.json
pnpm shelf:check
```

Your recipe file is `public/rebar-rutabaga/collage/<key>/images.recipes.json`; outputs go in the same folder (WebP).
Read `scripts/shelf-images/recipe.ts` for the steps. Use `cutout` for objects on plain grounds (gives alpha, so the
object floats free of any rectangle), and colour treatments (`duotone`, `tritone`, `riso`, `halftone`, `posterize`)
to push pictures into your clashing palette; vary the treatment between pictures. Keep first-screen pictures near
120 KB at 1280 and lazy-load (`loading="lazy"`) everything below the first screen; give every `<img>` width and
height. Mask every picture with an organic outline (clip-path or SVG mask) unless it is already a cutout. Read each
item's page for trademarks or identifiable people. Credits rows are written by the tool into your folder's
`CREDITS.md`; check them. If `shelf:build` says a source is missing (another implementer may have raced the shared
cache index), run the fetch again.

## Real facts

New outside-world facts are true and sourced in `components/rebar-rutabaga/sources/<key>.md` (one line per fact: the
fact as on the page, its source link, the date read). Use web search or fetch to check them. House facts (invented,
internal to the fictional restaurant) are marked as such there and must not contradict `lib/rebar-rutabaga/*` or
`copy.ts`. Anything that depends on the date (sunset, moon phase, name day) is computed in a pure function with its
method named in a comment, tested, rendered on the server for the render date and updated on the client.

## Tests

- Add `components/rebar-rutabaga/__tests__/surfaces/<key>.ts` declaring your files (see `surfaces/README.md`), so
  `maximal.test.ts` checks your shapes, patterns and font link.
- Add `components/rebar-rutabaga/__tests__/<key>.max.test.tsx`: render the page to server HTML the way
  `pages.test.tsx` does, and assert every existing fact that test already checks for your page plus each new
  information block (by its text), that no element is hidden before scripts (no `hidden`, no inline `opacity:0` /
  `visibility:hidden`), and that it renders inside `<div dir="rtl">`. Test any new pure function.
- Write the tests first, watch them fail, then build. Keep `pages.test.tsx` passing; if one of its assertions pins
  markup you have to change, edit only that assertion, minimally, keeping the fact it checks.
- Run: `pnpm test components/rebar-rutabaga lib/rebar-rutabaga lib/__tests__/raf-loop-allowlist.test.ts
  lib/__tests__/picture-webp.test.ts lib/__tests__/i18n-default-drift.test.ts`. Lint your files with
  `pnpm exec oxlint <files>`.
- Do NOT run `pnpm typecheck`, `pnpm build`, `pnpm install`, `pnpm i18n:extract`, `pnpm dev`, `git add` or
  `git commit`: the machine has 15 GB and 4 cores shared by several implementers; the orchestrator typechecks, builds
  and commits. Instead typecheck the Rebar & Rutabaga components and lib (about 6 s, little memory) with
  `node node_modules/typescript/bin/tsc -p .cache/tsconfig.rr.json` and fix every error in your files (route files are
  not in it: type them carefully by copying the existing route files' patterns).

## Lessons from the pages already built

- `lib/__tests__/stacking-consistency.test.ts`: a class that is `position: fixed; inset: 0` may not have a z-index
  above 50.
- The shell rule `.rr-root a { color: inherit }` beats single-class link colours: scope link colours as
  `.rr-root .your-class` or more specific, then re-check link contrast.
- Add `lib/__tests__/design-sources.test.ts lib/__tests__/stacking-consistency.test.ts` to your test run.
- The machine is shared by several builds, so measured frame times are inflated. Report them, but build cheaply:
  transforms and opacity, CSS scroll-driven animations, few large clip-path morphs per frame, few filters and blend
  modes over large areas, no per-frame layout reads.

- Review findings so far: (a) shapes that pass the tests can still READ as circles: a blob with low roughness, a
  disc, a bulb, a ring. Every round thing must visibly wobble at a glance (roughness 0.12 or more, spikes, a lump).
  (b) Below the first screen, pages thinned out into bare colour fields. Check viewport screenshots at many scroll
  positions (full-page screenshots mislead with scroll-driven animations): no empty region larger than about 10% of
  the viewport anywhere, all the way down. (c) Cards in a tidy column grid read as a template: overlap, rotate,
  offset, vary sizes.

## The second-pass bar (owner, 2026-12-17) — this overrides anything lighter above

The owner saw the first pages and asked for far more: "way more assets ... never an area with too much text ... vary
the way the text is shown more than just tilting slightly ... even more colors ... fill all available space ...
minimize areas with just plain filled color ... add background images, add foreground images, find more more more
images." Read the spec's "Second pass" section (under "Decisions after review") for the full numbers. In short:

- **At least 60 distinct pictures** for a page (nav and footer 40, error page 45, the course pages 200 between them,
  at least 18 seen on each). At least ten unrelated worlds per page. Declare them on your surface:
  `pictures: { dirs: ['public/rebar-rutabaga/collage/<key>'], min: 60 }`; `maximal.test.ts` counts the recipes.
  Use every shelf source, including the new `--source aic` (Art Institute of Chicago, CC0, keyless, fast) and `met`;
  Wikimedia may rate-limit. Fetch in batches; build with `pnpm shelf:build --recipe <your recipes>`.
- **Three layers:** large non-repeating background pictures toned into the palette under the fields and slips; middle
  pictures beside text; foreground cut-outs overlapping slip edges and seams (`aria-hidden`, `pointer-events: none`,
  never over a word).
- **Paper behind text:** slips carry a paper, newsprint, card, ledger or fabric scan (toned light) instead of a flat
  fill. Measure the text on the busiest part of it: 4.5:1.
- **Text treatments, at least eight per page, mixed:** text on a wobbly `textPath`, vertical runs, a rubber stamp, a
  ticker, ransom-note words in mixed faces and colours, organic speech balloons, picture-filled giant letters
  (`background-clip: text` with a no-repeat picture), outlined numerals, luggage or price tags, text round a cut-out
  (`shape-outside: polygon(...)`), a typed index card, margin notes with wobbly arrows, a column broken into fragments
  of different widths and faces. No block over 45 words: break longer passages with a picture, a shape or a change of
  treatment (keep the words, their order and their `t()` keys; split a long default into several keys if needed and
  say so).
- **Colours:** keep the page's five, add at least five more clashing ones; 4.5:1 for every text pair.
- **Shapes:** add starbursts, splats, ribbons, zigzag bolts, scribbles, lumpy stars, tape strips, cut-paper confetti
  and wobbly arrows, all from straight steps (add helpers to your own module, or ask the orchestrator to add them to
  organic.ts). Neighbours never repeat a shape.
- **Measure it:** `node scripts/rr-density.cjs http://127.0.0.1:7005/<path> 1280 800` and `... 390 844` (add
  `--out <dir>` for the screenshots it judged, `--still` for the Still path). Every stop must pass: flat colour at
  most 12% of a viewport with no flat region over 5%, at least six pictures in view, text covering at most 30%, no
  block over 45 words. Iterate until it passes, then look at the screenshots yourself; a stop you cannot pass is named
  and argued in your hand-back.
- **Scroll-driven animations survive the build only as longhands.** Lightning CSS folds an `animation` shorthand
  plus `animation-timeline` into one shorthand the browser drops, so in production nothing scroll-driven moves. In any
  rule with a timeline write `animation-name`, `animation-duration`, `animation-timing-function`,
  `animation-fill-mode`, `animation-timeline`, `animation-range` separately, never `animation:`. Add
  `lib/__tests__/scroll-timeline-minify.test.ts` to your test run; on 2026-12-17 it failed for the chrome, status,
  course, home, kitchen, menu and cellar sheets.
- **Cost:** WebP at two widths, cut-outs at 360 px, lazy below the first screen; first screen under 1.5 MB, the whole
  page under 6 MB. Background pictures do not move per frame below the full tier, and then only by transform.

## Look at it

A dev server is already running at `http://localhost:7005` (the orchestrator started it; do not start another). Write
a Playwright script in `/tmp/claude-0/s/963959786528/scratchpad/<key>/` (`require('playwright')` works; Chromium is
installed) that:

- screenshots the page at 1280 x 800 and 390 x 844 (full page and first screen), deviceScaleFactor 1;
- does the same with Still on (`page.addInitScript(() => localStorage.setItem('rmh-jelly-motion', 'still'))`, and
  check `document.documentElement.dataset.jellyMotion === 'still'`), and in Arabic (cookie `rmh-lang=ar` on
  localhost);
- checks `scrollWidth <= innerWidth` at 390;
- tabs through the page and screenshots a few focused controls;
- measures frame timing while scrolling top to bottom: collect `requestAnimationFrame` deltas in the page during a
  scripted smooth scroll at 1280 (target: no frame over 20 ms typical) and at 390 with CDP
  `Emulation.setCPUThrottlingRate { rate: 4 }` (target: no frame over 32 ms typical), and long tasks via
  `PerformanceObserver('longtask')`.

Open the screenshots with the Read tool and judge them honestly against the goals. Iterate until the page is dense,
loud, clashing, organic and alive, every word is readable, and nothing from today's page is missing. The dev server
compiles on request; the first load of a page can take a while.

## Hand back

Report: the files you created and modified (every path), the picture count and worlds, the fonts used, the new
information added (and where its sources are), the measured frame timings and page weight, anything you could not
finish or are unsure of. Be specific and honest; the orchestrator commits your files from this list.
