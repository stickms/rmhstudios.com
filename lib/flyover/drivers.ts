/**
 * The two drivers that pose planes (Sprint 16, feature 02; plan §Drivers).
 *
 * - ScrollDriver: per plane, one Web Animation on `transform` on the document's `ScrollTimeline`, whose keyframes are
 *   the plane's pose sampled across its scroll window, written as transform lists (`mapToList`: a browser interpolates
 *   those function by function, where it would decompose a pair of matrices and put the rows far off between
 *   keyframes). The compositor moves the scene in the same frame as the scroll with no main-thread work. Keyframes are
 *   rebuilt only when something they depend on changed (or on `invalidate()`). A plane whose keyframes cannot be built
 *   is posed by the FrameDriver.
 * - FrameDriver: writes `planeMatrix` from the scheduler's frame (Firefox, a transition, a game).
 *
 * Both write only `transform` and `transform-origin` on the plane's element, save what was there and give it back on
 * `release`. `setRaise` composites the raise's local rotation on top of either (`composite: 'add'`).
 *
 * The ScrollDriver poses everything through its FrameDriver while `cam.progress < 1` (a transition), and builds its
 * animations the first frame the camera is settled, so the engine may simply call the best driver.
 */
import { FOCUS, FOCUS_PHONE, SCROLL_SAMPLES, WINDOW_ABOVE, WINDOW_BELOW } from './constants';
import {
  listCorners,
  makePlaneMap,
  mapToList,
  planeMapInto,
  planeMatrixString,
  raiseLocalMatrix,
  type PlaneMap,
} from './geometry';
import type { Camera, DocRect, Plane, Pose, Viewport } from './types';

export interface PoseDriver {
  readonly kind: 'scroll' | 'frame';
  /** Poses every plane in `planes` (those inside the window) for this camera and viewport. */
  pose(planes: readonly Plane[], cam: Camera, vp: Viewport): void;
  /** Rebuild the keyframes on the next `pose` (a layout change). */
  invalidate(): void;
  /**
   * Composites the raise (0..1, toward facing the camera) on top of the plane's pose. `ms` asks the ScrollDriver to
   * tween there on the compositor (easeOutCubic); the FrameDriver, and a call without `ms`, set it at once.
   */
  setRaise(plane: Plane, raise: number, ms?: number): void;
  /** Cancels what the driver wrote on the plane's element and gives back what was there. */
  release(plane: Plane): void;
  dispose(): void;
  /** True while this driver needs `pose` called every frame (the FrameDriver with planes; the ScrollDriver with fallbacks). */
  needsFrames(): boolean;
}

/** Midway keyframe error above which a plane gets twice the samples, then falls back to the FrameDriver (V-1), px. */
export const MIDWAY_TOLERANCE_PX = 0.45;
/** A plane within this many viewport heights of the viewport counts as seen when checking interpolation. */
const SEEN_MARGIN = 0.15;
const EASE_OUT_CUBIC = 'cubic-bezier(0.215,0.61,0.355,1)';

// ── Saving and restoring inline writes ──
interface Saved {
  transform: string | null;
  transformPriority: string;
  origin: string | null;
  originPriority: string;
}
interface Saver {
  claimOrigin(el: HTMLElement): void;
  writeTransform(el: HTMLElement, value: string): void;
  restoreTransform(el: HTMLElement): void;
  restoreAll(el: HTMLElement): void;
}

function restore(el: HTMLElement, prop: string, value: string | null, priority: string): void {
  if (value === null) return;
  if (value === '') el.style.removeProperty(prop);
  else el.style.setProperty(prop, value, priority);
}

function makeSaver(): Saver {
  const saved = new Map<HTMLElement, Saved>();
  const entry = (el: HTMLElement): Saved => {
    let s = saved.get(el);
    if (!s) {
      s = { transform: null, transformPriority: '', origin: null, originPriority: '' };
      saved.set(el, s);
    }
    return s;
  };
  return {
    claimOrigin(el) {
      const s = entry(el);
      if (s.origin !== null) return;
      s.origin = el.style.getPropertyValue('transform-origin');
      s.originPriority = el.style.getPropertyPriority('transform-origin');
      el.style.setProperty('transform-origin', '0 0');
    },
    writeTransform(el, value) {
      const s = entry(el);
      if (s.transform === null) {
        s.transform = el.style.getPropertyValue('transform');
        s.transformPriority = el.style.getPropertyPriority('transform');
      }
      el.style.setProperty('transform', value);
    },
    restoreTransform(el) {
      const s = saved.get(el);
      if (!s || s.transform === null) return;
      restore(el, 'transform', s.transform, s.transformPriority);
      s.transform = null;
    },
    restoreAll(el) {
      const s = saved.get(el);
      if (!s) return;
      restore(el, 'transform', s.transform, s.transformPriority);
      restore(el, 'transform-origin', s.origin, s.originPriority);
      saved.delete(el);
    },
  };
}

