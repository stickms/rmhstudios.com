/**
 * BookCanvas — the 3D, drag-follow page-turn stage (react-three-fiber + three).
 *
 * Renders the open book as real geometry under a long-lens perspective camera: static
 * left/right page planes plus a "turning leaf" modelled as a sheet of paper that cannot
 * stretch. Its tangent angle runs linearly from the binding to the free edge, so the
 * leaf is a true constant-curvature arc (a vertex shader integrates it), not a rigid
 * plane with a bump. The free edge leads while a finger pulls it and trails when the
 * page is flung, the corner you hold peels first, and the leaf is lit and casts a
 * soft shadow on the pages beneath. The turn follows the pointer/finger as you drag
 * (release carries your flick's momentum into a critically damped spring; past the
 * halfway point it completes, otherwise it falls back), and arrow
 * keys / on-screen arrows / a hold-to-flip repeat trigger an animated turn. Two-page
 * spread on desktop, single page on mobile.
 *
 * The stage renders at the display's real resolution, browser zoom included: page zoom
 * and pinch zoom both feed one pixel ratio into the WebGL surface, which RasterSizer
 * then passes on so the page rasters sharpen to match rather than being magnified.
 *
 * Page textures are supplied ready-to-draw by the parent's PageStore via `getTex`:
 * they are already-decoded GPU textures, so this component never waits on an async
 * image decode at draw time — which is what lets a turn settle without the
 * end-of-flip flash the old (data-URL → TextureLoader) path suffered. Client-only —
 * mounted by BookReader after the PDF has loaded in the browser.
 */

import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { Canvas, useFrame, useThree } from '@react-three/fiber';
import { ChevronLeft, ChevronRight } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import * as THREE from 'three';
import { surfaceDprFor } from '@/lib/display-scale';
import { useDisplayScale } from '@/hooks/useDisplayScale';
import '@/components/library/library.css';

/** A long lens: the lifted leaf grows a little toward the viewer without distorting the page. */
const FOV = 10;
/**
 * Headroom around the page, as a fraction of the stage on every side. A lifted leaf is nearer the camera than the
 * page plane, so it appears larger than the book and would be cut off by the edge of its own canvas. The canvas is
 * therefore drawn this much bigger than the stage (it spills over the stage's padding), and the camera fits the
 * page to the middle of it, so the book rests at the same size as before and a turning leaf has room to rise.
 */
const BLEED = 0.16;
const BLEED_SCALE = 1 + 2 * BLEED;

type Dir = 'next' | 'prev';
type Spread = {
  left: number;
  right: number;
};

type Turn = {
  id: number;
  dir: Dir;
  target: number; // spread index to commit to
  side: 'left' | 'right';
  rotSign: 1 | -1; // direction of the leaf's rotateY
  staticLeft: number; // page numbers (0 = blank) painted under the leaf
  staticRight: number;
  front: number; // leaf front-face page
  back: number; // leaf back-face page (0 = blank paper)
};

export type BookCanvasProps = {
  aspect: number; // page width / height
  single: boolean;
  numPages: number;
  /** Best-available, already-decoded texture for a 1-based page (or undefined). */
  getTex: (n: number) => THREE.Texture | undefined;
  ensurePage: (n: number) => void;
  /** Scales the canvas surface; enlarged pages remain scrollable in the stage. */
  zoom?: number;
  onPageChange?: (info: { label: string; page: number; k: number }) => void;
  /** Reports a single page's on-screen width in device pixels so the parent can size
   *  page rasters to the display (DPR- and zoom-aware). */
  onRasterWidth?: (deviceWidthPx: number) => void;
  /** Parent stashes a `goToPage(n)` fn here so the toolbar can jump to any page. */
  seek?: React.MutableRefObject<((page: number) => void) | null>;
};

