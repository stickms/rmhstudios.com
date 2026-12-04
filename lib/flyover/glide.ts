/**
 * Glide (Sprint 16, feature 19, FR-1; reference REF-F44): the wheel eased to its target instead of stepped and "back to
 * the top" glided, all through `window.scrollTo` once a frame. The page stays the truth:
 * the ScrollDriver follows the native scroll, nothing here moves a plane.
 *
 * It is narrow on purpose. It acts only while the flyover is `active`, only for a fine pointer, only for a wheel event
 * with no modifier (a Ctrl or ⌘ wheel is the browser's zoom), only when the wheel's target has no scrollable ancestor
 * below the document (a code block, a menu, a map scrolls natively) and never over a dialog or menu. It never touches
 * the keyboard, the scrollbar, touch, find-in-page, `scrollIntoView` or any programmatic scroll: those stay native, and
 * a glide in progress ends the moment one of them (or a pointer press, a key, a focus change, a dialog opening, the
 * flyover pausing) happens, so a reader is never fought for the scroll position.
 *
 * Only a wheel's notches glide (review of 19, "scroll is sacred"). A trackpad, a Magic Mouse or any other
 * pixel-precise input already scrolls smoothly, on the compositor, with the system's own momentum; easing it again
 * would add latency to the first event and fight the inertia, so every event of such a gesture is left to the browser.
 * A notch is told apart by the event itself (`isNotch`): lines or pages (`deltaMode` 1, 2: Firefox), or a legacy
 * `wheelDeltaY` in whole 120-unit ticks that is not the `−3 × deltaY` a pixel-precise device reports (Chromium,
 * WebKit). Anything else, and the rest of a gesture once one of its events was precise, stays native: when in doubt,
 * native.
 *
 * In-page hash links are the browser's (review of 19): the site already scrolls them smoothly (`scroll-behavior:
 * smooth` on the root, and the router's own `scrollIntoView`), and taking the click cost the fragment navigation's
 * `:target`, `hashchange` and history entry, or, run alongside, lost the move to the router's scroll anyway.
 *
 * Curves and times are the reference's: a wheel notch eases to its target in 0.75 s with `min(1, 1.001 − 2^(−10t))`
 * (fast start, long tail), a fast stream of notches (10 events at 50 a second or faster: a free-spinning wheel) in
 * 0.1 s so it keeps up, 15's click-to-scroll (`to`) in 1.2 s with ease-in-out cubic and "scroll to top" in
 * `clamp(scrollY / 8000, 1.2, 3)` s. Successive notches add to the target, so spinning the wheel carries further.
 *
 * The one cost is a non-passive `wheel` listener (it must be able to `preventDefault`, which routes wheel scrolling
 * through the main thread in Chrome): it is attached only while the flyover is active, on a fine pointer. No frame is
 * pending once a glide has ended (the family returns `false` from `frame`).
 *
 * Framework-free: nothing here imports React or a component.
 */
import { clamp } from '@/lib/core/math';
import { GLIDE_ANCHOR_S, GLIDE_TRACKPAD_S, GLIDE_WHEEL_S, TRACKPAD_EVENTS_PER_S } from './constants';
import type { FlyoverState } from './types';

/** Wheel events the trackpad test looks across. */
export const TRACKPAD_WINDOW = 10;
/** A pause longer than this ends a gesture: the next event starts a fresh window, ms. */
export const TRACKPAD_GAP_MS = 300;
/** A wheel "line" and a "page" in px (`deltaMode` 1 and 2: Firefox, some mice). The page is the viewport's height. */
export const LINE_PX = 40;
/** "Scroll to top": px of scroll per second of glide, and the bounds, s. */
export const TOP_PX_PER_S = 8000;
export const TOP_MIN_S = 1.2;
export const TOP_MAX_S = 3;
/** A scroll position further than this from the one a glide wrote means something else scrolled the page, px. */
export const EXTERNAL_PX = 2;

// ── Curves and times (pure) ─────────────────────────────────────────────────────────────────────────────────────────

