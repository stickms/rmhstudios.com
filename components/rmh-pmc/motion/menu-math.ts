/** The menu's four phases. `closed` is the only one where the overlay is `hidden`. */
export type MenuPhase = 'closed' | 'opening' | 'open' | 'closing';

/** Where the phase goes when the `open` prop changes. Reduced motion skips straight to the end state. */
export function nextPhase(phase: MenuPhase, open: boolean, reduced: boolean): MenuPhase {
  if (open) {
    if (phase === 'open' || phase === 'opening') return phase;
    return reduced ? 'open' : 'opening';
  }
  if (phase === 'closed' || phase === 'closing') return phase;
  return reduced ? 'closed' : 'closing';
}

/** Where the phase goes when its animation finishes. */
export function settlePhase(phase: MenuPhase): MenuPhase {
  if (phase === 'opening') return 'open';
  if (phase === 'closing') return 'closed';
  return phase;
}

/**
 * `hidden` is set only when fully closed and not asked to open: the render that
 * follows an open request is already visible, so focus can move in at once.
 */
export function menuHidden(phase: MenuPhase, open: boolean): boolean {
  return phase === 'closed' && !open;
}

/** A CSS-style cubic-bezier(x1, y1, x2, y2) as a function GSAP accepts as an ease. */
export function cubicBezier(x1: number, y1: number, x2: number, y2: number): (p: number) => number {
  const cx = 3 * x1;
  const bx = 3 * (x2 - x1) - cx;
  const ax = 1 - cx - bx;
  const cy = 3 * y1;
  const by = 3 * (y2 - y1) - cy;
  const ay = 1 - cy - by;
  const sx = (t: number) => ((ax * t + bx) * t + cx) * t;
  const sy = (t: number) => ((ay * t + by) * t + cy) * t;
  return (x: number) => {
    if (x <= 0) return 0;
    if (x >= 1) return 1;
    let lo = 0;
    let hi = 1;
    let t = x;
    for (let i = 0; i < 32; i += 1) {
      const v = sx(t);
      if (Math.abs(v - x) < 1e-6) break;
      if (v < x) lo = t;
      else hi = t;
      t = (lo + hi) / 2;
    }
    return sy(t);
  };
}
