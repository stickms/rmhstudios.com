/**
 * The raise sources and the typing hold (Sprint 16, feature 12; plan §Drivers, §Accessibility).
 *
 * A row faces the reader for four reasons, combined by `max`:
 *
 * - READING: the geometry's reading lift (02) tilts whatever is at the reading row. It lives in the sheet's shape, not
 *   in a plane's raise, so it needs nothing here.
 * - HOVER DWELL: on a fine pointer, a row the pointer has rested on for `HOVER_DWELL_MS` rises to 1 over `RAISE_MS`
 *   (easeOutCubic). A touch never raises by hover, and neither does a pinch-zoomed page.
 * - FOCUS: a row holding keyboard focus (Tab, the feed keys; a mouse click that merely focuses a control is not
 *   `:focus-visible` and raises nothing, since a click on a post opens it) rises to 1 at once.
 * - TYPING: focus in an editable element raises its row to 1 at once and holds the camera's focus row on it (eased in
 *   over `RAISE_MS`, and back out on release), so the box being typed in is square to the reader and does not move
 *   under the caret: the row is posed at the height it had when typing began, so a box that grows leaves its top edge
 *   where it is. Ambient motion is suspended. A box the page swaps for another at the same place (a composer that
 *   opens) keeps the hold; one that is gone for longer than `TYPING_GRACE_MS` releases it.
 *
 * A raised row settles back (`RAISE_SETTLE`): linearly as the reader scrolls away from where it rose, reaching nothing
 * after `RAISE_SETTLE` of a viewport height; when another row raises (the newest of hover and focus wins); and, over
 * `RAISE_MS`, when focus and pointer leave. A typing row does not settle with scroll: it stays square while it is typed in.
 *
 * Clicks are never touched: this module listens to nothing itself (the engine forwards passive events) and writes only
 * `plane.pose.raise`, which the engine poses through `planeMatrix` every frame. The engine's frame is therefore the
 * FrameDriver for the whole hold, and a scroll-driven pose hands back to it on release (02 FR-3).
 */
import { clamp01 } from '@/lib/core/math';
import { RAISE_MS, RAISE_SETTLE } from './constants';
import type { DocRect, Plane, PlaneKind, Viewport } from './types';

/** How long the pointer rests on a row before it rises, ms. */
export const HOVER_DWELL_MS = 300;
/** How long after focus moves a scroll counts as revealing the focused control, ms. */
export const FOCUS_REVEAL_MS = 500;
/** How long a typing hold survives its field being replaced (focus out, then in on the new one), ms. */
export const TYPING_GRACE_MS = 250;
/** A replaced box within this many px of where the old one began is the same box. */
const SAME_BOX_PX = 4;
/** The plane kinds a resting pointer raises (a row is a post, a feature a card, prose a paragraph). */
export const HOVER_KINDS: ReadonlySet<PlaneKind> = new Set<PlaneKind>(['row', 'feature', 'prose']);

/** The roles a custom editor exposes instead of a native field (the same list as `isTypingTarget`). */
export const EDITABLE_ROLES = '[role="textbox"], [role="searchbox"], [role="combobox"]';

/**
 * Whether focus in `target` is typing: `isTypingTarget`'s rule (`lib/shortcuts/registry.ts`), repeated here so the
 * engine's lazy chunk does not import the registry's chunk (that edge alone put about 95 B of brotli on every page's
 * critical path, in the installer's preload list; 03's `page-toggle.ts` repeats its guard for the same reason).
 * `pose.product.test.ts` holds the two rules together.
 */
export function isEditable(target: unknown): boolean {
  const el = target as { isContentEditable?: unknown; tagName?: unknown; closest?: (sel: string) => unknown } | null;
  if (!el || typeof el !== 'object' || typeof el.tagName !== 'string') return false;
  if (el.isContentEditable === true) return true;
  if (/^(INPUT|TEXTAREA|SELECT)$/.test(el.tagName)) return true;
  return typeof el.closest === 'function' && el.closest(EDITABLE_ROLES) != null;
}

