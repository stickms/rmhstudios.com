/** Pure maths for the liquid reveal (no three.js). Ported from RMH PMC's thermal-math.ts. */

/** Slow Lissajous path (3:4) in 0..1 uv, for touch screens and idle mice. Writes into `out`. */
export function lissajous(time: number, out: { x: number; y: number }): { x: number; y: number } {
  out.x = 0.5 + 0.34 * Math.sin(time * 0.45 + 0.6);
  out.y = 0.5 + 0.27 * Math.sin(time * 0.6);
  return out;
}

/** Per-frame multiplier so the trail falls to `floor` of its strength after `seconds`, at any frame rate. */
export function trailDecay(dt: number, seconds = 1.2, floor = 0.05): number {
  const s = seconds > 0.05 ? seconds : 0.05;
  return Math.exp((dt * Math.log(floor)) / s);
}

/** How big the trail texture is: half the host, capped, smaller on phones. */
export function trailSize(width: number, height: number, phone: boolean): { w: number; h: number } {
  const scale = phone ? 0.3 : 0.5;
  const maxSide = phone ? 320 : 768;
  const k = Math.min(scale, maxSide / Math.max(width, height, 1));
  return { w: Math.max(16, Math.round(width * k)), h: Math.max(16, Math.round(height * k)) };
}

/**
 * The uv scale that makes a picture of aspect `imageAspect` cover a box of aspect `boxAspect` (CSS `object-fit:
 * cover`, centred): sample at `(uv - 0.5) * scale + 0.5`.
 */
export function coverScale(boxAspect: number, imageAspect: number): { x: number; y: number } {
  if (!(boxAspect > 0) || !(imageAspect > 0)) return { x: 1, y: 1 };
  return boxAspect > imageAspect ? { x: 1, y: imageAspect / boxAspect } : { x: boxAspect / imageAspect, y: 1 };
}
