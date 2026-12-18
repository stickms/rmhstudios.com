# MJify: marlonjackify any image, and the idle page takeover

Status: design, owner-requested build. Date: 2026-12-06.

Reference: [Spu7Nix/obamify](https://github.com/Spu7Nix/obamify) (MIT), read at its `main` on 2026-12-06. Its algorithms
and its WebAssembly architecture (a compute core in a web worker, a physics sim and a GPU Voronoi renderer on the page)
are what this design ports. Our target image is Marlon Jack (`features/mjify/assets/marlonjack-128.png`).

## 1. Intent and why

Two features built on one engine:

1. **MJify (app, `/mjify`)**: take any image and rearrange its pixels into Marlon Jack, animated, with the same features
   as obamify: presets, play/reverse, custom source and target with crop controls, resolution / proximity / algorithm
   settings, live progress preview, GIF export, and the drawing mode.
2. **Idle takeover (site-wide)**: after 10 s with no input at all, the largest centered square of the page the visitor
   is looking at morphs into Marlon Jack at a medium pace. Any input reverses the morph quickly and the page is back.

The owner's emphasis: extremely optimized code, and neither feature may noticeably slow the site down.

## 2. Goals, non-goals, anti-goals

Goals

- G1. Feature parity with obamify (section 6 lists every feature and where it maps).
- G2. A page at rest pays nothing: no frame requested, no worker, no WASM, no WebGL context, no network request until
  the visitor opens `/mjify` or has been idle for 8 s.
- G3. The idle takeover starts from a picture of the page that matches what is on screen, and always gives the page back
  within half a second of any input.
- G4. One engine (WASM core + worker + renderer) shared by both features.

Non-goals (v1)

- Server-side anything: no upload, no API, no database table. Images never leave the browser.
- Sharing a result to the feed, accounts, coins, achievements.
- The obamify page chrome that is not the app: its GitHub/merch icon row, its service worker, native file dialogs.
- A settings-page control for the takeover (the switch lives on `/mjify`; see 8.9).
- Translating the new strings (English catalog only; the i18n-translate workflow does the rest).

Anti-goals

- Any cost on the entry bundle or on first paint of any page.
- Blocking or swallowing input while the takeover is on screen.
- The takeover running under reduced motion, Still motion, Data Saver, low-end hardware, during media playback, in
  fullscreen, or inside automated browsers (screenshots, e2e) unless explicitly forced.
- Adding Rust to the web image build or to web CI.

## 3. Approaches considered

| #   | Approach                                                                                                                                                                                                   | Trade-off                                                                                                                                                                    | Verdict    |
| --- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------- |
| A   | Embed obamify itself (egui/eframe + wgpu compiled with trunk) in an iframe                                                                                                                                 | Zero porting, but a multi-megabyte WASM app with its own UI toolkit: not in-theme, not reusable for the page takeover, no control over cost                                  | Rejected   |
| B   | Port everything to TypeScript, no WASM                                                                                                                                                                     | Simplest build. The solver's inner loop (hundreds of millions of swap evaluations on i64 costs) is several times slower in JS, and the owner asked for the WASM architecture | Rejected   |
| C   | **A small Rust core compiled to raw WASM (no wasm-bindgen, no JS glue), run in a worker for solving and GIF export and on the page for the physics sim; a WebGL2 renderer and the UI in TypeScript/React** | Needs a Rust toolchain to change the core; the built `.wasm` is committed so builds and CI do not                                                                            | **Chosen** |

Within C, three sub-decisions that differ from obamify, each for cost:

1. **Renderer: depth-cone Voronoi, not jump flooding.** obamify draws the Voronoi diagram with about ten full-screen
   jump-flood passes of nine dependent texture reads each. We draw each cell as an instanced 12-sided cone whose depth
   is the distance from its seed (set at the vertices: 0 at the apex, 1 at the rim, interpolated linearly, so the
   fragment shader never writes depth) and let the depth test pick the nearest (Hoff et al., 1999): one pass, early
   depth rejection, no intermediate targets, and each fragment knows its offset from its seed, which the takeover needs
   to carry page fragments. Same picture wherever a seed is within 4 cells (the design review measured gaps of up to 3.8
   cells mid-morph); further than that the pixel is left clear: black in the app, the live page in the takeover.
2. **GIF frames are rasterized on the CPU inside the worker**, not read back from the GPU. Every pixel of a frame is
   exactly one seed's color, so the palette index is looked up per seed, not quantized per pixel. Export runs faster
   than real time, never blocks the page, and is testable in Node.
3. **Swaps per generation: 32 per pixel, not 128.** Measured on this design's spike (WASM, 128x128): 6.3 s at 128, 1.5 s
   at 32, final cost within 0.25 % (0.8 % at the takeover's 12). A test holds the quality bound (AC-S3).

The page capture for the takeover uses `modern-screenshot` (already a dependency, used by the EPUB reader), because only
the browser's own renderer reproduces the page faithfully; a hand-written canvas painter was rejected (fidelity), as was
`getDisplayMedia` (permission prompt).

## 4. Architecture

```
features/mjify/
  feature.ts, catalog.ts          manifest and card
  assets/                         marlonjack-128.png, weights-128.png, presets/<id>.{png,bin}
  core/                           Rust crate `mjify-core` (source only; `target/` is gitignored)
  engine/                         non-React runtime (shared by the app and the takeover)
    abi.ts constants.ts types.ts  contracts (written by the architect, section 5)
    wasm/mjify_core.wasm          committed build output  (+ mjify_core.manifest.json: source and binary hashes)
    core.ts, core-loader.ts       instantiate + typed memory helpers (DOM-free); fetch/compile once + the page instance
    mjify.worker.ts, client.ts    worker and its promise/stream client
    sim-runner.ts                 page-side sim instance + the one rAF loop (idle at rest)
    render/voronoi-gl.ts          WebGL2 renderer
    image.ts draw.ts target.ts presets.ts storage.ts
  ui/                             React app (Steel site tier)
  idle/                           detector, controller, capture, overlay
app/routes/_site/mjify.tsx        thin route
scripts/mjify/                    build-wasm.sh, gen-target-weights.mjs, build-presets.ts
testing/e2e/mjify-app.mjs         browser acceptance script for the /mjify page
testing/e2e/mjify-idle.mjs        browser acceptance script for the idle takeover
```

Runtime shape:

- **Page thread**: React UI, the WebGL2 renderer, and one WASM instance used only for the physics sim (positions live in
  WASM memory; the renderer uploads that view each frame).
- **Worker** (`mjify.worker.ts`, one per page, created lazily, shared by the app and the takeover): a second instance of
  the same module for the solver (fast and optimal), the drawing-mode solver, and GIF export (its own sim + CPU
  rasterizer + encoder). Long jobs run in slices and yield to the worker's event loop between slices (a `MessageChannel`
  ping), so `cancel` and drawing updates are received without terminating the worker. Jobs are independent and
  interleave. The one exception is the optimal solver, whose single row can run for seconds: cancelling it terminates
  the worker (as obamify does) and the client starts a fresh one on next use. Request buffers are structured-cloned,
  never transferred (callers keep theirs); buffers in events are fresh copies out of WASM memory and are transferred.
- The module is fetched and compiled once (`WebAssembly.compileStreaming`, with an `ArrayBuffer` fallback) on the page
  and the compiled `WebAssembly.Module` is posted to the worker.

### 4.1 Why the WASM is committed

The web image and web CI have no Rust. `features/mjify/engine/wasm/mjify_core.wasm` is committed with
`mjify_core.manifest.json` (`{ sourceSha256, wasmSha256, rustc, builtAt }`). `pnpm mjify:wasm` rebuilds both. A vitest
gate recomputes the hash of `features/mjify/core/{Cargo.toml,Cargo.lock,src/**}` and of the binary and fails if either
differs from the manifest, so a source edit without a rebuild cannot land (AC-B1).

Build profile: `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = true`,
`crate-type = ["cdylib"]`, target `wasm32-unknown-unknown`, no SIMD (Safari before 16.4), no wasm-bindgen. Dependencies:
`gif` (default features off) and `color_quant` only, the encoder and quantizer obamify uses.

## 5. Contracts

These three files are the interface between the workstreams and are written before implementation starts. Implementers
may not change them; a needed change comes back to the architect.

- `features/mjify/engine/abi.ts`: the exact WASM export list (names, parameter and return types, memory layout).
- `features/mjify/engine/constants.ts`: every tunable number in this document.
- `features/mjify/engine/types.ts`: domain types (`Preset`, `GenerationSettings`, `CropScale`), the worker protocol
  (requests, events), and the TypeScript interfaces of `client.ts`, `sim-runner.ts`, `render/voronoi-gl.ts`, `image.ts`,
  `target.ts`, `presets.ts`, `storage.ts`.

Conventions fixed here:

- Grid side `n` in `[64, 256]`; cell index `i = y * n + x`. An **assignment** is `Uint32Array(n*n)` indexed by target
  cell, holding the source cell that ends up there (obamify's `assignments`), always a permutation. Stored as
  little-endian `Uint16` (256 x 256 fits exactly).
- **Sim space** is a parameter of the sim: 1024 on screen regardless of canvas size (obamify's web resolution, so its
  force constants hold) and 400 for GIF export. A cell center is `((x + 0.5) * space / n, (y + 0.5) * space / n)`.
- Colors cross the ABI as `u8` RGB (solver) or RGBA (renderer). Weights are `u8`.
- Every handle-taking export tolerates being called in any order the contract allows and never traps on valid input;
  invalid input (`n` out of range, null handle) returns 0 / does nothing.

## 6. Feature parity map (functional requirements, app)

| FR    | obamify behavior                                                                                                                                                                                                                                                                                                                                                                     | MJify                                                                                                                                                                                                                                                                                                                                                                                |
| ----- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| FR-1  | Opens on a random built-in preset, already animating                                                                                                                                                                                                                                                                                                                                 | Same: five built-in presets (site art: altair, hearthworks, nightrail, dream-rift, cursed-logic), assignments precomputed at build time                                                                                                                                                                                                                                              |
| FR-2  | `play transformation` restarts the morph in the current direction                                                                                                                                                                                                                                                                                                                    | Same                                                                                                                                                                                                                                                                                                                                                                                 |
| FR-3  | `reverse` checkbox: flips direction and restarts                                                                                                                                                                                                                                                                                                                                     | Same (a Switch)                                                                                                                                                                                                                                                                                                                                                                      |
| FR-4  | `save gif` / `save reverse gif`: 400x400, 8 fps, sim advanced 7 steps per frame, 20 warm-up steps, 140 frames, 10 MB cap, global 256-color NeuQuant palette (sample factor 1) built from the seed colors, frame delay 8 cs, loops forever; file `obamify_<name>.gif` / `unobamify_<name>.gif`; modal with cancel                                                                     | Same numbers; `mjify_<name>.gif` / `unmjify_<name>.gif`; recording stops at 140 frames or when the next frame would pass 10 MB; progress bar; cancel                                                                                                                                                                                                                                 |
| FR-5  | Preset dropdown; presets persist; a preset can be deleted while more than five remain                                                                                                                                                                                                                                                                                                | Dropdown lists built-ins then the visitor's own; own presets persist in IndexedDB and can be deleted; built-ins cannot (deviation: simpler and cannot leave the app empty)                                                                                                                                                                                                           |
| FR-6  | `obamify new image` (glows until first use): pick png/jpg/jpeg/webp; larger than 512 px is scaled down                                                                                                                                                                                                                                                                               | `MJify an image`: opens the file picker when no image has been chosen on this page yet, the settings dialog afterwards; also drop a file on the stage. Accent until first use (`hasMjifiedOnce`, `lib/core/persist`): until then this is the page's one primary button and Play is a default button; afterwards Play is the primary                                                  |
| FR-7  | Settings window: name (default from file name, max 20 chars); source preview with zoom 1 to 5, x and y offset, `change source image`; target preview with the same three sliders, `change target image` (custom target, uniform weights); overlap preview (wide layouts); advanced: resolution 64 to 256, proximity importance 0 to 50, algorithm fast / optimal; `start!`, `cancel` | Same controls in a site Dialog. Defaults: 128, 13, fast. Overlap preview uses obamify's blend (blurred mean + 0.5 x both high-pass layers, sigma 1.5, 64 px). A new source image resets its crop and replaces the name only while the visitor has not typed one. With a custom target the Target pane also offers `Use Marlon Jack`, which returns to the default target and weights |
| FR-8  | Re-opening after a run restores the last configuration with name suffixed ` v2`, ` v3`                                                                                                                                                                                                                                                                                               | Same                                                                                                                                                                                                                                                                                                                                                                                 |
| FR-9  | Proximity is divided by `resolution / 128` before solving                                                                                                                                                                                                                                                                                                                            | Same (truncating)                                                                                                                                                                                                                                                                                                                                                                    |
| FR-10 | Progress panel: `preparing...` until first progress, then `processing...`, percent bar, the image-so-far on the stage, cancel                                                                                                                                                                                                                                                        | Same                                                                                                                                                                                                                                                                                                                                                                                 |
| FR-11 | On completion the new preset is added, selected and plays                                                                                                                                                                                                                                                                                                                            | Same                                                                                                                                                                                                                                                                                                                                                                                 |
| FR-12 | Optimal algorithm (Kuhn-Munkres), progress every 100 rows                                                                                                                                                                                                                                                                                                                            | Same algorithm, progress after every row; the dialog warns it is very slow above 64; Cancel terminates the worker                                                                                                                                                                                                                                                                    |
| FR-13 | Error window when an image fails to load                                                                                                                                                                                                                                                                                                                                             | Toast (`lib/toast`) plus inline message in the dialog                                                                                                                                                                                                                                                                                                                                |
| FR-14 | Drawing mode (native build only): 128x128 blank canvas, brush with five colors (keys 1 to 5 or the swatch), reset, back; pixels continuously re-assign while drawing; strokes hold together                                                                                                                                                                                          | Ported for the web: same brush sizes, colors, stroke physics and solver (section 7.4)                                                                                                                                                                                                                                                                                                |
| FR-15 | Narrow screens stack the controls                                                                                                                                                                                                                                                                                                                                                    | Same, at the site's breakpoints                                                                                                                                                                                                                                                                                                                                                      |

## 7. The core (Rust, `features/mjify/core`)

### 7.1 Cost function (identical to obamify)

For a source pixel with color `c` and home `(sx, sy)` placed on target cell `(tx, ty)` whose target color is `t` and
weight `w`:

```
cost = w * ((c.r-t.r)^2 + (c.g-t.g)^2 + (c.b-t.b)^2) + (proximity * ((sx-tx)^2 + (sy-ty)^2))^2      (i64)
```

### 7.2 Fast solver (obamify's `process_genetic`)

State: one 16-byte record per target cell (`h: i64`, `src_x: u16`, `src_y: u16`, `r, g, b: u8`) and one 4-byte record
per target cell (`r, g, b, weight`). Start with the identity assignment. Each generation makes `swaps_per_pixel * n * n`
attempts: pick cell `a` uniformly, pick `b` by offsetting each axis uniformly in `[-max_dist, +max_dist]` and clamping
to the grid, swap when the summed cost goes down. `max_dist` starts at `n` and after each generation becomes
`trunc(max(max_dist * 0.99, 2))`. Done when `max_dist < 4` and the generation made fewer than 10 swaps. Progress is
`1 - max_dist / n`.

Optimizations over the reference, none of which changes the algorithm: one 64-bit PRNG draw per attempt (SplitMix64
seeded 12345; high 32 bits pick `a` by multiply-shift, two 16-bit fields pick the offsets), no 128-bit arithmetic, no
per-generation allocation, the assignment vector is produced only when asked.

`solver_step(handle, budget)` runs `budget` generations and returns 1 when done. A valid permutation is available after
every generation, which is what lets the takeover stop at a deadline.

### 7.3 Optimal solver (obamify's `process_optimal`)

The Kuhn-Munkres loop ported as written (weights are negated costs, computed on demand). `solver_new` only stores its
input; the first `solver_step` runs the label initialization (a full pass over the matrix). `solver_step` runs `budget`
rows; progress is `rows_done / (n*n)`; the preview shows unassigned targets as source cell 0.

### 7.4 Physics sim (obamify's `morph_sim`)

A literal port of `src/app/morph_sim.rs`, one `sim_step` = one obamify `update`. Everything not listed under "Changes"
matches the reference, including these behaviors a reader would not guess:

- Constants: damping 0.97; the per-step displacement is clamped to 6 units per axis pair as the reference does, the
  stored velocity is not clamped; personal space 0.95 of a cell; alignment 0.8; wall margin `cell * 0.95 * 0.5`;
  destination force `dx * dist * factor / space` with `factor = min((age/60 * dst_force)^3, 1000)`, or 0.1 when
  `dst_force` is 0. `dst_force` is 0.13 in the app.
- Repulsion weight `(1/d) * (ps - d) / ps` for `0 < d < ps`; alignment averages neighbor velocities by that weight.
- Same-stroke attraction (0.8 x the weight clamped at 0) applies between any two cells with equal stroke ids, including
  id 0: in the app every cell has id 0, so it always applies.
- The neighbor search skips the last row and column of bins exactly as the reference does.
- `set_assignments` rebuilds each cell (velocity and acceleration zeroed) and keeps its age, stroke id and `dst_force`.

Changes:

- Positions are one contiguous `f32` array (the ABI hands the renderer a pointer to it); the neighbor grid is a counting
  sort into two reused arrays instead of a `Vec` of `Vec`s.
- Exactly coincident cells: the reference computes an infinite weight and poisons the sim with NaN. Here the pair gets
  the reference's random nudge (plus or minus 0.05) and a weight of 0.
- `sim_prepare_play(reverse)` is the reference's `reset_sim` followed by `prepare_play`: every cell at the start of the
  chosen direction, age, velocity and acceleration zero. It must be called after `sim_set_assignments`; it also records
  the mean distance to destination, the baseline of `sim_progress`.
- `sim_step` returns a rest metric: the larger of the largest stored speed and the largest distance to destination.
- The page advances the sim in fixed 1/60 s steps (the reference steps once per rendered frame, so its speed follows the
  display's refresh rate).

`sim_return_step(k)` is new, for the takeover's exit: every cell moves a fraction `k` of the way to its source position
with no other force, and the largest remaining distance is returned. `k = 1` snaps.

Settling, measured in the design review's port (128 grid, 1024 space): at `dst_force` 0.20 the mean distance to
destination is 4.4 units after 6 s and 0.2 after 12 s; the last few jammed cells arrive at about 16 s. At 0.13 it is
about 22 s. The frame loop stops when the rest metric has stayed under 0.5 units (a sixteenth of a cell) for ten frames,
or after 45 s.

### 7.5 Drawing solver (obamify's `drawing_process_genetic`)

A literal port of `src/app/calculate/drawing_process.rs` on a 128 grid, 128 swap attempts per pixel per generation (the
reference's number; a generation is about 50 ms in the worker). Behaviors kept as they are in the reference:

- Each cell's cached cost is computed once at start from the blank (white) colors plus the stroke reward, and is
  refreshed only when that cell swaps; candidate costs read the live painted colors.
- The stroke reward (-10^10) is granted when one of the four orthogonal neighbors of the new place holds a cell of the
  same stroke, read before the swap (so a cell can count as its own neighbor), and stroke 0 counts as a stroke.
- obamify derives each cell's swap range from its age, `round(32 * 0.99^(age/30))`, but the age it computes is always 0,
  so the range is the constant 32; we port that effective behavior.

One `draw_step` runs one generation and returns the number of swaps.

The brush (page side, obamify's `draw` in `src/app.rs`): while the pointer is down, once per rendered frame (also when
it is not moving, so a held press keeps darkening), every seed within `reach + feather` of the segment from the last
pointer position to the current one blends toward the brush color with
`alpha = clamp((reach + feather - dist) / feather, 0, 1) * 0.5`, has its age zeroed, and takes the stroke's id and a
destination force of `0.05 + sqrt(strokeId * 0.004)`. Reach is 15 sim units for black and 25 for the other colors,
feather 5 (obamify's 30, 50 and 10 at its native 2048, halved for our 1024 space; its absolute velocity cap is not
halved, so strokes travel relatively twice as fast as in the native app, as they would in obamify's own web build).
Stroke ids start at 1 (0 is unpainted) and are not reset by Reset. Painted colors are kept as floats on the page and
sent to the solver as `min(255, trunc(c * 256))`.

### 7.6 GIF export (obamify's `gif_recorder.rs`)

`gif_new` builds a sim from a preset and direction in a 400-unit space (obamify resizes its sim to the GIF resolution
while recording), trains the palette once (NeuQuant, sample factor 1, 256 colors, on the seed colors as RGBA with alpha
255, in source-cell order), maps each seed to its palette index, runs the 20 warm-up steps and writes the header (global
palette, loop forever). `gif_step(frames)` advances 7 sim steps per frame (60 / 8), rasterizes and encodes: for each
pixel of the 400x400 frame, the nearest seed by exact Euclidean distance, found by searching the seed grid in growing
rings and stopping once a ring cannot beat the best so far. The frame delay is 8 cs (`trunc((100 / 8) / 1.5)`, obamify's
1.5x speed-up), so the file plays at 12.5 frames per second and about 1.46 times faster than the screen.

Stopping, as the reference does it: a frame is written only while `bytes_so_far + 160000 + 32 <= 10 MiB` (160000 is the
raw frame size, not its encoded size); the frame counter advances either way; the file is finished when the counter
reaches 140, or when a frame was refused and the counter has reached 100. `gif_bytes` / `gif_len` expose the finished
file. Unlike obamify, exporting does not touch the stage (its recorder borrows the on-screen sim and leaves it reset and
paused).

## 8. The idle takeover (functional requirements, site)

### 8.1 Timeline

```
t=0      last input
t=8 s    preconditions pass -> PREP: load engine (first time only), capture the square, solve (<= 2 s), build overlay
t=10 s   (or when PREP finishes, whichever is later) -> MORPH: overlay fades in over 250 ms and the morph plays
~t=16 s  settled: Marlon Jack fills the square, the frame loop stops
any input, any time after t=8 s -> RETURN: cells ease back (k = 0.22 per step, at most 30 steps = 0.5 s),
         snap, overlay fades out over 150 ms, everything is released
```

- FR-I1. Idle means none of: `pointermove` (with a changed screen position; browsers synthesize moves when content
  shifts under a still cursor), `pointerdown`, `pointerup`, `keydown`, `keyup`, `wheel`, `touchstart`, `touchmove`,
  `input`, `compositionupdate`, `focusin`, `focus` (the window itself regaining focus), `scroll` (captured, so inner
  scrollers count), and the document becoming visible again. The input listeners are passive, capturing, and on
  `window`; visibility is a plain `visibilitychange` listener on `document`. Gamepads are not watched (no site page uses
  one). Losing focus is not input: the idle period keeps counting from the last real input, and a running takeover keeps
  running in a window the visitor has clicked away from (owner, 2026-12-06: "I'd like the takeover to occur when the
  page is unfocused too, with refocusing making it disappear").
- FR-I2. The square is the largest square that fits the layout viewport, centered: side `min(clientWidth, clientHeight)`
  of the root element (which leaves out the scrollbar gutter).
- FR-I3. Forward morph is "medium": `dst_force = 0.20` (the face has formed after about six seconds; the last stragglers
  are home at about sixteen, when the frame loop stops). Grid 128, 12 swaps per pixel, proximity 13, solver deadline
  2000 ms (the current permutation is used at the deadline).
- FR-I4. The first frame of the overlay is the captured page, pixel for pixel: each cell draws its own fragment of the
  capture (texture lookup at the cell's home plus the fragment's offset from its seed). As the morph proceeds the
  fragment blends to the cell's average color (`mix = smoothstep(0.15, 0.7, progress)`), so the end state is the same
  flat mosaic the app shows. On RETURN `mix` is its value at the interrupt times the fraction of the return still to go,
  so it reaches 0 with the cells and the last frame before the fade is the capture again. A fragment whose lookup falls
  outside the capture repeats the capture's edge.
- FR-I5. Input during PREP cancels it (worker told to cancel, results dropped). Input during MORPH or after it has
  settled starts RETURN, except a scroll of the document, which moshes the overlay instead (8.4). Input during RETURN
  changes nothing. The overlay has `pointer-events: none`, is `aria-hidden`, and is never focusable; the input that woke
  the page reaches the page.
- FR-I6. A `resize` (of the window or the visual viewport) that changes the layout viewport or the pixel ratio,
  `visibilitychange` to hidden, a route change, and `pagehide` tear the overlay down at once (no animation) and re-arm.
  A resize that leaves both alone does not (amended 2026-12-18, for 8.4): a phone's browser resizes the window and the
  visual viewport as its toolbars show and hide during a scroll (Safari on iOS, Chrome and Firefox on Android), and a
  pinch zoom moves only the visual viewport; neither moves the square, which is cut from the layout viewport
  (`idle/gestures.ts`, `layoutKey`). `blur` does not: the window regaining focus is input (FR-I1), so refocusing returns
  the page with the usual return animation.
- FR-I7. The route rule (`idle/routes.ts`). Every page in the site shell (`_site`) takes part. A page outside the shell
  takes part only when its path is in `IDLE_STILL_SECTIONS` (the games and apps catalog, every site the Ventures and
  Services hubs link to, and a few standalone pages), so a new game is out by default. The paths in
  `IDLE_SUPPRESSED_PATHS` (`/mjify`, and the games, live tools and sign-in steps inside the shell or a still section)
  never take part. A site that leaves the shell for a layout of its own has to join the still sections (RMH Homes did,
  `/homes`); `idle/__tests__/routes.test.ts` checks every site the Services hub links to and every vertical. Matching is
  by whole path segment and ignores letter case, as the router does (`/Canvas` is the canvas page). The site's static
  documents (`staticDocument: true`: `/terms`, `/privacy`, `/cookies`, `/copyright`, `/quotes`, `/ventures`,
  `/services`, `/developer/ai-practices`) ship no script and the islands render no router, so the takeover cannot mount
  on them. The mount lives in the chunk every hydrated route loads, so on a page that does not take part it adds no
  listener and starts no timer.
- FR-I8. Preconditions, all required at t=8 s, otherwise re-arm for another full idle period: page visible (a window
  without focus still takes part; a hidden document cannot draw); no fullscreen element; no `<video>`/`<audio>` playing
  (a muted, looping video without controls is a backdrop, not something being watched, and does not count: RMH PMC's
  heroes play one all the time), no speech synthesis speaking, no media session playing; no typing in progress (a
  focused select; or a focused text field or editable element that holds text or sits on a coarse-pointer device, where
  the on-screen keyboard is probably open. An empty focused field on a fine-pointer device does not count: `/explore`
  focuses its search box on arrival); viewport at least 320 px on its short side; not `motionStill()`; not
  `prefers-reduced-motion: reduce` (read from `matchMedia`; the site's `useReducedMotion` hook is a stub); not
  `isLowEndCapability()`; not `prefersLessData()` (the site's Data Saver); on iOS WebKit (`html.ios-webkit`), portrait
  only, because a fixed layer that touches the top or bottom edge tints Safari's bars
  (`lib/__tests__/ios-edge-contract.test.ts`); the switch (FR-I9) allows it; fewer than `IDLE_MAX_FAILURES` (2) failures
  this page load. WebGL2 is checked when preparing (a missing context is a failure). A visible `<iframe>` inside the
  square makes the capture decline (it cannot be drawn).
- FR-I9. Switch: `localStorage['rmh-idle-mjify']` (through `lib/core/persist`): `off` disables; absent means on, except
  in an automated browser (`navigator.webdriver`), where it is off; `on` enables even there (the e2e script sets it).
  `/mjify` has a Switch for it ("MJify the site when I'm idle").
- FR-I10. Any failure (capture throws or taints, WebGL context creation fails, worker error, WASM fails to compile) ends
  in the page untouched: no overlay, no console error spam (one `console.debug`), failure counter incremented.

### 8.2 Capture (`idle/capture.ts`)

`capturePageSquare(signal): Promise<{ canvas, side, scale, rect } | null>`, built on `modern-screenshot`'s
`domToCanvas`. `side` is the canvas edge in device pixels; `rect` is the square on the page in CSS pixels. The base
recipe was spiked against a 2000-element fixture (fixed header, inner scrollers, scrolled 0 to 5000 px, 390 to 1280 px
wide): mean absolute difference from a real screenshot under 1.1 / 255, about 0.5 s for 700 cloned elements. The first
measurements on the real site (2026-12-06) added the layer rules below: the home page on a wide window is a full-window
WebGL view (the world), pages have stuck sticky bars, and the sky is a canvas behind the page.

The page is drawn as a short list of **groups**, each a DOM subtree captured on its own and drawn at its place: the
**base** (the document in flow) and the **layers** (elements the browser positions against the window).

1. **Discover** (one read-only pass over `document.body.querySelectorAll('*')`; more than `CAPTURE_MAX_SCAN` (20 000)
   elements gives up). An element counts only if it has area, intersects the square and is visible (`checkVisibility`
   with the opacity and visibility checks, where the browser has it). A fixed box that is out of the square still counts
   when a generated box it places by its own offsets is in it (`generatedRects`: an absolutely positioned `::before` or
   `::after` of a positioned box that does not clip, worked out from its computed offsets, size and transform
   (`carriedRect`), since it has no rectangle to ask for): RMH Research's header slides out of the window and leaves the
   rule it hangs under itself 3 px down the page. The walk counts such boxes into a layer's `ink` (step 12). Collected:
   - **fixed layers**: `position: fixed`, not inside another fixed layer. More than `CAPTURE_MAX_LAYERS` (8) gives up.
   - **sticky layers**: `position: sticky`, not inside a fixed or sticky layer, in document order while fixed plus
     sticky stay within 8; the rest stay ordinary in-flow elements (drawn where the clone lays them out).
   - **plates**: `<canvas>` elements with `position: absolute` or `fixed` that are not themselves a layer. A plate
     belongs to the group that contains it. A canvas with a background image or gradient on an ancestor inside its group
     is not a plate: step 5 would paint that ancestor as a flat color, so the canvas is cloned where it is, like an
     in-flow canvas (RMH Capital's sections lost their paper texture behind an effect canvas). Nor is a canvas that lies
     over something the page paints before it: an earlier sibling of the canvas, or of a box that holds it inside its
     group, that is visible, crosses the canvas and draws something (`hasEarlierPaint`: content, a picture, a
     background, a border, a shadow, an outline or a generated box; a line of text counts as a sibling). A plate is
     drawn before the rest of its group, so it would end up under that sibling (Deeplink's dial was drawn over the
     stipple brain it sits behind). For a box placed with a negative `z-index` only the earlier siblings placed as low
     or lower are counted: the page paints that box under the others.
2. **Paint order**: the layers drawn before the base (ascending `z-index`, `auto` as 0, then document order): fixed
   layers with a negative `z-index`, and every other layer the page paints its own content over; the base; the other
   layers, fixed and sticky together (same order). `z-index` cannot order a layer against base content of another
   stacking context (Explore's sticky stage sits at `z-index: 0` behind sections at `z-index: 1`), so the browser's hit
   test decides, as in step 3: `document.elementsFromPoint` at the centers of a 3 x 3 grid over the part of the layer
   inside the square (`hitGrid`). A sample votes only when it lists an element of the layer and an element of the base
   (one inside no layer, and not an ancestor of this layer): "under" when the base element comes first, otherwise
   "over". A sample with nothing of the base says nothing about the order (the stage showing through a gap between two
   sections). The layer is drawn before the base when the under votes outnumber the over votes (`baseOverLayer`); a tie
   or no votes keeps its place after the base. A hit test skips every box that takes no pointer events, and an open
   dialog makes the whole page under it one (`pointer-events: none`), as a decorative layer usually is. So for the hit
   tests of this step and the next the capture adopts a style sheet that sets `pointer-events: auto` on every box and
   generated box (`hitEveryBox`) and drops it before the walk; nothing is dispatched meanwhile, since the capture does
   not yield between adopting it and dropping it.
3. **Cover**: the last layer in that order that is not a canvas, contains the whole square, has `opacity` 1 and a
   `background-color` with alpha 1 hides everything before it. Those groups are dropped (the base too when the cover
   comes after it; its plates and sticky layers go with it). This is what makes the world affordable: the flat page
   under it is never cloned. `z-index` only orders layers of one stacking context, so the browser settles the rest: a
   layer that sorts after the cover is dropped too when `document.elementsFromPoint`, at the center of the part of that
   layer inside the square, lists an element of the cover before any element of the layer (the site header under the
   open world). A layer the hit test does not list at all keeps its place.
4. **Budget walk**, recursive from the root of each kept group that is not a canvas: `display: none` is left out; in the
   base, a fixed layer is left out and a sticky layer is kept but hidden and not descended into; a plate is left out; an
   element with area that lies wholly outside the square is **pruned** (cloned itself, at its laid-out size; its
   children are not), unless it does not clip its content and a box it holds is in the square (`childReaches`, which
   looks as far down as the boxes go, through those that do not clip, and remembers what it found under each: RMH
   Ladder's pinned figure is moved 2190 px out of its spacer by a transform, and was missing from the capture; a page
   where this looks at more than `CAPTURE_MAX_REACH` (40 000) boxes gives up). A generated box counts as a box held
   (`generatedRects`), and a box that clips one way only is looked through where it lies along the square the other way:
   on a phone the flyover's sky is two sheets of tiles, the main column's `::before` and `::after`, which a scroll
   animation carries down the page, and at the foot of a profile the column, the shell around it (`overflow-x: clip`)
   and the body all end above the square while the tiles fill it. They were missing from the capture (0.77 / 255 on
   `/u/rmhqotd`, 0.02 now). A pruned block whose `::after` has a top margin, and whose own content came first on the
   page, has that box first in the copy, and its margin collapses out through the block: RMH Ladder's band labels draw a
   rule 0.9rem under their text, and everything after a label above the square came out 14.4 px lower (20.3 / 255 at
   three device pixels to the CSS pixel). Such a block carries `data-mjify-seal` and its clone is laid out as
   `flow-root`, which keeps the margin inside it (`opened`). A box with `backface-visibility: hidden` that is turned
   away is hidden, and pruned too (below); a visible `<iframe>` intersecting the square gives up; anything else is kept
   and descended into. Two kinds of box that lie outside the square are placed, in the copy, against the copy's own
   picture and not against the window: a **fixed** box that is not a layer (it does not touch the square) and a
   **sticky** box stuck out there. The scroll then moves them, and a bar or a banner at the foot of a phone's window lay
   across the square once the page was scrolled about 300 px. The fixed one is left out, since it takes no room, unless
   a box it holds is in the square; the sticky one is hidden and keeps its room. A row (or a group of rows) of a table
   with collapsed borders that is out of the square beside one that is not is not emptied but descended into, so that
   its cells are emptied one by one (`sharesBorders`): the two rows share a border, half of which lies in each, and a
   row without cells gives its half up, which raised what the first row in the square holds by half the border's width.
   The row beside it is the nearest one that is shown, in the next group of rows where its own has no other, and a row
   is any box laid out as one, whatever its tag. A wide border between two groups of rows can lie partly outside both
   boxes (RMH Adaptive Intelligence's ledger: a 2 px rule under the head, and the body 1 px under the head's box); an
   emptied group has no cells to draw it, so it is given the height that reaches the next group (`rowGroupReach`), where
   the body and everything under it rose 1 px (7.9 at 1280 px). More than `CAPTURE_MAX_NODES` (1500) elements to clone,
   summed over every group, gives up. Pruning is what makes this affordable: cost is about 0.7 ms per cloned element.
   Two things keep the clone where the page is (measured on the live site on 2026-12-06: without them the capture sat 2
   px off on every scrolled site page and 6 to 14 px off on News, Explore and the home feed):
   - **Whole boxes**. A box that takes part in baseline alignment is never emptied, because an empty box has a different
     baseline (and an empty inline box no width), which changes the height or the wrapping of the line it sits on. So an
     element with children whose `display` starts with `inline`, or that is an item of a flex or grid container aligned
     on the baseline (`align-items` or its own `align-self`), is cloned with everything under it even outside the square
     (`keepsWhole`). Replaced elements (`img`, `svg`, `canvas`, form controls and the like) are exempt: their content
     does not set their baseline.
   - **Margin pins**. The library gives every clone an explicit height, and a pruned clone has no children, so a margin
     that collapsed out of a box on the page (a last child's bottom margin, a first child's top margin) is lost in the
     clone and what follows moves up. For every kept block container (`display` block, flow-root, list-item,
     inline-block or table-cell; horizontal writing mode; one column) the walk measures the gap between neighboring
     block-level children in the flow (and between the first one and the container's content edge) and compares it with
     the gap their own margins collapse to. Where they differ by more than 0.05 px the clone's margins are pinned: the
     earlier box gets `margin-bottom: 0`, the later one `margin-top` = the measured gap (`marginPins`). A line of text
     or an inline box between two blocks, a float, `display: contents`, and a box that is not where the flow put it
     (sticky, relatively offset, turned or scaled, cleared) lose the measured edge, so nothing is pinned across them; a
     box that is only moved (a `transform` that is a 2D move, a `translate` in pixels: a scrubbed track, a parallax)
     keeps its place in the flow and is measured from where it would be without the move (`movedBy`; Rebar & Rutabaga's
     course track, moved sideways by its scroll animation, sat 64 px high). So is a box under a 3D matrix whose other
     terms act on depth alone and carry its own plane into itself (`flatMove`): the flyover gives a row a perspective of
     that kind, and the end of a profile's feed, under the 16 px bottom margin of its last post, sat 16 px high (0.70 /
     255 on a phone; 0.02 now). A box without height never becomes the edge (margins collapse through it). Nothing is
     pinned inside a box that scales, rotates or zooms its content (`keepsScale`), where a gap on screen is not a gap in
     CSS pixels, and a container with a generated `::before` box in its flow loses its top edge. On the pages measured
     this pins two elements per page.
   - **Auto margins**. The library copies the computed style, which holds a margin in pixels, and the browser gives
     `0px` for an `auto` margin on a flex or grid item and, at times, on a plain block (RMH Cars' centred column sat at
     the left edge of the clone, 35 to 350 px off). The typed style (`computedStyleMap`) still says `auto`, so the walk
     records the sides of every walked box whose margin is `auto` and the clone gets `margin-<side>: auto` back, with
     its logical margins removed (written out and read back they come after the physical ones and would win).
   - **Turned-away faces**. An SVG image does not honour `backface-visibility: hidden`: it paints the back of a flip
     card, mirrored, over the front. A box with that property is hidden in the clone (`opacity: 0`, its children not
     cloned) when it shows its back (`showsBack`): its own turn (its `rotate`, `scale` and `transform`) joined to those
     of the parents that keep it in 3D (`transform-style: preserve-3d`) turns it over. A mirror (`scaleX(-1)`) shows the
     front. Perspective is left out of the test, since it changes the answer only for a face seen almost edge-on. A
     turned-away box that is cloned whole (above) keeps its children, hidden with it: its neighbors are placed by what
     it holds.

   A box with a 3D transform, and everything inside a box with one or with `perspective` (`projects`), is never pruned:
   the rectangle the browser reports for it can lie outside the window while it is drawn in it (RMH Capital's coffered
   ceiling, tilted under `perspective`, reported a box 92 px above the window it filled). One such box needs more: a
   visible box with a 3D transform that reaches the plane of the viewer's eye or passes behind it under the
   `perspective` it is drawn with: its parent's, or one that reaches it through parents with
   `transform-style: preserve-3d` (`reachesBehindViewer`, from the depth terms of the box's own transform at its four
   corners). The browser draws the part in front of the viewer. Inside an SVG image what such a box holds is drawn or
   left out depending on the content and on where the transform puts it (measured on RMH Capital: a pattern-filled
   inline `<svg>` never, an image on one page and not on another, and a clip does not help), and the only thing that is
   always drawn is content whose own geometry stays in front. So the box is drawn as a **picture of itself**
   (`planeAsPicture`): the walk records the part in front (`partInFront`: the rows or columns where the depth is at
   least 0.02 of the way from the eye, for a plane that crosses the eye's plane along a straight edge, as a floor, a
   ceiling or a wall does), and in the built SVG the clone's content is replaced by one `<img>` of exactly that part.
   The image is a nested SVG whose `foreignObject` holds a copy of the clone laid flat (no transform, no effects, at the
   origin) with its `viewBox` set to the part; it carries the capture's style sheet when its content has text or
   generated boxes, and the SVG definitions it refers to. The clone itself keeps its place, transform and effects and
   draws nothing of its own. Boxes inside one another are done innermost first. The capture still gives up where it
   cannot do this: the box keeps its children in 3D (`transform-style: preserve-3d`), it crosses the eye's plane at a
   slant, nothing is left in front, it shows something other than its children (an image, a canvas, a video, a form
   field, an embedded document), or it is the root of a group.

5. **Under-sets**. Whatever sits behind a plate or a layer drawn before the base in the same group must not be painted
   over it by the group's DOM image. For the base: `body` and every ancestor of a layer drawn before the base, and
   separately every other ancestor of a base plate. For a layer: the layer root and every ancestor of one of its plates.
   These elements are cloned with a transparent background, and their `background-color` (when its alpha is above 0) is
   painted as a plain rectangle: the first set before the layers drawn before the base, the plate ancestors after them,
   since a plate's boxes cover such a layer (the column and map box of Homes are opaque over the sky canvas, which
   showed through them when both sets were painted first).
6. **Marking**. The clone callback only sees clones, so under-set and hidden elements other than a group's root carry
   `data-mjify-cap="under"` or `"hide"` on the live page while their group is cloned (removed in a `finally`);
   `onCloneEachNode` reads it off the clone, removes it there, and sets `background: transparent !important` or
   `opacity: 0 !important`. A root gets the same through the `style` option. Margin pins travel the same way, as
   `data-mjify-pin="<margin-top>,<margin-bottom>"` (either may be empty), and so do auto margins
   (`data-mjify-auto="<sides>"`) and the boxes drawn as pictures (`data-mjify-plane="<part and size>"`, read once the
   SVG is built), a size measured on the page (`data-mjify-size="<width>,<height>"`, either may be empty), the offsets
   to leave to the layout or to give exactly (`data-mjify-hold="<sides>"`, a side as `left=<px>` where it is given), the
   state of a field (`data-mjify-state="on"` or `"off"`), a block to lay out as `flow-root` (`data-mjify-seal`) and the
   scroll to move a child of a scrolled box back by (`data-mjify-shift="<left> <top>"`).
7. **Canvases**. `redrawCanvasNow(canvas)` (`lib/render/canvas-redraw.ts`) runs right before a canvas is read: before
   the `drawImage` of a plate or a canvas layer, and inside `filter` for an in-flow canvas (the library reads it
   synchronously after `filter` returns). A WebGL canvas without a preserved buffer registers its redraw there
   (`registerCanvasRedraw`); the world does, and so do every venture effect (`components/venture-fx/webgl/mount.ts`
   draws one frame with no time step), RMH PMC's effects, RMH Datacenter's thermal camera (blank on the cooling page
   until it did), RMH Rebar's panorama, the RMH Cars turntable and the MapLibre maps of Homes
   (`components/homes/index/PlatMap.tsx`) and Rideshare (`registerMapRedraw` in `lib/maplibre.ts`). Plates are drawn
   with the canvas's own computed `opacity`.
8. **DOM images**. The base is `domToCanvas(document.body)` at the full viewport (`clientWidth` x `clientHeight`; the
   library forces the root to the output size, so a square output would clip the page), the root styled
   `transform: translate(-scrollX, -scrollY)`, `transform-origin: 0 0`, `overflow: visible`, its own computed `margin`
   (the library strips the root's margin, which shifts everything by the browser's default 8 px) and a transparent
   background, `features.restoreScrollPosition` on (inner scrollers), `timeout` 1500 ms. A layer is `domToCanvas(layer)`
   with `transform: none; translate: none; margin: 0`, drawn at its `getBoundingClientRect()`. A layer that is itself a
   `<canvas>` is drawn directly. Every clone removes the `<source>` children of a `<picture>` (they outrank the inlined
   `<img>` and cannot load inside the SVG) and waits for the library's style sandbox iframe after each yield. Three
   things the library does not carry over are added to each clone:
   - **Sizes**. The library gives every clone its computed `width` and `height`. The browser reports a size to six
     digits and reads one back by dropping what is under 1/64 px (its layout step), so a size that was rounded down
     comes back a step narrower: a wrapping flex row that fit exactly (two buttons of 274.141 and 317.344 px and an 18
     px gap in 609.484 px) wrapped in the clone. `onCloneEachNode` raises such a size to the smallest six-digit value at
     or above the laid-out one (`layoutPx`; the step is 1/64 px divided by the zoom the copy is laid out at, below).
     From a thousand pixels up six digits are coarser than the step of a dense screen (two decimals against 1/192 px at
     three device pixels to the CSS pixel), and from ten thousand up coarser than the plain step: no six-digit value
     reads back as the size, the box came out a step short and everything after it a step higher. A step moves an edge
     that lies on the middle of a device pixel: the foot of RMH Datacenter's contact frame, 1129.401 px long, and its
     corner ornaments were a device pixel off. The walk measures such a box on the page (`measuredPx`, from its
     rectangle, where nothing scales it) and marks it, and the clone is given the measured size inside a `var()` of a
     name nothing sets: a style writes a plain number out to six digits again, and what stands in a `var()` as it was
     given. An absolutely placed box whose offset from one side is that long and from the opposite side is not
     (`nearSide`) is held from the nearer side alone: the far offset becomes `auto`, and the logical offsets, which
     follow the physical ones in the copied style and would win, are removed. That is done only where the two offsets,
     the margins and the size add up to the box it is placed in, so that an offset the page ignores is never the one
     kept, and not where that box is the group's own, whose clone has its picture's size. An offset is reported to six
     digits as it was given and laid out cut down to a step, so one on the grid that six digits round down reads back a
     step short at any length: RMH Research's field map places its divisions 359.8125 px in, reported as `359.812px`,
     and their cards came out 1/64 px to the left. The walk measures the offset of an absolutely placed box that no
     transform moves from its rectangle and its containing block's, and gives it as `left=` or `top=` in
     `data-mjify-hold` where the report does not read back as it (`measuredOffset`; not for an offset off the grid,
     which the copy cuts down as the page did, nor a negative one, which is cut toward zero). A border, an outline and a
     column rule are whole device pixels thick and are cut down to whole pixels again when read: four device pixels on a
     screen with three to the CSS pixel are reported as `1.33333px`, which is three, so twelve bordered rows came out 4
     px shorter. Their widths are raised the same way, with a whole device pixel as the step, where the copy is laid out
     at a zoom. A generated box (`::before`, `::after`) is not a clone: the library writes it into the picture's sheet
     with its computed style, and nothing visits it. A ticked box drawn by a `::before` 121 device pixels wide was
     reported as `40.3333px`, read back a step short, and ended a device pixel early. `onCloneNode` raises the widths,
     heights and border widths in the sheet the same way (`layoutSizesIn`, the logical sizes with the physical ones). A
     clone laid out as a table loses its `height`: the computed height counts the caption, and as a set height it goes
     to the rows alone, which stretch to fill it (a captioned ledger grew 38 px, an uncaptioned table 57 px). The rows
     keep their own heights. A pruned table has no rows and keeps the height, which is all that holds its place. A box
     of a formula (MathML) other than its table parts loses its `height` too: its computed height is that of its ink (an
     operator's is its glyph's), and set on the clone it moves the box's baseline, so each row of an aligned equation
     grew by 4.8 px.
   - **Device pixels**. Chromium lays a page out in device pixels: on a screen with two to the CSS pixel a hairline is
     0.5 px thick, a track can end on half a pixel, and a line of 12 px serif text is 13.5 px tall where it is 15 px on
     a plain screen. An SVG image is laid out as on a plain screen whatever the page's screen is, so a copy magnified to
     the capture's scale had its text and rules a device pixel or more from the page's (the held first frame differed
     from the page by 3.1 / 255 on RMH Cars and 1.6 on RMH Homes at a 390 px window; 0.1 and under now). The copy is
     therefore laid out at the capture's scale: its root carries `zoom: <scale>` and the SVG is that many times larger,
     drawn one to one. This applies only where the page itself is laid out in device pixels (`layoutZoom`: two probe
     boxes whose heights come back on the device grid and not on the CSS one, `laidOutInDevicePixels`); a browser that
     lays out in CSS pixels and only paints finer keeps the magnified copy. Playwright's `deviceScaleFactor` alone is
     such a browser: Chromium needs `--force-device-scale-factor` to lay out as a dense screen does, and measurements
     taken without it are not of this case.
   - **Text mode**. The browser keeps a font once for each text mode it is drawn in (`text-rendering`), and the copies
     of one family can stand a device pixel apart between a line's top and its baseline. Where glyphs are placed between
     pixels (Linux, Android) a font's ascent is taken down by a pixel when its descent rounds short; a copy made while
     the page was loading keeps the measure of a plain screen, as an SVG image does, and one made later, or for
     `geometricPrecision`, does not. Which a box has depends on when its font was first drawn and in which mode, so it
     is measured, per font and mode, in the box itself: each font a walked box sets text in (at most `FONT_MODE_PROBES`,
     64; `text-rendering` is part of what tells two fonts apart) gets a probe appended inside the first box that uses
     it, where it inherits that box's font exactly, with a line as the box sets it and a line with `geometricPrecision`;
     the probes are read in one pass and removed (`fontFindings`). Where the two lines agree in width, height and
     baseline the clone takes `geometricPrecision`, which is the copy's measure (`renderingMarks`); where they do not it
     keeps its mode. A probe in a box of its own, styled with the same font, measured another copy of the font than the
     text is drawn in: the held first frame differed from the page by 3.3 / 255 on a phone screen where it is 0.7 now.
     The library writes the page's own `text-rendering` on a clone whenever it writes any other `text-` property, so
     every such box is written, not only the first of a run. A box set to `optimizeSpeed` is left alone (that mode also
     drops kerning). A box that lays out no child of its own (a picture, a table part, `<br>`) is probed in a detached
     box with the font's properties. A formula's glyphs come from a fallback font the probe does not measure, and one
     page's equation stays a device pixel off on a 1.25 screen.
   - **A web font the page has not taken up**. Text laid out before a `font-display: optional` font arrived stays in the
     fallback after it arrives, while a box styled later with another list of families is drawn in it; the face is then
     in use (step 11) and embedded, and the copy, which is styled afresh, would draw every box in it. The same probe
     holds a line for each shorter list of families (the list without its first one, two or three web families,
     `leadingWebFamilies`), set in the characters of those families' loaded faces: where the box's own line measures as
     one of them, the page is not drawing the families before it, and the clone is given the shorter list
     (`familiesNotDrawn`, `data-mjify-family`). On Deeplink's co-scientist page the held first frame differed by 0.8 /
     255 without this and 0.05 with it.
   - **Line heights**. A line height written as a number is laid out as that number times the font size, with the font
     size first rounded to the layout step and the product then cut down to it, in single precision
     (`numberLineHeightUnits`; it agreed with the browser on 306 of 306 sizes and numbers at four screen ratios, where
     cutting the computed height down was wrong on about one in seven). The clone carries the height in pixels, which
     are rounded to the nearest step, so each line could be a step taller and the last of 192 lines a pixel lower. Where
     the two differ the walk writes the laid-out height on the clone, a quarter of a step over so that it reads back as
     that step (`lineHeightAsLaidOut`).
   - **Whole pixels**. A box with a transform animation has a layer of its own even while the animation leaves it alone,
     and the browser starts that layer on a whole device pixel; what it holds keeps its place from that corner. The
     clone of such a box is moved by the same fraction (`originSnaps`, as an inset on a relatively positioned clone). An
     animation that has ended where it began leaves the box at rest with `scale: 1` (or a transform with no effect),
     which counts as at rest (`stillTransform`): RMH Research's field cards grow in and keep their layers, and were 1 px
     off at 1280 px (3.8 / 255, 0.9 now). A table cell's first box does not start at the cell's content edge (the cell's
     alignment and half of a collapsed border set it down), so no margin is pinned from that edge (`marginPins` with a
     null content top).
   - **Properties**. A computed style lists the page's custom properties too (about 440 on this site), and the library
     copied all of them onto every clone: about 20 KB per element, 19 MB for one plate of SVG shapes, and a capture of 3
     to 5 s there. Nothing in a clone refers to one, since every value it is given is computed. The library is passed
     the list of standard properties only (`includeStyleProperties`), which made captures 2 to 4 times faster. What a
     `<use>` draws is copied as written, so the custom properties it names are set on that copy.
   - **First letters and first lines**. The library clones `::before` and `::after` only, so a floated drop capital came
     out as plain text and its paragraph wrapped differently, and Deeplink's charter, whose articles set their first
     line in red small capitals, came out in plain text (4.0 / 255 at three device pixels to the CSS pixel). The capture
     reads the `::first-letter` and `::first-line` selectors of the page's stylesheets (kept per stylesheet until its
     rule count changes; a nested rule's `&` is written out), finds the boxes they match within one window height of the
     window (at most `CAPTURE_MAX_FIRST_LETTERS`, 64, of those whose first letter or line is styled apart), and for each
     box whose pseudo-element's style differs from its own adds one rule to the SVG's stylesheet:
     `[data-mjify-letter~="<n>"]::first-letter { … }` (or `::first-line`) with the computed font (its capitals and
     features too), color, float, line height, spacing, margins, padding, borders, background and shadow. The box
     carries the attribute, with one index for each of its pseudo-elements, while its group is cloned and the clone
     keeps it. A first letter cannot be given a text fill color and inherits its box's, which the clone fixes to a
     color; where the page's follows the text color the clone's is set to `currentcolor`.
   - **Parts of form fields**. The same holds for the placeholder of an empty text field and the button of a file field:
     the clone fixes the field's text fill colour, which the placeholder inherits, so a grey italic placeholder came out
     upright in the field's text colour, and a file field the page had flattened got the browser's button back. For each
     such field in the window (at most `CAPTURE_MAX_CONTROL_PARTS`, 64) the capture adds a rule
     `[data-mjify-part="<n>"]::placeholder { … }` or `…::file-selector-button { … }` with the part's computed style
     (`controlParts`). The editable part of a date or time field is laid out by the browser with a width of its own: the
     widest text of each of its fields and two pixels of padding for each, taken at the screen's density whatever the
     zoom while the padding it stands for is zoomed. In a copy laid out at three times the part of a time field was
     twelve picture pixels short: its last letter was cut and its clock stood 4 px early (`/tools/timecard`, 1.56 /
     255). The capture lays two bare copies of the field out with no text size, at no zoom and at the copy's, and gives
     the part what the zoom costs it as end padding (`zoomShortfall`, a rule
     `[data-mjify-part="<n>"]::-webkit-datetime-edit { padding-inline-end: … }`); a browser that zooms the allowance
     measures nothing. A slider the page draws itself (`appearance: none`) came out with the browser's blue thumb and no
     track (1.8 / 255 on `/adaptive-intelligence/compute`): the browser reports the style of a slider's track and thumb
     as the slider's own, so their rules are read from the stylesheets (`partRules`, those whose media and support
     conditions hold, in their order), the ones whose host selector matches the slider are joined, their variables are
     written in from the slider's own (`withVariables`), and they are added as
     `[data-mjify-part~="<n>"]::-webkit-slider-thumb { … }` and `…::-webkit-slider-runnable-track { … }`. A field
     carries one index for each of its parts. Text in a field set in a hinted system font can still stand a device pixel
     off: where its glyphs land depends on which copy of the font the browser made first, and the font probe (below) is
     placed in a box of its own for a field, where it measures another copy.
   - **State of form fields**. What a visitor does to a form is held apart from its attributes, which are all a clone
     has: a box ticked or a choice made since the page loaded came out as the page loaded, and a text area showed its
     first text (the library writes the value as an attribute a text area does not read, and a script had put an emoji
     picture among its children). Each tick box, radio button and option whose state is not its attribute's carries
     `data-mjify-state` (`fieldStates`), and the clone sets or removes `checked` or `selected` to match; a text area's
     clone is given its value as its text.
   - **Scrollbars**. The copy is drawn as a picture, and in a picture every box that scrolls gets a scrollbar that takes
     room, where on a phone, a touch screen or a page that hides them it takes none. RMH Cars' strip of doors (aligned
     to its foot, scrolling sideways) rose 10 px at phone width and lost its door numbers (13.8 at two device pixels to
     the CSS pixel). A box whose `overflow` is `auto` or `scroll` and whose scrollbars take no room on the page
     (`barless`: its offset size less its client size and borders is under a pixel each way) carries `data-mjify-bare`,
     and its clone gets `scrollbar-width: none`. Where they take room on the page, the picture draws them as the page
     does. The library moves the children of a scrolled box back by its scroll on the base only, and only those that are
     HTML: RMH Rebar's rooms page pans its plan, an `svg`, sideways inside a strip on a phone, and the copy showed the
     strip's start (6.4 / 255). Every other child of a scrolled box (any child on a layer) carries `data-mjify-shift`
     with the scroll, and its clone is translated back by it.
   - **SVG definitions**. A gradient, pattern or filter may be defined once for a page, outside the subtree a group
     clones (RMH Capital's pinned hero is filled from a shared `<defs>`). After the SVG is built the capture reads the
     ids its elements point at (`url(#id)` in a paint attribute or a style, `href="#id"` on SVG elements), and copies
     each one that is an SVG element of the page and is not in the clone into a `<defs>` at the top of the SVG, with its
     computed paint, stroke and fill rules (a stylesheet may have set them), then the ids those copies point at, up to
     `CAPTURE_MAX_DEFINITIONS` (64). Only gradients, patterns, filters, clip paths, masks and markers get that style:
     what a `<use>` draws (a symbol, a shape) is copied as written, since it takes its paint from the `<use>`.
   - **References inside an inline SVG image**. The library rewrites every `url(...)` in a background, border image,
     mask or list image to the fetched resource, and its pattern also matches a reference inside an inline
     `data:image/svg+xml` image (`url(%23grain)` for a filter of that image), which it replaces with a placeholder, so
     the image loses its filter (RMH Capital's porphyry texture came out flat). `onCloneEachNode` writes the brackets of
     such a reference as `%28` and `%29` (`shieldInnerReferences`); the image reads the same and the library no longer
     sees a `url(`.
9. **Not blocking**: `onCloneEachNode` yields to the event loop every `CAPTURE_YIELD_EVERY` (20) elements and throws
   when `signal` is aborted, so a clone is a series of short tasks and input cancels it. (At 100 the home page's
   88-element base never yielded and was one 300 ms task; a clone costs 1 to 3 ms per element on the real site, more
   than the fixture's 0.7 ms.)
10. **Images** (`idle/capture-images.ts`): the page's CSP has no `connect-src` for arbitrary hosts, so the library
    cannot fetch an image from another origin (it would log and report a violation per image). Such an image is drawn
    from the site's own image proxy instead (`/api/image-proxy?url=…&w=…&f=webp`, the route `OptimizedImage` uses):
    before the clone starts, the capture lists the loaded `<img>` elements whose box touches the square, keeps the
    `https:` ones from other origins, and requests the 12 with the largest boxes (`CAPTURE_PROXY_MAX`), each at the
    width its box needs at the capture scale (never wider than the picture or than the proxy's 2048 px). The requests
    run while the library loads and the page is cloned; `fetchFn` hands the library the data URL. One deadline of 1.2 s
    from the capture's start (`CAPTURE_PROXY_TIMEOUT_MS`) covers all of them: an image that is late, fails, or was not
    planned (a CSS background, an image past the twelve) is answered with a transparent pixel, as every cross-origin
    image was before. Requests are not aborted, and up to 24 results are kept for the page load
    (`CAPTURE_PROXY_CACHE_MAX`), so the next capture of the same page has them at once; the proxy's responses are also
    cacheable for 30 days. Same-origin, `data:` and `blob:` URLs are left to the library. The library embeds the images
    of a clone's own style. The style of a generated box is a rule in the picture's sheet, which the library leaves as
    it is, and a picture cannot load an address: every `::before` or `::after` with a background image came out empty
    (the sky's tiles on every phone capture). `onCloneNode` rewrites the sheet with those images as data URLs
    (`embedCssImages`, for the background, border, mask and list images and `content`): the capture's own answer for
    another origin, and a fetch of its own, kept for the page load, for what it leaves to the library. An image that
    does not load keeps its address.
11. **Fonts**: the first capture of a page load lets the library embed the page's web fonts and keeps the `@font-face`
    rules it produced (`fontFaces`, read from the SVG in `onCreateForeignObjectSvg`) with the families its clones named
    (`fontFamiliesMet`); later captures pass the rules back as `font.cssText`, which skips the stylesheet scan and the
    font downloads. The library embeds only the families a capture's clones name, so a capture further down the page can
    name one the kept rules lack: the authors' names on RMH Research, 2972 px below a first capture, were drawn in a
    fallback font (4.6 / 255). `onCloneNode` runs once a group is cloned and before its fonts are embedded; where the
    clones name a family no capture has met, it clears the passed text for that group, the library scans again and its
    rules join the kept ones. A page load whose captures found no web font passes a comment as the text (the library
    reads `font: false` before it clones, where it could not be taken back). The library embeds a font only where a text
    node uses it, but a font with no text of its own in the square still sets the height of the lines its boxes lay out
    (an icon button on a line by itself came out 1 px shorter in the fallback font), so `onCloneEachNode` also registers
    the `font-family` of every clone that has children in the library's family list (`fontFamilyNames`). Only the faces
    the page draws with are embedded. A face the browser gave up on (`font-display: optional` that arrived after its
    window, on a first visit) is still in the stylesheet, and embedded as a data URL it would load at once and apply in
    the capture. For each `@font-face` rule (once per family, style, weight and `unicode-range` in a capture,
    `faceIdentity`) the capture first asks the browser (`document.fonts`): a face it has not loaded is not in use, and
    is not measured, since measuring would fetch it. For a loaded face it measures a line of text in
    `"<family>", monospace` against the same line in `monospace`, and again with `serif`, at the rule's style and a
    weight inside its range (`probeWeight`): equal widths both times mean the page does not use the face. The line is
    the page's own characters that the rule's range covers (the first 32 met in its text), which says whether this face
    is the one drawn; where the page's text has none (a character in generated content, an icon), it is a Latin sample
    and a few characters of the range, which says whether the family is drawn at all (`probeText`). A Latin sample alone
    would call every Cyrillic, Arabic or icon face unused. Such a rule is kept without its font
    (`src: local("mjify-unapplied")`, with its `unicode-range`), not removed: text that asks for a failed face falls to
    the next family of its list, while with the rule gone the browser would slant or embolden another face of the family
    (`withFailedFontFaces`). The faces the page draws with are made to wait for their font (`font-display: block`): a
    picture lays its text out before an embedded font is ready, and a face that may give up on it (`optional`,
    `fallback`) set Homes' titles and room labels in the next family for good (2.5 / 255 on `/homes/rent-split` at three
    device pixels to the CSS pixel). A browser applies a font embedded in an SVG image one task after the image first
    needs it, so each DOM image is drawn again `CAPTURE_REDRAW_MS` (20 ms) after its first draw where the library would
    not redraw it (`onCreateForeignObjectSvg` sets the library's `drawImageCount` and `drawImageInterval`). Measured on
    `/roadmap` scrolled 1500 px: the held first frame differed from the page by 4.7 / 255 without the redraw and 0.5
    with it.
12. **Compose** into a square canvas: the page's background color (the root element's, else the body's, else white); the
    base's first under-set rectangles, outermost first; then each kept group in paint order as: its under-set rectangles
    (a layer's, or the base's plate ancestors), its plates in document order, its DOM image. The base's plates and DOM
    image come at the base's place in the order, after the layers drawn before it. A layer's DOM image is the picture of
    its own box, so what the layer draws outside that box would be cut off: the walk measures how far the layer's own
    shadow and outline, and the boxes it holds with theirs (where it does not clip them), reach past it inside the
    square (`ink`, from `shadowReach`), and the picture is made that much larger, with the clone moved in by a margin.
    The clone is positioned again (the library drops a root's position) so the boxes placed inside it are still measured
    from it, and gets its own size back. Such a picture, and that of any layer at a fraction of a pixel, is drawn on
    whole pixels: the browser moves a layer by a fraction of a pixel but keeps its text on whole ones, and a picture
    drawn at a fraction smears the text (a centred dialog 653.05 px high sat at 123.48 px; its text differed from the
    page by 1.1 / 255, now 0.14). A layer the layout itself puts at a fraction of a pixel (a sticky column) keeps that
    fraction inside its picture (`pastGrid`); one a transform carries there does not. A transform that changes nothing
    does not count as one (`carried`, `atRest`): a script that pins a section sets `translate(0px, 0px)` on it and a
    fixed `top` at a fraction of a pixel (RMH Research's hall of years sat at 0.109 px, and three of its lines were a
    device pixel off). A fixed box also keeps the margins of what it holds inside itself, which its clone, no longer
    fixed, would let out through its top to join the margin that carries the fraction: the clone of a fixed block is a
    `flow-root` (of a fixed list item, a `flow-root list-item`). Every picture is a whole number of capture pixels on a
    side (`wholePictureSide`: the library cuts a side down, and a measured side of 1525.6 px at a ratio of 1.25 read a
    hair under 1907 pixels, came out 1906 and was stretched back, which moved the text at its far end by a pixel), and
    the square's corner is rounded to a capture pixel once, for the base, the layers, the plates and the fills under
    them alike. A scaled layer keeps the plain picture of its box, stretched to where it is, and so does an inline one,
    which takes no margin above it.
13. Scale is `min(devicePixelRatio, 3)` (`CAPTURE_MAX_SCALE`), lowered so the square is at most 2304 px
    (`CAPTURE_MAX_SIDE`). The copy lands on the page's pixels only when the scale is the screen's ratio, so the bounds
    are set where phones (3) and laptops (2 at up to 1152 px of window height) keep it; a larger or denser screen is
    drawn coarser and its text can sit a pixel off. They were 2 and 1536. Measured side by side on a 390 px window, a
    capture at 3 took 0.4 to 0.7 s on RMH Cars where one at 2 took 0.4 to 0.6 s, and 2.2 to 2.4 s on RMH PMC where one
    at 2 took 1.9 to 2.1 s.
14. A `SecurityError` on read-back (a tainted canvas), an abort, or any rejection returns null. So does a capture that
    has not finished after `CAPTURE_DEADLINE_MS` (15 s): the library reloads a `<video>` to redraw it and waits without
    a limit for it to seek, which a video with nothing to reload (a stream) never does. A clone still in progress at the
    deadline stops at its next element.
15. The library measures default styles in a hidden iframe (`__SANDBOX__…`) that it removes only when a clone completes.
    Each clone therefore runs on a context the capture creates (`createContext`) and destroys in a `finally`
    (`destroyContext`), which removes that clone's frame and no other (the epub reader uses the same library); the wait
    in step 9 is on that context's frame.

Known limits, accepted: a WebGL canvas that has not registered a redraw comes out blank, and so do CSS background images
from other origins and cross-origin `<img>` elements past the limits of step 10; gradient and image backgrounds of
under-set elements are lost (the site's surfaces are flat colors, and a canvas under a decorated ancestor is not a
plate); a sticky element past the layer limit is drawn at its in-flow place; `backdrop-filter` is not reproduced;
`::first-line`, `::marker` and `::selection` styles are not; a page that is animating is captured as it stood when its
group was cloned; a view with a box tilted past the viewer's eye that the capture cannot draw as a picture has no
takeover (step 4). The 250 ms cross-fade covers small misses.

### 8.3 Modules

- `idle/IdleMjifyMount.tsx`: the only code loaded with every hydrated route (it is mounted from
  `components/site/ShellMounts.tsx`; target: under 2 kB gzip with `preconditions.ts` and `routes.ts`). Reads the
  pathname and whether the matched routes include `_site`, asks `idle/routes.ts`, and adds nothing on a page that does
  not take part. Owns the listeners and one timer. The timer is lazy: activity stores a timestamp (and, during a
  takeover, tells the controller to return the page); when the timer fires it either re-schedules for the remainder, or
  checks the switch and the preconditions and, only if they pass, calls `import('./controller')` and
  `import('./overlay')`.
- `idle/routes.ts`: FR-I7 as one pure function, `idleRouteAllowed(pathname, inSiteShell)`, over the two path lists in
  `engine/constants.ts`. Imports only the constants.
- `idle/preconditions.ts`: FR-I8 and FR-I9 as two cheap synchronous functions. Statically imports only
  `lib/core/persist`, `lib/low-end`, `lib/network-quality`, `lib/appearance/prefs` and the constants.
- `idle/controller.ts`: the state machine (`armed -> prep -> waiting -> morph -> settled -> return -> armed`; `waiting`
  is "prepared before t=10 s"; a document scroll takes `morph` or `settled` to `mosh`, which leaves by `return` or, worn
  out, straight to `armed`), written against an injected `IdleEngine` interface so it is unit-tested with fakes and fake
  timers.
- `idle/capture.ts`: 8.2.
- `idle/overlay.ts`: the real `IdleEngine`: capture, worker client, sim-runner, renderer, the canvas element (appended
  to `document.body`, `position: fixed` at the square's rect, `z-index: var(--z-idle-takeover)` (10000, above tooltips,
  below the bedtime dim), opacity transition).
- `idle/mosh-plan.ts` and `idle/mosh-gl.ts`: 8.4, the encoder (pure, unit-tested) and the decoder (WebGL2);
  `idle/mosh-core.ts` steps the two to a scroll position, in `idle/mosh.worker.ts` (messages in `idle/mosh-protocol.ts`)
  or, where a worker cannot draw, on the page (`overlay.ts`).

### 8.4 Datamosh (owner, 2026-12-18)

The owner asked for the takeover to be "more of a data mosh, where only scrolling that changes pixel colors resets the
color there". A scroll of the document no longer returns the page: the overlay becomes a stale frame that the page's own
changes are encoded against, as a video with its keyframes removed plays its motion on the wrong picture. The owner's
second pass the same day asked for a stronger mosh, "more smear before blocks reset", and reported it "very laggy when
scrolling especially on high framerate screens": the thresholds below were raised, blocks beyond the capture are dragged
instead of reset, the skip threshold scales with the step, and the mosh draws in its own worker (FR-M5).

- FR-M1. Starts on the first `scroll` event whose target is the document while the state is `morph` or `settled`. The
  sim stops where it is, the renderer draws that frame once, and it is copied into the mosh's own canvas, which takes
  the old canvas's place (same rect, `aria-hidden`, `pointer-events: none`, `data-mjify-overlay`). The cells and the
  renderer are released. While the overlay shows, the inputs that start a scroll do not return the page: `wheel`,
  `touchstart`, `touchmove`, a touch `pointerdown` or `pointermove`, and a scroll key (arrows, Page Up and Down, Home,
  End, Space, with no modifier and not in a field). A tap still returns it (`pointerup`); so do a mouse move, a click,
  typing, focus, and a scroll inside a box rather than the document.
- FR-M2. The encoder (`mosh-plan.ts`) keeps the capture as luma, one sample per `IDLE_MOSH_SAMPLE_CSS` (2) CSS pixels,
  and splits the square into macroblocks of `IDLE_MOSH_BLOCK_CSS` (16). Each animation frame in which the document's
  scroll changed, it compares, per block, the page that was under the block with the page that is under it now (the
  capture read at the old and the new scroll offset). Mean absolute luma change under `IDLE_MOSH_SKIP_LUMA` (1.5),
  scaled down in proportion for a step shorter than `IDLE_MOSH_SKIP_FULL_CSS` (8 CSS px, so a 120 Hz screen's half steps
  are not all skipped): **skip**, the block keeps what it shows. Otherwise the change is added to the block's damage;
  while the damage is under `IDLE_MOSH_RESET_LUMA` (240) times a fixed per-block factor of 0.5 to 1.5 (a hash of its
  index, so the reveal is ragged), **carry**: the block's pixels come from where the scroll moved them, with the page's
  change at that pixel added (`IDLE_MOSH_RESIDUAL_GAIN`, 1). Where either offset reads outside the capture, **drag**:
  the pixels are carried with no change added, and the damage grows by `IDLE_MOSH_DRAG_LUMA_PER_CSS` (0.5) per CSS pixel
  of the step, so a block is dragged about 480 CSS px past what the encoder has seen. A carried pixel that would come
  from beyond the frame repeats the frame's edge, so the edge streaks. Past the threshold, **reset**: the block clears
  and the live page shows. A block wholly inside a layer the window holds in place (a fixed layer, or a sticky one stuck
  to the window's edge, drawn over the page: `PageCapture.still`) is skipped while scrolling.
- FR-M3. Once the scroll has been still for `IDLE_MOSH_RECAPTURE_MS` (1 000 ms) and the browser is then idle
  (`requestIdleCallback`, with the same timeout; at once where there is none), and the view has moved at least
  `IDLE_MOSH_RECAPTURE_SHIFT` (1/8) of the square's side since the capture held (a capture costs main-thread time and,
  on a phone, battery; under that the held one still covers most of the view), the page is captured again with the
  overlay left out (capture.ts skips `[data-mjify-overlay]` and keeps it out of the hit tests). One more step compares
  the old capture at the last offset with the new capture, with no motion, so what changed other than by the scroll (a
  header that hid, a scroll animation) is encoded too, and the new capture is the reference from then on. Any scroll
  aborts a capture in progress; one that ends on another scroll offset or another size is dropped.
- FR-M4. Any input that returns the page (FR-M1) fades the mosh canvas out over `IDLE_FADE_OUT_MS` and releases it. When
  no block is left showing the takeover it is released at once and the controller re-arms. Resize, hidden, route change
  and `pagehide` tear it down as before (FR-I6). The scroll offsets the mosh reads are held to the document's range, so
  Safari's rubber band past either end, which springs back, does not wear blocks away.
- FR-M5. Cost. Nothing runs while the document is not scrolling (`raf-loop-allowlist.test.ts`). The mosh draws in its
  own worker, on an OffscreenCanvas handed over while the takeover prepares (its shaders compile there, alongside the
  solve): a scroll event costs the page reading the scroll offsets (the document's range is measured once, and again
  only when an offset falls outside it, so no layout is read) and one message. The worker steps once per frame of its
  own clock (`requestAnimationFrame` in a worker, which follows the display; a zero timer where there is none), to the
  last scroll it was sent, so the steps neither queue behind the page's own work nor pile up on a 120 Hz screen. The
  first step's frame and the capture are handed over as bitmaps (`createImageBitmap`, taken in the scroll's task; the
  worker scales them), and a recapture likewise; the morph's canvas stays under the mosh's for two frames, until the
  worker's first frame has reached the screen. Where a canvas cannot be handed to a worker, or the worker reports no
  WebGL2 or has not compiled within 5 s, the same core runs on the page's frames. A step costs the block pass on the CPU
  (for an 800 px square, 2 500 blocks of 64 samples: 0.37 ms in Node; 0.1 to 0.5 ms in Chromium and Firefox for a 390 px
  square at 3x and an 800 px square at 2x) and two full-frame passes on the GPU at the capture's backing size, at most
  `IDLE_MOSH_DENSITY` (1.5) pixels per CSS pixel and at most `IDLE_MOSH_MAX_BACKING` (1024): one to write the next
  frame, one to draw it. That area is the mosh's GPU cost, and every pixel of it is paid on every frame of a 120 Hz
  scroll; the 16-pixel blocks lose nothing visible at that density, and it is 41% of the capture's area for an 800 px
  square at 2x and 25% for a 390 px square at 3x (before the second pass the frame was the capture's size up to 1280). A
  step allocates nothing and reads nothing back from the GPU. (In a browser whose GPU is emulated on the CPU, as in the
  Playwright runs, the page's own readbacks wait behind those passes, so frame timings there say nothing of a real GPU.)
  Memory, allocated only when the first scroll begins the mosh: two frames and two captures (the captures are scaled
  down to the frame before upload), 4 x 4.2 MB at the cap, and the block arrays (under 20 kB). The renderer is made
  while the takeover prepares, so its shaders compile off the scroll path; at the first scroll the morph is drawn once
  at the frame's size and copied, and the cells, their renderer and the capture canvas are released then. Released
  canvases are set to zero size, since Safari keeps a canvas's backing store until it is collected and iOS caps the
  total. The context asks for the low-power GPU. A recapture costs what the first capture did (8.2), at most once per
  scroll pause; its scaling, luma and upload are the worker's.
- FR-M6. Portability. WebGL2 core only (no extension; integer textures, `texelFetch`, `texStorage2D`), as the morph
  already requires. The decoder was run in Chromium 158, WebKit 26.6 and Firefox 155 (Playwright, software GL) on the
  same synthetic page and frame, with matching output; the differences were the fonts of the synthetic page. The worker
  ran in Chromium and Firefox, its first frame matching the page's pixel for pixel; Linux WebKit's build has no WebGL in
  a worker, reported it, and fell back to the page (Safari has had WebGL on OffscreenCanvas in workers since 17). The
  worker uses no API the page fallback does not test for: `transferControlToOffscreen`, `OffscreenCanvas`,
  `createImageBitmap` and module workers. Bitmaps reach the GPU through a 2D canvas, since browsers disagree on whether
  WebGL's unpack flags apply to an `ImageBitmap`. Input: wheel and trackpad (Chromium, Safari and Firefox on desktop),
  touch and pen pans on phones and tablets, and the scroll keys all mosh; a tap returns the page. Right-to-left pages
  scroll to negative x; only offsets are used, so they work unchanged.

## 9. Nonfunctional requirements

| NFR    | Requirement                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | How it is checked                                                                                                                |
| ------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------- |
| NFR-1  | The entry bundle grows only by the new route record and catalog row (every new app pays this; the entry and critical-path lines in `scripts/check-bundle-budget.ts` are raised by the measured bytes: 1,368 B raw, 498 B Brotli against the merge base); the site stylesheet grows only by the `/mjify` page's own utilities (74 B Brotli measured; the card reuses gradient classes already in the sheet and the Rust core is excluded from the scan); the shell-overlays chunk grows by at most 2 kB gzip (1.4 kB measured, plus a 0.4 kB constants chunk); no engine code in either | `pnpm build`, compare chunk sizes; `check-entry-composition` still passes                                                        |
| NFR-2  | At rest (page loaded, no interaction, before 8 s idle): no rAF requested, no Worker, no WebGL context, no fetch from this feature                                                                                                                                                                                                                                                                                                                                                                                                                                                      | `testing/e2e/steel-rest.mjs` unchanged and green; `testing/e2e/mjify-idle.mjs` asserts it at 3 s                                 |
| NFR-3  | `mjify_core.wasm` at most 150 kB raw, 60 kB Brotli                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | size assertion in the core test                                                                                                  |
| NFR-4  | Fast solve, 128 grid, 32 swaps per pixel: at most 2.5 s in WASM on the reference container (4 cores); takeover solve (12 swaps): at most 1.0 s                                                                                                                                                                                                                                                                                                                                                                                                                                         | timing printed by the product test and recorded in the plan; not asserted (wall-clock assertions flake under the parallel suite) |
| NFR-5  | Sim step at 128: about 1 ms; at 256: about 4.5 ms (WASM, reference container, a shared 2.1 GHz machine; measured 0.94 to 1.19 ms and 4.35 to 4.42 ms). The step is kept bit-identical to a literal transcription of the reference update, which rules out reordering the neighbor sums for speed                                                                                                                                                                                                                                                                                       | same                                                                                                                             |
| NFR-6  | Morph renders at display rate with the frame loop's own work (sim + upload + draw call submission) under 4 ms per frame at 128                                                                                                                                                                                                                                                                                                                                                                                                                                                         | e2e trace, reported                                                                                                              |
| NFR-7  | GIF export of 140 frames at 128: at most 6 s, entirely off the page thread                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | core test timing; e2e asserts no long task on the page during export                                                             |
| NFR-8  | Capture: total at most 1.5 s and no single page-thread task over 250 ms on the e2e fixture (600 elements to clone, 6000 pruned away inside offscreen parents). Measured on the real site (dev server, shared 2.1 GHz container under load, 2026-12-06): 0.4 to 1.6 s in total, longest task 70 to 380 ms; the longest task is one the browser cannot split (rasterizing the cloned page). It runs once, after 8 s without input                                                                                                                                                        | e2e, reported; asserted with a 3x allowance                                                                                      |
| NFR-9  | Input to page-restored: at most 700 ms (RETURN 500 + fade 150 + slack). The return runs every step a late frame owes (the per-frame step cap applies to the morph only), so the bound holds at any frame rate, give or take one frame                                                                                                                                                                                                                                                                                                                                                  | sim-runner test; e2e                                                                                                             |
| NFR-10 | Every frame loop ends: the sim-runner stops when the rest metric is under threshold or after 45 s, and is cancelled on unmount                                                                                                                                                                                                                                                                                                                                                                                                                                                         | unit test of the runner's stop conditions; `raf-loop-allowlist` entry                                                            |
| NFR-11 | All memory is released after the takeover: canvas removed, context lost, textures and buffers deleted; the worker and module stay warm                                                                                                                                                                                                                                                                                                                                                                                                                                                 | e2e counts canvases and live contexts                                                                                            |
| NFR-12 | Accessibility: `/mjify` is keyboard-operable, labelled, Day and Night, 390 and 1280, Arabic (RTL); the stage has a text alternative; focus follows the controls (Start moves it to Cancel once the dialog has closed, closing the dialog any other way to `MJify an image`, a finished or cancelled solve to `MJify an image` when it would otherwise be lost, Draw to the selected swatch, Back to Draw; no timers); the takeover is `aria-hidden` and respects NFR in FR-I8                                                                                                          | manual pass per the UI definition of done + design review                                                                        |
| NFR-13 | Security: no new network destinations, no `eval`, CSP unchanged (`wasm-unsafe-eval`, `worker-src 'self'`, `img-src data: blob:` already allow everything used); small assets that Vite would inline as `data:` URLs are loaded through `Image`, never `fetch` (`connect-src` has no `data:`)                                                                                                                                                                                                                                                                                           | CSP tests unchanged and green; e2e asserts no CSP violation                                                                      |
| NFR-14 | Privacy: source images, captures and presets never leave the device                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    | no network code in the feature; review                                                                                           |

## 10. UI (`/mjify`)

A standard site page: `PageLayout` (title "MJify", description "Turn any image into Marlon Jack."), site primitives only
(`Button`, `Switch`, `Select`, `Slider`, `Dialog`, `Input`, `Checkbox`), Steel tokens, no bespoke palette.

```
MJify                                                    [ Idle takeover  (o) ]
Turn any image into Marlon Jack.

+--------------------------------------+   Preset  [ Altair            v ] [x]
|                                      |
|            stage (square)            |   [ Play ]   Reverse ( o)
|        WebGL canvas, max 640 px      |   [ Save GIF ]
|                                      |
+--------------------------------------+   [ MJify an image ]   [ Draw ]
 progress bar + label while solving
```

- Wide: stage left, controls in a column to its right. Narrow (under the site's `md`): stage on top, controls below.
- The stage is a square `canvas` with `role="img"` and an `aria-label` naming the preset and direction.
- New-image dialog: name field; two columns (source, target), each a 128 px preview, a "Change image" button and three
  sliders (Zoom, Horizontal, Vertical); between them on wide screens the overlap preview and an arrow; an "Advanced"
  disclosure (Resolution, Proximity importance, Algorithm select with the slow-warning line); Start and Cancel.
- Solving: the dialog closes, the stage shows the image-so-far, a progress row (label, bar, percent, Cancel) sits under
  the stage; the other controls are disabled.
- GIF: a dialog with "Recording GIF...", a progress bar and Cancel; on completion the file downloads.
- Draw mode: the control column is replaced by five color swatches (keys 1 to 5), Reset, and Back.
- Without WebGL2 the stage is replaced by an `EmptyState` explaining it.
- Strings: namespace `mjify`, literal `defaultValue`s, extracted with `pnpm i18n:extract`.

Head: `appRouteHead('mjify')` (title, description, canonical, OG card from the catalog).

Catalog entry: id `mjify`, order 137, title "MJify", status "New", icon `ScanFace`, `authGate: false`,
`usesSiteTheme: true`, card/banner/logo/icon art generated by `scripts/game-art/mjify.mjs` (a Voronoi mosaic of the
target resolving out of scattered cells, steel dark ground, wordmark "MJify").

## 11. Testing

The main suite is deliberately narrow (`docs/testing.md`: mission-critical only, no gameplay or quality tests, no
wall-clock assertions), so solver quality and timing live in a product test and in `cargo test`.

1. `features/mjify/core` unit tests (`cargo test`, native, run by `pnpm mjify:wasm` before it builds): cost function
   against hand-computed values; PRNG range; the fast solver's result is a permutation and never increases total cost
   between generations; the optimal solver beats or ties the fast solver on an 8x8 case and matches a brute-force
   optimum on 3x3; sim: cells at rest stay at rest, a 16x16 identity morph settles, coincident cells produce no NaN,
   `return_step` converges monotonically; rasterizer equals a brute-force nearest-seed search on random seeds; GIF
   header, logical screen, palette size, frame count, trailer.
2. `features/mjify/engine/__tests__/core-freshness.test.ts` (main suite, milliseconds): AC-B1; the binary's export list
   equals `abi.ts`; `mj_abi_version`; NFR-3 size.
3. `features/mjify/engine/__tests__/core.product.test.ts` (`pnpm test:product`, loads the committed `.wasm` in Node):
   AC-S1..S4; sim and GIF smoke through the ABI; prints NFR-4/5/7 timings.
4. `features/mjify/engine/__tests__/image.test.ts`, `draw.test.ts`, `sim-runner.test.ts` (main suite, pure): `cropRect`
   (obamify's `CropScale::apply` arithmetic in `f32`), the Lanczos resampler, default preset name, ` v2` naming,
   proximity scaling, assignment encode/decode round trip; the brush's falloff and stroke force; the runner's fixed-step
   accumulator and every stop condition (NFR-10) with a fake scheduler.
5. `features/mjify/idle/__tests__/controller.test.ts` (main suite, fake timers, fake engine): every transition in 8.1,
   cancellation at each await point, failure counting, teardown events.
6. `testing/e2e/mjify-app.mjs` and `testing/e2e/mjify-idle.mjs` (Playwright against a running app; run by hand and
   before release, like `steel-rest.mjs`): the app flow (load, play, reverse, new image through to a finished preset,
   the GIF download is a valid 400x400 GIF of 140 frames, draw mode paints, persistence across reload) and the takeover
   (NFR-2, appears after 10 s, the first overlay frame differs from a screenshot of the page by a mean absolute
   difference of at most 6 / 255, the overlay is opaque and its settled picture differs from the page (a pale page moves
   little: about 6 / 255 on `/help`, so the bound is relative to the first frame), settles and stops its frames, input
   restores within NFR-9, nothing left behind (canvas, WebGL context, the capture library's hidden iframe), an
   interrupted preparation does not prevent the next takeover, no CSP violation, suppressed under each FR-I8 condition
   it can simulate; the capture sits where the page is, a cross-origin picture is drawn from the image proxy, a sticky
   layer under the page's content is drawn under it, and the held first frame on `/roadmap` scrolled 1500 px differs
   from the page by at most 2.0 / 255; and, in a browser started with `--force-device-scale-factor=2` at a 390 x 844
   window, the held first frame on `/rmh-cars` and `/homes` differs from the page by at most 1.0 / 255, a bar stuck to
   the window's bottom and a banner fixed there are not drawn in the square of a scrolled page, and a file field's
   styled button shows the page's colour; and, started with `--force-device-scale-factor=3` at the same window, the held
   first frame differs from the page by at most 1.5 on `/adaptive-intelligence/simulations` scrolled 2900 px and 0.4 on
   `/deeplink/co-scientist` scrolled 5870 px, and no more than 100 pixels differ around each part of a fixture: boxes
   with a 1.5 px border, a table with collapsed borders whose first row is above the square, 192 lines of a numeric line
   height, a fixed box at a fraction of a pixel under a transform that moves nothing, the rule a fixed box above the
   square hangs into it, the end of a box over 4000 px long, with a band held from that end, that lies on the middle of
   a device pixel, and a generated box with a background image that a box above the square, inside one that clips
   sideways, carries into it, and a tick box ticked, an option chosen and a text area filled in since the page was made,
   with a time field shaped as the site's, and a box with a depth that moves nothing in its plane under a margin that
   collapsed out of the box above it, a strip that scrolls sideways with its content at its foot and a scrollbar that
   takes no room on the page, and a table with collapsed borders whose head, out of the square, has a wider rule than
   its rows, over a group of rows out of the square too, a heading out of the square whose rule under its text has a top
   margin, over a box in the square, a strip panned sideways whose content is an `svg`, and a box at a fraction of a
   pixel that an animation grew and left at `scale: 1`, with a box inside it. Each of those faults, put back, moves 144
   pixels or more (the animated box 240, the generated box's size in the sheet 246, the ledger's head 1080, the time
   field 1295, the strip's scrollbar 3600, the fields' state 4807, the heading's rule 6300, the text area 7662, the
   panned strip 25200 and the depth 17280); `/homes/rent-split` at the top differs by at most 0.5 (2.4 with its
   `optional` faces embedded as they are); and the held first frame of a second takeover on `/rmh-research/authors`,
   2972 px down from the first, differs from the page by at most 1.0, where fonts kept from the first capture alone gave
   4.6).

Existing gates touched: `raf-loop-allowlist` (one entry: `features/mjify/engine/sim-runner.ts`; no other file of the
feature may contain the word outside a comment), `catalog-contract` snapshot, `feature-manifests`,
`image-manifest-entry-cost` (the games folder cap), the device-data registry (`lib/device-data/registry.ts`: the
IndexedDB database and the two keys), the z-index token list, the bundle budget, the i18n namespace registry, and the
generated site reference (`pnpm docs:site`).

## 12. Acceptance criteria

Build

- AC-B1. Editing any file under `features/mjify/core/` without rebuilding fails `core-freshness.test.ts`.
- AC-B2. `pnpm typecheck`, `pnpm lint`, `pnpm check:consistency --base main` pass; `pnpm build` succeeds.

Solver

- AC-S1. For five seeded 128x128 fixtures the fast solver returns a permutation, deterministically (same bytes on two
  runs).
- AC-S2. Total cost after solving is lower than the identity assignment's by at least 20 % on each fixture.
- AC-S3. Cost at 32 swaps per pixel is within 1 % of cost at 128; at 12 within 3 % (measured in review: 0.2 % and 0.8
  %).
- AC-S4. With a deadline (a fixed generation budget of 20) the result is still a permutation.

App

- AC-A1. `/mjify` server-renders its title, description and controls; the stage animates a preset within 1 s of the
  engine loading; no console errors.
- AC-A2. Every row of section 6 can be exercised by hand and by the e2e script.
- AC-A3. A new 128 grid image with the fast algorithm finishes in under 5 s on the reference container, shows a changing
  preview meanwhile, and Cancel returns to the previous preset within 200 ms.
- AC-A4. The saved GIF opens in a browser, is 400x400, has 140 frames (or fewer only when over 10 MB), loops.
- AC-A5. Presets created by the visitor survive a reload; deleting one removes it from IndexedDB.
- AC-A6. Day and Night, 390 px and 1280 px, and Arabic all lay out without overflow.

Takeover

- AC-I1. Nothing happens before 10 s without input; pointer movement, a key press, a wheel tick, a touch or a scroll
  each restart the count.
- AC-I2. At 10 s the centered square begins to morph, starting from an image of the page (fidelity bound in 11.5).
- AC-I3. Input at any point restores the page within 700 ms and leaves no canvas, no WebGL context and no frame loop.
- AC-I4. The takeover does not occur under any FR-I8 condition, on a suppressed path, or on a page outside the shell
  that is not in a still section.
- AC-I5. Clicking a link while the overlay is up follows the link (the click is not swallowed).
- AC-I6. NFR-1 and NFR-2 hold.

## 13. Risks

- Capture fidelity varies by page (web fonts, canvases, sticky chrome). Mitigation: cross-fade, failure counter,
  conservative limits; the fidelity bound is asserted on a fixture, not on every page.
- Capture is the one piece that blocks the page thread for a noticeable moment (hundreds of milliseconds), by design
  only after eight seconds without input. The node cap bounds it.
- Safari: SVG `foreignObject` drawn to a canvas has tainted it in old versions; that path returns null (FR-I10).
- The optimal solver at 256 is hours. It is offered because obamify offers it; the dialog says so and Cancel works.

## 14. Calls the architect made (not the owner's words)

`/mjify` under the site shell rather than full-screen (a titled page: no section-10 recipe of the Steel plan fits a
stage with controls, so it takes that plan's X2 default); built-in presets from the site's own game art; built-ins not
deletable; drawing mode included on the web; 32 swaps per pixel; the depth-cone renderer and CPU GIF rasterizer; the
takeover's page-fragment blend, its 8 s preparation lead, its suppression rules and its switch on `/mjify`; committing
the built WASM; the default target and its weights are 128 px because the supplied picture is (obamify ships 256 px, so
a 192 or 256 grid upsamples the face); transparent source pixels are read as stored (usually black), as obamify does;
images are resampled with our own Lanczos-3 so built-in and visitor presets are computed the same way; leaving drawing
mode returns to the previous preset (obamify: the first); the GIF dialog has a progress bar (obamify: text only); the
name field takes 32 characters (the default name is cut at 20, as in obamify); the takeover is skipped in landscape on
iOS Safari; the takeover runs over the home page's 3D view through a redraw hook in `lib/render/canvas-redraw.ts`; the
first-use accent is the page's primary button changing places (no glow); `Use Marlon Jack` in the dialog (obamify has no
way back from a custom target); a typed name survives a change of source image; the focus rules in NFR-12. From the
owner's follow-up of 2026-12-06 (the takeover in an unfocused window, the shift at the start and end, blank pictures on
News): losing focus neither stops the takeover nor counts as input, while regaining focus and the tab becoming visible
again do count; cross-origin pictures go through the site's image proxy, at most 12 per capture with a 1.2 s deadline;
whole boxes, margin pins and embedding the fonts of every kept box as the way to keep the clone aligned (rather than
laying the clone out a second time to measure it). From the owner's second follow-up ("anywhere there's a static page",
not the games themselves): outside the shell the takeover runs on the games and apps catalog (`/games`), the venture
sites (`/rmh-capital`, `/rmh-cars`, `/rmh-datacenter`, `/rmh-research`, `/rmh-pmc`), RMH Med Schools' document pages
(`/med`), `/design`, `/black-lives-matter` and `/rmhcode`, and is refused on their live tools and sign-in steps
(`/rmh-cars/drive`, `/rmh-cars/ride`, `/med/ask`, `/med/live`, `/med/practice`, `/rmhcode/auth`); inside the shell the
Lights Out boards and `/canvas` are out as a game and a live tool; a page outside the shell is out unless listed, so
every game, the app shells that need sign-in (RMHbox, RMHType, RMHStudy, RMHTube, RMHMusic), `/strategies`, `/tf2`,
`/daily`, `/sohumtracker`, `/login`, `/reset-password`, `/embed` and `/sohumbum` stay out; whether the page paints over
a layer is settled by the browser's hit test (3 x 3 samples, majority) rather than by `z-index`; each capture image is
drawn twice, 20 ms apart, so that its embedded fonts have applied; a font face the page did not apply is kept in the
capture as a face that cannot load, so text falls back as it does on the page; drop capitals and shared SVG gradients
are copied into the capture rather than left as known limits. From the owner's third follow-up of 2026-12-07 (no
takeover on the venture and service pages; the capture far off on RMH Cars and Homes): every site the Ventures and
Services hubs link to takes part (`/adaptive-intelligence`, `/deeplink`, `/elections`, `/rmh-fashion`, `/rebar-rutabaga`
and `/rmhladder` joined the list, with `/rmh-fashion/studio` refused as a live tool), including the ones that draw a
canvas continuously, whose canvases register a redraw; a backdrop video (muted, looping, no controls) no longer holds
the takeover back, so RMH PMC takes part while its film plays; a tilted box that passes behind the viewer's eye is drawn
as a picture of its part in front, rather than refusing the view (RMH Capital's ceiling is in every one of its heroes,
so the site had no takeover at the top of any page); auto margins are carried into the clone; the hit tests see through
`pointer-events: none`; and the deviation of the capture from the page is measured on every route that takes part, at
several window sizes, before a change to the capture ships. From that measurement: moved boxes keep their margin pins, a
table's clone has no set height, a turned-away face is hidden, a box whose child reaches the square is not pruned, a
plate's boxes are painted over the layers under the page, a canvas over earlier paint is not a plate, custom properties
are left out of the clones, and a capture has a deadline. The two hubs themselves (`/ventures`, `/services`) are static
documents and still have no takeover on a direct load (FR-I7).

## 15. Site rules this feature amends

The Steel plan (`docs/plans/2026-11-11-steel-design-implementation.md`) says nothing moves at rest (R5) and the site
tier creates one WebGL context and no worker (B3). The owner asked for this feature on 2026-12-06 in these words: "When
the user is idle for 10 seconds ... the center of the screen will marlonjackify at a medium pace", and for an app with
"all the same features as the obamify project". That request is recorded in the Steel plan as an owner amendment
(section "MJify"), scoped to `features/mjify/`: the takeover may run a frame loop, one extra WebGL context and one
worker from 8 s of idleness until input returns; `/mjify` may run them while a morph plays. Everything else in R5 and B3
holds: nothing of this feature runs on a page at rest before 8 s without input, every loop ends, and both honor Still
motion and reduced motion (the takeover does not run; `/mjify` shows the finished picture and plays only when asked).
