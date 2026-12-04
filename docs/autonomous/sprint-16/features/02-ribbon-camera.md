# 02 — The ribbon and the camera

Surface: every flyover surface. Wave 1 (slot B). No namespace (no strings). Depends on Wave 0 (`types.ts`,
`constants.ts`, `curves.ts`). Pure geometry and the two drivers; no schema, no endpoint.

## User story

As a member scrolling the feed in the flyover, I want the page I have read to lie back and curl up into a wall behind
me while the post I am reading faces me, and the whole scene to move with my scroll as one thing with no shake, so the
flyover feels like flying over a real object rather than a picture of one.

## Requirements elicitation

- **What exists (verified):** Wave 0's `lib/flyover/geometry.ts` exports `flatGeometry` (identity matrices: the flat
  page) bound as `geometry`; `lib/flyover/curves.ts` has `easeInOutCubic`, `easeOutCubic`, `remap`, `rise`, `fade`,
  `expCurl`. The constants (`FOLD_DEG`, `SHARPNESS`, `PITCH_FLAT`, `PITCH_SET`, `FOV_FLAT`, `FOV_SET`, `CAM_HEIGHT`,
  `FOCUS`, `READ_HALF`, `READ_LIFT_DEG`, `SEGMENTS`, `WINDOW_ABOVE`, `WINDOW_BELOW`, `BEND_SPAN`, `SCROLL_SAMPLES`) are
  in `lib/flyover/constants.ts`. The scheduler (01) calls the driver's write phase.
- **Reference (traced):** REF-F14 (the strip: page width, 5 H of geometry, 64 segments, exponential curl to ~80° facing
  the camera), F15 (camera: perspective, pitch −90° → −30°, fov 50° → 45°, focus row at the viewport centre, following
  the scroll), F49 (resize), F50 (phones render the same scene), N03 (geometry for the window only), N05; analysis
  §3.1–3.3, §3.5 (z-order).
- **Owner decisions:** O-16-4 (motion may run to the reference's values), O-16-5 (CSS 3D on the real DOM, no GPU
  context), O-16-8 (hit testing and focus keep working: they do natively on transformed elements).
- **Decisions:**
  - **Read content lies behind.** The stills show ruler readings growing down the screen and the page top as the far
    curled wall: the part of the page already read recedes up the screen and curls into a wall facing the camera; the
    part still to come runs toward the reader at the bottom. `angle(s)` in plan §The ribbon and the camera.
  - **The reading lift** (ours): a raised-cosine bump of half-width `READ_HALF·H` at the focus row tilts the sheet up
    by up to `READ_LIFT_DEG` (34°) toward the camera, so the post at the reading row is foreshortened by at most 18 %
    (`READ_MIN_SCALE` 0.82, both axes, at 1280×800 and 390×844). The reference reads at a 30° grazing angle (a 50 %
    vertical squash); that suits a showpiece page, not a feed people read for minutes. It is geometry, so it costs
    nothing and moves with the scroll.
  - **Rigid planes on a smooth curve.** Each content row is one rigid plane tangent to the curve at its anchor's
    centre; a row taller than the local radius of curvature lifts off the sheet at its ends, which reads as a slab and
    is drawn as one by 07. The sheet itself is 64 tiles over the window (05 draws them).
  - **Perspective in every matrix** (plan): no ancestor gets `perspective` or `preserve-3d`, so nothing about the
    flat page's stacking or overflow changes, and a plane inside a `translateY` wrapper (the virtualiser) projects
    correctly.
  - **Two drivers, one function.** The ScrollDriver hands the compositor per-plane keyframes on the document's
    `ScrollTimeline` (Chrome ≥ 115, Safari ≥ 26), so the scene moves in the same frame as the scroll with no main
    thread; the FrameDriver writes from the scheduler (Firefox, transitions, the game). Both call `planeMatrix`.
  - **Phones:** `FOLD_DEG_PHONE` 62°, `SHARPNESS_PHONE` 5.2, focus at 0.45 H (Q8: a gentler bend; the strip is narrow
    and the wall would otherwise eat the screen).

## Functional requirements

