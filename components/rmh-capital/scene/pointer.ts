/** The stage's pointer, as pure functions: where it is over the host, and one eased step toward it. */

export interface Point2 {
  x: number;
  y: number;
}

const clamp1 = (n: number) => Math.max(-1, Math.min(1, n));

/**
 * The pointer relative to a host's box: -1..1 across it (x to the right, y up), clamped, so a pointer beside the
 * host still leans the scene toward it, never further than the edge.
 */
export function pointerIn(
  rect: { left: number; top: number; width: number; height: number },
  clientX: number,
  clientY: number,
): Point2 {
  if (rect.width <= 0 || rect.height <= 0) return { x: 0, y: 0 };
  const x = (clientX - (rect.left + rect.width / 2)) / (rect.width / 2);
  const y = -(clientY - (rect.top + rect.height / 2)) / (rect.height / 2);
  return { x: clamp1(x), y: clamp1(y) };
}

/** How quickly the eased pointer closes on its target, per second (about 90% in 0.4s). */
export const POINTER_RATE = 6;
const EPS = 1e-3;

/**
 * Move `p` one frame toward `target` (frame-rate independent). Returns true while it is still travelling, so the
 * caller asks for a frame; it snaps to the target when within 0.001.
 */
export function easePointer(p: Point2, target: Point2, deltaMs: number): boolean {
  const dx = target.x - p.x;
  const dy = target.y - p.y;
  if (Math.abs(dx) < EPS && Math.abs(dy) < EPS) {
    const moved = dx !== 0 || dy !== 0;
    p.x = target.x;
    p.y = target.y;
    return moved;
  }
  const k = 1 - Math.exp((-POINTER_RATE * Math.min(Math.max(deltaMs, 0), 100)) / 1000);
  p.x += dx * k;
  p.y += dy * k;
  return true;
}

/** A damped step for any scalar a scene eases (camera parameter, a station's rise): returns the new value. */
export function damp(current: number, to: number, rate: number, dtSeconds: number): number {
  return current + (to - current) * (1 - Math.exp(-rate * Math.min(Math.max(dtSeconds, 0), 0.1)));
}
