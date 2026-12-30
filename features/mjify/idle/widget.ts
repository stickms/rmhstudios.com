/**
 * What the idle takeover of a page drawn by Rust (web-rs/crates/ui/src/browser/idle/) borrows from here, built as a
 * widget (vite.islands.config.ts) and fetched when a takeover is being prepared: the capture of the page, which stands on
 * a JavaScript library (modern-screenshot), and the target picture the solve aims at. The watch, the timeline, the
 * solve, the sim, the renderer and the mosh are Rust's there.
 */
import { IDLE_SIDE } from '../engine/constants';
import { resolveTarget } from '../engine/target';
import { capturePageSquare } from './capture';

declare global {
  interface Window {
    __rmhIdle?: {
      capture: typeof capturePageSquare;
      target: () => Promise<{ target: Uint8Array; weights: Uint8Array }>;
    };
  }
}

window.__rmhIdle = {
  capture: capturePageSquare,
  target: () => resolveTarget({ side: IDLE_SIDE, targetCrop: { x: 0, y: 0, scale: 1 }, customTarget: null }),
};
