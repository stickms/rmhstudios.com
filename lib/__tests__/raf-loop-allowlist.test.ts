import { describe, it, expect } from 'vitest';
import { readFileSync, readdirSync } from 'node:fs';
import { join, posix } from 'node:path';

/**
 * §17.3 — "animations always end": a `requestAnimationFrame` file allowlist so a
 * NEW unbounded rAF loop cannot land silently.
 *
 * Every rAF loop in the repo must have a provable settle/stop condition — the
 * §16.4 idle-at-rest pattern for the shared motion tier (samplers idle when
 * nothing animates), or an unmount `cancelAnimationFrame` for the self-contained
 * games/apps (their loops run only while the game is mounted/active).
 *
 * Two standards. Steel R5 ("nothing moves at rest") made the first the rule and the second an exception; the owner
 * retired R5 on 2026-12-06, so a designed ambient motion may take the second, with its cost stated
 * (docs/design-sources.md SR3). A loop that spins while nothing moves or nobody can see it is still refused.
 *   - IDLE-AT-REST — a loop that answers input stops when the response ends.
 *   - IDLE-WHEN-UNSEEN — a loop that moves by itself stops when the tab is hidden or unfocused, when it is off
 *     screen, and under Still. Three files take it today. The second is the RMH PMC microsite's WebGL mount
 *     (`components/rmh-pmc/motion/webgl/mount.ts`, owner's call for the 2026-12-05 award pass): see its ALLOW entry.
 *     The third is its copy in the venture microsites' effects kit (`components/venture-fx/webgl/mount.ts`, the
 *     same owner request for the ten venture sites, 2026-12-06), which also rests when its effect does.
 *     Explore's nebula (`components/explore/nebula/engine.ts`, the
     owner's request of 2026-12-14) turns its orbits on a 30 Hz tick with the same ones.
 *     The first is the chrome globe's idle drift (`lib/globe/view.ts`):
 *     a 15 Hz tick (7 on handhelds) that stops when the tab is hidden or unfocused, the globe is off screen, or
 *     motion is Still (Steel G5a, bounded by `testing/e2e/site-rest.mjs`). This test
 * enumerates every source that calls `requestAnimationFrame` and asserts the set
 * exactly matches {@link ALLOW}. When it fails:
 *   - a NEW file appears → prove it has a settle/stop condition (idle-at-rest for
 *     the design tier, unmount cancel for a game), THEN add it here. Never add a
 *     file that spins a rAF loop forever while the page is at rest.
 *   - a listed file no longer uses rAF → remove it from the list (keep it honest).
 *
 * The shared MOTION-TIER files below are the freeze-relevant ones; each is
 * verified idle-at-rest / one-shot:
 *   - components/ui/tabs.tsx   — one-shot rAF to move focus after a tab key, and one per selection change to measure
 *                                the new tab and start the glide (the glide itself is WAAPI, on the compositor).
 *   - components/ui/use-tab-glide.tsx — the same one-shot rAF per selection change, for strips that are not `Tabs`.
 *   - (`useLiquidBackground.ts`, `useGlassLight.ts`, `useCardSheen.ts` and
 *     `useParallax.ts` were here; all are deleted (§5.1.1). So was
 *                                       `lib/glass-lens.ts`, whose rAF belonged to
 *                                       a generator with no caller.
 *   - components/ui/use-popper.ts — one re-place THROTTLE for the hover card and
 *                                       the select list: it coalesces a scroll/resize
 *                                       burst into one frame, never schedules from
 *                                       inside its own callback, and cancels the
 *                                       pending frame in cleanup (it only runs while
 *                                       the panel is open).
 *   - components/ui/anchored-menu.tsx — two one-shots, no loop: the same
 *                                       move-focus-after-open frame as a menu,
 *                                       and a re-anchor THROTTLE that coalesces a
 *                                       scroll/resize burst into one frame (the
 *                                       handler no-ops while a frame is already
 *                                       pending and never schedules from inside
 *                                       its own callback). Both are cancelled in
 *                                       cleanup, and both effects only run while
 *                                       the menu is open — a page at rest has
 *                                       neither.
 *   - hooks/fluid-drag-settle.ts      — the settle spring behind `useFluidDrag`: a frame is requested only
 *                                       between a release and the spring arriving, `cancel()` / `dispose()`
 *                                       cancel it, and nothing is scheduled at rest.
 *   - components/rideshare/cars/LiquidCarStage.tsx — the RMH family of cars'
 *                                       turntable. Idle-at-rest by construction
 *                                       and NOT bounded by mount, which matters
 *                                       because unlike the globe it sits on a
 *                                       content page you might read for a
 *                                       minute: the scene's `frame()` returns
 *                                       false the instant the throw has settled,
 *                                       the wobble has died and the last ripple
 *                                       has expired, and the loop is not
 *                                       rescheduled. Drag, poke, a body swap, a
 *                                       resize and a theme change each start it
 *                                       again. There is deliberately no idle
 *                                       spin, so a car nobody is touching runs
 *                                       no loop at all; an IntersectionObserver
 *                                       stops it off-screen on top of that, and
 *                                       the effect cancels the pending frame on
 *                                       unmount.
 *   - components/rmhfashion/site/useBeam.ts and CollectionsPage.tsx — RMH Fashion's index spotlight and plan
 *                                       scrub. Neither is a loop: each coalesces scroll/pointer events into one
 *                                       frame (`if (!raf) raf = requestAnimationFrame(...)`), so nothing runs
 *                                       between events, and the effect cancels the pending frame on unmount.
 *                                       Neither attaches under reduced motion.
 *   - components/rmhfashion/site/LookbookPage.tsx and StudioPage.tsx — RMH Fashion's loupe and the studio's
 *                                       dimension lines. Neither is a loop: the loupe reads the plate under the
 *                                       pointer once per frame while the pointer moves (cancelling the pending
 *                                       frame first, and on unmount), and the studio coalesces scroll and resize
 *                                       into one measure of the stage's rectangle (`if (!raf) raf = ...`),
 *                                       cancelled on unmount. Nothing runs between events.
 *   - components/rmhfashion/FashionStage.tsx — RMH Fashion's figure turntable.
 *                                       The same construction as the car stage
 *                                       above and idle-at-rest for the same
 *                                       reason: `frame()` returns false once the
 *                                       throw has settled, the sway has died and
 *                                       the last ripple has expired, and the
 *                                       loop is not rescheduled. Dressing,
 *                                       dyeing, a figure slider, a drag, a poke
 *                                       and a theme change each start it again.
 *                                       There is no idle spin, so a dressed
 *                                       figure nobody is touching runs no loop;
 *                                       an IntersectionObserver stops it
 *                                       off-screen, and the effect cancels the
 *                                       pending frame on unmount.
 *   - components/temple-of-joy/TempleGlobes.tsx — the temple's globe field: the
 *                                       spin/ripple/wobble loop for one to eight
 *                                       liquid globes. Bounded by MOUNT, like the
 *                                       navigation globe's and like the game's own
 *                                       tick: the temple renders it only while the
 *                                       game is open and the effect cancels the
 *                                       frame on unmount, so a page at rest has no
 *                                       loop. While it runs it writes only
 *                                       transform/opacity/custom properties and
 *                                       strokes one canvas, and reads no layout.
 *   - app/routes/_site/library/index.tsx — one-shot rAF that starts the
 *                                       scroll-settle glide after a category
 *                                       switch; cancelled in cleanup and on the
 *                                       next switch.
 *   - features/laundry-sort/ui/hud/HudReadout.tsx — writes score/clock/combo to its
 *                                       own text nodes instead of re-rendering the
 *                                       overlay 60× a second. Starts only while a
 *                                       round is running and cancels on unmount and
 *                                       whenever the round stops.
 *   - hooks/useDeviceAttitude.ts      — gyroscope lerp: a frame is scheduled only
 *                                       while the smoothed rotation is still short
 *                                       of the latest sensor reading, and the loop
 *                                       stops the frame it arrives; the effect
 *                                       cancels it when motion is switched off,
 *                                       when the sensor is absent, and on unmount.
 *   - hooks/useSpatialParallax.ts     — pointer-event throttle; cancels on unmount.
 *   - hooks/useScrollRestoration.ts, hooks/useCelebration.ts,
 *     components/ui/AnimatedCount.tsx,
 *     components/ui/TwemojiProvider.tsx — one-shot / self-terminating.
 * Everything else is a self-contained game/app or media widget whose loop is
 * bounded by mount lifetime (unmount cancels the rAF).
 */

