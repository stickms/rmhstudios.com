/**
 * Keycaps (Sprint 16, feature 11; plan §The plane model, reference F22 and E8). Every button and button-link inside a row,
 * and the action words of a post (`data-fly="key"`), stand off the row by `KEY_LIFT` and tilt `KEY_TILT_DEG` toward the
 * camera like the keys of a keyboard, each with `KEY_DEPTH` of edge drawn in hatching (`plates.ts`). Pressing one pushes it
 * down to the row on a spring (`PRESS_STIFFNESS`, damping e^(-22 t)) and letting go lets it back up with a little
 * overshoot. The spring is visual only: the click is the button's own, and a pointer capture on the key (mouse and pen;
 * a touch is captured by the browser already) keeps the release on it however far the face moved under the pointer,
 * until the pointer is dragged clearly off the key, which gives the capture back so the click is cancelled as on the
 * flat page.
 *
 * A key stands off only as far as it can without rising over what its row holds above it (a post's last line of text): the
 * share of the lift, tilt and edge that fits (`propShare`), all of it where there is room. At most `MAX_KEYS` at once, nearest the focus row first. Minimum quality tier 2. The press spring asks for frames only
 * while it moves.
 */
import { KEY_DEPTH, KEY_LIFT, KEY_TILT_DEG, PRESS_DAMPING, PRESS_STIFFNESS } from '../constants';
import type { DrawingFamily, FamilyContext } from '../types';
import { PosedSet, propShare, toRad, type Posed } from './plates';

/** Keys in the window, in all. */
export const MAX_KEYS = 12;
/** What a key is: a `Button` (also as a link) or a button or link in a post's action group. */
export const KEY_SELECTOR = "[data-slot='button'], [data-fly='key'] :is(button, a[href])";
/** The family's lowest quality tier (plan §Quality tiers: tier 2 adds marks and walls). */
export const KEYCAPS_TIER = 2;

// ── The press spring (pure; tested in node) ─────────────────────────────────────────────────────────────────────────

export interface Spring {
  /** 1 = the key is up, 0 = pushed down to the row. */
  x: number;
  v: number;
}
/** The spring settles when it is this close to its target and this slow. */
const SETTLE_X = 0.002;
const SETTLE_V = 0.02;
/** The integration step, s (semi-implicit Euler is stable here: stiffness 900 is ω = 30 rad/s). */
const SUBSTEP = 1 / 240;
/** Longest frame the spring takes in one go, s (a background tab's first frame back must not fling it). */
const MAX_DT = 1 / 20;

/**
 * Advances `s` toward `target` by `dt` seconds. A mass on a spring of stiffness `PRESS_STIFFNESS` with damping `2 ·
 * PRESS_DAMPING` (the envelope is e^(-22 t)); returns whether it is still moving (and snaps to the target when settled).
 */
export function stepPress(s: Spring, target: number, dt: number): boolean {
  let left = Math.min(Math.max(dt, 0), MAX_DT);
  const c = 2 * PRESS_DAMPING;
  while (left > 0) {
    const h = Math.min(SUBSTEP, left);
    s.v += (-PRESS_STIFFNESS * (s.x - target) - c * s.v) * h;
    s.x += s.v * h;
    left -= h;
  }
  if (Math.abs(s.x - target) < SETTLE_X && Math.abs(s.v) < SETTLE_V) {
    s.x = target;
    s.v = 0;
    return false;
  }
  return true;
}

/** A key's lift for the camera's rise and its press (1 up, 0 down), px. */
export function keyLift(rise: number, press: number): number {
  const r = rise < 0 ? 0 : rise > 1 ? 1 : rise;
  return KEY_LIFT * r * press;
}

// ── The family ──────────────────────────────────────────────────────────────────────────────────────────────────────

interface State {
  readonly ctx: FamilyContext;
  readonly set: PosedSet;
  readonly springs: Map<HTMLElement, Spring>;
  /** The key a pointer is down on (it stays down until the pointer is released). */
  pressed: HTMLElement | null;
  /** The pointer holding the key, and the key's box (viewport px) when it went down, while the key holds a capture. */
  capture: { id: number; rect: DOMRect } | null;
}

/**
 * How far past the key's box at `pointerdown` the pointer may go and still be "on" the sinking key, px: the face moves at
 * most its lift on screen as it sinks. Beyond it the capture is given back, so dragging off a key cancels its click as it
 * does on the flat page (a captured `pointerup` would send the click to the key wherever the pointer was let go).
 */