/** The wheel curve (REF-F44): `min(1, 1.001 − 2^(−10t))` over `t` in 0..1. */
export function wheelCurve(t: number): number {
  const u = clamp(t, 0, 1);
  return Math.min(1, 1.001 - 2 ** (-10 * u));
}

/** Ease-in-out cubic: the back-to-top glide and 15's click-to-scroll (the reference's in-page link curve). */
export function anchorCurve(t: number): number {
  const u = clamp(t, 0, 1);
  return u < 0.5 ? 4 * u * u * u : 1 - (-2 * u + 2) ** 3 / 2;
}

/** The duration of a wheel glide, s: a trackpad stream follows the fingers, a notch takes its time. */
export function wheelSeconds(trackpad: boolean): number {
  return trackpad ? GLIDE_TRACKPAD_S : GLIDE_WHEEL_S;
}

/** The duration of "scroll to top" from `scrollY`, s: `clamp(scrollY / 8000, 1.2, 3)`. */
export function topSeconds(scrollY: number): number {
  return clamp(scrollY / TOP_PX_PER_S, TOP_MIN_S, TOP_MAX_S);
}

/** A wheel event's vertical delta in px. */
export function wheelPixels(deltaY: number, deltaMode: number, viewportH: number): number {
  if (deltaMode === 1) return deltaY * LINE_PX;
  if (deltaMode === 2) return deltaY * viewportH;
  return deltaY;
}

// ── Trackpad detection (pure) ───────────────────────────────────────────────────────────────────────────────────────

export interface TrackpadDetector {
  /** Note a wheel event at `ms`; true when the input is taken for a trackpad. */
  note(ms: number): boolean;
  reset(): void;
  readonly trackpad: boolean;
}

/**
 * A trackpad streams wheel events (60 a second and more); a mouse wheel gives one per notch. The last
 * `TRACKPAD_WINDOW` events decide: the input is a trackpad when they arrived at `TRACKPAD_EVENTS_PER_S` a second or
 * faster (nine gaps over the time they spanned, in integers so the threshold is exact). Fewer than ten events decide
 * nothing yet, and a pause of `TRACKPAD_GAP_MS` starts the count again.
 */
export function createTrackpadDetector(): TrackpadDetector {
  let times: number[] = [];
  let trackpad = false;
  return {
    note(ms) {
      const last = times[times.length - 1];
      if (last !== undefined && ms - last > TRACKPAD_GAP_MS) {
        times = [];
        trackpad = false;
      }
      times.push(ms);
      if (times.length > TRACKPAD_WINDOW) times.shift();
      if (times.length === TRACKPAD_WINDOW) {
        const first = times[0] ?? ms;
        const span = ms - first;
        trackpad = (TRACKPAD_WINDOW - 1) * 1000 >= TRACKPAD_EVENTS_PER_S * span;
      }
      return trackpad;
    },
    reset() {
      times = [];
      trackpad = false;
    },
    get trackpad() {
      return trackpad;
    },
  };
}

/** One wheel tick in the legacy `wheelDelta` units (Chromium, WebKit). */
export const WHEEL_TICK = 120;

/**
 * True when a wheel event is a mouse wheel's notch, the only input the glide takes. `deltaMode` is read by the caller
 * before any delta (Firefox reports lines only to a page that asks for the mode first). A pixel-precise device
 * (trackpad, Magic Mouse) reports `wheelDeltaY = −3 × deltaY` in Chromium and WebKit, rarely a whole tick; a synthetic
 * event reports 0. Either is not a notch.
 */
export function isNotch(deltaMode: number, deltaY: number, wheelDeltaY: number | undefined): boolean {
  if (deltaMode === 1 || deltaMode === 2) return true;
  if (typeof wheelDeltaY !== 'number' || !Number.isFinite(wheelDeltaY) || wheelDeltaY === 0) return false;
  if (wheelDeltaY % WHEEL_TICK !== 0) return false;
  return Math.abs(wheelDeltaY + 3 * deltaY) > 0.5;
}

// ── Where a glide must not run (pure) ───────────────────────────────────────────────────────────────────────────────