- FR-1 `lib/flyover/geometry.ts` replaces the stub binding with `ribbonGeometry: Geometry`:
  - `camera(vp, progress)`: `progress` 0 → identical to the flat page (pitch −90°, fov 50°, distance `(H/2)/tan(25°)`,
    every `planeMatrix` the identity to within 1e-6 px); 1 → settled (pitch −30.2°, fov 45°, height 1.015 H, the
    pitched distance); in between, `easeInOutCubic(progress)` interpolation of pitch, fov and distance (REF-F10's `e`).
  - `ribbonAt(y, cam, vp)`: the sheet's world position and slope at document row `y`, by integrating `angle(s)` from
    the focus row (closed form for the exponential, a 64-step sum for the bump, cached per frame).
  - `project(x, y, lift, cam, vp)`: a document point raised `lift` px along the sheet's normal, to viewport px, with
    depth, scale and visibility (behind the camera or beyond the far plane is invisible).
  - `planeMatrix(rect, pose, cam, vp)`: the `matrix3d` of plan §The ribbon and the camera, including `pose.lift`
    (along the normal), `pose.stand` (about the plane's base edge, 0 lying, π/2 standing), `pose.yaw` (about the
    normal) and `pose.raise` (0..1 toward facing the camera, up to `RAISE_DEG`), written with six significant digits.
- FR-2 `lib/flyover/drivers.ts`: `supportsScrollDriver()` (feature-detects `ScrollTimeline` and WAAPI `rangeStart`
  with px), `createScrollDriver()` and `createFrameDriver()`, each with `pose(planes, cam, vp)`, `invalidate()` (rebuild
  keyframes after a layout change), `setRaise(plane, raise)` (a `composite: 'add'` animation, 12 uses it), `release(plane)`
  (cancel and clear) and `dispose()`. The ScrollDriver samples `SCROLL_SAMPLES` offsets across each plane's window,
  rebuilds only on `invalidate`, and falls back to the FrameDriver for a plane when its keyframes cannot be built.
- FR-3 Integration with 01: the engine asks `drivers.ts` for the best driver at start; while `progress < 1` (a
  transition) or the state is `paused` it uses the FrameDriver for every plane, and hands back to the ScrollDriver at
  `progress === 1`.
- FR-3a **Off stage** (V-1, plan §The ribbon and the camera): `planeMatrix` returns the off-stage translation for a
  plane with any corner at `w ≤ NEAR_W` or projected more than one viewport below the bottom edge; the ScrollDriver
  writes the boundary as a step (two keyframes at one offset). An off-stage plane keeps its tab stop and its place in
  the accessibility tree; 12's focus raise overrides it.
- FR-4 RTL: the curl is vertical, so nothing mirrors; `vp.rtl` only flips margin-side helpers (`sideOf(x)`).
- FR-5 Resize and DPR change: the camera and every keyframe are rebuilt on the next frame (REF-F49).

## Non-functional requirements

- **Exactness:** at `progress` 0 every matrix is the identity (the flat page pixel for pixel; `--compare-off` passes
  with the engine on and progress held at 0).
- **Legibility:** at `progress` 1 the plane at the focus row has horizontal and vertical projected scale ≥ 0.82 at
  1280×800 and 390×844 (a test computes it).
- **Continuity:** for any two consecutive rows, the gap **or overlap** between the projected bottom edge of one and the
  top edge of the next is under 2 px at the focus row and under 6 px anywhere in the window for rows ≤ 0.3 H tall
  (an overlap would put one row's face over the next one's text; faces are opaque, V-18, but rows must still not eat
  each other's lines).
- **No shake:** on the ScrollDriver, the main thread does no work while scrolling at a constant layout; on the
  FrameDriver, poses for a frame are written in the scroll event's frame (no one-frame lag beyond the compositor's).
- **Cost:** `planeMatrix` ≤ 2 µs per call on the harness machine; keyframe rebuild for 40 planes ≤ 6 ms.
- **Pure:** `geometry.ts` touches no DOM (tested in node).

## Testing requirements

- Product suite `lib/flyover/__tests__/geometry.product.test.ts`: identity at progress 0; the curl's angle at the far
  end ≥ 78° and facing the camera within 10°; monotone depth up the page; the reading-lift scale bound; continuity;
  phone constants; `project` agrees with `planeMatrix` applied to the same corner (to 0.5 px); behind-camera
  invisibility.
- Product suite `lib/flyover/__tests__/drivers.product.test.ts`: both drivers produce the same matrices at the same
  scroll offsets (sampled, interpolation error ≤ 1 px for 24 samples); raise composition order; release restores;
  the off-stage rule (no matrix ever has `w ≤ 0` at a corner; an off-stage plane's matrix is a pure translation).
- Browser (`--case ribbon-camera`, `/?flyover=on` with 01 merged): screenshots settled at the top, at 1500 px and at
  4000 px, Day and Night, 390 and 1280, `ar`; frame times during a scripted 4000 px scroll on Chrome (ScrollDriver)
  and WebKit (ScrollDriver) and Firefox if available (FrameDriver), p95 ≤ 16.7 ms at 1280 and ≤ 20 ms at 390;
  `elementFromPoint` at five points of a posed row returns that row's element (native hit testing), and a link in it
  is clicked through `page.mouse.click` at its projected centre; midway between ScrollDriver keyframes the rendered
  corners (read with `getBoxQuads` where available, else `getBoundingClientRect`) agree with `planeMatrix` to 1 px (the
  browser interpolates `matrix3d` by decomposition); no posed row is drawn torn or mirrored at the bottom edge (the
  off-stage rule), checked by screenshot at 390 and 1280 while scrolled 1500 px.

## Acceptance criteria

- [ ] The settled scene matches the plan's shape: read content lies back and curls into a far wall; the post at the
      reading row faces the reader and is legible.
- [ ] At progress 0 the page is the flat page pixel for pixel.
- [ ] Scrolling on Chrome and Safari runs on the compositor with no main-thread frames.
- [ ] Clicking, hovering and selecting text on a posed row works at its drawn position.

## Out of scope

The transition timeline (04), raise sources (12), drawing the sheet (05), adaptive driver choice (25).