export const CAPTURE_SLOP = KEY_LIFT;

/** Whether a point is inside a box grown by `slop` on every side. */
export function withinSlop(
  r: Pick<DOMRect, 'left' | 'top' | 'right' | 'bottom'>,
  x: number,
  y: number,
  slop: number,
): boolean {
  return x >= r.left - slop && x <= r.right + slop && y >= r.top - slop && y <= r.bottom + slop;
}

let state: State | null = null;

function springOf(st: State, item: Posed): Spring {
  let s = st.springs.get(item.el);
  if (!s) {
    s = { x: 1, v: 0 };
    st.springs.set(item.el, s);
  }
  return s;
}

function onPointer(st: State, e: PointerEvent | MouseEvent): void {
  const pe = e as PointerEvent;
  if (pe.type === 'pointerdown') {
    if (pe.isPrimary === false || pe.button !== 0) return;
    const target = pe.target as Node | null;
    if (!target) return;
    for (const item of st.set.items.values()) {
      if (!item.el.contains(target)) continue;
      st.pressed = item.el;
      st.capture = null;
      // The face moves under the pointer as the key sinks; the capture keeps the release (and so the click) on the key.
      // A touch is already captured by the browser to what it touched; only a mouse or a pen needs it.
      if (pe.pointerType !== 'touch') {
        try {
          item.el.setPointerCapture(pe.pointerId);
          st.capture = { id: pe.pointerId, rect: item.el.getBoundingClientRect() };
        } catch {
          /* the pointer is gone, or this element cannot capture: the click is whatever the browser makes of it */
        }
      }
      st.ctx.request('physics');
      return;
    }
  } else if (pe.type === 'pointermove') {
    const cap = st.capture;
    if (!st.pressed || !cap || pe.pointerId !== cap.id) return;
    if (withinSlop(cap.rect, pe.clientX, pe.clientY, CAPTURE_SLOP)) return;
    // Dragged off the key: hand the pointer back to the page, so letting go out here clicks nothing (as flat).
    st.capture = null;
    try {
      if (st.pressed.hasPointerCapture(pe.pointerId)) st.pressed.releasePointerCapture(pe.pointerId);
    } catch {
      /* already released */
    }
  } else if (pe.type === 'pointerup' || pe.type === 'pointercancel') {
    st.capture = null;
    if (st.pressed) {
      st.pressed = null;
      st.ctx.request('physics');
    }
  }
}

export const family: DrawingFamily = {
  id: 'keycaps',
  minTier: KEYCAPS_TIER,

  mount(ctx) {
    const st: State = {
      ctx,
      set: new PosedSet(ctx, { selector: KEY_SELECTOR, cap: MAX_KEYS, device: false, ring: true }),
      springs: new Map(),
      pressed: null,
      capture: null,
    };
    state = st;
    ctx.on('pointer', (e) => onPointer(st, e));
  },

  layout(f) {
    state?.set.relayout(f);
  },

  frame(f) {
    const st = state;
    if (!st) return false;
    const waiting = st.set.watch(f);
    st.set.sync(f, f.vp.rtl, f.vp.w / 2);
    const rise = f.cam.rise;
    const stand = toRad(KEY_TILT_DEG) * (rise < 0 ? 0 : rise > 1 ? 1 : rise);
    const depth = KEY_DEPTH * (rise < 0 ? 0 : rise > 1 ? 1 : rise);
    let moving = false;
    for (const [el, item] of st.set.items) {
      const spring = springOf(st, item);
      if (stepPress(spring, st.pressed === el ? 0 : 1, f.dt)) moving = true;
      // Stood off as far as the key can without rising over what the row holds above it (`propShare`).
      const k =
        depth > 0
          ? propShare(
              (y, z) => f.geometry.project(item.rect.x + item.rect.w / 2, y, z, f.cam, f.vp).y,
              item.rect,
              item.row.pose.lift,
              item.ceiling,
              stand,
              depth,
              keyLift(rise, 1),
            )
          : 0;
      st.set.pose(f, item, keyLift(rise, spring.x) * k, stand * k, depth * k);
    }
    for (const el of [...st.springs.keys()]) if (!st.set.items.has(el)) st.springs.delete(el);
    return moving || waiting;
  },

  unmount() {
    const st = state;
    state = null;
    if (!st) return;
    st.set.dispose();
    st.springs.clear();
    st.pressed = null;
    st.capture = null;
  },
};