const ROOT = process.cwd();
const SCAN_DIRS = ['components', 'app', 'hooks', 'lib', 'stores', 'features'];

/** Files permitted to call requestAnimationFrame (see the doc block above). */
const ALLOW = new Set<string>([
  // Home's hero laptop (Orbit, 2026-12-14): not a loop. laptop-scene.ts renders ON DEMAND: one frame per change of
  // pointer, size, theme or screen, none while the object is off screen or the tab is hidden, a single frame under
  // Still, and `dispose()` cancels the pending one. The one run of frames is the lid's opening on arrival, bounded to
  // 1.4s: each of its frames asks for the next until the lid is open, then none. Cost stated in its header.
  'components/home/laptop-scene.ts',
  // RMH Research's landing room (the silo, 2026-12-17): idle-when-unseen. Frames are asked for only while something
  // moves. The loop stops when the tab is hidden, when the canvas is off screen (`setVisible(false)`), on context
  // loss and on dispose, and under the Still setting it draws one frame per change and none at rest. With motion on,
  // the slow turn of the room is the one thing that moves at rest, held to about 30 frames a second. Cost stated in
  // its header.
  'components/rmh-research/silo/silo-scene.ts',
  // The library's closing flights (Orbit, 2026-12-14): `findOnShelf` is not a loop. It runs only after a book or album
  // close navigates back to the shelf, asks for one frame at a time until the target cover has held the same rect for
  // three frames, and stops for good by 1.6s whatever happens. Nothing is requested at rest or under Still (the close
  // flights return before calling it).
  'components/library/flight-kit.ts',
  // Altair co-op match: the draw loop is cancelled in the effect cleanup (unmount); it only draws.
  'features/altair/ui/multiplayer/MultiplayerGameScreen.tsx',
  // RMH Med Schools charts (owner O7, 2026-11-23): the y-scale tween when a toggle, program or source changes the
  // scale. Not a loop and not idle: nothing is requested until the target scale differs, ONE frame is requested at a
  // time, the frame that reaches 280 ms (inside R5's 360) requests no successor, and the hook's cleanup cancels the
  // pending frame on unmount. The Still setting skips it entirely (M7). Settle proven in
  // features/medschools/ui/charts/tween.test.ts ("then requests no further frame"). The server render and the first
  // client render never animate.
  'features/medschools/ui/charts/useTween.ts',
  // Altair main-menu backdrop (pixel-art corridor). Bounded by MOUNT and by visibility: the effect
  // cancels the frame on unmount, a hidden tab cancels it and `visibilitychange` restarts it, and it
  // is capped at 30 fps with a fixed-size buffer (no per-frame canvas reallocation).
  'features/altair/ui/menu/MenuBackdrop.tsx',
  // Kowloon Knockout main-menu backdrop (pixel-art street). Same bounds as the Altair one: the effect
  // cancels the frame on unmount, a hidden tab cancels it and `visibilitychange` restarts it, Jelly
  // motion Still draws one frame and stops (a MutationObserver restarts it), and it is capped at 30 fps
  // (15 on the Low graphics preference) with a fixed-size buffer (no per-frame canvas reallocation).
  'components/kowloon-knockout/MenuBackdrop.tsx',
  // RMH Music's paper backdrop (notes drifting on staff paper). Same bounds as the Kowloon one: the
  // effect cancels the frame on unmount, a hidden tab cancels it and `visibilitychange` restarts it,
  // the band scrolling out of view stops it (IntersectionObserver), Jelly motion Still draws one
  // frame and stops (a MutationObserver restarts it), and it is capped at 30 fps (15 on handhelds and
  // low-end devices) with a buffer sized per layout (no per-frame canvas reallocation).
  'components/rmhmusic/learn/PaperBackdrop.tsx',
  // The chrome renderer's frame source (Steel 4.3, V9). Not a loop: input requests ONE
  // coalesced frame; a frame asks for the next only while a thumb's `--c` is mid-fade
  // or a declared transition (the globe opening) is running. Settle proven in
  // lib/chrome/__tests__/chrome.test.ts ("leaves no frame pending once input stops").
  'lib/chrome/index.ts',
  // The globe's body (owner, 2026-11-12: the chrome globe keeps the liquid globe's physics and rotation). The loop
  // SLEEPS when nothing moves: a press, a scroll kick, a keyboard focus or the menu opening wakes it and it runs until
  // lib/globe/engine.ts reports rest. The idle drift advances on a 15 Hz timer (7 on handhelds), one frame per tick,
  // and not at all while the tab is hidden or unfocused, the ball is off screen, or motion is Still / reduced.
  // Rest is proven in lib/globe/__tests__/engine.test.ts.
  'lib/globe/view.ts',
  // Explore's nebula (owner, 2026-12-14: "a full-screen 'nebula' experience [...] that react and scroll", with a
  // supernova opening and a black-hole closing). Its loop runs in a worker that owns the canvas (2026-12-15), on the
  // worker's own frame clock, so the page's work cannot drop its frames; the rules are the same. IDLE-AT-REST through the opening, the closing, a scroll, the pointer's
  // linger and a lit planet's change; between those its orbits turn on a 30 Hz timer, one frame per tick, and not at all
  // while the tab is hidden or unfocused, the stage is off screen, or motion is Still / reduced / a low-end device (one
  // still picture then, redrawn only on a resize or a lit planet). Its cost is stated in the file.
  'components/explore/nebula/engine.ts',
  // The TF2 HUD editor's preview canvas. Not a loop: it requests ONE frame per
  // change (scene, zoom, selection) to coalesce redraws, and the effect's cleanup
  // cancels any pending frame on re-run and on unmount. Nothing is scheduled at rest.
  'components/tf2-hud/Preview.tsx',
  // RMexcHange's stream batcher (features/rmexchange/engine/frame-batch.ts). Not a loop: a stream message arriving
  // requests ONE frame (unless one is pending) that runs the queued handlers together, so a 250 ms tick is one
  // React commit instead of one per WebSocket message. The callback schedules no successor; at rest (no messages)
  // nothing is pending. A timer flushes too when no frame comes (a hidden tab), and either cancels the other.
  'features/rmexchange/engine/frame-batch.ts',
  'app/routes/_site/library/index.tsx',
  'app/routes/rmhladder/pipeline.tsx',
  'components/assistant/ConciergePanel.tsx',
  'components/canvas/CanvasReplay.tsx', // P19 Z5: stops at the last pixel; cancelled on unmount/pause
  'features/cursed-logic/ui/MinigameOverlay.tsx',
  // GlobeSet's globe: the seven cards of the daily deal pinned to a sphere you
  // turn. Idle-at-rest, which is the standard this has to meet because /daily
  // is a game surface a player leaves open. A frame is scheduled only while a
  // finger is down, while the release is still coasting (the coast decays to a
  // hard REST_DEG_PER_S floor, then stops), while a focused card is gliding to
  // the front (which converges and clears its own target), or while the
  // gyroscope is live — and the sensor's own loop is the one in
  // `useDeviceAttitude`, already listed below. The effect that starts it
  // returns a teardown whose first statement is `cancelAnimationFrame`, so
  // switching to the flat board or leaving the page ends it.
  // Dunesday 7 desktop: the draggable soap-bubble physics (BubbleWorld) and the
  // wallpaper parallax throttle (`rafThrottle`, one-shot per pointer event). The
  // bubble loop is a self-contained toy like the games': it runs only while the
  // desktop (or the screen saver) is mounted, skips frames while
  // `document.hidden`, is never started under reduced motion, and is cancelled
  // on unmount. Transform-only, writes nothing to <html>.
  'components/dunesday/os/frame.ts',
  // R3F menu-backdrop cap: while a menu covers a `frameloop="demand"` scene it
  // invalidates on the vsync ticks `FrameCap` lets through. It runs only while
  // `fps` is non-null (a menu is open); the effect's teardown cancels it, and a
  // hidden tab runs no rAF callbacks.
  'components/render/FrameCap.tsx',
  'components/daily-puzzles/globeset/GlobeSetGlobe.tsx',
  // One-shot, not a loop: a single deferred frame that restores the caret after
  // a smart-paste rewrites the textarea value (B16). It schedules no successor,
  // so it settles by construction.
  'components/feed/ComposeBox.tsx',
  // One-shot, no loop: the search field's autofocus waits one frame (rAF →
  // setTimeout) so `focus()` reads the layout the frame already computed instead
  // of forcing one mid page switch; both handles are cancelled on unmount.
  'components/feed/ExploreColumn.tsx',
  'components/feed/GhostTextArea.tsx',
  'components/feed/HandleInput.tsx',
  'components/feed/MentionTextarea.tsx',
  // The ONE loop behind every canvas view on the site tier: the debt counter's
  // three spatial views (the 3D terrain, the 4D projection and the debt globe)
  // and the Rebar & Rutabaga menu globe. These are `_site` pages rather than
  // games, so it is held to the idle-at-rest standard and meets it three times
  // over: a frame is scheduled only while the canvas is intersecting AND the tab
  // is foreground AND either React says it is animating or the renderer's own
  // return value says it has not settled. That last channel is what lets a
  // thrown globe coast to a stop and a ripple finish travelling and then have
  // the loop STOP — states React never sees, because they are integrated in refs
  // inside the loop. Cancelled on unmount, on leaving the viewport, and on the
  // tab going to the background. A page parked on the analytics panel with
  // nothing moving schedules no frames at all.
  'hooks/useCanvasStage.ts',
  'features/slice-it/ui/GameCanvas.tsx',
  'features/slice-it/ui/HUD.tsx',
  // The music in the margins of a wide screen. Idle at rest: it only exists while
  // the playfield is locked to its ratio in landscape, it advances motion only while
  // there is sound, and once every bar, the thump and the sparks have settled it
  // stops asking for frames and polls on a 4 Hz TIMER for the music to return — a
  // paused run schedules no animation frames. Hidden tabs poll the same way. The
  // effect cancels the frame and the timer on unmount.
  'features/slice-it/ui/SideWaves.tsx',
  // Replay playback (R4). Idle at rest: the loop only exists while the replay
  // is *playing* — a paused or finished one paints once and schedules nothing —
  // and it stops itself at the end of the track. `cancelAnimationFrame` on
  // unmount and on every dependency change besides.
  'features/slice-it/ui/ReplayViewer.tsx',
  // Chart editor playtest (C1 phase 4). Idle at rest in the strongest sense:
  // the effect returns before creating a loop unless `playtesting` is true, so
  // an editor sitting open schedules no frames at all. It also stops itself
  // past the end of the song, and cancels on unmount.
  'features/slice-it/ui/editor/PlaytestControls.tsx',
  // Chart editor timeline. Dirty-flag gated — the loop schedules, but returns
  // immediately unless an edit, a seek or a zoom marked the canvas dirty, so a
  // still timeline does no work per frame. Cancels on unmount.
  //
  // This one is a scheduling-at-rest loop rather than a true idle one; it stays
  // because the alternative (re-arming rAF from every mutation site) puts the
  // scheduling decision in a dozen places instead of one.
  'features/slice-it/ui/editor/Timeline.tsx',
  'components/kowloon-knockout/arena/GameView.tsx',
  'features/laundry-sort/ui/hud/HudReadout.tsx',
  'components/library/AlbumUploader.tsx',
  'components/library/BookReader.tsx',
  'components/library/EpubReader.tsx',
  'components/library/LibraryReveal.tsx',
  'components/library/UploadModal.tsx',
  'components/neon-driftway/NeonDriftwayGame.tsx',
  // Keelsong: the game loop. Cancelled on unmount and while the tab is hidden; a paused solo game draws nothing.
  'features/keelsong/ui/KeelsongGame.tsx',
  'features/nightrail/ui/NightrailGame.tsx',
  'components/rideshare/cars/LiquidCarStage.tsx',
  'components/rmhfashion/FashionStage.tsx',
  // RMH Cars: one rAF-throttled scroll handler per scene, queued only while the scene is on screen and cancelled on unmount;
  // it writes CSS variables and idles at rest (no loop while nothing scrolls).
  'components/rmh-cars/HeritagePage.tsx',
  'components/rmh-cars/SafetyPage.tsx',
  'components/rmh-cars/motion/useWall.ts',
  // The page wipe: two one-shot frames after the new page commits, so the doors open on its first painted frame (no
  // loop; cancelled on cleanup).
  'components/rmh-cars/shared.tsx',
  // Rebar & Rutabaga index panorama: a bounded wake. Each load, pointer or key input runs the loop for 20 s at most
  // and then it stops; it never runs off screen or in a hidden tab, never starts under reduced motion, on low-end
  // devices or without WebGL (a still shows instead), and unmount cancels the frame and releases the context.
  'components/rebar-rutabaga/Panorama.tsx',
  // Rebar & Rutabaga maximalist redesign (owner, 2026-12-17: "a majority of the page should be moving at all times"):
  // the pages' one IDLE-WHEN-UNSEEN loop. It runs only while motion is not Still (and stops the moment Still is set,
  // via a MutationObserver), the tab is visible and its element intersects the viewport; at most 20 Hz on a weak
  // device; unmount cancels. Every redesigned page animates through it and calls no rAF of its own.
  'components/rebar-rutabaga/motion/useLiveLoop.ts',
  'components/rmhfashion/site/useBeam.ts',
  'components/rmhfashion/site/CollectionsPage.tsx',
  'components/rmhfashion/site/LookbookPage.tsx',
  'components/rmhfashion/site/StudioPage.tsx',
  // `components/rmh-capital/shared.tsx` came OUT on 2026-08-12: its rAF was the
  // deferred `querySelectorAll` inside `useReveal(key)`, and the reveal is now a
  // scroll-driven CSS animation with no JS at all.
  // See docs/archive/2026/performance-audit-2026-08-12.md §1.4.
  // `components/rmh-capital/ContactPage.tsx` came OUT on 2026-12-06 with the
  // Palazzo rewrite: the form moves focus to its status line with no frame wait.
  // `rmh-pmc/shared.tsx` and `rmh-pmc/mercury-renderer.ts` came OUT on 2026-12-05
  // with the Anduril-style rewrite (Decrypt and the liquid mercury are gone).
  // IDLE-WHEN-UNSEEN, not idle-at-rest: the RMH PMC award pass (2026-12-05) runs three WebGL moments (thermal
  // hero, Operations particles, closing tunnel) through this one mount. The owner asked for award-level motion on
  // this full-screen microsite and allowed design rules to bend for it; the thermal hero drifts while in view by
  // design. The loop starts only when the effect's host is within its IntersectionObserver margin AND the tab is
  // visible, stops on either change, never starts under reduced motion or without WebGL, and on unmount cancels
  // the frame, disposes every GPU resource and calls forceContextLoss().
  'components/rmh-pmc/motion/webgl/mount.ts',
  // SETTLES (no loop): RMH Datacenter's Index and Power pages read the scroll position once per frame, and only when a
  // scroll event asked (`if (!raf) raf = requestAnimationFrame(read)`); the read never reschedules itself, and unmount
  // removes the listener and cancels the pending frame. Nothing runs at rest. (2026-12-07)
  'components/rmh-datacenter/HomePage.tsx',
  'components/rmh-datacenter/PowerPage.tsx',
  // SETTLES: RMH Datacenter's Cooling thermal camera redraws for five seconds after a wake (a mode change, the pointer, a
  // resize), then stops on a still frame; it also stops while the canvas is off screen or the tab is hidden, never loops
  // under reduced motion (one frame per change), and on unmount cancels the frame and loses the context. (2026-12-07)
  'components/rmh-datacenter/cooling/thermal-effect.ts',
  // IDLE-WHEN-UNSEEN, and idle at rest where the effect allows it: the venture microsites' effects kit
  // (components/venture-fx, 2026-12-06), a copy of the RMH PMC mount above for the ten venture sites, under the same
  // owner request (award-level motion on full-screen microsites). The loop starts only when the effect's host is within
  // its IntersectionObserver margin AND the tab is visible, stops on either change, never starts under reduced motion or
  // without WebGL, and stops when the effect's frame() reports rest (the momentum field once everything sleeps; the
  // liquid reveal once its trail fades when drift is off), until pointer input wakes it. Unmount cancels the frame,
  // disposes every GPU resource and calls forceContextLoss().
  'components/venture-fx/webgl/mount.ts',
  // components/deeplink (2026-12-07, RMH Deeplink chunk 1). HeroRaster: the index's synthetic spike raster scrolls by
  // itself for a bounded travel (TRAVEL_S) and stops when it is off screen, the tab is hidden, or motion is reduced (one
  // painted frame); pointer input wakes a short redraw. Cost stated in the design record. GlossaryPage: one rAF per
  // scroll/IntersectionObserver batch to update the running head, never self-rescheduling.
  'components/deeplink/HeroRaster.tsx',
  // IDLE-WHEN-UNSEEN: the clinic walk's one loop (/deeplink/clinic) moves the words and asks its lazy three.js stage for a frame
  // (react-three-fiber, frameloop="demand", so the stage has no loop of its own). It runs only while the host is on screen, the
  // tab is visible and motion is not Still; once the walk settles it redraws only at the stage's capped idle rate (30 fps at
  // most, none on the lowest tier, where the loop stops until the next scroll); under Still, with no WebGL or on a weak device
  // there is no loop, one frame per settle.
  'components/deeplink/clinic/ClinicScene.tsx',
  'components/deeplink/pages/GlossaryPage.tsx',
  // RMH Ladder front (2026-12-07): three bounded tweens, none a loop. The board shuffle (flap.tsx) runs once for
  // about 1.6 s when the board first scrolls into view; the route marker (RouteDrawing.tsx) tweens 600 ms to the
  // station you scroll to; the specimen gauge (Specimen.tsx) tweens when its step changes. Each stops when its
  // progress reaches 1 (or when the tab is hidden), never starts under reduced or Still motion, and unmount cancels it.
  'components/rmhladder/front/RouteDrawing.tsx',
  'components/rmhladder/front/Specimen.tsx',
  'components/rmhladder/front/flap.tsx',
  'components/rmhcoins/PlinkoGame.tsx',
  // The stem's fit (2026-12-27): not a loop. One frame after the sidebar mounts or its page changes, which marks the
  // first fit done so later ones may move, cancelled on cleanup. The fit itself runs from observers.
  // Holds a move until the page has settled: stops after three steady frames, or 900ms at the most (LIMIT).
  'components/shell/calm.ts',
  'components/shell/use-stem-fit.ts',
  'components/site/LanguageSwitcher.tsx',
  'components/studio/arrangement/PlayheadCursor.tsx',
  'components/studio/mixer/VUMeter.tsx',
  'features/synapse-storm/ui/PuzzleCard.tsx',
  'components/temple-of-joy/TempleGlobes.tsx',
  'components/temple-of-joy/TempleOfJoyGame.tsx',
  // The headline joy/rate readouts write textContent on a frame loop
  // rather than re-rendering their subtree 60 times a second.
  'components/temple-of-joy/ui.tsx',
  'components/ui/AnimatedCount.tsx',
  'components/ui/TwemojiProvider.tsx',
  'components/ui/anchored-menu.tsx',
  'components/ui/tabs.tsx',
  // ONE-SHOT: one frame per selection change, to read the new tab's box after layout and start the WAAPI glide.
  'components/ui/use-tab-glide.tsx',
  'components/ui/use-popper.ts',
  // Explore's web (components/explore/web): IDLE-AT-REST. First sight, a resize, a change of DPR, the pointer moving
  // over the panel and a pointer or focus change in the hero schedule the loop, and so does a scroll event while the
  // sections' canvas is registered (a wide window with motion on, not iOS); a frame redraws only when the size, DPR,
  // layout, camera or lit hubs changed, and the loop stops 150 ms after the last event. Dragging a node of the hero
  // with the mouse (where motion is on) also keeps the loop running while the drag's spring simulation is awake; the
  // loop ends when the simulation sleeps, back at the layout. Unregistering the last canvas cancels the frame, ends any
  // drag and drops the scroll listener.
  'components/explore/web/stage.ts',
  'components/velum2099/game/main.ts',
  'features/void-breaker/ui/VoidBreakerGame.tsx',
  'hooks/fluid-drag-settle.ts',
  'hooks/useCelebration.ts',
  'hooks/useDeviceAttitude.ts',
  'hooks/useScrollRestoration.ts',
  'hooks/useSpatialParallax.ts',
  'features/altair/engine/engine/game-loop.ts',
  // Balatro: the render governor's frame sampler runs while the engine does and is cancelled in
  // stop(); the phone keyboard's key queue is a one-shot chain that ends when the queue is empty.
  'features/balatro/engine/runtime.ts',
  'features/balatro/engine/text-input.ts',
  'features/dream-rift/engine/net/session.ts',
  // MJify sim: runs only while a morph, a return or drawing mode is active; stops itself at rest or after
  // SIM_MAX_SECONDS.
  'features/mjify/engine/sim-runner.ts',
  // MJify's datamosh where it cannot run in its worker: one frame per animation frame in which a scroll event arrived; a
  // frame schedules no other, so nothing runs once the document stops scrolling. Also two one-shot frames that hold
  // the morph's canvas under the worker's first frame. (The worker, idle/mosh.worker.ts, is exempt as a worker.)
  'features/mjify/idle/overlay.ts',
  'lib/emoji/use-emoji-insert.ts',
  'lib/emoji/use-emoji-shortcodes.tsx',
  'lib/house-always-wins/engine/GameEngine.ts',
  'lib/kowloon-knockout/net/session.ts',
  'lib/library/epub-raster.ts',
  'lib/library/page-store.ts',
  // Display refresh-rate probe for the 3D governor's target. Bounded by
  // construction, not by mount: exactly SAMPLE_FRAMES (40) callbacks, once per
  // document, then it stops for good and only the cached number is read. It
  // runs only on pages that mount a governed Canvas, and writes nothing to the
  // DOM.
  // One-shot, not a loop: while an orbit turn runs in Firefox, a resize of the page's column has the turn's snapshot
  // measured again on the next frame. The write is to the snapshot, never the column, so it cannot resize what it
  // watches, and the observer is disconnected when the transition ends.
  'lib/orbit-turn.ts',
  // The dusk between Explore and the other pages: two one-shot frames before the layer lifts, so
  // the page it lifts off has been painted. No loop: one frame asks for the next, once, and a timer stands in.
  'lib/orbit-dusk.ts',
  'lib/render/refresh-rate.ts',
  'lib/rmhvibe/vibe.server.ts',
  'features/vega/engine/VegaGame.ts',
  // The browser TF2 / Half-Life 2 / Portal clients' ONE frame loop (`GameLoop`). Every
  // part of a running game — input, simulation/command ticks, rendering, audio, the
  // HUD — rides this callback; nothing else in lib/tf2-game or components/tf2-game
  // calls rAF but the menus' 3D models, below. Bounded by mount: the client's `dispose()` (the play page's unmount)
  // calls `stop()`, which cancels the pending frame and unsubscribes from visibility.
  // It also schedules NOTHING while the tab is hidden (resuming with a zero-length
  // frame), and the jelly material is off for the whole run (`markGamePlaying`).
  'lib/tf2-game/client/loop.ts',
  // The 3D models in TF2's menus (the rank's medal, the team and class rooms, the class). Runs only while one of
  // the screen's models plays an animation that moves it; a model at rest, or the Still motion setting, asks for no
  // further frame. `dispose()` (the screen's unmount) cancels the pending one and frees the models.
  'lib/tf2-game/render/panels/scene-painter.ts',
  // Adaptive Intelligence index: the neuron-count ruler. Not a loop and not idle: a scroll or resize event requests
  // ONE frame (a second event while it is pending requests nothing), the frame reads the section headings and writes
  // the odometer and marker, and requests no successor. The effect cleanup removes the listeners and cancels the
  // pending frame. The still path (reduced motion or the Globe motion setting) never subscribes.
  'components/rmhtech/pages/HomePage.tsx',
  // Adaptive Intelligence neuromorphic: the pinned strip. Same single-frame throttle as the index ruler: a scroll or
  // resize event requests ONE frame, the frame writes the strip transform and requests no successor; cleanup removes the
  // listeners and cancels the pending frame. The still path (narrow screen, reduced motion, Globe motion) never subscribes.
  'components/rmhtech/pages/NeuromorphicPage.tsx',
  // Adaptive Intelligence memorial: the neuron portrait. A bounded run, not idle: the loop draws for 4.2s (gather,
  // develop, dissolve) and the frame that passes TOTAL_MS requests no successor and unmounts the canvas. An off-screen
  // section (IntersectionObserver) or a hidden tab cancels the pending frame and a return resumes it; the effect
  // cleanup cancels it on unmount. The still path (reduced motion, Globe motion) never mounts the canvas.
  'components/rmhtech/keynote/NeuronPortrait.tsx',
  // Adaptive Intelligence page band: the print's lean toward a mouse. Not a loop: a pointermove or pointerleave
  // requests ONE frame (a second event while it is pending requests nothing), the frame writes three custom properties
  // and requests no successor. Mouse only; cleanup removes the listeners and cancels the pending frame. The still path
  // never subscribes.
  'components/rmhtech/keynote/PageBand.tsx',
  // Adaptive Intelligence keynote hall: the ring of prints that page scroll turns. Not a loop: a scroll event requests
  // ONE frame (none while one is pending), the frame writes the ring's one transform and requests no successor. The
  // passive listener exists only while the hall is within a screen of the viewport (IntersectionObserver); cleanup
  // removes it and cancels the pending frame. The still path (reduced motion, Globe motion) never subscribes.
  'components/rmhtech/keynote/KeynoteHall.tsx',
  // Adaptive Intelligence fly brain: the arena's paint loop (three.js, or the 2D top-down fallback). It runs only while
  // the simulation runs AND the stage is on screen (IntersectionObserver in Simulator.tsx) AND the tab is visible;
  // `sync()` cancels the frame the moment any of the three fails, and `visibilitychange` stops the run. Each frame
  // blends the worker's last two poses (about 15 a second) and paints about 40 meshes at a DPR clamped by
  // gameSurfaceDpr(), allocating nothing. At rest a new pose, view or size requests ONE settling frame and no successor.
  // `dispose()` cancels both handles on unmount. Under Still nothing starts until the reader presses Start.
  'components/rmhtech/fly/arena.ts',
  // Adaptive Intelligence brain lab, Compose: the spike raster, rate and membrane plots (lab/scope.ts) and the live
  // readouts. Not a loop: each frame message from the engine worker requests ONE frame if none is pending, and the frame
  // paints the queued engine frames and requests no successor. The worker posts at most one frame every 16 ms and only
  // while it runs; it is paused off screen (IntersectionObserver), while the tab is hidden and when the reader pauses, so
  // at rest nothing is requested. Canvases are sized per resize at gameSurfaceDpr() and nothing is allocated per frame.
  // Cleanup cancels the pending frame and terminates the worker. Under Still nothing runs until Run.
  'components/rmhtech/lab/Compose.tsx',
  // Adaptive Intelligence brain lab, Evolve: the world canvas and the chosen brain's firing. Not a loop: each frame
  // message from the engine worker (about 60 a second watching, 10 in fast mode) requests ONE frame if none is pending;
  // the frame draws the latest snapshot and requests no successor. The worker is paused off screen, while the tab is
  // hidden and when the reader pauses. Up to 600 triangles a frame at a DPR clamped by gameSurfaceDpr(), allocating
  // nothing. Cleanup cancels the pending frame and terminates the worker. Under Still nothing runs until Run.
  'components/rmhtech/lab/Evolve.tsx',
  // Check-in pad on /progress, Today: the sheet's corner lifting under a pointer, following a hand, and the tear (0.36s
  // pull, 0.72s flight). Runs only while the sheet moves: it stops the frame the spring settles or the sheet lands, and
  // the canvas (the pad and the pile, DPR at most 2) is cleared. Cancelled on dispose. Under Still no frame is requested.
  'components/today/tear.ts',
  // The coin wheel: two images and the pointer on one canvas (DPR at most 2), from the press until the wheel is at rest on
  // its prize (about 5s) or a hand lets it go. No layout. Cancelled on dispose. Under Still it goes straight to
  // the prize.
  'components/today/wheel-spin.ts',
]);

