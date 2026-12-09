/**
 * The globe's geometry as pure functions, shared by the live scene (GlobeScene.tsx) and its SVG still
 * (GlobeStill.tsx). Three-free.
 *
 * Coordinates: a unit sphere, y to the north pole, longitude 0 facing +z, east toward +x. The view turns the
 * globe so that longitude `lon` and latitude `lat` face the reader (+z): first about y by -lon, then about x by
 * lat, which is three's Euler order 'XYZ' with rotation (lat, -lon, 0).
 */
import { LAND, WATER } from './land';

export type Vec3 = [number, number, number];
export type OfficeId =
  | 'la'
  | 'chicago'
  | 'ny'
  | 'london'
  | 'zurich'
  | 'telaviv'
  | 'riyadh'
  | 'dubai'
  | 'sg'
  | 'hk'
  | 'shanghai'
  | 'tokyo';

const DEG = Math.PI / 180;

/**
 * The offices, west to east: where the pin stands, and the meridian the page turns to (the longitude
 * ContactPage.tsx gives each office on its axis).
 */
export const GLOBE_OFFICES: readonly { id: OfficeId; lon: number; lat: number; face: number }[] = [
  { id: 'la', lon: -118.24, lat: 34.05, face: -118 },
  { id: 'chicago', lon: -87.63, lat: 41.88, face: -88 },
  { id: 'ny', lon: -74.01, lat: 40.71, face: -74 },
  { id: 'london', lon: -0.13, lat: 51.51, face: 0 },
  { id: 'zurich', lon: 8.54, lat: 47.37, face: 9 },
  { id: 'telaviv', lon: 34.78, lat: 32.08, face: 35 },
  { id: 'riyadh', lon: 46.68, lat: 24.71, face: 47 },
  { id: 'dubai', lon: 55.27, lat: 25.2, face: 55 },
  { id: 'sg', lon: 103.82, lat: 1.35, face: 104 },
  { id: 'hk', lon: 114.16, lat: 22.28, face: 114 },
  { id: 'shanghai', lon: 121.5, lat: 31.24, face: 121 },
  { id: 'tokyo', lon: 139.76, lat: 35.68, face: 140 },
];

/** The latitude at the centre of the view: the offices lie between 1 and 52 degrees north. */
export const GLOBE_TILT = 22;
/** The globe's diameter as a share of the host's shorter side. */
export const GLOBE_FILL = 0.9;
/** Spacing of the land dots, in degrees. */
export const DOT_STEP = 2.5;

export function toVec(lon: number, lat: number, r = 1): Vec3 {
  const l = lon * DEG;
  const p = lat * DEG;
  return [r * Math.cos(p) * Math.sin(l), r * Math.sin(p), r * Math.cos(p) * Math.cos(l)];
}

export function dot(a: Vec3, b: Vec3): number {
  return a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
}

/** An angle in degrees, wrapped to [-180, 180). */
export function wrap180(d: number): number {
  return ((((d + 180) % 360) + 360) % 360) - 180;
}

/** `to`, moved by whole turns to lie within half a turn of `from`, so easing toward it takes the short way. */
export function nearestTurn(from: number, to: number): number {
  return from + wrap180(to - from);
}

/** The office's facing meridian; an unknown id faces London. */
export function officeFace(id: OfficeId | undefined): number {
  return GLOBE_OFFICES.find((o) => o.id === id)?.face ?? 0;
}

/**
 * The meridian to face at a stack's progress `p` (0 to 1) whose items stand at the meridians `stops`, evenly
 * spaced along the run: p = 0 faces the first, p = 1 the last, linearly between neighbours.
 */
export function faceAt(stops: readonly number[], p: number): number {
  if (stops.length === 0) return 0;
  if (stops.length === 1) return stops[0]!;
  const u = Math.min(1, Math.max(0, p)) * (stops.length - 1);
  const i = Math.min(stops.length - 2, Math.floor(u));
  const a = stops[i]!;
  const b = nearestTurn(a, stops[i + 1]!);
  return a + (b - a) * (u - i);
}

/**
 * The meridian to face when the item on the reading line is `at` (a fraction: `i` at item `i`'s own stop, see
 * `stackAt` in tape/tape-math), linear between neighbours by the shortest way, as {@link faceAt}. Past either end it
 * faces the first or the last.
 */
export function faceAtIndex(stops: readonly number[], at: number): number {
  if (stops.length === 0) return 0;
  if (stops.length === 1) return stops[0]!;
  const u = Math.min(stops.length - 1, Math.max(0, Number.isFinite(at) ? at : 0));
  const i = Math.min(stops.length - 2, Math.floor(u));
  const a = stops[i]!;
  const b = nearestTurn(a, stops[i + 1]!);
  return a + (b - a) * (u - i);
}