export function BookCanvas({
  aspect,
  single,
  numPages,
  getTex,
  ensurePage,
  zoom = 1,
  onPageChange,
  onRasterWidth,
  seek,
}: BookCanvasProps) {
  const { t } = useTranslation('c-library');
  const wrapRef = useRef<HTMLDivElement>(null);
  const [k, setK] = useState(0);
  const [turn, setTurn] = useState<Turn | null>(null);
  const turnId = useRef(0);
  // Live mirrors of the committed spread and the active turn, read synchronously by
  // beginTurn so rapid clicks/keypresses chain correctly without waiting on a React
  // re-render to update the `k`/`turn` state they close over.
  const kRef = useRef(0);
  const turnRef = useRef<Turn | null>(null);
  useLayoutEffect(() => {
    kRef.current = k;
  }, [k]);

  // Animation/drag share one mutable progress value (0→1) read every frame, so
  // dragging and the settle animation never trigger React re-renders.
  const progress = useRef(0);
  // Where the finger says the leaf should be; the leaf eases toward it so the paper has a little weight.
  const dragTarget = useRef(0);
  const anim = useRef<{
    active: boolean;
    target: number;
    /** Release velocity in progress/s, carried into the settle spring. */
    v?: number;
  }>({
    active: false,
    target: 0,
  });
  const dragging = useRef(false);
  const dragStartX = useRef(0);
  const dragStartY = useRef(0);
  const moved = useRef(false);
  // Vertical lean (-1..1) so the page follows the cursor up/down, not just across.
  const tilt = useRef(0);
  const holdTimer = useRef<ReturnType<typeof setInterval> | null>(null);
  const holdDelay = useRef<ReturnType<typeof setTimeout> | null>(null);
  const holdFired = useRef(false);
  const stopHold = useCallback(() => {
    if (holdTimer.current) {
      clearInterval(holdTimer.current);
      holdTimer.current = null;
    }
    if (holdDelay.current) {
      clearTimeout(holdDelay.current);
      holdDelay.current = null;
    }
  }, []);

  // ─── Zoom-aware resolution ───────────────────────────────────────────────────
  // Whatever the browser is doing to magnify the page has to reach the drawing buffer,
  // or zooming in on a book just enlarges the pixels of the raster that was already
  // there. `useDisplayScale` reports both kinds of zoom as one ratio (page zoom moves
  // devicePixelRatio, pinch moves visualViewport.scale — see lib/display-scale.ts), and
  // the stage's own CSS size — which the in-app zoom control also changes — bounds how
  // many pixels that ratio is allowed to ask for. r3f applies `dpr` to the renderer, so
  // the surface re-sizes and `viewport.dpr` carries the new resolution into RasterSizer,
  // which re-rasterises the pages themselves to match.
  const displayScale = useDisplayScale();
  const [stage, setStage] = useState({
    width: 0,
    height: 0,
  });
  useEffect(() => {
    const el = wrapRef.current;
    if (!el) return;
    const observer = new ResizeObserver((entries) => {
      const box = entries[0]?.contentRect;
      if (!box) return;
      // Sub-pixel churn (a scrollbar appearing, a fractional zoom step) must not
      // reallocate the buffer; a real resize always clears a pixel.
      setStage((prev) =>
        Math.abs(prev.width - box.width) < 1 && Math.abs(prev.height - box.height) < 1
          ? prev
          : {
              width: box.width,
              height: box.height,
            },
      );
    });
    observer.observe(el);
    return () => observer.disconnect();
  }, []);
  const dpr = surfaceDprFor(displayScale, stage.width * BLEED_SCALE, stage.height * BLEED_SCALE);

  const maxK = single ? Math.max(0, numPages - 1) : Math.max(0, Math.floor(numPages / 2));
  const view = useCallback(
    (idx: number): Spread =>
      single
        ? {
            left: 0,
            right: idx + 1,
          }
        : {
            left: idx === 0 ? 0 : idx * 2,
            right: idx * 2 + 1,
          },
    [single],
  );

  // `k` is a page index in single mode and a spread index in book mode. Preserve
  // the actual leading page when a resize or device rotation changes the layout.
  const previousSingle = useRef(single);
  useLayoutEffect(() => {
    if (previousSingle.current === single) return;
    const logicalPage = previousSingle.current ? kRef.current + 1 : kRef.current === 0 ? 1 : kRef.current * 2;
    const nextK = single ? logicalPage - 1 : Math.floor(logicalPage / 2);
    const clamped = Math.max(0, Math.min(maxK, nextK));
    kRef.current = clamped;
    setK(clamped);
    setTurn(null);
    turnRef.current = null;
    progress.current = 0;
    anim.current = {
      active: false,
      target: 0,
    };
    dragging.current = false;
    moved.current = false;
    tilt.current = 0;
    stopHold();
    previousSingle.current = single;
  }, [maxK, single, stopHold]);

  // Prefetch a window of spreads around the current one so spam-clicking through the
  // book stays ahead of the rasteriser and never flashes a blank page. Forward-biased
  // — reading advances forward — and ordered nearest-first so the pages you're about to
  // see render before the ones further out. ensurePage skips anything already
  // rendered/in-flight, so each step only rasterises the new frontier.
  useEffect(() => {
    const AHEAD = 5;
    const BEHIND = 2;
    const order = [k];
    for (let d = 1; d <= Math.max(AHEAD, BEHIND); d++) {
      if (d <= AHEAD) order.push(k + d);
      if (d <= BEHIND) order.push(k - d);
    }
    for (const idx of order) {
      if (idx < 0 || idx > maxK) continue;
      const s = view(idx);
      if (s.left) ensurePage(s.left);
      if (s.right) ensurePage(s.right);
    }
  }, [k, maxK, view, ensurePage]);

  // Report the page label + leading page number upward for the toolbar.
  useEffect(() => {
    const cur = view(k);
    const page = single ? cur.right : cur.left || cur.right;
    const label = single
      ? `${cur.right} / ${numPages}`
      : `${cur.left || cur.right}–${Math.min(cur.right, numPages)} / ${numPages}`;
    onPageChange?.({
      label,
      page,
      k,
    });
  }, [k, single, numPages, view, onPageChange]);

  // Map a 1-based page number to its spread index and jump there instantly,
  // cancelling any in-flight turn. Exposed to the parent via the `seek` ref so the
  // page-jump input, chapter menu, bookmarks and the scrubber can all navigate.
  useEffect(() => {
    if (!seek) return;
    seek.current = (page: number) => {
      const p = Math.max(1, Math.min(numPages, Math.round(page)));
      const target = single ? p - 1 : Math.floor(p / 2);
      setTurn(null);
      turnRef.current = null;
      progress.current = 0;
      anim.current = {
        active: false,
        target: 0,
      };
      const tgt = Math.max(0, Math.min(maxK, target));
      kRef.current = tgt;
      setK(tgt);
    };
    return () => {
      if (seek) seek.current = null;
    };
  }, [seek, single, numPages, maxK]);

  // Build a turn descriptor and queue its bitmaps.
  const beginTurn = useCallback(
    (dir: Dir, viaDrag: boolean): boolean => {
      // Interruptible turns are what let you rip through pages: if an animated turn is
      // still settling, commit it instantly and start the next one from where it landed
      // instead of dropping the input. The spread we turn FROM:
      //  - mid-drag (turn set, anim not yet running): never interrupt — return false;
      //  - settling toward completion (anim.target ≥ 0.5): treat it as done → its target;
      //  - settling back to a cancel, or idle: the still-committed spread (kRef).
      const inFlight = turnRef.current;
      if (inFlight && !anim.current.active) return false;
      const committing = !!inFlight && anim.current.target >= 0.5;
      const fromK = committing ? inFlight!.target : kRef.current;
      const target = dir === 'next' ? fromK + 1 : fromK - 1;
      if (target < 0 || target > maxK) return false;
      const cur = view(fromK);
      const dest = view(target);
      [cur.left, cur.right, dest.left, dest.right].forEach((n) => n && ensurePage(n));

      let t: Turn;
      if (single) {
        t = {
          id: ++turnId.current,
          dir,
          target,
          side: 'right',
          rotSign: dir === 'next' ? -1 : 1,
          staticLeft: 0,
          staticRight: dest.right,
          front: cur.right,
          back: 0,
        };
      } else if (dir === 'next') {
        t = {
          id: ++turnId.current,
          dir,
          target,
          side: 'right',
          rotSign: -1,
          staticLeft: cur.left,
          staticRight: dest.right,
          front: cur.right,
          back: dest.left,
        };
      } else {
        t = {
          id: ++turnId.current,
          dir,
          target,
          side: 'left',
          rotSign: 1,
          staticLeft: dest.left,
          staticRight: cur.right,
          front: cur.left,
          back: dest.right,
        };
      }

      // Finalise the interrupted turn so the committed spread underneath is correct
      // before the fresh leaf flips off it.
      if (committing && fromK !== kRef.current) {
        kRef.current = fromK;
        setK(fromK);
      }
      turnRef.current = t;
      progress.current = 0;
      dragTarget.current = 0;
      anim.current = viaDrag
        ? {
            active: false,
            target: 0,
          }
        : {
            active: true,
            target: 1,
          };
      setTurn(t);
      return true;
    },
    [maxK, view, single, ensurePage],
  );

  // Called by the scene when progress settles at 0 (cancelled) or 1 (completed).
  const onSettle = useCallback((reached: number) => {
    const t = turnRef.current;
    turnRef.current = null;
    // Commit the new spread and drop the leaf as sibling top-level setters so React
    // batches them into ONE commit. Calling setK from *inside* a setTurn updater (it
    // runs in the render phase) made it a separate render-phase update: React applied
    // `turn → null` first — a frame where the leaf is gone but `k` still points at the
    // OLD spread, so `base` painted the previous pages — then re-rendered with the new
    // `k`. r3f drew that stale in-between frame, which was the end-of-turn flicker.
    if (t && reached >= 0.999) {
      kRef.current = t.target;
      setK(t.target);
    }
    setTurn(null);
    // Pin progress at the value it settled on rather than snapping to 0. Clearing
    // `turn` only takes effect on React's next commit, so the leaf stays mounted for
    // a frame or two longer — and if we reset progress to 0 here, that lingering leaf
    // rotates flat back onto its *original* side, flashing the page you just turned
    // away from. Holding it at `reached` keeps it showing the completed (or snapped-
    // back) spread until it unmounts. The next turn's beginTurn resets progress to 0.
    progress.current = reached;
    anim.current = {
      active: false,
      target: 0,
    };
  }, []);

  // ─── Pointer drag ────────────────────────────────────────────────────────────
  const dragSpan = () => {
    const w = wrapRef.current?.clientWidth ?? 800;
    return w * (single ? 0.7 : 0.42);
  };

  // The turn starts on the first real horizontal movement, not on touch-down, so the
  // swipe itself picks the direction (left = forward, right = back) and the leaf then
  // tracks the finger 1:1 from that point. A touch that never moves is a tap: the
  // edge you tapped turns the page.
  const pending = useRef(false);
  const lastX = useRef(0);
  const lastT = useRef(0);
  const velocity = useRef(0); // px/ms, signed like dx
  const TAP_SLOP = 8;

  const onPointerDown = (e: React.PointerEvent) => {
    // Let the on-screen arrows (and any control) handle their own clicks — without
    // this, the wrapper would start a drag-turn on pointerdown and cancel it on
    // pointerup, swallowing the button click.
    if ((e.target as HTMLElement).closest('button, a, input')) return;
    if (turnRef.current && !anim.current.active) return;
    pending.current = true;
    dragging.current = false;
    moved.current = false;
    dragStartX.current = e.clientX;
    dragStartY.current = e.clientY;
    lastX.current = e.clientX;
    lastT.current = e.timeStamp;
    velocity.current = 0;
    tilt.current = 0;
    wrapRef.current?.setPointerCapture(e.pointerId);
  };

  const onPointerMove = (e: React.PointerEvent) => {
    if (!pending.current && !dragging.current) return;
    const dx = e.clientX - dragStartX.current;
    const dy = e.clientY - dragStartY.current;
    if (pending.current) {
      if (Math.abs(dx) < TAP_SLOP && Math.abs(dy) < TAP_SLOP) return;
      moved.current = true;
      // Mostly vertical: not a page turn. Let go so the stage can scroll.
      if (Math.abs(dy) > Math.abs(dx)) {
        pending.current = false;
        return;
      }
      const dir: Dir = dx < 0 ? 'next' : 'prev';
      if (!beginTurn(dir, true)) {
        pending.current = false;
        return;
      }
      pending.current = false;
      dragging.current = true;
      // Measure from where the turn began so the leaf starts flat under the finger.
      dragStartX.current = e.clientX;
      dragStartY.current = e.clientY;
      lastX.current = e.clientX;
      lastT.current = e.timeStamp;
      return;
    }
    const t = turnRef.current;
    if (!t) return;
    const ddx = e.clientX - dragStartX.current;
    const ddy = e.clientY - dragStartY.current;
    // Forward turns advance as you drag left; backward turns as you drag right.
    const signed = t.dir === 'next' ? -ddx : ddx;
    dragTarget.current = Math.min(1, Math.max(0, signed / dragSpan()));
    const dt = e.timeStamp - lastT.current;
    if (dt > 0) {
      const v = ((e.clientX - lastX.current) / dt) * (t.dir === 'next' ? -1 : 1);
      velocity.current = velocity.current * 0.6 + v * 0.4;
    }
    lastX.current = e.clientX;
    lastT.current = e.timeStamp;
    // Vertical follow: drag up/down leans the page the same way (clamped).
    const h = wrapRef.current?.clientHeight ?? 600;
    tilt.current = Math.max(-1, Math.min(1, ddy / (h * 0.5)));
  };

  const endDrag = (e: React.PointerEvent) => {
    try {
      wrapRef.current?.releasePointerCapture(e.pointerId);
    } catch {
      /* pointer may already be released */
    }
    if (pending.current) {
      pending.current = false;
      // Never crossed the slop: a tap on the right half turns forward, left half back.
      if (e.type === 'pointerup' && !moved.current) {
        const rect = wrapRef.current?.getBoundingClientRect();
        if (rect) beginTurn(e.clientX - rect.left > rect.width / 2 ? 'next' : 'prev', false);
      }
      return;
    }
    if (!dragging.current) return;
    dragging.current = false;
    tilt.current = 0;
    // Past halfway, or flicked quickly the way the page is turning, completes the turn.
    const flick = velocity.current > 0.5 && progress.current > 0.04;
    const target = e.type === 'pointercancel' ? 0 : progress.current > 0.5 || flick ? 1 : 0;
    // Hand the flick's speed to the settle spring so a fast throw keeps its momentum.
    const v = Math.max(-5, Math.min(5, (velocity.current * 1000) / dragSpan()));
    anim.current = {
      active: true,
      target,
      v: e.type === 'pointercancel' ? 0 : v,
    };
  };

  // ─── Keyboard + hold-to-flip ─────────────────────────────────────────────────
  // Arrow keys turn a page; the browser's own key-repeat (held arrow) chains turns,
  // and because turns are interruptible the flips stay smooth at any repeat rate.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      if (
        target?.isContentEditable ||
        target?.closest('input, textarea, select, [role="menu"], [role="listbox"], [role="dialog"]')
      )
        return;
      const turned =
        e.key === 'ArrowRight' ? beginTurn('next', false) : e.key === 'ArrowLeft' ? beginTurn('prev', false) : false;
      if (turned) e.preventDefault();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [beginTurn]);

  // Press-and-hold an on-screen arrow to flip continuously. A click turns exactly
  // one page; only after holding past a short cooldown does it auto-repeat so you
  // can rip through pages without machine-gunning the button.
  const HOLD_DELAY = 500; // ms held before auto-repeat begins
  const HOLD_EVERY = 320; // ms between auto-repeated turns
  // pointerdown only *arms* the repeat — the first turn comes from onClick, so a
  // tap never double-fires. The cooldown gives a deliberate pause before speed-up.
  const startHold = useCallback(
    (dir: Dir) => {
      stopHold();
      holdFired.current = false;
      holdDelay.current = setTimeout(() => {
        holdFired.current = true;
        beginTurn(dir, false);
        holdTimer.current = setInterval(() => {
          if (!beginTurn(dir, false)) stopHold();
        }, HOLD_EVERY);
      }, HOLD_DELAY);
    },
    [beginTurn, stopHold],
  );
  // A click turns one page — unless a hold already auto-repeated, in which case the
  // trailing click that fires on release is swallowed so the page count stays right.
  const navClick = useCallback(
    (dir: Dir) => {
      if (holdFired.current) {
        holdFired.current = false;
        return;
      }
      beginTurn(dir, false);
    },
    [beginTurn],
  );
  useEffect(() => stopHold, [stopHold]);

  // Gate the arrows on the page we'll be on once the current turn lands (its target,
  // if one's in flight), not on whether an animation is running — turns are
  // interruptible, so the only reason to hide an arrow is hitting the book's edge.
  const effK = turn ? turn.target : k;
  const canPrev = effK > 0;
  const canNext = effK < maxK;

  const base = turn
    ? {
        left: turn.staticLeft,
        right: turn.staticRight,
      }
    : view(k);
  const contentW = single ? aspect : 2 * aspect;
  // Fit box height = the page height exactly (1). The leaf can never exceed the page
  // rectangle vertically — it rotates around the vertical spine (no height change),
  // and the corner lean is a bend along the page, not a lift of its edges. So no
  // vertical headroom is needed: we size to the page itself so the book stands as tall as the stage allows.
  const contentH = 1.0;

  return (
    <div
      ref={wrapRef}
      className="lib-canvas-wrap"
      style={{
        width: `${zoom * 100}%`,
        height: `${zoom * 100}%`,
      }}
      // The page is turned by dragging it and by holding the arrows, so every
      // way to use this surface is a slow press — which is the same gesture the
      // browser reads as "start selecting" and iOS reads as "offer to save this
      // image". Neither belongs on a book you are reading. (globals.css
      // §Selection; the page TEXT is drawn into the canvas, so nothing
      // selectable is lost here.)
      data-gesture=""
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={endDrag}
      onPointerCancel={endDrag}
    >
      <div className="lib-canvas-bleed" style={{ inset: `${-BLEED * 100}%` }}>
        <Canvas
          flat
          dpr={dpr}
          gl={{
            alpha: true,
            antialias: true,
            powerPreference: 'high-performance',
          }}
          camera={{
            fov: FOV,
            position: [0, 0, 6],
            near: 1,
            far: 40,
          }}
        >
          <RasterSizer aspect={aspect} contentW={contentW} contentH={contentH} onRasterWidth={onRasterWidth} />
          <Scene
            aspect={aspect}
            single={single}
            contentW={contentW}
            contentH={contentH}
            base={base}
            turn={turn}
            getTex={getTex}
            progress={progress}
            dragTarget={dragTarget}
            tilt={tilt}
            anim={anim}
            onSettle={onSettle}
          />
        </Canvas>
      </div>

      <button
        type="button"
        className="lib-reader__nav lib-reader__nav--prev"
        onClick={() => navClick('prev')}
        onPointerDown={(e) => {
          e.preventDefault();
          startHold('prev');
        }}
        onPointerUp={stopHold}
        onPointerLeave={stopHold}
        onPointerCancel={stopHold}
        disabled={!canPrev}
        aria-label={t('previous-page', {
          defaultValue: 'Previous page',
        })}
      >
        <ChevronLeft size={26} />
      </button>
      <button
        type="button"
        className="lib-reader__nav lib-reader__nav--next"
        onClick={() => navClick('next')}
        onPointerDown={(e) => {
          e.preventDefault();
          startHold('next');
        }}
        onPointerUp={stopHold}
        onPointerLeave={stopHold}
        onPointerCancel={stopHold}
        disabled={!canNext}
        aria-label={t('next-page', {
          defaultValue: 'Next page',
        })}
      >
        <ChevronRight size={26} />
      </button>
    </div>
  );
}