/** easeOutCubic, 0..1. */
export function easeOutCubic(t: number): number {
  const u = 1 - clamp01(t);
  return 1 - u * u * u;
}

/** The share of a raise that is left once the reader has scrolled `distance` px from where it rose (`h` = viewport height). */
export function scrollSettle(distance: number, h: number): number {
  if (h <= 0) return 1;
  return 1 - clamp01(Math.abs(distance) / (RAISE_SETTLE * h));
}

/** The raise sources combine by `max`. */
export function combineRaise(...levels: number[]): number {
  let out = 0;
  for (const level of levels) if (level > out) out = level;
  return clamp01(out);
}

export interface FocusKind {
  /** The focused element is an editable one (`isTypingTarget`). */
  editable: boolean;
  /** `:focus-visible` matches (a key moved focus, or the control takes text). */
  visible: boolean;
}

export interface PoseOptions {
  /** The content plane containing `el`, or null. */
  planeOf(el: Element | null): Plane | null;
}

export interface PoseStep {
  /** A tween or a dwell is in progress: keep frames coming. */
  active: boolean;
  /** Ask for a frame this many ms from now (the dwell completes then), or null. */
  wakeIn: number | null;
}

export interface PoseController {
  /** The pointer moved onto `el` (any element; the row containing it is what dwells). `fine` is false for touch. */
  pointerOver(el: Element | null, fine: boolean, now: number): void;
  pointerOut(): void;
  focusIn(el: Element, kind: FocusKind, now: number): void;
  focusOut(now: number): void;
  /** `visualViewport.scale > 1`: no hover raise, ambient suspended, until it returns to 1. */
  setPinched(pinched: boolean): void;
  pinched(): boolean;
  /** Compute every raise for this frame and write `plane.pose.raise`. `all` is every plane of the surface. */
  step(now: number, vp: Viewport, all: readonly Plane[]): PoseStep;
  /** Holds the camera's focus row on `plane` (typing does this itself), and releases it. Both ease over `RAISE_MS`. */
  holdFocusRow(plane: Plane, now?: number): void;
  releaseFocusRow(now?: number): void;
  /** The camera's focus row for this frame: `natural` (the scroll's) blended toward the held row's centre, or null. */
  focusFor(natural: number, now: number): number | null;
  /** The held row's rect at the height it had when the hold began, when that differs from its own; else null. */
  frozen(): { plane: Plane; rect: DocRect } | null;
  /** True while a box is being typed in (ambient is suspended). */
  typing(): boolean;
  /** The plane that must be posed even outside the window (the focused one), or null. */
  pinnedPlane(all: readonly Plane[]): Plane | null;
  /** Whether anything is raised or about to be. */
  busy(): boolean;
  /** Puts every raise back to 0. */
  reset(): void;
}

interface Raise {
  plane: Plane;
  /** The level the tween started from, 0..1. */
  from: number;
  to: number;
  t0: number;
  dur: number;
  /** scrollY where it rose; null until the first frame after (a key move scrolls after it focuses). */
  anchor: number | null;
  /** Whether scroll distance settles it. */
  settles: boolean;
  target: 0 | 1;
}

