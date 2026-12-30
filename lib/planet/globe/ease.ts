/**
 * The curve that carries the globe: `--ease-orbit` (app/globals/tokens-themes.css), with the sums a worker needs to be
 * where the stylesheet is. One curve for the ball, its light and its names, or they part on the way.
 */
export const ORBIT = [0.2, 0.8, 0.2, 1] as const;

const cubic = (a: number, b: number, t: number) => ((1 - 3 * b + 3 * a) * t + (3 * b - 6 * a)) * t * t + 3 * a * t;

/** How far along it is after a share `x` of its time. */
export function ease(x: number): number {
  if (x <= 0) return 0;
  if (x >= 1) return 1;
  let [low, high] = [0, 1];
  for (let i = 0; i < 18; i++) {
    const t = (low + high) / 2;
    if (cubic(ORBIT[0], ORBIT[2], t) < x) low = t;
    else high = t;
  }
  return cubic(ORBIT[1], ORBIT[3], (low + high) / 2);
}