/**
 * Reports a single page's on-screen width in *device* pixels (its CSS width × the WebGL
 * surface's pixel ratio) so the parent's raster pipeline can size page textures to the
 * display — DPR- and zoom-aware — instead of a fixed width. Lives inside <Canvas> so it
 * can read the live surface size and pixel ratio. The value is quantised to 128px steps
 * so a few pixels of resize never thrash a re-raster, and only reported when it changes.
 */
function RasterSizer({
  aspect,
  contentW,
  contentH,
  onRasterWidth,
}: {
  aspect: number;
  contentW: number;
  contentH: number;
  onRasterWidth?: (deviceWidthPx: number) => void;
}) {
  const size = useThree((s) => s.size);
  // The store's dpr rather than gl.getPixelRatio(): it is reactive, and a pinch zoom
  // raises the ratio without moving a single CSS dimension — so the surface size alone
  // would never tell us the pages now need re-rasterising sharper.
  const dpr = useThree((s) => s.viewport.dpr);
  const last = useRef(0);
  useEffect(() => {
    if (!onRasterWidth) return;
    // Mirror Fit's camera zoom (fit the book to whichever axis binds). A single page's
    // on-screen CSS width is then aspect × that zoom; scale by the surface's pixel ratio
    // to get the width the page actually occupies in device pixels — the resolution a
    // raster needs to be pixel-crisp rather than upscaled.
    const camZoom = (Math.min(size.width / contentW, size.height / contentH) * 0.995) / BLEED_SCALE;
    const deviceWidth = aspect * camZoom * dpr;
    if (!Number.isFinite(deviceWidth) || deviceWidth <= 0) return;
    const quantised = Math.ceil(deviceWidth / 128) * 128;
    if (quantised !== last.current) {
      last.current = quantised;
      onRasterWidth(quantised);
    }
  }, [size.width, size.height, aspect, contentW, contentH, dpr, onRasterWidth]);
  return null;
}

