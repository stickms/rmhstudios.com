/**
 * The kitchen page's own outlines (second pass, owner 2026-12-17: "vary the way the text is shown"): a speech balloon
 * for each supplier's house story and a luggage tag for each crow-flies distance. Both are CSS `clip-path: polygon()`
 * strings in percentages of their box, drawn from short straight steps that wander (no arc, no ruled edge), like the
 * shared shapes in `organic.ts`. Pure and seeded, so the server and the client draw the same outline.
 */
import { blobPoints, rng, type Pt } from './organic';

const r2 = (n: number) => Math.round(n * 100) / 100;
const pct = (pts: readonly Pt[]) => `polygon(${pts.map(([x, y]) => `${r2(x)}% ${r2(y)}%`).join(', ')})`;

/**
 * An organic speech balloon: a lumpy body over the top 84 per cent of the box and a tail dropping to its foot, on the
 * start or the end side. The body keeps close to the box edge (roughness is small) so no word inside is cut.
 */
export function balloonPoints({ seed, tail = 'start' }: { seed: number; tail?: 'start' | 'end' }): Pt[] {
  const body = blobPoints({ seed, cx: 50, cy: 42, r: 50, points: 120, roughness: 0.05, spikes: 0.012, aspect: 1 }).map(
    ([x, y]) => [50 + (x - 50) * 1.04, 42 + (y - 42) * 0.92] as Pt,
  );
  // where the tail leaves the body: the bottom point nearest the chosen side
  const at = tail === 'start' ? 22 : 78;
  let k = 0;
  let best = Infinity;
  body.forEach(([x, y], i) => {
    const d = Math.abs(x - at) + Math.abs(y - 88) * 0.5;
    if (y > 60 && d < best) {
      best = d;
      k = i;
    }
  });
  const r = rng(seed + 7);
  const dir = tail === 'start' ? -1 : 1;
  const base = body[k]!;
  const tip: Pt = [base[0] + dir * (6 + r() * 4), 99];
  const tailPts: Pt[] = [
    [base[0] - 5, base[1]],
    [base[0] - 2 + dir * 3, base[1] + (tip[1] - base[1]) * 0.45],
    tip,
    [base[0] + 2 + dir * 2, base[1] + (tip[1] - base[1]) * 0.4],
    [base[0] + 6, base[1] - 0.5],
  ];
  // splice the tail in where the body passes its base, dropping the body points it covers
  const out: Pt[] = [];
  body.forEach((p, i) => {
    if (i === k) out.push(...(dir > 0 ? tailPts : [...tailPts].reverse()));
    else if (Math.abs(p[0] - base[0]) > 6 || p[1] < base[1] - 4) out.push(p);
  });
  return out;
}
export const balloonCss = (o: { seed: number; tail?: 'start' | 'end' }) => pct(balloonPoints(o));

/**
 * A luggage tag: a card with its two outer corners cut off, torn a little along every edge, and a hole for the
 * string, cut by a hair-thin bridge so the whole tag stays one polygon. The hole sits at the start side.
 */
export function tagPoints({ seed }: { seed: number }): Pt[] {
  const r = rng(seed);
  const j = (n: number) => (r() - 0.5) * n;
  const pts: Pt[] = [];
  const edge = (a: Pt, b: Pt, steps: number) => {
    for (let i = 0; i < steps; i++) {
      const f = i / steps;
      pts.push([a[0] + (b[0] - a[0]) * f + j(1.4), a[1] + (b[1] - a[1]) * f + j(2.4)]);
    }
  };
  // the cut corners at the start (x = 0) side; the hole sits between them
  edge([16, 1], [99, 2], 12);
  edge([99, 2], [98, 98], 6);
  edge([98, 98], [16, 99], 12);
  edge([16, 99], [1, 66], 4);
  // bridge into the hole at mid-height, round it with wandering steps, and back out
  pts.push([1, 52], [9, 52]);
  const n = 14;
  for (let i = 0; i <= n; i++) {
    const a = Math.PI + (i / n) * Math.PI * 2;
    const k = 1 + j(0.25);
    pts.push([14 + Math.cos(a) * 5 * k, 50 + Math.sin(a) * 14 * k]);
  }
  pts.push([9, 49.4], [1, 49.4]);
  edge([1, 34], [16, 1], 4);
  return pts;
}
export const tagCss = (o: { seed: number }) => pct(tagPoints(o));