export function createPose(opts: PoseOptions): PoseController {
  const raises = new Map<number, Raise>();
  let hoverPlane: Plane | null = null;
  let hoverSince = 0;
  let hoverDoneAt: number | null = null;
  let focusEl: Element | null = null;
  let focusAt = 0;
  /** Focus moved since the last step: the row it is on is measured from where the page is now (a key scrolled it in). */
  let focusFresh = false;
  let typingEl: Element | null = null;
  let typingLast: Plane | null = null;
  let typingEndedAt: number | null = null;
  /** The held row: its plane, the height and the top it had, and the rect the engine poses it with. */
  let hold: { plane: Plane; h: number; top: number; rect: DocRect } | null = null;
  /** The camera blend toward the held row, 0..1, easing from `from` to `to`. */
  const blend = { from: 0, to: 0, t0: 0 };
  let lastNow = 0;
  let pinchedNow = false;

  const levelOf = (r: Raise, now: number): number => {
    if (r.dur <= 0) return r.to;
    return r.from + (r.to - r.from) * easeOutCubic((now - r.t0) / r.dur);
  };

  const blendAt = (now: number): number =>
    blend.from + (blend.to - blend.from) * easeOutCubic((now - blend.t0) / RAISE_MS);
  const blendTo = (to: 0 | 1, now: number): void => {
    if (blend.to === to) return;
    blend.from = blendAt(now);
    blend.to = to;
    blend.t0 = now;
  };

  const holdFocusRow = (plane: Plane, now: number = lastNow): void => {
    if (hold && hold.plane === plane) {
      blendTo(1, now);
      return;
    }
    if (hold && Math.abs(hold.top - plane.rect.y) <= SAME_BOX_PX) {
      // The same box, replaced: keep the height and the camera as they are.
      hold.plane = plane;
      blendTo(1, now);
      return;
    }
    // The box's own top and its height as they are now: a composer that grows while typed in does not pull the scene.
    hold = { plane, h: plane.rect.h, top: plane.rect.y, rect: { ...plane.rect } };
    blendTo(1, now);
  };
  const releaseFocusRow = (now: number = lastNow): void => {
    blendTo(0, now);
  };

  const api: PoseController = {
    pointerOver(el, fine, now) {
      if (!fine || pinchedNow) {
        api.pointerOut();
        return;
      }
      const plane = opts.planeOf(el);
      if (!plane || !HOVER_KINDS.has(plane.kind)) {
        api.pointerOut();
        return;
      }
      if (plane === hoverPlane) return;
      hoverPlane = plane;
      hoverSince = now;
      hoverDoneAt = null;
    },
    pointerOut() {
      hoverPlane = null;
      hoverDoneAt = null;
    },
    focusIn(el, kind, now) {
      if (kind.editable) {
        typingEl = el;
        focusEl = el;
        focusAt = now;
        focusFresh = true;
        return;
      }
      typingEl = null;
      if (!kind.visible) {
        focusEl = null;
        return;
      }
      focusEl = el;
      focusAt = now;
      focusFresh = true;
    },
    focusOut(now) {
      focusEl = null;
      if (typingEl) {
        typingEl = null;
        typingEndedAt = now;
      }
    },
    setPinched(pinched) {
      pinchedNow = pinched;
      if (pinched) api.pointerOut();
    },
    pinched: () => pinchedNow,

    step(now, vp, all) {
      const present = new Set<Plane>(all);
      if (hoverPlane && !present.has(hoverPlane)) api.pointerOut();
      lastNow = now;
      let typingPlane = typingEl ? opts.planeOf(typingEl) : null;
      const focusPlane = focusEl ? opts.planeOf(focusEl) : null;
      let wakeIn: number | null = null;
      if (typingEl && !typingPlane && typingEndedAt === null) typingEndedAt = now;
      if (typingPlane) {
        typingLast = typingPlane;
        typingEndedAt = null;
      } else if (typingEndedAt !== null && typingLast) {
        // Focus left the box, or the box was swapped for another: the hold waits out the swap.
        const left = TYPING_GRACE_MS - (now - typingEndedAt);
        if (left > 0 && present.has(typingLast)) {
          typingPlane = typingLast;
          wakeIn = left;
        } else {
          typingEndedAt = null;
          typingEl = null;
          typingLast = null;
        }
      }
      if (typingPlane) holdFocusRow(typingPlane, now);
      else if (hold) releaseFocusRow(now);
      if (hold) {
        if (blend.to === 0 && blendAt(now) <= 0.0005) hold = null;
        else {
          const r = hold.plane.rect;
          // The top follows the layout above it; the height stays what it was.
          hold.top = r.y;
          hold.rect.x = r.x;
          hold.rect.y = r.y;
          hold.rect.w = r.w;
          hold.rect.h = hold.h;
        }
      }

      if (hoverPlane && hoverDoneAt === null) {
        const left = HOVER_DWELL_MS - (now - hoverSince);
        if (left <= 0) hoverDoneAt = now;
        else wakeIn = wakeIn === null ? left : Math.min(wakeIn, left);
      }

      // The newest of focus and a completed dwell is the one row that rises; the other settles ("another row raises").
      let winner: Plane | null = null;
      let immediate = false;
      let winnerAt = Number.NEGATIVE_INFINITY;
      if (focusPlane) {
        winner = focusPlane;
        immediate = true;
        winnerAt = focusAt;
      }
      if (hoverPlane && hoverDoneAt !== null && hoverDoneAt > winnerAt) {
        winner = hoverPlane;
        immediate = false;
      }
      const targets = new Map<Plane, { immediate: boolean; settles: boolean }>();
      if (winner) targets.set(winner, { immediate, settles: winner !== typingPlane });
      if (typingPlane) targets.set(typingPlane, { immediate: true, settles: false });

      for (const [plane, how] of targets) {
        const existing = raises.get(plane.id);
        // A key that moves focus scrolls the control into view (smoothly on some pages): that is the page revealing it, not
        // the reader leaving it, so the settle is measured from where the scroll ends up.
        if (existing && plane === focusPlane && (focusFresh || now - focusAt < FOCUS_REVEAL_MS)) existing.anchor = null;
        let r = raises.get(plane.id);
        if (!r) {
          r = { plane, from: 0, to: 0, t0: now, dur: 0, anchor: null, settles: how.settles, target: 0 };
          raises.set(plane.id, r);
        }
        r.plane = plane;
        r.settles = how.settles;
        if (r.target !== 1) {
          const shown = levelOf(r, now);
          r.target = 1;
          r.anchor = null;
          r.from = how.immediate ? 1 : shown;
          r.to = 1;
          r.t0 = now;
          r.dur = how.immediate ? 0 : RAISE_MS;
        } else if (how.immediate && r.to === 1 && r.dur > 0) {
          // Focus arrived while a hover tween was still running: face the reader now.
          r.from = 1;
          r.dur = 0;
        }
      }

      focusFresh = false;
      let active = false;
      for (const [id, r] of [...raises]) {
        if (!present.has(r.plane)) {
          r.plane.pose.raise = 0;
          raises.delete(id);
          continue;
        }
        if (r.target === 1 && !targets.has(r.plane)) {
          r.from = levelOf(r, now);
          r.to = 0;
          r.t0 = now;
          r.dur = RAISE_MS;
          r.target = 0;
        }
        const level = levelOf(r, now);
        if (r.anchor === null) r.anchor = vp.scrollY;
        const factor = r.settles ? scrollSettle(vp.scrollY - r.anchor, vp.h) : 1;
        r.plane.pose.raise = clamp01(level * factor);
        if (r.dur > 0 && now - r.t0 < r.dur) active = true;
        if (r.target === 0 && level <= 0.0005) {
          r.plane.pose.raise = 0;
          raises.delete(id);
        }
      }
      if (hold && blend.from !== blend.to && now - blend.t0 < RAISE_MS) active = true;
      return { active, wakeIn };
    },

    holdFocusRow,
    releaseFocusRow,
    focusFor(natural, now) {
      if (!hold) return null;
      const v = blendAt(now);
      if (v <= 0) return null;
      return natural + (hold.top + hold.h / 2 - natural) * v;
    },
    frozen() {
      return hold && hold.rect.h !== hold.plane.rect.h ? { plane: hold.plane, rect: hold.rect } : null;
    },
    typing: () => typingEl !== null,
    pinnedPlane(all) {
      const el = typingEl ?? focusEl;
      const plane = el ? opts.planeOf(el) : null;
      return plane && all.includes(plane) ? plane : null;
    },
    busy: () => raises.size > 0 || hoverPlane !== null || focusEl !== null,
    reset() {
      for (const r of raises.values()) r.plane.pose.raise = 0;
      raises.clear();
      hoverPlane = null;
      hoverDoneAt = null;
      focusEl = null;
      typingEl = null;
      typingLast = null;
      typingEndedAt = null;
      hold = null;
      blend.from = blend.to = 0;
    },
  };
  return api;
}