// ── the sun ─────────────────────────────────────────────────────────────────────────────────────────────────

/**
 * Where the sun is overhead at `date`: the subsolar point, from the low-precision solar coordinates of the
 * Astronomical Almanac (good to about a hundredth of a degree in declination, which is far finer than the band).
 */
export function subsolar(date: Date): { lon: number; lat: number } {
  const n = date.getTime() / 86_400_000 + 2440587.5 - 2451545.0;
  const L = 280.46 + 0.9856474 * n;
  const g = (357.528 + 0.9856003 * n) * DEG;
  const lambda = (L + 1.915 * Math.sin(g) + 0.02 * Math.sin(2 * g)) * DEG;
  const eps = (23.439 - 0.0000004 * n) * DEG;
  const lat = Math.asin(Math.sin(eps) * Math.sin(lambda)) / DEG;
  const ra = Math.atan2(Math.cos(eps) * Math.sin(lambda), Math.cos(lambda)) / DEG;
  const gmst = 280.46061837 + 360.98564736629 * n;
  return { lon: wrap180(ra - gmst), lat };
}

export function sunVector(date: Date): Vec3 {
  const s = subsolar(date);
  return toVec(s.lon, s.lat);
}

/** True where the sun is below the horizon at `date`. */
export function isNight(lon: number, lat: number, date: Date): boolean {
  return dot(toVec(lon, lat), sunVector(date)) < 0;
}

// ── the view ────────────────────────────────────────────────────────────────────────────────────────────────

/** A point turned into view coordinates: x to the right, y up, z toward the reader. */
export function toView(v: Vec3, lon: number, lat: number): Vec3 {
  const b = -lon * DEG;
  const x1 = v[0] * Math.cos(b) + v[2] * Math.sin(b);
  const z1 = -v[0] * Math.sin(b) + v[2] * Math.cos(b);
  const a = lat * DEG;
  return [x1, v[1] * Math.cos(a) - z1 * Math.sin(a), v[1] * Math.sin(a) + z1 * Math.cos(a)];
}

/**
 * How squarely the point at `lon`, `lat` faces the reader when the view faces `viewLon`, `viewLat`: 1 at the
 * centre of the disc, 0 on the outline, below 0 behind.
 */
export function facing(lon: number, lat: number, viewLon: number, viewLat: number): number {
  return toView(toVec(lon, lat), viewLon, viewLat)[2];
}

/** The pins' height over the surface, in globe radii; the lit office's pin stands `PIN_LIT` times taller. */
export const PIN_H = 0.065;
export const PIN_LIT = 1.3;
/** How far out from the centre, as a share of the outline's radius, anything raised off the surface may show. */
export const RIM = 0.96;

/**
 * Whether a point raised off the surface (a pin's head, a point of the route), in view coordinates, shows: in
 * front of the globe and inside its outline. Near the outline a raised point would stand off the edge in the air,
 * so the route goes over the horizon and a pin there is left out.
 */
export function shows(v: Vec3): boolean {
  return v[2] > 0 && Math.hypot(v[0], v[1]) < RIM;
}

/** An unlit pin shows only this squarely toward the reader; seen at a slant toward the outline it reads as a stray bead. */
export const PIN_MIN_FACING = 0.5;

/**
 * Whether the office's pin shows when the view faces `viewLon`, `viewLat` (`lit` pins stand taller). The lit pin is
 * always the one the globe is turned to; the others show only while they face the reader well.
 */
export function pinShows(lon: number, lat: number, viewLon: number, viewLat: number, lit = false): boolean {
  const f = facing(lon, lat, viewLon, viewLat);
  if (f <= 0 || (!lit && f < PIN_MIN_FACING)) return false;
  return shows(toView(toVec(lon, lat, 1 + PIN_H * (lit ? PIN_LIT : 1)), viewLon, viewLat));
}

/** How long the route takes to draw on, Los Angeles to Tokyo, the first time the globe shows. */
export const DRAW_SECONDS = 1.8;

/** The share of the route drawn at `t` (0 to 1) of the draw-on: eased in and out, clamped. */
export function drawEase(t: number): number {
  const x = Math.min(1, Math.max(0, t));
  return x < 0.5 ? 4 * x * x * x : 1 - (-2 * x + 2) ** 3 / 2;
}

/** A pointer over the globe's host, in pixels from the host's centre (x right, y up), with the host's size. */
export interface PointerAt {
  ox: number;
  oy: number;
  w: number;
  h: number;
}

/**
 * What the wrapper (Globe.tsx) hands the live scene, mutated in place: presses not yet answered with a wave, the
 * mouse or pen press that is being held, and how to wake the scene for a frame (the scene sets it).
 */
export interface GlobeInput {
  pokes: PointerAt[];
  held: { start: PointerAt; now: PointerAt } | null;
  wake: (() => void) | null;
}