// ─── 3D scene ──────────────────────────────────────────────────────────────────

type SceneProps = {
  aspect: number;
  single: boolean;
  contentW: number;
  contentH: number;
  base: Spread;
  turn: Turn | null;
  getTex: (n: number) => THREE.Texture | undefined;
  progress: React.RefObject<number>;
  dragTarget: React.RefObject<number>;
  tilt: React.RefObject<number>;
  anim: React.RefObject<{
    active: boolean;
    target: number;
    v?: number;
  }>;
  onSettle: (reached: number) => void;
};

function Scene({
  aspect,
  single,
  contentW,
  contentH,
  base,
  turn,
  getTex,
  progress,
  dragTarget,
  tilt,
  anim,
  onSettle,
}: SceneProps) {
  // Centre the content: a single page hinges at its left edge, so shift it so the
  // page (not the spine) is centred; a two-page spread is already centred at x=0.
  const groupX = single ? -aspect / 2 : 0;

  return (
    <>
      <Fit width={contentW} height={contentH} />
      <group position={[groupX, 0, 0]}>
        {/* Static pages painted under the turning leaf. */}
        {base.left > 0 && <PageMesh tex={getTex(base.left)} cx={-aspect / 2} w={aspect} side={-1} />}
        {base.right > 0 && <PageMesh tex={getTex(base.right)} cx={aspect / 2} w={aspect} side={1} />}

        {turn && (
          <Leaf
            key={turn.id}
            turn={turn}
            w={aspect}
            single={single}
            frontTex={getTex(turn.front)}
            backTex={turn.back ? getTex(turn.back) : undefined}
            progress={progress}
            dragTarget={dragTarget}
            tilt={tilt}
            anim={anim}
            onSettle={onSettle}
            hasLeft={base.left > 0}
            hasRight={base.right > 0}
          />
        )}
      </group>
    </>
  );
}

