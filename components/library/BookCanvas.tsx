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
 * Turns chain: every leaf in the air has its own spring, so fast flipping shows a rippling
 * run of pages (speeding up as more are airborne) instead of dropping or snapping the one in
 * flight, and turning the other way mid-flurry swings the newest leaf back in hand. Pages at
 * rest are flat and unshaded; the lighting, gutter shade and cast shadow belong to a leaf in
 * the air and taper with its height to exactly nothing at landing, so a leaf hands over to
 * the page beneath without a visible seam.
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
import { parseHex } from '@/lib/appearance/contrast';
import { surfaceDprFor } from '@/lib/display-scale';
import { MAX_PICTURES, type PictureBox } from '@/lib/library/page-ambience';
import { INK_KEEP, type PaperColors } from '@/lib/library/reader-look';
import { useDisplayScale } from '@/hooks/useDisplayScale';
import '@/components/library/library.css';
import { IconButton } from '@/components/ui/icon-button';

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
  from: number; // spread index the leaf lifts off
  target: number; // spread index to commit to
  side: 'left' | 'right';
  front: number; // leaf front-face page
  back: number; // leaf back-face page (0 = blank paper)
};

/**
 * One leaf's live motion, mutated every frame by its <Leaf> and by the pointer handlers —
 * never React state, so dragging and settling don't re-render. Every leaf in flight owns one,
 * which is what lets several pages be in the air at once.
 */
type LeafMotion = {
  /** 0 = lying on its origin side, 1 = lying on the far side. */
  progress: number;
  /** Where the settle spring is heading (0 cancels the turn, 1 completes it). */
  target: number;
  /** Settle spring running (false while a finger holds the leaf). */
  active: boolean;
  /** Spring velocity in progress/s — the release speed of a flick, then the spring's own. */
  v: number;
  /** Where the finger says the leaf should be; the leaf eases toward it. */
  dragTarget: number;
  /** Vertical lean (-1..1) so the page follows the cursor up/down. */
  tilt: number;
  dragging: boolean;
  /** Arrived at its target; waits (pinned) for older leaves to land first, then unmounts. */
  done: boolean;
};

/**
 * A leaf is live while it is on its way to completing its turn; one springing back (an undone
 * turn) does not count towards where the book is heading. A leaf held by a finger has not
 * decided yet, so it counts.
 */
const isLive = (m: LeafMotion | undefined) => !!m && (m.target >= 0.5 || m.dragging);

/** Most leaves in the air at once — more than this and the oldest is landed on the spot. */
const MAX_LEAVES = 6;
/** Each extra leaf in flight speeds every leaf up by this much, so a flurry of turns never backs up. */
const FLURRY_SPEEDUP = 0.5;
const MAX_FLURRY_SPEED = 3.2;
/** A leaf's height above the page plane, and the depth separation between stacked leaves (so a pile never z-fights). */
const LEAF_BASE_Z = 0.002;
const LEAF_Z = 0.0012;