export function createGlobeInput(): GlobeInput {
  return { pokes: [], held: null, wake: null };
}

/**
 * How far a camera with vertical field of view `fovDeg` stands from a sphere of radius `r` so that the sphere's
 * outline spans `fill` of the shorter side of a host of `aspect` (width / height).
 */
export function fitDistance(aspect: number, fovDeg: number, fill = GLOBE_FILL, r = 1): number {
  const halfV = (fovDeg / 2) * DEG;
  const halfH = Math.atan(Math.tan(halfV) * Math.max(aspect, 1e-3));
  const half = Math.min(halfV, halfH);
  const alpha = Math.atan(fill * Math.tan(half));
  return r / Math.sin(alpha);
}

/** The sphere's outline seen from distance `d`: a circle `offset` toward the camera, of radius `radius`. */
export function limbCircle(d: number, r = 1): { offset: number; radius: number } {
  const k = Math.min(1, (r * r) / (d * d));
  return { offset: (r * r) / d, radius: r * Math.sqrt(1 - k) };
}

// ── what is drawn ───────────────────────────────────────────────────────────────────────────────────────────

/**
 * Meridians every 15 degrees (an hour of the clock apart) and parallels every 15, as [lon, lat] polylines. Only
 * every sixth meridian runs on to the poles; the rest stop at the last parallel, so the poles do not clot.
 */
export function graticule(step = 15, samples = 96): { meridians: [number, number][][]; parallels: [number, number][][] } {
  const meridians: [number, number][][] = [];
  const cap = 90 - step;
  for (let lon = -180; lon < 180; lon += step) {
    const reach = lon % 90 === 0 ? 90 : cap;
    const line: [number, number][] = [];
    const n = Math.round((samples / 2) * (reach / 90));
    for (let i = 0; i <= n; i++) line.push([lon, -reach + (2 * reach * i) / n]);
    meridians.push(line);
  }
  const parallels: [number, number][][] = [];
  for (let lat = -90 + step; lat < 90; lat += step) {
    const line: [number, number][] = [];
    for (let i = 0; i <= samples; i++) line.push([-180 + (360 * i) / samples, lat]);
    parallels.push(line);
  }
  return { meridians, parallels };
}

function inRing(ring: readonly (readonly [number, number])[], x: number, y: number): boolean {
  let inside = false;
  for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
    const [xi, yi] = ring[i]!;
    const [xj, yj] = ring[j]!;
    if (yi > y !== yj > y && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) inside = !inside;
  }
  return inside;
}

function inAny(rings: readonly (readonly (readonly [number, number])[])[], lon: number, lat: number): boolean {
  return rings.some((r) => inRing(r, lon, lat) || inRing(r, lon + 360, lat));
}

/** True on land (by the coarse outlines in land.ts). */
export function isLand(lon: number, lat: number): boolean {
  return inAny(LAND, lon, lat) && !inAny(WATER, lon, lat);
}

let dotsCache: { step: number; dots: [number, number][] } | null = null;

/**
 * The land as dots about `step` degrees apart in both directions (rows of latitude, each with as many dots as its
 * circumference holds), as [lon, lat] pairs. Computed once per step.
 */
export function landDots(step = DOT_STEP): [number, number][] {
  if (dotsCache && dotsCache.step === step) return dotsCache.dots;
  const dots: [number, number][] = [];
  for (let lat = -90 + step / 2; lat < 90; lat += step) {
    const n = Math.max(1, Math.round((360 * Math.cos(lat * DEG)) / step));
    for (let i = 0; i < n; i++) {
      const lon = -180 + (360 * (i + 0.5)) / n;
      if (isLand(lon, lat)) dots.push([lon, lat]);
    }
  }
  dotsCache = { step, dots };
  return dots;
}

/** Spherical interpolation between two unit vectors. */
export function slerp(a: Vec3, b: Vec3, t: number): Vec3 {
  const c = Math.min(1, Math.max(-1, dot(a, b)));
  const w = Math.acos(c);
  if (w < 1e-6) return [a[0], a[1], a[2]];
  const s = Math.sin(w);
  const ka = Math.sin((1 - t) * w) / s;
  const kb = Math.sin(t * w) / s;
  return [a[0] * ka + b[0] * kb, a[1] * ka + b[1] * kb, a[2] * ka + b[2] * kb];
}

/** How high an arc between two points rises over the surface at its middle: longer flights fly higher. */
export function arcLift(a: Vec3, b: Vec3): number {
  const w = Math.acos(Math.min(1, Math.max(-1, dot(a, b))));
  return 0.02 + 0.07 * (w / Math.PI);
}

