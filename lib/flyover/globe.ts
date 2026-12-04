/**
 * The liquid globe, kept (Sprint 16, feature 09; owner O-16-5; plan §The globe, validation V-7).
 *
 * The globe is the one fixed element above the scene and the flyover never covers it, hides it or replaces it. This
 * module is the flyover's half of that promise, and it is framework-free: it never imports `lib/globe/` or any
 * component. What it does:
 *
 *  - Pause on open. `GlobeNav` raises the bridge's `globe` event when the globe opens or closes. The engine already
 *    pauses on it (`globe-open`: no frames, no ambient, the scene frozen as it was) and resumes on close; here the same
 *    event keeps the keep-out exact and asks the engine to take a fresh picture of the keep-outs when the globe puts
 *    itself away (the bridge's `invalidate`), so a keep-out that covered the whole viewport never outlives the open globe.
 *  - The precise keep-out (P-7). Docked on a phone the globe's lane is its box plus `GLOBE_LANE` px all round (the
 *    circle plus 24 px); docked in the desktop sidebar it is the globe's own box (the sidebar's cell is the engine's);
 *    open, it is the whole viewport (nothing draws while open anyway). Margin reservations skip it; nothing draws in it.
 *  - The kick (V-7). When the camera's speed changes sharply (the lift begins or ends; not the set-down) the flyover raises the bridge's
 *    `globe-kick` with a `dy` in px, which `GlobeNav` forwards to the mounted view. The globe turns a little, as it does
 *    for a page scroll, unless its motion is Still or the device asks for reduced motion (the view decides). Before the
 *    globe is live the event is simply dropped. Later features that move the camera sharply (19's glide and run-out)
 *    call `kickGlobe(dy)`.
 */
import { emitFlyover, onFlyover } from './bridge';
import type { FamilyContext } from './types';

/** How far past the docked globe's box nothing is drawn, px. */
export const GLOBE_LANE = 24;
/** The kick at the lift's start and end, as a share of the viewport's height. */
export const KICK_SHARE = 0.25;
/** A first progress below this is the lift beginning; the set-down begins from settled and reads high. */
export const LIFT_START_BELOW = 0.5;
/** The desktop frame (the sidebar and its globe) begins here, px (site-shell.css). */
export const DESKTOP_MIN_W = 1024;

/** A rectangle in viewport px, the shape of a `DOMRect` the keep-outs need. */
export interface Box {
  left: number;
  top: number;
  right: number;
  bottom: number;
  width: number;
  height: number;
}

export function box(left: number, top: number, right: number, bottom: number): Box {
  return { left, top, right, bottom, width: right - left, height: bottom - top };
}

/** What the module reads from the page. The default reads the real document; a test passes its own. */
export interface GlobeEnv {
  /** The docked globe's box (`.globe-nav__dock`), viewport px; null when there is none. */
  dock(): Box | null;
  /** The viewport, px. */
  viewport(): { w: number; h: number };
}

export function pageGlobeEnv(): GlobeEnv {
  return {
    dock: () => {
      const el = document.querySelector('.globe-nav__dock');
      if (!el) return null;
      const r = el.getBoundingClientRect();
      return box(r.left, r.top, r.right, r.bottom);
    },
    viewport: () => ({ w: document.documentElement.clientWidth || window.innerWidth, h: window.innerHeight }),
  };
}

/**
 * The globe's keep-out for the given state: the whole viewport while open; the box plus `GLOBE_LANE` on a phone; the
 * box alone on desktop, where it sits in the sidebar's cell. Null when the globe is not on the page.
 */
export function globeKeepOut(dock: Box | null, open: boolean, viewport: { w: number; h: number }): Box | null {
  if (open) return box(0, 0, viewport.w, viewport.h);
  if (!dock || dock.width <= 0 || dock.height <= 0) return null;
  if (viewport.w >= DESKTOP_MIN_W) return dock;
  return box(dock.left - GLOBE_LANE, dock.top - GLOBE_LANE, dock.right + GLOBE_LANE, dock.bottom + GLOBE_LANE);
}

/**
 * The kick for a change in the camera's progress (0 flat .. 1 settled): a push at the moment the lift begins (progress
 * leaves settled and is still near flat) and another as it arrives. Not at the set-down's start (that is the page going
 * flat, not the world starting to move), and zero in every frame between. `h` is the viewport's height.
 */
export function kickFor(prev: number, next: number, h: number): number {
  if (!Number.isFinite(prev) || !Number.isFinite(next)) return 0;
  if (prev >= 1 && next < LIFT_START_BELOW) return KICK_SHARE * h;
  if (prev < 1 && next >= 1) return KICK_SHARE * h;
  return 0;
}

/** Raise a kick of `dy` px for the globe (the view ignores it while open, off screen, still or reduced). */
export function kickGlobe(dy: number): void {
  if (dy !== 0 && Number.isFinite(dy)) emitFlyover('globe-kick', dy);
}

/** True for the bridge's `globe` detail: `true`, or `{ open: true }`. */
export function isOpenDetail(detail: unknown): boolean {
  if (detail === true) return true;
  return typeof detail === 'object' && detail !== null && (detail as { open?: unknown }).open === true;
}

/**
 * Wire the globe into a mounted family: register the keep-out, follow the globe's open state, kick on the camera's
 * sharp changes. Returns the function that undoes all of it.
 */
export function installGlobe(ctx: FamilyContext, env: GlobeEnv = pageGlobeEnv()): () => void {
  let open = false;
  let progress = 1;
  const offs: Array<() => void> = [];
  offs.push(
    ctx.keepOut.add('globe-lane', () => {
      const b = globeKeepOut(env.dock(), open, env.viewport());
      return b as unknown as DOMRect | null;
    }),
  );
  offs.push(
    onFlyover('globe', (detail) => {
      const next = isOpenDetail(detail);
      if (next === open) return;
      open = next;
      // Closing: the whole-viewport keep-out is gone, so the engine takes a fresh picture of every keep-out on its next
      // layout pass. Opening asks for nothing: the engine is paused, and a pause must leave no timer or frame behind.
      if (!next) emitFlyover('invalidate');
    }),
  );
  offs.push(
    onFlyover('transition', (detail) => {
      if (typeof detail !== 'number') return;
      const dy = kickFor(progress, detail, env.viewport().h);
      progress = detail;
      if (dy !== 0) kickGlobe(dy);
    }),
  );
  return () => {
    for (const off of offs.splice(0)) off();
  };
}