// ── FrameDriver ──
interface FrameDriverImpl extends PoseDriver {
  /** Gives back the plane's inline transform only (the ScrollDriver keeps the origin). */
  releaseTransform(plane: Plane): void;
  has(plane: Plane): boolean;
}

function makeFrameDriver(saver: Saver): FrameDriverImpl {
  const last = new Map<number, string>();
  const planes = new Map<number, Plane>();
  const raises = new Map<number, number>();
  let lastCam: Camera | null = null;
  let lastVp: Viewport | null = null;

  const write = (plane: Plane, cam: Camera, vp: Viewport): void => {
    const raise = raises.get(plane.id) ?? plane.pose.raise;
    const matrix = planeMatrixString(plane.rect, plane.pose, raise, cam, vp);
    if (last.get(plane.id) === matrix) return;
    saver.claimOrigin(plane.el);
    saver.writeTransform(plane.el, matrix);
    last.set(plane.id, matrix);
    planes.set(plane.id, plane);
  };

  return {
    kind: 'frame',
    pose(list, cam, vp) {
      lastCam = cam;
      lastVp = vp;
      for (let i = 0; i < list.length; i++) write(list[i]!, cam, vp);
    },
    invalidate() {
      last.clear();
    },
    setRaise(plane, raise) {
      raises.set(plane.id, raise);
      last.delete(plane.id);
      if (lastCam && lastVp && planes.has(plane.id)) write(plane, lastCam, lastVp);
    },
    release(plane) {
      saver.restoreAll(plane.el);
      last.delete(plane.id);
      planes.delete(plane.id);
      raises.delete(plane.id);
    },
    releaseTransform(plane) {
      saver.restoreTransform(plane.el);
      last.delete(plane.id);
      planes.delete(plane.id);
    },
    has(plane) {
      return planes.has(plane.id);
    },
    dispose() {
      for (const p of planes.values()) saver.restoreAll(p.el);
      planes.clear();
      last.clear();
      raises.clear();
    },
    needsFrames() {
      return planes.size > 0;
    },
  };
}

export function createFrameDriver(): PoseDriver {
  return makeFrameDriver(makeSaver());
}

// ── ScrollDriver ──
type ScrollTimelineLike = object;
interface AnimatableEl {
  animate(keyframes: Keyframe[], options: Record<string, unknown>): Animation;
}

/** True where the compositor can drive an animation from the document's scroll position (Chrome ≥ 115, Safari ≥ 26). */
export function supportsScrollDriver(): boolean {
  try {
    const g = globalThis as Record<string, unknown>;
    const anim = g['Animation'] as { prototype?: object } | undefined;
    const el = g['Element'] as { prototype?: { animate?: unknown } } | undefined;
    return (
      typeof g['ScrollTimeline'] === 'function' &&
      typeof el?.prototype?.animate === 'function' &&
      !!anim?.prototype &&
      'rangeStart' in anim.prototype
    );
  } catch {
    return false;
  }
}

interface Frame {
  offset: number;
  transform: string;
}
interface Built {
  keyframes: Frame[];
  lo: number;
  hi: number;
  /** Largest interpolation error among the midway checks, px. */
  error: number;
}

const focusFrac = (vp: Viewport): number => (vp.phone ? FOCUS_PHONE : FOCUS);

const mapA = makePlaneMap();
const mapB = makePlaneMap();

/** Offsets of the four corners from the layout box, viewport px: dehomogenised, without the box's own position. */
function relCorners(map: PlaneMap, w: number, h: number, out: Float64Array): void {
  const m = map.m;
  for (let k = 0; k < 4; k++) {
    const lx = k & 1 ? w : 0;
    const ly = k & 2 ? h : 0;
    const wk = m[3]! * lx + m[7]! * ly + m[15]!;
    out[k * 2] = (m[0]! * lx + m[4]! * ly + m[12]!) / wk;
    out[k * 2 + 1] = (m[1]! * lx + m[5]! * ly + m[13]!) / wk;
  }
}

