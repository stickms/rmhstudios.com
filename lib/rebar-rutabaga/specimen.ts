/**
 * Rebar & Rutabaga: the geometry of a course's specimen, generated from a seeded PRNG so a course is drawn the same on
 * every visit and on server and client alike. Pure data: `Specimen.tsx` draws it.
 *
 * Shapes live in a unit disc (radius 1) except the caviar heap, which is in pixels because it sits on a spoon.
 * Element counts are bounded (foam about 220, stipple 900, heap 300) so a page never draws more than ~900 nodes.
 */
import { mulberry32 } from '@/lib/core/rng';
import type { Technique } from './menu';

export { mulberry32 };

/** FNV-1a, so a course id becomes a seed. */
export function hashId(id: string): number {
  let h = 2166136261;
  for (let i = 0; i < id.length; i++) {
    h ^= id.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return h >>> 0;
}

export type Disc = readonly [x: number, y: number, r: number];
export type Needle = readonly [x1: number, y1: number, x2: number, y2: number];

export interface SpecimenShape {
  /** Discs (foam bubbles, a pack of pearls, the caviar heap). */
  discs: Disc[];
  /** Frost needles on a frozen sphere's rim. */
  needles: Needle[];
  /** Stipple points with a radius each (aerogel). */
  dots: Disc[];
}

const gauss = (rng: () => number) => Math.sqrt(-2 * Math.log(1 - rng())) * Math.cos(2 * Math.PI * rng());

/** Dart-throw discs into a unit circle of radius `limit`, largest first, none overlapping, up to `n`. */
function pack(rng: () => number, radii: number[], limit: number, gap = 0.006): Disc[] {
  const out: Disc[] = [];
  for (const r of radii) {
    for (let tries = 0; tries < 60; tries++) {
      const a = rng() * Math.PI * 2;
      const d = Math.sqrt(rng()) * (limit - r);
      const x = Math.cos(a) * d;
      const y = Math.sin(a) * d;
      if (out.every(([ox, oy, or]) => Math.hypot(x - ox, y - oy) >= r + or + gap)) {
        out.push([x, y, r]);
        break;
      }
    }
  }
  return out;
}

/** About 220 bubbles with a log-normal size distribution. */
export function foam(rng: () => number, n = 260): Disc[] {
  const radii = Array.from({ length: n }, () => Math.min(0.13, Math.max(0.014, Math.exp(Math.log(0.04) + 0.55 * gauss(rng))))).sort((a, b) => b - a);
  return pack(rng, radii, 0.93);
}

/** A tight pack of eighteen small pearls. */
export function pearlPack(rng: () => number, n = 18): Disc[] {
  const radii = Array.from({ length: n }, () => 0.17 + rng() * 0.07).sort((a, b) => b - a);
  return pack(rng, radii, 0.92, 0.01);
}

/** Frost needles radiating from the rim. */
export function needles(rng: () => number, n = 28): Needle[] {
  return Array.from({ length: n }, (_, i) => {
    const a = ((i + (rng() - 0.5) * 0.7) / n) * Math.PI * 2;
    const len = 0.08 + rng() * 0.17;
    return [Math.cos(a) * 0.98, Math.sin(a) * 0.98, Math.cos(a) * (0.98 + len), Math.sin(a) * (0.98 + len)] as const;
  });
}

/** About 900 dots, dense at the edge and thin in the middle. */
export function stipple(rng: () => number, n = 900): Disc[] {
  return Array.from({ length: n }, () => {
    const a = rng() * Math.PI * 2;
    const r = 0.97 * (1 - 0.92 * Math.pow(rng(), 2.2));
    return [Math.cos(a) * r, Math.sin(a) * r, 0.006 + rng() * 0.009] as const;
  });
}

/**
 * Three hundred pearls of 2 mm heaped on a spoon: dart-thrown into a dome, pearl radius `r` px, the dome `halfW` px
 * wide and `h` px high, with a little overlap so they read as piled.
 */
export function caviarHeap(rng: () => number, n = 300, r = 2.5, halfW = 80, h = 60): Disc[] {
  const out: Disc[] = [];
  for (let tries = 0; out.length < n && tries < 60000; tries++) {
    const x = (rng() * 2 - 1) * halfW;
    const dome = h * Math.pow(Math.max(0, 1 - (x / halfW) ** 2), 0.75);
    const y = -rng() * dome;
    if (out.every(([ox, oy]) => Math.hypot(x - ox, y - oy) >= r * 1.5)) out.push([x, y, r]);
  }
  return out;
}

/** Everything one course needs drawn, by technique. */
export function specimenShape(id: string, technique: Technique): SpecimenShape {
  const rng = mulberry32(hashId(id));
  const none: SpecimenShape = { discs: [], needles: [], dots: [] };
  switch (technique) {
    case 'direct':
      return { ...none, discs: caviarHeap(rng) };
    case 'frozen-reverse':
      return { ...none, needles: needles(rng) };
    case 'fluid-gel':
      return { ...none, discs: pearlPack(rng) };
    case 'espuma':
      return { ...none, discs: foam(rng) };
    case 'aerogel':
      return { ...none, dots: stipple(rng) };
    default:
      return none;
  }
}

/**
 * The size of the course title in px from the sphere's diameter: 48 px for the 2 mm pearl to 96 px for the 38 mm
 * ravioli, so the big sphere has the big name. (Besley has no width axis, so the diameter sets the size.)
 */
export function titleSize(diameterMm: number): number {
  return Math.round(48 + (48 * (diameterMm - 2)) / 36);
}
/** Besley's weight axis from the serving temperature: 400 + 5 per degree, so cold courses are light and hot ones heavy, 400 to 900. */
export function weightAxis(tempC: number): number {
  return Math.min(900, Math.max(400, 400 + 5 * tempC));
}

/** The largest of 1, 2, 5, 10 mm whose bar at `pxPerMm` fits in `maxPx`. */
export function scaleBarMm(pxPerMm: number, maxPx = 130): number {
  const steps = [10, 5, 2, 1];
  return steps.find((s) => s * pxPerMm <= maxPx) ?? 1;
}

/** Where the mercury stands, 0 to 1, on the −20 to 70 °C tube. */
export function mercuryLevel(tempC: number, min = -20, max = 70): number {
  return Math.min(1, Math.max(0, (tempC - min) / (max - min)));
}

/*
 * The maximalist redesign (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md): nothing the reader
 * sees is a circle, so every disc above is drawn as a lump, a small irregular polygon of straight steps whose radius
 * wanders by up to a fifth. Many lumps go into ONE path string, so a 300-pearl heap or a 900-dot stipple is a single
 * SVG node.
 */

const r2 = (n: number) => Math.round(n * 100) / 100;

/** One lump: an irregular `n`-gon (at least 7 sides) round `cx, cy`, radius `r`, its corners wandering by `wander`. */
export function lumpPath(cx: number, cy: number, r: number, seed: number, n = 9, wander = 0.2): string {
  const rng = mulberry32(seed);
  const k = Math.max(7, n);
  const turn = rng() * Math.PI * 2;
  let d = '';
  for (let i = 0; i < k; i++) {
    const a = turn + ((i + (rng() - 0.5) * 0.5) / k) * Math.PI * 2;
    const rr = r * (1 + (rng() * 2 - 1) * wander);
    d += `${i === 0 ? 'M' : 'L'}${r2(cx + Math.cos(a) * rr)} ${r2(cy + Math.sin(a) * rr)}`;
  }
  return `${d}Z`;
}

/** Many discs as one path of lumps, each its own seed. `scale` maps the disc's units to px. */
export function lumpsPath(discs: readonly Disc[], scale: number, seed: number, minR = 0): string {
  return discs.map(([x, y, r], i) => lumpPath(x * scale, y * scale, Math.max(minR, r * scale), seed + i * 7919, r * scale > 6 ? 11 : 7, r * scale > 6 ? 0.24 : 0.4)).join('');
}

/**
 * Climate Crisis's YEAR axis from the serving temperature, so the course name keeps its "weight is the temperature"
 * reading in a face with no weight axis: the face is heaviest at 1979 and melts thinner toward 2050, so the weight
 * (`weightAxis`, 400 to 900) maps onto the year backwards: 400 (cold, light) is 2050 and 900 (hot, heavy) is 1979.
 */
export function yearAxis(tempC: number): number {
  const w = weightAxis(tempC);
  return Math.round(2050 - ((w - 400) / 500) * (2050 - 1979));
}

/**
 * The sphere's outline: a lumpy closed polygon of straight steps whose radius wanders round `r` in several octaves
 * (three, five and eight lobes, then a fine noise and teeth), about 7 % of r peak to peak at the large lobes, so it
 * reads as matter and never as a circle. Every octave is a sine round the whole turn, so the MEAN radius is exactly
 * `r` and the drawn diameter is still the measured one. `t` moves each octave's phase at its own speed (the breath).
 */
export function lobedPath(seed: number, cx: number, cy: number, r: number, t = 0, n = 160, amp = 1, aspect = 1): string {
  const rng = mulberry32(seed ^ 0x51ed);
  const oct = [
    [3, 0.036, 0.31],
    [5, 0.022, -0.23],
    [8, 0.013, 0.47],
    [13, 0.007, -0.61],
  ].map(([k, a, v]) => ({ k: k!, a: a! * amp, v: v!, p: rng() * Math.PI * 2 }));
  const teeth = Array.from({ length: n }, () => (rng() * 2 - 1) * 0.004 * amp);
  let d = '';
  for (let i = 0; i < n; i++) {
    const th = (i / n) * Math.PI * 2;
    let f = 1 + teeth[i]!;
    for (const o of oct) f += o.a * Math.sin(o.k * th + o.p + o.v * t);
    d += `${i === 0 ? 'M' : 'L'}${r2(cx + Math.cos(th) * r * f * aspect)} ${r2(cy + Math.sin(th) * r * f)}`;
  }
  return `${d}Z`;
}

/**
 * A thermometer tube as a soft, uneven column: both walls wander in and out along the length (never parallel rules)
 * and the top is a lumpy cap. Origin at the tube's top centre, `w` wide and `h` long.
 */
export function tubePath(seed: number, w: number, h: number, steps = 48): string {
  const rng = mulberry32(seed ^ 0x7ab3);
  const ph = [rng() * 6.28, rng() * 6.28, rng() * 6.28, rng() * 6.28];
  const wall = (u: number, s: number) => (w / 2) * (1 + 0.34 * Math.sin(u * 9 + ph[s]!) + 0.18 * Math.sin(u * 23 + ph[s + 2]!));
  const pts: [number, number][] = [];
  for (let i = 0; i <= steps; i++) pts.push([-wall(i / steps, 0), (i / steps) * h]);
  for (let i = steps; i >= 0; i--) pts.push([wall(i / steps, 1), (i / steps) * h]);
  // the cap: a lump across the top
  for (let i = 1; i < 9; i++) {
    const a = (i / 9) * Math.PI;
    pts.push([Math.cos(a) * (w / 2) * (1 + (rng() - 0.5) * 0.3), -Math.sin(a) * (w * 0.6) * (1 + (rng() - 0.5) * 0.4)]);
  }
  return `M${pts.map(([x, y]) => `${r2(x)} ${r2(y)}`).join('L')}Z`;
}