/** Fit the perspective camera so the page plane (z = 0) fills the canvas with a little padding. */
function Fit({ width, height }: { width: number; height: number }) {
  const size = useThree((s) => s.size);
  const camera = useThree((s) => s.camera) as THREE.PerspectiveCamera;
  useEffect(() => {
    // Fit to whichever axis binds, filling nearly all of it. The 0.5% trim
    // leaves a sliver for antialiased edges; the stage's padding provides the margin.
    const tanHalf = Math.tan(THREE.MathUtils.degToRad(camera.fov / 2));
    // The canvas is BLEED_SCALE times the stage, so the page is fitted to the middle of it.
    const need = BLEED_SCALE * Math.max(height, width / Math.max(0.01, size.width / size.height));
    camera.position.z = need / (2 * tanHalf) / 0.995;
    camera.updateProjectionMatrix();
  }, [size.width, size.height, width, height, camera]);
  return null;
}

/**
 * Paper shading shared by the static pages and the leaf. `vSpine` runs 0 at the binding
 * to 1 at the fore-edge, so every page darkens a little into the gutter and a turning
 * leaf keeps that shading as it lifts away; `vLit` is the cosine to a soft key light
 * (high, a touch left), so a leaf catches light as it rises and falls into shade as it
 * stands on edge.
 */