function sampleAt(
  out: PlaneMap,
  rect: DocRect,
  pose: Pose,
  cam: Camera,
  vp: Viewport,
  scrollY: number,
  scratchVp: Viewport,
  scratchCam: Camera,
): PlaneMap {
  scratchVp.scrollY = scrollY;
  scratchCam.focusY = scrollY + focusFrac(vp) * vp.h;
  return planeMapInto(out, rect, pose, 0, scratchCam, scratchVp);
}

interface KeyNode {
  s: number;
  on: boolean;
  /** Corner offsets from the layout box (null off stage). */
  rel: Float64Array | null;
  /** The transform list's parameters (null off stage). */
  params: Float64Array | null;
  /** The offset this node is written at; a step's far side shares its near side's. */
  offset: number;
}

/** A plane gets at most this many keyframes; one that needs more falls back to the FrameDriver. */
const MAX_KEYFRAMES = 160;
/** An interval is split at most this many times (a 5 H window in 24 samples is ~170 px; 5 splits make it ~5 px). */
const MAX_DEPTH = 5;

/**
 * The plane's keyframes over its scroll window: `samples` evenly spaced offsets, a step (two keyframes at one offset)
 * wherever the plane crosses the off-stage boundary, and, where the plane can be seen, extra keyframes between
 * neighbours until the first-order interpolation is within MIDWAY_TOLERANCE_PX of the exact matrix at the midpoint
 * (the browser's decomposed interpolation is checked in the browser case). `error` is what remains above tolerance.
 */
export function buildKeyframes(plane: Plane, cam: Camera, vp: Viewport, samples: number): Built {
  const { rect, pose } = plane;
  const H = vp.h;
  const yc = rect.y + rect.h / 2;
  const lo = Math.max(0, yc - WINDOW_BELOW * H);
  const hi = Math.max(lo + 1, yc + WINDOW_ABOVE * H);
  const span = hi - lo;
  const scratchVp: Viewport = { ...vp };
  const scratchCam: Camera = { ...cam };
  const offsetOf = (s: number) => (s - lo) / span;
  const node = (s: number): KeyNode => {
    const map = sampleAt(mapA, rect, pose, cam, vp, s, scratchVp, scratchCam);
    let rel: Float64Array | null = null;
    let params: Float64Array | null = null;
    if (map.onStage) {
      rel = new Float64Array(8);
      relCorners(map, rect.w, rect.h, rel);
      params = Float64Array.from(map.list);
    }
    return { s, on: map.onStage, rel, params, offset: offsetOf(s) };
  };
  const stringAt = (s: number): string =>
    mapToList(sampleAt(mapA, rect, pose, cam, vp, s, scratchVp, scratchCam), rect, scratchVp);

  // 1. Even samples, with a step wherever the stage changes.
  const nodes: KeyNode[] = [];
  let prev = node(lo);
  nodes.push(prev);
  for (let i = 1; i < samples; i++) {
    const s = i === samples - 1 ? hi : lo + (span * i) / (samples - 1);
    const cur = node(s);
    if (cur.on !== prev.on) {
      let a = prev.s;
      let b = s;
      for (let it = 0; it < 16; it++) {
        const mid = (a + b) / 2;
        if (sampleAt(mapB, rect, pose, cam, vp, mid, scratchVp, scratchCam).onStage === prev.on) a = mid;
        else b = mid;
      }
      const near = node(a);
      const far = node(b);
      far.offset = near.offset;
      if (near.s > prev.s) nodes.push(near);
      nodes.push(far);
    }
    nodes.push(cur);
    prev = cur;
  }

  // 2. Split between on-stage neighbours, where the plane can be seen, until the midpoint is within tolerance.
  const marginPx = SEEN_MARGIN * H;
  let error = 0;
  const extra: KeyNode[] = [];
  const lerped = new Float64Array(9);
  const lerpedCorners = new Float64Array(8);
  const refine = (a: KeyNode, b: KeyNode, depth: number): void => {
    if (!a.on || !b.on || b.s - a.s < 1) return;
    const mid = node((a.s + b.s) / 2);
    if (!mid.on) return;
    let lowest = Infinity;
    let highest = -Infinity;
    for (let k = 0; k < 4; k++) {
      const vy = mid.rel![k * 2 + 1]! + rect.y - mid.s;
      if (vy < lowest) lowest = vy;
      if (vy > highest) highest = vy;
    }
    if (highest < -marginPx || lowest > H + marginPx) return;
    // What the browser draws between the two keyframes: their lists, interpolated function by function.
    for (let k = 0; k < 9; k++) lerped[k] = (a.params![k]! + b.params![k]!) / 2;
    listCorners(lerped, rect.w, rect.h, lerpedCorners);
    let err = 0;
    for (let k = 0; k < 8; k++) {
      const e = Math.abs(mid.rel![k]! - lerpedCorners[k]!);
      if (e > err) err = e;
    }
    if (err <= MIDWAY_TOLERANCE_PX) return;
    if (depth >= MAX_DEPTH || nodes.length + extra.length >= MAX_KEYFRAMES) {
      if (err > error) error = err;
      return;
    }
    extra.push(mid);
    refine(a, mid, depth + 1);
    refine(mid, b, depth + 1);
  };
  for (let i = 1; i < nodes.length; i++) refine(nodes[i - 1]!, nodes[i]!, 0);

  const all = extra.length ? nodes.concat(extra).sort((x, y) => x.s - y.s) : nodes;
  const strings = new Map<KeyNode, string>();
  for (const n of all) strings.set(n, stringAt(n.s));
  return {
    keyframes: all.map((n) => ({ offset: n.offset, transform: strings.get(n)! })),
    lo,
    hi,
    error,
  };
}