/** The part of an element the exclusions read (an `Element` is one). */
export interface ScrollNode {
  parentElement: ScrollNode | null;
  tagName?: string;
  scrollHeight: number;
  clientHeight: number;
  closest?(selector: string): unknown;
}
export interface ScrollView {
  getComputedStyle(el: never): { overflowY: string };
}

/** Overlays that scroll for themselves and stop a glide: dialogs, menus, listboxes. */
export const OVERLAY_SELECTOR = "dialog, [role='dialog'], [aria-modal='true'], [role='menu'], [role='listbox']";

/**
 * The first element from `target` up (the document and its body excluded) that scrolls vertically on its own: an
 * `overflow` of auto, scroll or overlay with more content than box. Null when the wheel's only scroller is the page.
 */
export function nestedScroller(target: ScrollNode | null, view: ScrollView): ScrollNode | null {
  for (let el = target; el; el = el.parentElement) {
    const tag = el.tagName?.toUpperCase();
    if (tag === 'HTML' || tag === 'BODY') return null;
    let overflow: string;
    try {
      overflow = view.getComputedStyle(el as never).overflowY;
    } catch {
      // Not an element (a synthetic event on the document): nothing to scroll.
      return null;
    }
    if (
      (overflow === 'auto' || overflow === 'scroll' || overflow === 'overlay') &&
      el.scrollHeight > el.clientHeight + 1
    )
      return el;
  }
  return null;
}

/** True when a wheel event on `target` belongs to something other than the page. */
export function wheelBelongsElsewhere(target: ScrollNode | null, view: ScrollView): boolean {
  if (target?.closest?.(OVERLAY_SELECTOR)) return true;
  return nestedScroller(target, view) !== null;
}

/** The modifiers that make a wheel or a click the browser's own (zoom, horizontal scroll, new tab, download). */
export interface Modifiers {
  ctrlKey: boolean;
  metaKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
}
export const hasModifier = (e: Modifiers): boolean => e.ctrlKey || e.metaKey || e.altKey || e.shiftKey;

/**
 * Something other than the glide moved the page: the scroll position is not where the last write put it (touch, the
 * scrollbar, the keyboard's own smooth scroll, `scrollIntoView`). A write beyond the document's end lands on the end,
 * which is not another source.
 */
export function externalScroll(actual: number, commanded: number, max: number): boolean {
  if (Math.abs(actual - commanded) <= EXTERNAL_PX) return false;
  return !(commanded > max && actual >= max - EXTERNAL_PX);
}

// ── The controller ──────────────────────────────────────────────────────────────────────────────────────────────────

export interface WheelLike extends Modifiers {
  deltaX: number;
  deltaY: number;
  deltaMode: number;
  /** The legacy tick delta (Chromium, WebKit; Firefox too): whole ticks of 120 for a notch. */
  wheelDeltaY?: number;
  defaultPrevented: boolean;
  target: ScrollNode | null;
}
export interface GlideEnv {
  /** `performance.now()`, ms. */
  now(): number;
  scrollY(): number;
  /** The furthest the page scrolls now, px. */
  maxScroll(): number;
  viewportH(): number;
  /** The flyover is `active` (not paused, not entering or leaving). */
  active(): boolean;
  /** A fine primary pointer. */
  fine(): boolean;
  /** A dialog has locked the page's scroll. */
  locked(): boolean;
  /** Write the scroll position, instantly (the page's own smooth scrolling must not take it over). */
  scrollTo(y: number): void;
  /** Ask for the next frame. */
  request(): void;
  view: ScrollView;
}

export type GlideCurve = 'wheel' | 'anchor';
interface Run {
  from: number;
  to: number;
  start: number;
  dur: number;
  curve: GlideCurve;
  commanded: number | null;
}

/** Where a run is at `now`, px. */
export function positionAt(run: Pick<Run, 'from' | 'to' | 'start' | 'dur' | 'curve'>, now: number): number {
  const t = run.dur > 0 ? (now - run.start) / (run.dur * 1000) : 1;
  const e = run.curve === 'wheel' ? wheelCurve(t) : anchorCurve(t);
  return run.from + (run.to - run.from) * e;
}