export type BookCanvasProps = {
  aspect: number; // page width / height
  single: boolean;
  numPages: number;
  /** Best-available, already-decoded texture for a 1-based page (or undefined). */
  getTex: (n: number) => THREE.Texture | undefined;
  ensurePage: (n: number) => void;
  /** Scales the canvas surface; enlarged pages remain scrollable in the stage. */
  zoom?: number;
  onPageChange?: (info: { label: string; page: number; k: number; left: number; right: number }) => void;
  /** Reports a single page's on-screen width in device pixels so the parent can size
   *  page rasters to the display (DPR- and zoom-aware). */
  onRasterWidth?: (deviceWidthPx: number) => void;
  /** Parent stashes a `goToPage(n)` fn here so the toolbar can jump to any page. */
  seek?: React.MutableRefObject<((page: number) => void) | null>;
  /** The colour of a page that is not drawn yet, when it is not white. */
  blank?: string | undefined;
  /** Show the pages, which are black on white, in these colours. */
  ink?: PaperColors | undefined;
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
  blank,
  ink,
}: BookCanvasProps) {
  const { t } = useTranslation('c-library');
  const wrapRef = useRef<HTMLDivElement>(null);
  const [dye] = useState(makeDye);
  useLayoutEffect(() => setDye(dye, ink), [dye, ink]);
  const [k, setK] = useState(0);
  // Every leaf in the air, oldest first. Turns chain: a new one starts while earlier ones are
  // still settling, so fast flipping shows a rippling stack of pages instead of dropping or
  // snapping the turn in flight.
  const [turns, setTurns] = useState<Turn[]>([]);
  const turnId = useRef(0);
  // Live mirrors of the committed spread and the leaves in flight, read synchronously by
  // beginTurn so rapid clicks/keypresses chain correctly without waiting on a React
  // re-render to update the `k`/`turns` state they close over.
  const kRef = useRef(0);
  const turnsRef = useRef<Turn[]>([]);
  const motions = useRef(new Map<number, LeafMotion>());
  useLayoutEffect(() => {
    kRef.current = k;
  }, [k]);
  // The leaf the finger currently holds, if any.
  const dragLeaf = useRef<LeafMotion | null>(null);
  const dragStartX = useRef(0);
  const dragStartY = useRef(0);
  const moved = useRef(false);
  const holdTimer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const holdDelay = useRef<ReturnType<typeof setTimeout> | null>(null);
  const holdFired = useRef(false);
  const stopHold = useCallback(() => {
    if (holdTimer.current) {
      clearTimeout(holdTimer.current);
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
    turnsRef.current = [];
    motions.current.clear();
    dragLeaf.current = null;
    setTurns([]);
    kRef.current = clamped;
    setK(clamped);
    moved.current = false;
    stopHold();
    previousSingle.current = single;
  }, [maxK, single, stopHold]);

  // Where the book will be once every leaf in the air has landed: the last leaf's target.
  const liveTurn = [...turns].reverse().find((t) => isLive(motions.current.get(t.id)));
  const effK = liveTurn ? liveTurn.target : k;

  // Prefetch a window of spreads around the destination so spam-clicking through the
  // book stays ahead of the rasteriser and never flashes a blank page. Forward-biased
  // — reading advances forward — and ordered nearest-first so the pages you're about to
  // see render before the ones further out. ensurePage skips anything already
  // rendered/in-flight, so each step only rasterises the new frontier.
  useEffect(() => {
    const AHEAD = 5;
    const BEHIND = 2;
    const order = [effK];
    for (let d = 1; d <= Math.max(AHEAD, BEHIND); d++) {
      if (d <= AHEAD) order.push(effK + d);
      if (d <= BEHIND) order.push(effK - d);
    }
    for (const idx of order) {
      if (idx < 0 || idx > maxK) continue;
      const sp = view(idx);
      if (sp.left) ensurePage(sp.left);
      if (sp.right) ensurePage(sp.right);
    }
  }, [effK, maxK, view, ensurePage]);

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
      // The pages on show, so a closing flight can carry them (book-flight.ts `flyBookClose`). 0: none on that side.
      left: single ? 0 : cur.left || 0,
      right: cur.right || 0,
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
      turnsRef.current = [];
      motions.current.clear();
      dragLeaf.current = null;
      setTurns([]);
      const tgt = Math.max(0, Math.min(maxK, target));
      kRef.current = tgt;
      setK(tgt);
    };
    return () => {
      if (seek) seek.current = null;
    };
  }, [seek, single, numPages, maxK]);

  // Called by a leaf when it reaches its target (or snaps back to its origin). Leaves hand
  // over strictly in the order they were sent: a leaf that arrives early waits, pinned where
  // it landed, until every older one has landed, so the spread underneath never jumps ahead
  // of a leaf still in the air. Each hand-over commits the spread and drops the leaf as
  // sibling top-level setters so React batches them into ONE commit — a render in which the
  // leaf is gone but `k` still points at the OLD spread would paint the previous pages for a
  // frame (the end-of-turn flicker). The leaf keeps its pinned progress until it unmounts, so
  // it never rotates flat back onto its original side in the meantime.
  const flushLanded = useCallback(() => {
    const list = turnsRef.current;
    let n = 0;
    while (n < list.length && motions.current.get(list[n].id)?.done) {
      const t = list[n];
      if ((motions.current.get(t.id)?.target ?? 0) >= 0.5) kRef.current = t.target;
      motions.current.delete(t.id);
      n++;
    }
    if (!n) return;
    turnsRef.current = list.slice(n);
    setK(kRef.current);
    setTurns(turnsRef.current);
  }, []);
  const onLeafDone = useCallback(
    (id: number) => {
      const m = motions.current.get(id);
      if (m) m.done = true;
      flushLanded();
    },
    [flushLanded],
  );

  // Build a turn descriptor and queue its bitmaps.
  const beginTurn = useCallback(
    (dir: Dir, viaDrag: boolean): boolean => {
      // Turns chain. A new leaf lifts while earlier ones are still settling — the page it
      // turns is the one the last leaf in the air is about to reveal — so fast input shows a
      // rippling run of pages. Only a leaf held by a finger blocks the next turn.
      if (dragLeaf.current) return false;
      // A leaf springing back to where it started (a turn undone) never completes, so the
      // chain continues from the last leaf that will: that is the spread the book is heading to.
      const live = [...turnsRef.current].reverse().find((t) => isLive(motions.current.get(t.id)));
      // Turning the other way while leaves are in the air undoes the newest one: the page
      // you flipped forward turns back in your hand, curl and shadow and all, rather than
      // vanishing. (A single page just chains — its leaves are blank-backed.)
      if (live && !single && live.dir !== dir) {
        const m = motions.current.get(live.id);
        if (!m) return false;
        m.target = 0;
        m.done = false;
        m.active = true;
        m.dragging = false;
        // New array identity: the arrows and the prefetch window follow where the book is heading.
        setTurns([...turnsRef.current]);
        return true;
      }
      // Too many in the air: land the oldest where it is. At a held key's repeat rate it is
      // already nearly there, and a flurry's speed-up keeps it so.
      while (turnsRef.current.length >= MAX_LEAVES) {
        const oldest = motions.current.get(turnsRef.current[0].id);
        if (!oldest) break;
        oldest.progress = oldest.target;
        oldest.done = true;
        flushLanded();
      }

      const fromK = live ? live.target : kRef.current;
      const target = dir === 'next' ? fromK + 1 : fromK - 1;
      if (target < 0 || target > maxK) {
        return false;
      }
      const cur = view(fromK);
      const dest = view(target);
      [cur.left, cur.right, dest.left, dest.right].forEach((n) => n && ensurePage(n));

      let t: Turn;
      if (single) {
        t = {
          id: ++turnId.current,
          dir,
          from: fromK,
          target,
          side: 'right',
          front: cur.right,
          back: 0,
        };
      } else if (dir === 'next') {
        t = {
          id: ++turnId.current,
          dir,
          from: fromK,
          target,
          side: 'right',
          front: cur.right,
          back: dest.left,
        };
      } else {
        t = {
          id: ++turnId.current,
          dir,
          from: fromK,
          target,
          side: 'left',
          front: cur.left,
          back: dest.right,
        };
      }

      const m: LeafMotion = {
        progress: 0,
        target: viaDrag ? 0 : 1,
        active: !viaDrag,
        v: 0,
        dragTarget: 0,
        tilt: 0,
        dragging: viaDrag,
        done: false,
      };
      motions.current.set(t.id, m);
      if (viaDrag) dragLeaf.current = m;
      turnsRef.current = [...turnsRef.current, t];
      setTurns(turnsRef.current);
      return true;
    },
    [maxK, view, single, ensurePage, flushLanded],
  );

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
    if (dragLeaf.current) return;
    pending.current = true;
    moved.current = false;
    dragStartX.current = e.clientX;
    dragStartY.current = e.clientY;
    lastX.current = e.clientX;
    lastT.current = e.timeStamp;
    velocity.current = 0;
    wrapRef.current?.setPointerCapture(e.pointerId);
  };

  const onPointerMove = (e: React.PointerEvent) => {
    if (!pending.current && !dragLeaf.current) return;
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
      // Measure from where the turn began so the leaf starts flat under the finger.
      dragStartX.current = e.clientX;
      dragStartY.current = e.clientY;
      lastX.current = e.clientX;
      lastT.current = e.timeStamp;
      return;
    }
    const m = dragLeaf.current;
    const t = turnsRef.current[turnsRef.current.length - 1];
    if (!m || !t) return;
    const ddx = e.clientX - dragStartX.current;
    const ddy = e.clientY - dragStartY.current;
    // Forward turns advance as you drag left; backward turns as you drag right.
    const signed = t.dir === 'next' ? -ddx : ddx;
    m.dragTarget = Math.min(1, Math.max(0, signed / dragSpan()));
    const dt = e.timeStamp - lastT.current;
    if (dt > 0) {
      const v = ((e.clientX - lastX.current) / dt) * (t.dir === 'next' ? -1 : 1);
      velocity.current = velocity.current * 0.6 + v * 0.4;
    }
    lastX.current = e.clientX;
    lastT.current = e.timeStamp;
    // Vertical follow: drag up/down leans the page the same way (clamped).
    const h = wrapRef.current?.clientHeight ?? 600;
    m.tilt = Math.max(-1, Math.min(1, ddy / (h * 0.5)));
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
    const m = dragLeaf.current;
    if (!m) return;
    dragLeaf.current = null;
    m.dragging = false;
    // Past halfway, or flicked quickly the way the page is turning, completes the turn.
    const flick = velocity.current > 0.5 && m.progress > 0.04;
    const target = e.type === 'pointercancel' ? 0 : m.progress > 0.5 || flick ? 1 : 0;
    // Hand the flick's speed to the settle spring so a fast throw keeps its momentum.
    const v = Math.max(-5, Math.min(5, (velocity.current * 1000) / dragSpan()));
    m.target = target;
    m.v = e.type === 'pointercancel' ? 0 : v;
    m.active = true;
  };

  // ─── Keyboard + hold-to-flip ─────────────────────────────────────────────────
  // Arrow keys turn a page; the browser's own key-repeat (held arrow) chains turns, and
  // because turns overlap — each leaf springs on its own — the flips stay smooth at any
  // repeat rate.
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
  // can rip through pages without machine-gunning the button. The repeat accelerates the
  // longer the arrow is held — a slow start for a few pages, then a rapid riffle.
  const HOLD_DELAY = 450; // ms held before auto-repeat begins
  const HOLD_START = 240; // ms between the first auto-repeated turns
  const HOLD_MIN = 55; // ms between turns once fully ramped
  const HOLD_RAMP = 0.86; // each repeat waits this fraction of the last
  // pointerdown only *arms* the repeat — the first turn comes from onClick, so a
  // tap never double-fires. The cooldown gives a deliberate pause before speed-up.
  const startHold = useCallback(
    (dir: Dir) => {
      stopHold();
      holdFired.current = false;
      const repeat = (wait: number) => {
        holdTimer.current = setTimeout(() => {
          if (!beginTurn(dir, false)) {
            stopHold();
            return;
          }
          repeat(Math.max(HOLD_MIN, wait * HOLD_RAMP));
        }, wait);
      };
      holdDelay.current = setTimeout(() => {
        holdFired.current = true;
        if (!beginTurn(dir, false)) return;
        repeat(HOLD_START);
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

  // Gate the arrows on the page we'll be on once every leaf in the air has landed, not on
  // whether an animation is running — turns chain, so the only reason to hide an arrow is
  // hitting the book's edge.
  const canPrev = effK > 0;
  const canNext = effK < maxK;

  // The pages lying under the leaves. Leaves land on the page they lift off and lift off the
  // page they reveal, so the side a leaf lands on shows the last page to have landed (the
  // committed spread) and the side it leaves shows what the last leaf in the air reveals.
  // (A single page only has the right-hand side.) Leaves go the same way for as long as they
  // overlap, so one rule covers the lot.
  const lead = view(effK);
  const landed = view(k);
  const lastDir = turns[turns.length - 1]?.dir;
  const base: Spread =
    !turns.length || single
      ? { left: single ? 0 : landed.left, right: lead.right }
      : lastDir === 'next'
        ? { left: landed.left, right: lead.right }
        : { left: lead.left, right: landed.right };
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
      // Read by the book flight (book-flight.ts) to land the flown book on this one.
      data-page-aspect={aspect}
      data-single={single ? 'true' : 'false'}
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
            turns={turns}
            motions={motions}
            getTex={getTex}
            blank={blank}
            dye={dye}
            onLeafDone={onLeafDone}
          />
        </Canvas>
      </div>

      <IconButton icon={ChevronLeft} label={t('previous-page', {
          defaultValue: 'Previous page',
        })} size="icon-sm" showTooltip={false} className="lib-reader__nav lib-reader__nav--prev" onClick={() => navClick('prev')} onPointerDown={(e) => { e.preventDefault(); startHold('prev'); }} onPointerUp={stopHold} onPointerLeave={stopHold} onPointerCancel={stopHold} disabled={!canPrev} />
      <IconButton icon={ChevronRight} label={t('next-page', {
          defaultValue: 'Next page',
        })} size="icon-sm" showTooltip={false} className="lib-reader__nav lib-reader__nav--next" onClick={() => navClick('next')} onPointerDown={(e) => { e.preventDefault(); startHold('next'); }} onPointerUp={stopHold} onPointerLeave={stopHold} onPointerCancel={stopHold} disabled={!canNext} />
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
  turns: Turn[];
  motions: React.RefObject<Map<number, LeafMotion>>;
  getTex: (n: number) => THREE.Texture | undefined;
  blank: string | undefined;
  dye: Dye;
  onLeafDone: (id: number) => void;
};

function Scene({ aspect, single, contentW, contentH, base, turns, motions, getTex, blank, dye, onLeafDone }: SceneProps) {
  // Centre the content: a single page hinges at its left edge, so shift it so the
  // page (not the spine) is centred; a two-page spread is already centred at x=0.
  const groupX = single ? -aspect / 2 : 0;

  return (
    <>
      <Fit width={contentW} height={contentH} />
      <group position={[groupX, 0, 0]}>
        {/* Static pages painted under the turning leaves. */}
        {base.left > 0 && <PageMesh tex={getTex(base.left)} cx={-aspect / 2} w={aspect} side={-1} blank={blank} dye={dye} />}
        {base.right > 0 && <PageMesh tex={getTex(base.right)} cx={aspect / 2} w={aspect} side={1} blank={blank} dye={dye} />}

        {turns.map((turn, index) => {
          const motion = motions.current.get(turn.id);
          if (!motion) return null;
          return (
            <Leaf
              key={turn.id}
              turn={turn}
              index={index}
              flock={turns.length}
              w={aspect}
              single={single}
              frontTex={getTex(turn.front)}
              backTex={turn.back ? getTex(turn.back) : undefined}
              motion={motion}
              blank={blank}
              dye={dye}
              onDone={onLeafDone}
              hasLeft={base.left > 0}
              hasRight={base.right > 0}
            />
          );
        })}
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
const PAGE_VARYINGS = 'varying float vSpine;\nvarying float vLit;\nvarying float vLift;\n';
// Pages at rest carry no shading at all (`vLift` is 0, `vLit` is full): the gutter dip and the light
// falloff belong to a leaf that is in the air, and they ease in and out with its height so a leaf
// landing flat is pixel-identical to the page it lands on — nothing to pop when it hands over.
// (`vLift` is the sine of the turn: the leaf's height, so the shading is strongest mid-air and
// tapers to exactly nothing as it comes to rest, however long the spring's tail takes.)
const PAGE_FRAGMENT = `#include <dithering_fragment>
         float _gutter = mix(1.0, mix(0.88, 1.0, smoothstep(0.0, 0.07, vSpine)), vLift);
         float _lit = mix(1.0, mix(0.72, 1.0, clamp(abs(vLit) / 0.92, 0.0, 1.0)), vLift);
         gl_FragColor.rgb *= _gutter * _lit;`;

/**
 * The reader's page and text colours, shared by every sheet of the book, so a change of colour is a change of three
 * numbers. The sum is `inkPixel`'s: lightness runs from the text colour to the page colour and a pixel's own colour
 * stays on top. A picture keeps its colours on a dark page and lies on the paper of a light one.
 */
type Dye = {
  uInk: { value: number };
  uPaper: { value: THREE.Vector3 };
  uText: { value: THREE.Vector3 };
};

function makeDye(): Dye {
  return { uInk: { value: 0 }, uPaper: { value: new THREE.Vector3() }, uText: { value: new THREE.Vector3() } };
}

function setDye(dye: Dye, colors: PaperColors | undefined): void {
  dye.uInk.value = colors ? 1 : 0;
  if (!colors) return;
  // The sum is done on the colours as the screen gets them.
  const rgb = (hex: string, to: THREE.Vector3) => {
    const { r, g, b } = parseHex(hex);
    to.set(r / 255, g / 255, b / 255);
  };
  rgb(colors.page, dye.uPaper.value);
  rgb(colors.text, dye.uText.value);
}

const DYE_UNIFORMS = `
  uniform float uInk;
  uniform vec3 uPaper;
  uniform vec3 uText;
  uniform vec4 uPicture[${MAX_PICTURES}];
`;
const LUMA = 'vec3(0.2126, 0.7152, 0.0722)';
const DYE_FRAGMENT = `
         if (uInk > 0.5) {
           vec3 _own = gl_FragColor.rgb;
           float _light = dot(_own, ${LUMA});
           vec3 _inked = clamp(mix(uText, uPaper, _light) + (_own - _light) * ${INK_KEEP}, 0.0, 1.0);
           #ifdef USE_MAP
             vec2 _at = vec2(vMapUv.x, 1.0 - vMapUv.y);
             float _picture = 0.0;
             for (int i = 0; i < ${MAX_PICTURES}; i++) {
               vec4 _b = uPicture[i];
               if (_at.x >= _b.x && _at.y >= _b.y && _at.x <= _b.z && _at.y <= _b.w) _picture = 1.0;
             }
             vec3 _kept = dot(uPaper, ${LUMA}) > 0.66 ? _own * uPaper : _own;
             _inked = mix(_inked, _kept, _picture);
           #endif
           gl_FragColor.rgb = _inked;
         }`;

/** The rest of a sheet's fragment shader: its colours, then its shading. */
const dyed = (fragment: string) =>
  DYE_UNIFORMS +
  PAGE_VARYINGS +
  fragment.replace('#include <dithering_fragment>', PAGE_FRAGMENT.replace('\n', `${DYE_FRAGMENT}\n`));

/** Where the page's pictures are, as the shader reads them. An empty box holds no point. */
function pictureUniform(tex: THREE.Texture | null | undefined): THREE.Vector4[] {
  const boxes = (tex?.userData.pictures ?? []) as PictureBox[];
  return Array.from({ length: MAX_PICTURES }, (_, i) => new THREE.Vector4(...(boxes[i] ?? [1, 1, 0, 0])));
}

/** A flat, unshaded page plane. `side` is +1 for the right page, -1 for the left. */
function PageMesh({
  tex,
  cx,
  w,
  side,
  blank = '#f1f1ee',
  dye,
}: {
  tex?: THREE.Texture;
  cx: number;
  w: number;
  side: 1 | -1;
  blank?: string | undefined;
  dye: Dye;
}) {
  // A page that mounts with its texture already in hand (the left page the first time a turn
  // lands off the cover) must be created WITH the map: assigning it in the effect below would
  // paint the first frame as blank paper, a flash right as the leaf hands over.
  const latestTex = useRef(tex);
  latestTex.current = tex;
  const latestBlank = useRef(blank);
  latestBlank.current = blank;
  const [pictures] = useState(() => ({ value: pictureUniform(tex) }));
  const mat = useMemo(() => {
    const first = latestTex.current;
    const m = new THREE.MeshBasicMaterial({
      map: first ?? null,
      color: first ? '#ffffff' : latestBlank.current,
      toneMapped: false,
    });
    m.onBeforeCompile = (sh) => {
      Object.assign(sh.uniforms, dye, { uPicture: pictures });
      sh.vertexShader =
        PAGE_VARYINGS +
        sh.vertexShader.replace(
          '#include <begin_vertex>',
          `#include <begin_vertex>
           vSpine = ${side > 0 ? `(position.x + ${(w / 2).toFixed(5)})` : `(${(w / 2).toFixed(5)} - position.x)`} / ${w.toFixed(5)};
           vLit = 0.92;
           vLift = 0.0;`,
        );
      sh.fragmentShader = dyed(sh.fragmentShader);
    };
    return m;
  }, [w, side, dye, pictures]);
  useEffect(() => () => mat.dispose(), [mat]);
  // A material first compiled without a `map` won't enable the USE_MAP shader path
  // just because a map is later assigned — force a recompile when the texture arrives
  // so the page stops showing the blank fallback colour.
  useEffect(() => {
    mat.map = tex ?? null;
    mat.color.set(tex ? '#ffffff' : blank);
    pictures.value = pictureUniform(tex);
    mat.needsUpdate = true;
  }, [tex, mat, blank, pictures]);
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
  index,
  flock,
  w,
  single,
  frontTex,
  backTex,
  motion,
  blank,
  dye,
  onDone,
  hasLeft,
  hasRight,
}: {
  turn: Turn;
  /** Position in the stack of leaves in the air (0 = oldest). */
  index: number;
  /** How many leaves are in the air; they all speed up together so a flurry never backs up. */
  flock: number;
  w: number;
  single: boolean;
  frontTex?: THREE.Texture;
  backTex?: THREE.Texture;
  motion: LeafMotion;
  blank: string | undefined;
  dye: Dye;
  onDone: (id: number) => void;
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
  const group = useRef<THREE.Group>(null);
  // Read inside the frame loop without re-subscribing it.
  const flockRef = useRef(flock);
  flockRef.current = flock;
  const indexRef = useRef(index);
  indexRef.current = index;

  // Front face draws the store's texture directly. The back face needs the page
  // mirrored (it's seen from behind), so we clone the shared texture — a clone shares
  // the same GPU image but carries its own UV transform — and flip it horizontally.
  // The clone is ours to dispose; the store-owned front texture is never disposed here.
  const frontMat = useMemo(
    () => makeLeafMaterial(frontTex ?? null, THREE.FrontSide, w, side, planeOffset, uniforms, dye, blank ?? '#fbfbf9'),
    [frontTex, w, side, planeOffset, uniforms, dye, blank],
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
    return makeLeafMaterial(map, THREE.BackSide, w, side, planeOffset, uniforms, dye, blank ?? '#f1efe9');
  }, [backTex, w, side, planeOffset, uniforms, dye, blank]);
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
    const m = motion;
    // Arrived and waiting for older leaves to land (or for React to unmount it): stay put.
    if (!m.done) {
      if (m.active) {
        // A critically damped spring, started with the speed you let go at. A tap starts
        // from rest, so the page lifts gently and then sweeps; a flick keeps its momentum.
        // Run faster the more leaves are in the air, so rapid turns ripple through instead
        // of queueing behind each other.
        const rate = Math.min(MAX_FLURRY_SPEED, 1 + FLURRY_SPEEDUP * (flockRef.current - 1));
        const K = 140;
        const C = 2 * Math.sqrt(K);
        let v = m.v;
        let p = m.progress;
        const dt = delta * rate;
        const steps = Math.max(1, Math.ceil(dt / (1 / 240)));
        const h = dt / steps;
        for (let i = 0; i < steps; i++) {
          v += (K * (m.target - p) - C * v) * h;
          p += v * h;
          if (p < 0 || p > 1) {
            p = Math.min(1, Math.max(0, p));
            v = 0;
          }
        }
        m.v = v;
        m.progress = p;
        // Ease the vertical lean back to neutral as the turn settles.
        m.tilt = THREE.MathUtils.damp(m.tilt, 0, 9, delta);
        if (Math.abs(p - m.target) < 0.0008 && Math.abs(v) < 0.03) {
          m.progress = m.target;
          m.active = false;
          m.v = 0;
          onDone(turn.id);
        }
      } else if (m.dragging) {
        // Mid-drag: the leaf chases the finger, so the paper has a little weight.
        m.progress = THREE.MathUtils.damp(m.progress, m.dragTarget, 30, delta);
      }
    }
    const p = m.progress;
    if (delta > 0) speed.current = THREE.MathUtils.lerp(speed.current, (p - lastP.current) / delta, 0.35);
    lastP.current = p;
    // The free edge leads while a finger pulls it, relaxes to a gentle droop as the page
    // settles, and trails when the page is flung (air resists the edge).
    const bendTarget = THREE.MathUtils.clamp((m.dragging ? 0.5 : 0.2) - 0.1 * speed.current, -0.45, 0.8);
    uniforms.uBend.value = THREE.MathUtils.damp(uniforms.uBend.value, bendTarget, 12, delta);
    uniforms.uProgress.value = p;
    uniforms.uTilt.value = m.tilt;
    // Stack order: on the origin pile a younger leaf lies under an older one; on the far
    // pile it lies on top. Blending on the turn keeps that continuous as they cross. The
    // separation is relative — a lone leaf, the newest leaf at lift-off and the oldest at
    // landing all sit at the depth of the page itself — so a leaf hands over to the static
    // page at the exact same scale and position, with nothing to shift.
    if (group.current) {
      const n = flockRef.current;
      const i = indexRef.current;
      const c = Math.cos(p * Math.PI);
      group.current.position.z = LEAF_BASE_Z + (LEAF_Z * ((n - 1 - i) * (1 + c) + i * (1 - c))) / 2;
    }
    // In single-page mode the leaf's back is blank paper (there's no facing page), so
    // it would pop out of existence when the turn commits. The back only becomes
    // visible past halfway, so fade it from there to gone — it dissolves, never snaps.
    backMat.opacity = single ? THREE.MathUtils.clamp((1 - p) / 0.5, 0, 1) : 1;
  });

  return (
    <group ref={group} position={[0, 0, LEAF_BASE_Z]}>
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
 * the paper is near the page and softens as it lifts. Its strength follows the leaf's height
 * (sin of the turn), so it grows as the leaf rises and tapers to nothing as it comes to
 * rest — a leaf lying flat, at either end, casts no shadow and leaves no band behind.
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
            float lift = smoothstep(0.0, 0.8, sin(uProgress * 3.14159265));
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
  dye: Dye,
  blank: string,
): THREE.MeshBasicMaterial {
  const m = new THREE.MeshBasicMaterial({
    map: map ?? null,
    color: map ? '#ffffff' : blank,
    side: faceSide,
    toneMapped: false,
  });
  const pictures = { value: pictureUniform(map) };
  m.onBeforeCompile = (sh) => {
    Object.assign(sh.uniforms, dye, { uPicture: pictures });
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
         vLit = dot(vec2(-uSide * sin(_theta), cos(_theta)), normalize(vec2(-0.4, 0.92)));
         vLift = sin(uProgress * 3.14159265);`,
      );
    sh.fragmentShader = dyed(sh.fragmentShader);
  };
  return m;
}