const PAGE_VARYINGS = 'varying float vSpine;\nvarying float vLit;\n';
const PAGE_FRAGMENT = `#include <dithering_fragment>
         float _gutter = mix(0.88, 1.0, smoothstep(0.0, 0.07, vSpine));
         float _lit = mix(0.72, 1.0, clamp(abs(vLit) / 0.92, 0.0, 1.0));
         gl_FragColor.rgb *= _gutter * _lit;`;

/** A flat page plane with gutter shading. `side` is +1 for the right page, -1 for the left. */
function PageMesh({ tex, cx, w, side }: { tex?: THREE.Texture; cx: number; w: number; side: 1 | -1 }) {
  const mat = useMemo(() => {
    const m = new THREE.MeshBasicMaterial({ color: '#f1f1ee', toneMapped: false });
    m.onBeforeCompile = (sh) => {
      sh.vertexShader =
        PAGE_VARYINGS +
        sh.vertexShader.replace(
          '#include <begin_vertex>',
          `#include <begin_vertex>
           vSpine = ${side > 0 ? `(position.x + ${(w / 2).toFixed(5)})` : `(${(w / 2).toFixed(5)} - position.x)`} / ${w.toFixed(5)};
           vLit = 0.92;`,
        );
      sh.fragmentShader = PAGE_VARYINGS + sh.fragmentShader.replace('#include <dithering_fragment>', PAGE_FRAGMENT);
    };
    return m;
  }, [w, side]);
  useEffect(() => () => mat.dispose(), [mat]);
  // A material first compiled without a `map` won't enable the USE_MAP shader path
  // just because a map is later assigned — force a recompile when the texture arrives
  // so the page stops showing the blank fallback colour.
  useEffect(() => {
    mat.map = tex ?? null;
    mat.color.set(tex ? '#ffffff' : '#f1f1ee');
    mat.needsUpdate = true;
  }, [tex, mat]);
  return (
    <mesh position={[cx, 0, 0]} material={mat}>
      <planeGeometry args={[w, 1]} />
    </mesh>
  );
}

type LeafUniforms = {
  uProgress: { value: number };
  uBend: { value: number };
  uTilt: { value: number };
};

/**
 * Shared GLSL for the leaf's shape. The sheet is inextensible: its tangent angle θ
 * (measured from the page plane, toward the viewer) runs linearly from the binding
 * (θh) to the free edge (θe). Integrating the tangent along the arc gives the surface
 * in closed form, so the leaf is a true circular arc whose length never changes. θ
 * averages π·progress, so at 0 and 1 the leaf lies flat on one side or the other;
 * `uBend` is how far the free edge runs ahead of (>0) or behind (<0) the binding, and
 * `uTilt` makes the corner you are holding lead the opposite one.
 */