export interface Glide {
  /** A wheel event: true when the glide took it (the caller calls `preventDefault`). */
  wheel(e: WheelLike): boolean;
  /** "Scroll to top": true when the glide took it. */
  toTop(): boolean;
  /** Glide to a document y with the in-page link's curve and time (15's click-to-scroll): true when it took it. */
  to(y: number): boolean;
  /** The glide may run now: the flyover is active, the pointer fine and no dialog holds the page. */
  readonly enabled: boolean;
  /** One frame: write the position. True while a glide wants the next frame. */
  step(now: number, actualY: number): boolean;
  /** End a glide where it stands (a press, a key, a focus change, a dialog). */
  stop(): void;
  readonly gliding: boolean;
  /** The current stream of notches is fast (a free-spinning wheel): it glides in `GLIDE_TRACKPAD_S`. */
  readonly trackpad: boolean;
  /** The current gesture is pixel-precise (a trackpad): it is left to the browser until it pauses. */
  readonly precise: boolean;
  /** The target the glide is heading for, or null. */
  readonly target: number | null;
}

export function createGlide(env: GlideEnv): Glide {
  const detector = createTrackpadDetector();
  let run: Run | null = null;
  // A gesture that had one pixel-precise event is the browser's until it pauses for `TRACKPAD_GAP_MS`.
  let precise = false;
  let lastWheel = Number.NEGATIVE_INFINITY;

  const allowed = (): boolean => env.active() && env.fine() && !env.locked();

  return {
    wheel(e) {
      // The mode before any delta (Firefox's lines are reported only to a page that reads the mode first).
      const mode = e.deltaMode;
      if (e.defaultPrevented || hasModifier(e) || e.deltaY === 0) return false;
      const now = env.now();
      if (now - lastWheel > TRACKPAD_GAP_MS) precise = false;
      lastWheel = now;
      if (!isNotch(mode, e.deltaY, e.wheelDeltaY)) precise = true;
      if (precise) {
        // A trackpad scrolls natively, momentum and all. A glide it interrupts ends where it stands (no jump).
        if (run?.curve === 'wheel') run = null;
        detector.reset();
        return false;
      }
      if (Math.abs(e.deltaX) > Math.abs(e.deltaY)) return false;
      if (!allowed()) return false;
      if (wheelBelongsElsewhere(e.target, env.view)) return false;
      const trackpad = detector.note(now);
      const max = env.maxScroll();
      const current = run ? positionAt(run, now) : env.scrollY();
      const base = run && run.curve === 'wheel' ? run.to : current;
      const to = clamp(base + wheelPixels(e.deltaY, mode, env.viewportH()), 0, max);
      // Nothing to scroll to (the top going up, the end going down): leave the browser its overscroll and its gestures.
      if (!run && Math.abs(to - current) < 0.5) return false;
      run = { from: current, to, start: now, dur: wheelSeconds(trackpad), curve: 'wheel', commanded: null };
      env.request();
      return true;
    },

    toTop() {
      if (!allowed()) return false;
      const now = env.now();
      const from = run ? positionAt(run, now) : env.scrollY();
      if (from < 1) return false;
      run = { from, to: 0, start: now, dur: topSeconds(from), curve: 'anchor', commanded: null };
      env.request();
      return true;
    },

    to(y) {
      if (!allowed() || !Number.isFinite(y)) return false;
      const now = env.now();
      const from = run ? positionAt(run, now) : env.scrollY();
      const to = clamp(y, 0, env.maxScroll());
      if (Math.abs(to - from) < 1) return false;
      run = { from, to, start: now, dur: GLIDE_ANCHOR_S, curve: 'anchor', commanded: null };
      env.request();
      return true;
    },

    step(now, actualY) {
      const r = run;
      if (!r) return false;
      if (!env.active() || env.locked()) {
        run = null;
        return false;
      }
      if (r.commanded !== null && externalScroll(actualY, r.commanded, env.maxScroll())) {
        run = null;
        return false;
      }
      const t = r.dur > 0 ? (now - r.start) / (r.dur * 1000) : 1;
      const y = t >= 1 ? r.to : positionAt(r, now);
      env.scrollTo(y);
      r.commanded = y;
      if (t >= 1) {
        run = null;
        return false;
      }
      return true;
    },

    stop() {
      run = null;
      detector.reset();
    },

    get gliding() {
      return run !== null;
    },
    get trackpad() {
      return detector.trackpad;
    },
    get enabled() {
      return allowed();
    },
    get precise() {
      return precise;
    },
    get target() {
      return run ? run.to : null;
    },
  };
}

