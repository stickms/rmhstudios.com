/**
 * The docked globe's two gestures on a touch screen (Orbit, owner 2026-12-14: "apple-designed human interfacing with the
 * swipe up tab bar"), the maths only. lib/globe/view.ts feeds it the press; components/shell/GlobeNav.tsx draws it.
 *
 *  - PULL: a press on the docked ball that sets off upward. The ball follows the finger 1:1 toward the middle of the
 *    screen and grows as it goes, the veil coming up with it; let go and it carries on to open, or falls back, by where
 *    the release was heading, not only where it was (the projection below), so a short flick opens it as surely as a
 *    long drag.
 *  - SWIPE: a press that sets off sideways turns the planet as before, and on release steps to the neighbouring section,
 *    as a swipe along the iPhone's home bar steps to the neighbouring app.
 *  - Anything else is a TURN: the ball spins under the finger, and nothing else happens.
 *
 * The decision is made once, at the first 10px of travel, by the larger axis (with a 1.2 margin, so a diagonal does not
 * flip between them), and holds for the rest of the press.
 */

export type DockGestureKind = 'pending' | 'pull' | 'swipe' | 'turn';

/** Travel before the press is read, px. */
export const DECIDE_PX = 10;
const AXIS_MARGIN = 1.2;

/** What the first `DECIDE_PX` of travel make of a press. `dx`, `dy` from where it started (y grows downward). */
export function classifyDockGesture(dx: number, dy: number): DockGestureKind {
  const ax = Math.abs(dx);
  const ay = Math.abs(dy);
  if (Math.max(ax, ay) < DECIDE_PX) return 'pending';
  if (dy < 0 && ay > ax * AXIS_MARGIN) return 'pull';
  if (ax > ay * AXIS_MARGIN) return 'swipe';
  return 'turn';
}

/**
 * Where a release is heading: its offset plus the distance its velocity would still carry it under UIKit's normal
 * scroll deceleration (0.998 per ms), so `projected = d + v * r / (1 - r)` with `v` in px per ms. A flick at 1 px/ms
 * travels on about 500px; held still at release, the projection is the offset itself.
 */
export function project(offset: number, velocity: number, rate = 0.998): number {
  return offset + (velocity * rate) / (1 - rate);
}

/** A pull lets go: open when it is heading past a third of the way, or flung up hard from anywhere. */
export function pullOpens(dy: number, vy: number, travel: number): boolean {
  if (vy < -0.6) return true;
  if (vy > 0.4) return false;
  return -project(dy, vy, 0.99) > travel / 3;
}

/** A swipe lets go: -1 for the previous section, 1 for the next, 0 to stay. In right-to-left reading the axis flips. */
export function swipeStep(dx: number, vx: number, rtl: boolean): -1 | 0 | 1 {
  const heading = project(dx, vx, 0.99);
  if (Math.abs(heading) < 72 && Math.abs(vx) < 0.5) return 0;
  // A finger moving left brings in what is to the right: the next section (LTR).
  const toNext = heading < 0;
  return (toNext !== rtl ? 1 : -1) as -1 | 1;
}

/**
 * The ball's offset for a pull of `dy` toward a target `travel` px above: 1:1 up to the target, then rubber-banded past
 * it (UIKit's `(1 - 1 / (x * c / d + 1)) * d`, c = 0.55), and rubber-banded downward below the dock.
 */
export function pullOffset(dy: number, travel: number): number {
  const band = (x: number, d: number) => (1 - 1 / ((x * 0.55) / d + 1)) * d;
  if (dy > 0) return band(dy, 120);
  if (-dy <= travel) return dy;
  return -(travel + band(-dy - travel, 160));
}

/** A press's recent positions, for its velocity at release: px per ms over the last ~80ms. */
export class VelocityTracker {
  private samples: Array<{ x: number; y: number; t: number }> = [];

  reset(x: number, y: number, t: number): void {
    this.samples = [{ x, y, t }];
  }

  add(x: number, y: number, t: number): void {
    this.samples.push({ x, y, t });
    while (this.samples.length > 2 && t - this.samples[0]!.t > 80) this.samples.shift();
  }

  /** Velocity now, px per ms; 0 when the finger has rested for more than 80ms. */
  velocity(now: number): { vx: number; vy: number } {
    const s = this.samples;
    const last = s[s.length - 1];
    const first = s[0];
    if (!last || !first || last === first || now - last.t > 80) return { vx: 0, vy: 0 };
    const dt = Math.max(1, last.t - first.t);
    return { vx: (last.x - first.x) / dt, vy: (last.y - first.y) / dt };
  }
}