const LEAF_SHAPE = `
  vec3 leafPoint(float s, float y, out float theta) {
    float mean = uProgress * 3.14159265;
    float k = clamp(1.0 + uTilt * y * 2.2, 0.0, 2.2);
    float halfBend = uBend * k * sin(mean);
    float ah = mean - halfBend;
    float b = 2.0 * halfBend;
    float u = s / uWidth;
    theta = ah + b * u;
    float X;
    float Z;
    if (abs(b) < 0.001) {
      X = s * cos(ah);
      Z = s * sin(ah);
    } else {
      X = (uWidth / b) * (sin(theta) - sin(ah));
      Z = (uWidth / b) * (cos(ah) - cos(theta));
    }
    return vec3(uSide * X, y, Z);
  }
`;

const LEAF_UNIFORMS = `
  uniform float uProgress;
  uniform float uBend;
  uniform float uTilt;
  uniform float uWidth;
  uniform float uSide;
`;

/** The turning leaf: a sheet of paper bending around the binding, lit and shadowed. */
function Leaf({
  turn,
  w,
  single,
  frontTex,
  backTex,
  progress,
  dragTarget,
  tilt,
  anim,
  onSettle,
  hasLeft,
  hasRight,
}: {
  turn: Turn;
  w: number;
  single: boolean;
  frontTex?: THREE.Texture;
  backTex?: THREE.Texture;
  progress: React.RefObject<number>;
  dragTarget: React.RefObject<number>;
  tilt: React.RefObject<number>;
  anim: React.RefObject<{
    active: boolean;
    target: number;
    v?: number;
  }>;
  onSettle: (reached: number) => void;
  /** Whether a static page lies under each side: the shadow only falls on paper. */
  hasLeft: boolean;
  hasRight: boolean;
}) {
  // Shared shape uniforms, driven each frame.
  const uniforms = useMemo<LeafUniforms>(
    () => ({ uProgress: { value: 0 }, uBend: { value: 0.5 }, uTilt: { value: 0 } }),
    [],
  );
  const side = turn.side === 'right' ? 1 : -1;
  const planeOffset = side * (w / 2);
  const lastP = useRef(0);
  const speed = useRef(0); // progress/s, smoothed

  // Front face draws the store's texture directly. The back face needs the page
  // mirrored (it's seen from behind), so we clone the shared texture — a clone shares
  // the same GPU image but carries its own UV transform — and flip it horizontally.
  // The clone is ours to dispose; the store-owned front texture is never disposed here.
  const frontMat = useMemo(
    () => makeLeafMaterial(frontTex ?? null, THREE.FrontSide, w, side, planeOffset, uniforms, '#fbfbf9'),
    [frontTex, w, side, planeOffset, uniforms],
  );
  const backMat = useMemo(() => {
    let map: THREE.Texture | null = null;
    if (backTex) {
      map = backTex.clone();
      map.wrapS = THREE.RepeatWrapping;
      map.repeat.x = -1;
      map.offset.x = 1;
      map.needsUpdate = true;
    }
    return makeLeafMaterial(map, THREE.BackSide, w, side, planeOffset, uniforms, '#f1efe9');
  }, [backTex, w, side, planeOffset, uniforms]);
  // Only the single-page leaf's back face fades out (see useFrame); enabling
  // transparency lets its opacity take effect without changing how the opaque
  // two-page leaf — or the real page content on the front face — renders/sorts.
  backMat.transparent = single;
  useEffect(
    () => () => {
      frontMat.dispose(); // material only — its map belongs to the PageStore
      backMat.map?.dispose(); // our mirrored clone — safe to dispose
      backMat.dispose();
    },
    [frontMat, backMat],
  );

  useFrame((_, rawDelta) => {
    const delta = Math.min(rawDelta, 1 / 30);
    const a = anim.current!;
    if (a.active) {
      // A critically damped spring, started with the speed you let go at. A tap starts
      // from rest, so the page lifts gently and then sweeps; a flick keeps its momentum.
      const K = 120;
      const C = 2 * Math.sqrt(K);
      let v = a.v ?? 0;
      let p = progress.current!;
      const steps = Math.max(1, Math.ceil(delta / (1 / 240)));
      const h = delta / steps;
      for (let i = 0; i < steps; i++) {
        v += (K * (a.target - p) - C * v) * h;
        p += v * h;
        if (p < 0 || p > 1) {
          p = Math.min(1, Math.max(0, p));
          v = 0;
        }
      }
      a.v = v;
      progress.current = p;
      // Ease the vertical lean back to neutral as the turn settles.
      tilt.current = THREE.MathUtils.damp(tilt.current!, 0, 9, delta);
      if (Math.abs(p - a.target) < 0.002 && Math.abs(v) < 0.05) {
        progress.current = a.target;
        const reached = a.target;
        a.active = false;
        a.v = 0;
        onSettle(reached);
      }
    } else {
      // Mid-drag: the leaf chases the finger, so the paper has a little weight.
      progress.current = THREE.MathUtils.damp(progress.current!, dragTarget.current!, 30, delta);
    }
    const p = progress.current!;
    if (delta > 0) speed.current = THREE.MathUtils.lerp(speed.current, (p - lastP.current) / delta, 0.35);
    lastP.current = p;
    // The free edge leads while a finger pulls it, relaxes to a gentle droop as the page
    // settles, and trails when the page is flung (air resists the edge).
    const dragging = !a.active;
    const bendTarget = THREE.MathUtils.clamp((dragging ? 0.5 : 0.2) - 0.1 * speed.current, -0.45, 0.8);
    uniforms.uBend.value = THREE.MathUtils.damp(uniforms.uBend.value, bendTarget, 12, delta);
    uniforms.uProgress.value = p;
    uniforms.uTilt.value = tilt.current!;
    // In single-page mode the leaf's back is blank paper (there's no facing page), so
    // it would pop out of existence when the turn commits. The back only becomes
    // visible past halfway, so fade it from there to gone — it dissolves, never snaps.
    backMat.opacity = single ? THREE.MathUtils.clamp((1 - p) / 0.5, 0, 1) : 1;
  });

  return (
    <group position={[0, 0, 0.002]}>
      <mesh position={[planeOffset, 0, 0]} material={frontMat}>
        <planeGeometry args={[w, 1, 64, 4]} />
      </mesh>
      <mesh position={[planeOffset, 0, 0]} material={backMat}>
        <planeGeometry args={[w, 1, 64, 4]} />
      </mesh>
      <LeafShadow w={w} single={single} side={side} uniforms={uniforms} hasLeft={hasLeft} hasRight={hasRight} />
    </group>
  );
}

