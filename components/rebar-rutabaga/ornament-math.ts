/**
 * The geometry behind the banquet's ornament: the lemon peel that hangs off the
 * table edge in every Dutch still life (a helix seen from the side), the curl
 * that ends each rule (an Archimedean spiral), and the petals of a rosette.
 *
 * Pure and deterministic, so the server draws the same SVG the browser does and
 * hydration never disagrees. Coordinates are rounded to 0.1 to keep paths short.
 */

/** Rounds a coordinate to 0.1, so server and browser print the same number. */
export const r1 = (n: number) => Math.round(n * 10) / 10;

/**
 * An Archimedean spiral from radius `from` to `to` over `turns` turns, as an SVG
 * path. `dir` 1 winds clockwise (in SVG's y-down space), -1 the other way.
 */
export function spiralPath(
  cx: number,
  cy: number,
  from: number,
  to: number,
  turns: number,
  { start = 0, dir = 1, steps = 64 }: { start?: number; dir?: 1 | -1; steps?: number } = {},
): string {
  const pts: string[] = [];
  const total = turns * Math.PI * 2;
  for (let i = 0; i <= steps; i++) {
    const t = i / steps;
    const a = start + dir * t * total;
    const r = from + (to - from) * t;
    pts.push(`${r1(cx + r * Math.cos(a))} ${r1(cy + r * Math.sin(a))}`);
  }
  return `M${pts.join('L')}`;
}

/**
 * A peel hanging in a corkscrew: a helix seen side-on, narrowing as it falls
 * (`ampStart` to `ampEnd`) over `length` px and `turns` turns. Returns the front
 * and back halves separately so the back can be drawn darker, which is what
 * makes a flat sine read as a twist.
 */
export function helixPaths(
  x0: number,
  y0: number,
  length: number,
  turns: number,
  ampStart: number,
  ampEnd: number,
  steps = 120,
): { front: string; back: string; whole: string } {
  const front: string[] = [];
  const back: string[] = [];
  const whole: string[] = [];
  let wasFront: boolean | null = null;
  for (let i = 0; i <= steps; i++) {
    const t = i / steps;
    const phase = t * turns * Math.PI * 2;
    const amp = ampStart + (ampEnd - ampStart) * t;
    const x = r1(x0 + amp * Math.sin(phase));
    const y = r1(y0 + length * t);
    const isFront = Math.cos(phase) >= 0;
    const seg = `${x} ${y}`;
    whole.push(`${i === 0 ? 'M' : 'L'}${seg}`);
    const list = isFront ? front : back;
    list.push(`${wasFront === isFront ? 'L' : 'M'}${seg}`);
    wasFront = isFront;
  }
  return { front: front.join(''), back: back.join(''), whole: whole.join('') };
}

/**
 * A rosette's petals: `n` teardrop petals around (cx, cy), from radius `inner`
 * to `outer`, each a closed quadratic path. One path for all, so it strokes and
 * fills in one paint.
 */
export function rosettePetals(cx: number, cy: number, inner: number, outer: number, n: number, width = 0.42): string {
  const parts: string[] = [];
  const half = (Math.PI / n) * width;
  for (let i = 0; i < n; i++) {
    const a = (i / n) * Math.PI * 2 - Math.PI / 2;
    const p = (r: number, ang: number) => `${r1(cx + r * Math.cos(ang))} ${r1(cy + r * Math.sin(ang))}`;
    parts.push(
      `M${p(inner, a)}Q${p((inner + outer) * 0.62, a - half * 2.2)} ${p(outer, a)}Q${p((inner + outer) * 0.62, a + half * 2.2)} ${p(inner, a)}Z`,
    );
  }
  return parts.join('');
}