function collect(dir: string, out: string[] = []): string[] {
  let entries;
  try {
    entries = readdirSync(join(ROOT, dir), { withFileTypes: true });
  } catch {
    return out;
  }
  for (const entry of entries) {
    const rel = join(dir, entry.name).replaceAll('\\', '/');
    if (entry.isDirectory()) {
      if (entry.name === 'node_modules' || entry.name === '__tests__') continue;
      collect(rel, out);
    } else if (
      (entry.name.endsWith('.ts') || entry.name.endsWith('.tsx')) &&
      !entry.name.endsWith('.test.ts') &&
      !entry.name.endsWith('.test.tsx') &&
      entry.name !== 'routeTree.gen.ts'
    ) {
      out.push(rel);
    }
  }
  return out;
}

/**
 * Comments are stripped before the search, because a file that DOCUMENTS not
 * owning a loop — "this renderer does not call `requestAnimationFrame`; the
 * component that mounts it owns the loop and its cancel-on-unmount" — is
 * exactly the ownership statement this gate wants people to write, and a bare
 * substring match punished it by demanding an allowlist entry for a file with
 * no loop in it. An allowlist that fills up with non-loops stops meaning
 * anything, which is the failure mode this test exists to prevent.
 *
 * Stripping cannot hide a real call: code that runs is code outside a comment.
 */