/** The great circle from a to b, raised by `arcLift` in a sine, as `n + 1` points. */
export function greatArc(a: Vec3, b: Vec3, n = 64): Vec3[] {
  const lift = arcLift(a, b);
  const pts: Vec3[] = [];
  for (let i = 0; i <= n; i++) {
    const t = i / n;
    const p = slerp(a, b, t);
    const k = 1 + lift * Math.sin(Math.PI * t);
    pts.push([p[0] * k, p[1] * k, p[2] * k]);
  }
  return pts;
}

/**
 * The route through the offices, west to east (Los Angeles to Tokyo): one
 * polyline per leg, each point with `f`, its share (0 to 1) of the whole route's length, which picks its ink from
 * emerald to cobalt.
 */
export function officeRoute(n = 64): { points: Vec3[]; f: number[] }[] {
  const at = GLOBE_OFFICES.map((o) => toVec(o.lon, o.lat));
  const legs = at.slice(1).map((b, i) => greatArc(at[i]!, b, n));
  const lengths = legs.map((leg) => {
    let s = 0;
    for (let i = 1; i < leg.length; i++) s += Math.hypot(...(leg[i]!.map((c, k) => c - leg[i - 1]![k]!) as Vec3));
    return s;
  });
  const total = lengths.reduce((a, b) => a + b, 0);
  let run = 0;
  return legs.map((leg, li) => {
    const f: number[] = [0];
    let s = 0;
    for (let i = 1; i < leg.length; i++) {
      s += Math.hypot(...(leg[i]!.map((c, k) => c - leg[i - 1]![k]!) as Vec3));
      f.push((run + s) / total);
    }
    f[0] = run / total;
    run += lengths[li]!;
    return { points: leg, f };
  });
}

// ── the still ───────────────────────────────────────────────────────────────────────────────────────────────

/**
 * The night side as seen from the front, in the view's unit disc (x right, y up): the visible part of the
 * terminator closed by the arc of the outline that lies in the dark. `sun` is in view coordinates. Returns an
 * empty list when no night shows, and the whole outline when the night fills the disc.
 */
export function nightOutline(sun: Vec3, samples = 180): [number, number][] {
  const len = Math.hypot(...sun) || 1;
  const s: Vec3 = [sun[0] / len, sun[1] / len, sun[2] / len];
  const circle = (from: number, to: number, steps: number): [number, number][] => {
    const out: [number, number][] = [];
    for (let i = 0; i <= steps; i++) {
      const a = from + ((to - from) * i) / steps;
      out.push([Math.cos(a), Math.sin(a)]);
    }
    return out;
  };
  // Two unit vectors across the sun's direction span the terminator.
  const helper: Vec3 = Math.abs(s[2]) < 0.9 ? [0, 0, 1] : [1, 0, 0];
  const u = normalize(cross(s, helper));
  const v = cross(s, u);
  const ring: Vec3[] = [];
  for (let i = 0; i < samples; i++) {
    const t = (2 * Math.PI * i) / samples;
    ring.push([u[0] * Math.cos(t) + v[0] * Math.sin(t), u[1] * Math.cos(t) + v[1] * Math.sin(t), u[2] * Math.cos(t) + v[2] * Math.sin(t)]);
  }
  const front = ring.map((p) => p[2] > 0);
  if (!front.some(Boolean) || front.every(Boolean)) {
    // The terminator lies wholly behind (or wholly in front, only when the sun sits exactly on the outline).
    return s[2] < 0 ? circle(0, 2 * Math.PI, samples) : [];
  }
  // Start the walk just after a hidden point, so the visible run is contiguous.
  const start = front.findIndex((f, i) => f && !front[(i - 1 + samples) % samples]);
  const arc: [number, number][] = [];
  for (let k = 0; k < samples; k++) {
    const i = (start + k) % samples;
    if (!front[i]) break;
    arc.push([ring[i]![0], ring[i]![1]]);
  }
  const a0 = Math.atan2(arc[0]![1], arc[0]![0]);
  const a1 = Math.atan2(arc[arc.length - 1]![1], arc[arc.length - 1]![0]);
  // Close from the arc's end back to its start round the outline, the way whose middle is dark.
  let sweep = a0 - a1;
  while (sweep <= 0) sweep += 2 * Math.PI;
  const mid = a1 + sweep / 2;
  const dark = Math.cos(mid) * s[0] + Math.sin(mid) * s[1] < 0;
  const to = dark ? a1 + sweep : a1 - (2 * Math.PI - sweep);
  const steps = Math.max(2, Math.round((Math.abs(to - a1) / (2 * Math.PI)) * samples));
  return [...arc, ...circle(a1, to, steps).slice(1, -1)];
}

function cross(a: Vec3, b: Vec3): Vec3 {
  return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
}

function normalize(a: Vec3): Vec3 {
  const l = Math.hypot(...a) || 1;
  return [a[0] / l, a[1] / l, a[2] / l];
}