/**
 * The leaf's shadow on the pages beneath it. One quad over the page(s); each fragment
 * asks how close the leaf's arc passes above it, so the shadow is dark and tight where
 * the paper is near the page and softens as it lifts. It fades in with the lift, so a
 * leaf lying flat leaves no band behind.
 */
function LeafShadow({
  w,
  single,
  side,
  uniforms,
  hasLeft,
  hasRight,
}: {
  w: number;
  single: boolean;
  side: number;
  uniforms: LeafUniforms;
  hasLeft: boolean;
  hasRight: boolean;
}) {
  const width = single ? w : 2 * w;
  const centre = single ? (side * w) / 2 : 0;
  const mat = useMemo(
    () =>
      new THREE.ShaderMaterial({
        transparent: true,
        depthWrite: false,
        uniforms: {
          ...uniforms,
          uWidth: { value: w },
          uSide: { value: side },
          uCentre: { value: centre },
          uHasL: { value: hasLeft ? 1 : 0 },
          uHasR: { value: hasRight ? 1 : 0 },
        },
        vertexShader: `
          varying vec2 vP;
          uniform float uCentre;
          void main() {
            vP = vec2(position.x + uCentre, position.y);
            gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
          }`,
        fragmentShader: `
          ${LEAF_UNIFORMS}
          uniform float uHasL;
          uniform float uHasR;
          varying vec2 vP;
          ${LEAF_SHAPE}
          void main() {
            float lift = smoothstep(0.0, 0.12, sin(uProgress * 3.14159265));
            float shade = 0.0;
            for (int i = 0; i < 24; i++) {
              float s = (float(i) + 0.5) / 24.0 * uWidth;
              float th;
              vec3 q = leafPoint(s, vP.y, th);
              float near = 1.0 - smoothstep(0.0, 0.07 + 0.3 * q.z, abs(q.x - vP.x));
              shade = max(shade, near * exp(-q.z * 3.4));
            }
            float onPaper = vP.x < 0.0 ? uHasL : uHasR;
            gl_FragColor = vec4(0.0, 0.0, 0.0, shade * lift * onPaper * 0.3);
          }`,
      }),
    [uniforms, w, side, centre, hasLeft, hasRight],
  );
  useEffect(() => () => mat.dispose(), [mat]);
  return (
    <mesh position={[centre, 0, -0.0008]} material={mat} renderOrder={1}>
      <planeGeometry args={[width, 1]} />
    </mesh>
  );
}

/**
 * An unlit page material whose vertices follow the leaf's arc (see LEAF_SHAPE), shaded
 * by the surface's angle to the light. Built on MeshBasicMaterial so three's colour
 * management still applies to the page texture.
 */
function makeLeafMaterial(
  map: THREE.Texture | null,
  faceSide: THREE.Side,
  width: number,
  side: number,
  planeOffset: number,
  u: LeafUniforms,
  blank: string,
): THREE.MeshBasicMaterial {
  const m = new THREE.MeshBasicMaterial({
    map: map ?? null,
    color: map ? '#ffffff' : blank,
    side: faceSide,
    toneMapped: false,
  });
  m.onBeforeCompile = (sh) => {
    sh.uniforms.uProgress = u.uProgress;
    sh.uniforms.uBend = u.uBend;
    sh.uniforms.uTilt = u.uTilt;
    sh.uniforms.uWidth = { value: width };
    sh.uniforms.uSide = { value: side };
    sh.vertexShader =
      LEAF_UNIFORMS +
      PAGE_VARYINGS +
      LEAF_SHAPE +
      sh.vertexShader.replace(
        '#include <begin_vertex>',
        `#include <begin_vertex>
         float _s = ${side > 0 ? `position.x + ${(width / 2).toFixed(5)}` : `${(width / 2).toFixed(5)} - position.x`};
         float _theta;
         vec3 _p = leafPoint(_s, position.y, _theta);
         transformed = vec3(_p.x - ${planeOffset.toFixed(5)}, _p.y, _p.z);
         vSpine = _s / uWidth;
         // Surface normal in the x-z plane, against a key light high and a little to the left.
         vLit = dot(vec2(-uSide * sin(_theta), cos(_theta)), normalize(vec2(-0.4, 0.92)));`,
      );
    sh.fragmentShader = PAGE_VARYINGS + sh.fragmentShader.replace('#include <dithering_fragment>', PAGE_FRAGMENT);
  };
  return m;
}