const stripComments = (src: string) =>
  src.replace(/\/\*[\s\S]*?\*\//g, ' ').replace(/(^|[^:])\/\/[^\n]*/g, '$1');

const WORKER_URL = /new\s+Worker\(\s*new\s+URL\(\s*['"]([^'"]+)['"]\s*,\s*import\.meta\.url/g;

/**
 * Every file some source starts as a dedicated worker — `new Worker(new URL('./x.worker.ts', import.meta.url))` — as a
 * repo-relative path. Comments are stripped first, so a doc block quoting the pattern does not count.
 */
function workerTargets(sources: ReadonlyArray<{ file: string; src: string }>): Set<string> {
  const out = new Set<string>();
  for (const { file, src } of sources) {
    for (const m of stripComments(src).matchAll(WORKER_URL)) {
      out.add(posix.normalize(posix.join(posix.dirname(file), m[1]!)));
    }
  }
  return out;
}

/**
 * A dedicated worker's own `requestAnimationFrame` (e.g. a render worker) is
 * not a page frame: it never wakes the page's frame driver or its main thread, which is what this gate guards. Exempt
 * only a file that IS started as a worker somewhere in the repo AND touches no `document.` / `window.` — not a file
 * that merely carries `/// <reference lib="webworker" />` (a directive anyone can add to a page module).
 */
function isWorkerOnlyRaf(file: string, strippedSrc: string, targets: Set<string>): boolean {
  return targets.has(file) && !/\b(?:document|window)\./.test(strippedSrc);
}

let targetsCache: Set<string> | null = null;
function repoWorkerTargets(): Set<string> {
  if (!targetsCache) {
    targetsCache = workerTargets(
      SCAN_DIRS.flatMap((d) => collect(d)).map((file) => ({
        file,
        src: readFileSync(join(ROOT, file), 'utf8'),
      })),
    );
  }
  return targetsCache;
}

function usesRaf(file: string): boolean {
  const src = stripComments(readFileSync(join(ROOT, file), 'utf8'));
  if (!src.includes('requestAnimationFrame')) return false;
  return !isWorkerOnlyRaf(file, src, repoWorkerTargets());
}

describe('the worker exemption bites (fixtures)', () => {
  const host = {
    file: 'fixture/globe-worker-host.ts',
    src: "const w = new Worker(new URL('./globe-worker.ts', import.meta.url), { type: 'module' });",
  };
  const targets = workerTargets([
    host,
    {
      file: 'fixture/a/b/client.ts',
      src: "new Worker(new URL('../c/tick.worker.ts', import.meta.url))",
    },
    // A comment quoting the pattern is not a worker.
    { file: 'fixture/doc.ts', src: "/** new Worker(new URL('./ghost.ts', import.meta.url)) */" },
  ]);

  it('resolves worker URLs relative to the file that starts them', () => {
    expect([...targets].sort()).toEqual(['fixture/a/c/tick.worker.ts', 'fixture/globe-worker.ts']);
  });

  it('exempts a real worker that touches no DOM', () => {
    const src = stripComments(
      '/// <reference lib="webworker" />\nscope.requestAnimationFrame(onFrame);',
    );
    expect(isWorkerOnlyRaf('fixture/globe-worker.ts', src, targets)).toBe(true);
  });

  it('does NOT exempt a page module that only carries the webworker directive', () => {
    const src = stripComments('/// <reference lib="webworker" />\nrequestAnimationFrame(loop);');
    expect(isWorkerOnlyRaf('fixture/Spinner.tsx', src, targets)).toBe(false);
  });

  it('does NOT exempt a worker target that reaches for the page (document. / window.)', () => {
    expect(
      isWorkerOnlyRaf('fixture/globe-worker.ts', 'window.requestAnimationFrame(f);', targets),
    ).toBe(false);
    expect(
      isWorkerOnlyRaf(
        'fixture/a/c/tick.worker.ts',
        'document.title = "x"; requestAnimationFrame(f);',
        targets,
      ),
    ).toBe(false);
  });

  it('does NOT exempt a file only a comment points at', () => {
    expect(isWorkerOnlyRaf('fixture/ghost.ts', 'requestAnimationFrame(f);', targets)).toBe(false);
  });
});

describe('§17.3 requestAnimationFrame loop allowlist', () => {
  const found = SCAN_DIRS.flatMap((d) => collect(d)).filter(usesRaf);

  it('scans a non-trivial source set', () => {
    expect(found.length).toBeGreaterThan(40);
  });

  it('no rAF file lands outside the reviewed allowlist', () => {
    const unlisted = found.filter((f) => !ALLOW.has(f)).sort();
    expect(
      unlisted,
      `\nNew requestAnimationFrame loop(s) not in the §17.3 allowlist:\n` +
        unlisted.map((f) => `  ${f}`).join('\n') +
        `\n\nProve each has a settle/stop condition (idle-at-rest for the shared ` +
        `motion tier, or an unmount cancelAnimationFrame for a game/app), then add ` +
        `it to ALLOW in lib/__tests__/raf-loop-allowlist.test.ts. Idle-when-unseen ` +
        `(a loop that keeps ticking while visible) is reserved for the chrome globe's ` +
        `idle drift (lib/globe/view.ts).\n`,
    ).toEqual([]);
  });

  it('the allowlist has no stale entries', () => {
    const foundSet = new Set(found);
    const stale = [...ALLOW].filter((f) => !foundSet.has(f)).sort();
    expect(
      stale,
      `\nAllowlisted files that no longer call requestAnimationFrame (remove them):\n` +
        stale.map((f) => `  ${f}`).join('\n') +
        `\n`,
    ).toEqual([]);
  });
});