interface ScrollState {
  plane: Plane;
  main: Animation | null;
  raiseAnim: Animation | null;
  /** The raise the additive animation currently ends at. */
  raiseShown: number;
  raise: number | undefined;
  raiseMs: number;
  fallback: boolean;
  key: number[];
}

function keyOf(plane: Plane, cam: Camera, vp: Viewport): number[] {
  const { rect, pose } = plane;
  return [
    rect.x,
    rect.y,
    rect.w,
    rect.h,
    pose.lift,
    pose.stand,
    pose.yaw,
    cam.progress,
    vp.w,
    vp.h,
    vp.dpr,
    vp.phone ? 1 : 0,
  ];
}
function sameKey(a: number[], b: number[]): boolean {
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) return false;
  return true;
}

export function createScrollDriver(): PoseDriver {
  const saver = makeSaver();
  const frame = makeFrameDriver(saver);
  const states = new Map<number, ScrollState>();
  let timeline: ScrollTimelineLike | null = null;
  let dirty = false;

  const getTimeline = (): ScrollTimelineLike | null => {
    if (timeline) return timeline;
    try {
      const g = globalThis as Record<string, unknown>;
      const Ctor = g['ScrollTimeline'] as new (init: { source: unknown; axis: string }) => ScrollTimelineLike;
      const doc = g['document'] as { scrollingElement?: unknown; documentElement?: unknown } | undefined;
      timeline = new Ctor({ source: doc?.scrollingElement ?? doc?.documentElement, axis: 'block' });
    } catch {
      timeline = null;
    }
    return timeline;
  };

  const cancel = (a: Animation | null): void => {
    if (!a) return;
    try {
      a.cancel();
    } catch {
      /* already gone */
    }
  };

  /** A scroll offset as the range options want it: a length string (a CSSUnitValue is read as a percentage). */
  const px = (v: number): string => `${Math.round(v * 1000) / 1000}px`;

  /** (Re)creates the additive raise animation; it must be created after the base so it sits above it. */
  const syncRaise = (st: ScrollState, fromShown: number): void => {
    cancel(st.raiseAnim);
    st.raiseAnim = null;
    const target = st.raise ?? st.plane.pose.raise;
    const h = st.plane.rect.h;
    st.raiseShown = target;
    const tween = st.raiseMs > 0 && fromShown !== target;
    if (target === 0 && !tween) {
      st.raiseMs = 0;
      return;
    }
    const el = st.plane.el as unknown as AnimatableEl;
    const to = raiseLocalMatrix(target, h);
    const from = tween ? raiseLocalMatrix(fromShown, h) : to;
    try {
      st.raiseAnim = el.animate(
        [{ transform: from }, { transform: to }] as Keyframe[],
        tween
          ? { duration: st.raiseMs, easing: EASE_OUT_CUBIC, fill: 'forwards', composite: 'add' }
          : { duration: 1, fill: 'forwards', composite: 'add' },
      );
    } catch {
      st.raiseAnim = null;
    }
    st.raiseMs = 0;
  };

  const rebuild = (st: ScrollState, cam: Camera, vp: Viewport): boolean => {
    const tl = getTimeline();
    if (!tl) return false;
    let built = buildKeyframes(st.plane, cam, vp, SCROLL_SAMPLES);
    if (built.error > MIDWAY_TOLERANCE_PX) built = buildKeyframes(st.plane, cam, vp, SCROLL_SAMPLES * 2);
    if (built.error > MIDWAY_TOLERANCE_PX) return false;
    let anim: Animation;
    try {
      anim = (st.plane.el as unknown as AnimatableEl).animate(built.keyframes as unknown as Keyframe[], {
        timeline: tl,
        rangeStart: px(built.lo),
        rangeEnd: px(built.hi),
        fill: 'both',
        easing: 'linear',
      });
      // Engines that ignore the range options on animate() still honour the properties.
      const ranged = anim as unknown as { rangeStart?: unknown; rangeEnd?: unknown };
      ranged.rangeStart = px(built.lo);
      ranged.rangeEnd = px(built.hi);
    } catch {
      return false;
    }
    const shown = st.raiseAnim ? st.raiseShown : 0;
    cancel(st.main);
    st.main = anim;
    syncRaise(st, shown);
    return true;
  };

  return {
    kind: 'scroll',
    pose(planes, cam, vp) {
      if (cam.progress < 1) {
        // A transition: the FrameDriver poses everything; animations are dropped after the frame's writes.
        for (let i = 0; i < planes.length; i++) {
          const st = states.get(planes[i]!.id);
          if (st?.raise !== undefined) frame.setRaise(planes[i]!, st.raise);
        }
        frame.pose(planes, cam, vp);
        for (let i = 0; i < planes.length; i++) {
          const st = states.get(planes[i]!.id);
          if (st) {
            cancel(st.main);
            cancel(st.raiseAnim);
            st.main = null;
            st.raiseAnim = null;
            st.key = [];
          }
        }
        return;
      }
      for (let i = 0; i < planes.length; i++) {
        const plane = planes[i]!;
        let st = states.get(plane.id);
        if (!st) {
          st = {
            plane,
            main: null,
            raiseAnim: null,
            raiseShown: 0,
            raise: undefined,
            raiseMs: 0,
            fallback: false,
            key: [],
          };
          states.set(plane.id, st);
        }
        st.plane = plane;
        saver.claimOrigin(plane.el);
        const key = keyOf(plane, cam, vp);
        if (st.main && !dirty && sameKey(st.key, key)) {
          if ((st.raise ?? plane.pose.raise) !== st.raiseShown) syncRaise(st, st.raiseShown);
          continue;
        }
        if (st.fallback && !dirty && sameKey(st.key, key)) {
          frame.pose([plane], cam, vp);
          continue;
        }
        st.key = key;
        if (rebuild(st, cam, vp)) {
          st.fallback = false;
          // The animation is in place; only now give back any inline transform the FrameDriver had written.
          if (frame.has(plane)) frame.releaseTransform(plane);
        } else {
          st.fallback = true;
          cancel(st.main);
          cancel(st.raiseAnim);
          st.main = null;
          st.raiseAnim = null;
          if (st.raise !== undefined) frame.setRaise(plane, st.raise);
          frame.pose([plane], cam, vp);
        }
      }
      dirty = false;
    },
    invalidate() {
      dirty = true;
      frame.invalidate();
    },
    setRaise(plane, raise, ms = 0) {
      const st = states.get(plane.id);
      if (!st) {
        // Not posed yet: remember it for when it is.
        states.set(plane.id, {
          plane,
          main: null,
          raiseAnim: null,
          raiseShown: 0,
          raise,
          raiseMs: 0,
          fallback: false,
          key: [],
        });
        return;
      }
      st.raise = raise;
      st.raiseMs = ms;
      frame.setRaise(plane, raise);
      if (st.main) syncRaise(st, st.raiseShown);
    },
    release(plane) {
      const st = states.get(plane.id);
      if (st) {
        cancel(st.main);
        cancel(st.raiseAnim);
        states.delete(plane.id);
      }
      frame.release(plane);
      saver.restoreAll(plane.el);
    },
    dispose() {
      for (const st of states.values()) {
        cancel(st.main);
        cancel(st.raiseAnim);
        saver.restoreAll(st.plane.el);
      }
      states.clear();
      frame.dispose();
      timeline = null;
    },
    needsFrames() {
      for (const st of states.values()) if (st.fallback) return true;
      return frame.needsFrames();
    },
  };
}