// ── The page wiring ─────────────────────────────────────────────────────────────────────────────────────────────────

/** What `attachGlide` needs of the family's context and the page. */
export interface GlideHost {
  win: Window;
  doc: Document;
  request(): void;
  state(): FlyoverState;
  /** Subscribe to the flyover's state. */
  onState(fn: () => void): () => void;
}

export interface GlideHandle {
  /** One frame (the family's `frame`): true while a glide wants the next. */
  frame(now: number, scrollY: number): boolean;
  readonly glide: Glide;
  detach(): void;
}

/**
 * The event `scrollPageToTop` (`components/ui/back-to-top.tsx`, `SCROLL_TOP_EVENT`) raises before it scrolls: the glide
 * cancels it when it takes the scroll. The same literal on both sides (`lib/` never imports `components/`), held equal
 * by the product test.
 */
export const SCROLL_TOP_EVENT = 'rmh:scroll-to-top';

/** Attach the wheel, "Back to top" and stop listeners. Returns the handle the family drives and detaches. */
export function attachGlide(host: GlideHost): GlideHandle {
  const { win, doc } = host;
  const root = doc.documentElement;
  const view = win as unknown as ScrollView;
  const fine = (): boolean => {
    try {
      return win.matchMedia('(pointer: fine)').matches;
    } catch {
      return false;
    }
  };
  const maxScroll = (): number => Math.max(0, root.scrollHeight - win.innerHeight);

  const g = createGlide({
    now: () => win.performance.now(),
    scrollY: () => win.scrollY,
    maxScroll,
    viewportH: () => win.innerHeight,
    active: () => host.state() === 'active',
    fine,
    locked: () => doc.body?.hasAttribute('data-scroll-locked') === true,
    scrollTo: (y) => win.scrollTo({ top: y, left: win.scrollX, behavior: 'instant' }),
    request: host.request,
    view,
  });

  const onWheel = (e: WheelEvent): void => {
    if (g.wheel(e as unknown as WheelLike)) e.preventDefault();
  };
  const stop = (): void => g.stop();
  const onTop = (e: Event): void => {
    if (g.toTop()) e.preventDefault();
  };

  // The non-passive wheel listener routes the browser's wheel scrolling through the main thread, so it is there only
  // while it can take a wheel: the flyover active (not entering, leaving or paused) on a fine pointer.
  let wheelOn = false;
  const syncWheel = (): void => {
    const want = host.state() === 'active' && fine();
    if (want === wheelOn) return;
    wheelOn = want;
    if (want) win.addEventListener('wheel', onWheel, { passive: false });
    else win.removeEventListener('wheel', onWheel);
  };
  syncWheel();
  for (const type of ['pointerdown', 'keydown', 'touchstart'] as const)
    win.addEventListener(type, stop, { capture: true, passive: true });
  doc.addEventListener('focusin', stop);
  win.addEventListener(SCROLL_TOP_EVENT, onTop);
  const offState = host.onState(() => {
    if (host.state() !== 'active') g.stop();
    syncWheel();
  });

  return {
    glide: g,
    frame: (now, scrollY) => g.step(now, scrollY),
    detach() {
      if (wheelOn) win.removeEventListener('wheel', onWheel);
      wheelOn = false;
      for (const type of ['pointerdown', 'keydown', 'touchstart'] as const)
        win.removeEventListener(type, stop, { capture: true });
      doc.removeEventListener('focusin', stop);
      win.removeEventListener(SCROLL_TOP_EVENT, onTop);
      offState();
      g.stop();
    },
  };
}
