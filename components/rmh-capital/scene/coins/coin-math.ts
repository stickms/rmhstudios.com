/**
 * The coin columns as pure numbers: how many coins an amount is, where a column stands in its strip, the size of a
 * coin for a strip's height, each coin's colour, and the camera that keeps the floor of the scene at one CSS pixel per
 * world unit, so a column drawn in 3D stands exactly where the page's own log axis puts that amount.
 *
 * World units are CSS pixels of the strip. x runs along the strip (physical, left to right), y up, z toward the
 * reader. The floor is the line y = 0, z = 0: every column stands on it, centred on its x.
 */
import { ARC_FROM, ARC_TO, arcColor } from '../../ui/arc-math';

/** One column: a deal at its amount, or the ghost (the combined total). `at` is its place, 0 to 1 along the strip. */
export interface CoinColumnSpec {
  id: string;
  /** US dollars. The column holds log10(amount) coins. */
  amount: number;
  /** Where the column stands, as a fraction of the strip's inline size (from its inline start). */
  at: number;
  /** Drawn as glass: a total, not a transaction. */
  ghost?: boolean;
}

/** One coin of a column, in coin units: `bottom` from the floor, `size` 1 for a whole coin, less for the top one. */
export interface Coin {
  index: number;
  bottom: number;
  size: number;
}

/** The most coins a column can hold ($10 trillion): sizes are set so this many fit the strip. */
export const COIN_MAX = 13;

/** A coin's height is this share of the coin pitch; the rest is a dark gap so the coins read one by one. */
export const COIN_FILL = 0.84;

/** A coin's radius, in coin pitches. */
export const COIN_R = 2;

/** The camera's tilt, looking down (degrees). */
export const PITCH_DEG = 11;
/**
 * How far the camera stands back, in window widths: a column at the window's edge is seen about 12 degrees off
 * axis, so the columns turn a little as the tape carries them across, and never lean.
 */
export const DEPTH_WIDTHS = 2.4;

/** A fractional top coin thinner than this share of a coin is left out (it would be a sliver, not a coin). */
const MIN_PART = 0.05;

/** How many coins an amount is: one per power of ten ($50 is 1.7, $955 billion is 12.0). Never negative. */
export function coinCount(amount: number): number {
  if (!(amount > 1) || !Number.isFinite(amount)) return 0;
  return Math.log10(amount);
}

/** The coins of an amount, bottom first: whole coins, then the fraction as a thinner coin on top. */
export function coinsFor(amount: number): Coin[] {
  const n = coinCount(amount);
  const whole = Math.floor(n + 1e-9);
  const part = n - whole;
  const coins: Coin[] = [];
  for (let i = 0; i < whole; i++) coins.push({ index: i, bottom: i, size: 1 });
  if (part >= MIN_PART) coins.push({ index: whole, bottom: whole, size: part });
  return coins;
}

/** A column's x in the strip, physical pixels from its left edge (an RTL strip runs from the right). */
export function columnX(at: number, width: number, rtl = false): number {
  const f = Math.min(1, Math.max(0, at));
  return (rtl ? 1 - f : f) * width;
}

/** The sizes for a strip `height` px tall: the coin pitch, the coin's radius, the lift and the floor's margin. */
export interface CoinSizes {
  /** One coin's pitch (a coin plus its gap), px. */
  pitch: number;
  /** The coin's radius, px. */
  radius: number;
  /** How far the column under the reader's pointer or focus rises, px. */
  lift: number;
  /** The floor's distance above the strip's bottom edge, px (room for the front of the bottom coin). */
  floor: number;
}

export function coinSizes(height: number): CoinSizes {
  const h = Math.max(0, height);
  // The tallest column, its lift and the floor margin fill the strip: 13 pitches + 0.9 lift + 0.6 floor + 0.9 top.
  const pitch = h / (COIN_MAX + 2.4);
  return { pitch, radius: pitch * COIN_R, lift: pitch * 0.9, floor: pitch * 0.6 };
}

/**
 * The colour of coin `index`: emerald for the first power of ten to cobalt for the thirteenth, the site's own ink.
 * The same coin is the same colour in every column, so equal heights read as equal powers of ten.
 */
export function coinColor(index: number): string {
  return arcColor(Math.min(index, COIN_MAX - 1), COIN_MAX - 1, ARC_FROM, ARC_TO);
}

/** The camera for a view of the strip: position, x rotation (radians, negative looks down) and vertical fov. */
export interface CoinCamera {
  position: [number, number, number];
  rotationX: number;
  /** Vertical field of view, degrees. */
  fov: number;
  /** The distance from the camera to the floor line along its view axis. */
  depth: number;
}

/**
 * The camera over a window of the strip, `left` to `left + width` (strip px), `height` px tall: it stands back
 * `DEPTH_WIDTHS` window widths, looks down by `PITCH_DEG`, and its field of view is set so the floor line lies
 * `floor` px above the window's bottom edge at exactly one pixel per unit. Since the camera turns about x only, every
 * point of the floor line is at the same depth, so the whole floor maps 1:1 and each column stands under the page's
 * own position for its amount.
 */
export function cameraFor(left: number, width: number, height: number, floor: number): CoinCamera {
  const theta = (PITCH_DEG * Math.PI) / 180;
  const depth = Math.max(width, height, 1) * DEPTH_WIDTHS;
  const half = height / (2 * depth);
  // The floor line sits Y px below the window's centre.
  const y = height / 2 - floor;
  return {
    position: [
      left + width / 2,
      depth * Math.sin(theta) + y * Math.cos(theta),
      depth * Math.cos(theta) - y * Math.sin(theta),
    ],
    rotationX: -theta,
    fov: (2 * Math.atan(half) * 180) / Math.PI,
    depth,
  };
}

/**
 * Where a world point lands in the window (px from its top-left), for the camera above. Used by the tests and the
 * still, so both agree with the 3D picture.
 */
export function project(cam: CoinCamera, left: number, width: number, height: number, p: [number, number, number]) {
  const [px, py, pz] = cam.position;
  const theta = -cam.rotationX;
  const dx = p[0] - px;
  const dy = p[1] - py;
  const dz = p[2] - pz;
  // Camera axes: right (1,0,0); up (0, cos, -sin); forward (0, -sin, -cos).
  const depth = -dy * Math.sin(theta) - dz * Math.cos(theta);
  const up = dy * Math.cos(theta) - dz * Math.sin(theta);
  const k = height / (2 * Math.tan((cam.fov * Math.PI) / 360) * depth);
  return { x: width / 2 + dx * k, y: height / 2 - up * k, depth };
}

/** The ellipse a coin's face makes seen from the camera's pitch: its vertical radius for a horizontal radius `r`. */
export function faceRy(r: number): number {
  return r * Math.sin((PITCH_DEG * Math.PI) / 180);
}

/**
 * One brief swell, 0 at the start and the end, 1 at the middle (`t` 0 to 1): the two compared columns pulse once.
 */
export function pulse(t: number): number {
  if (!(t > 0) || t >= 1) return 0;
  return Math.sin(Math.PI * t);
}

/** How long the compare pulse lasts, seconds. */
export const PULSE_S = 1.1;

/** A key for a compared pair that ignores order, or '' for none. */
export function pairKey(pair: readonly [string, string] | null | undefined): string {
  if (!pair) return '';
  return [...pair].sort().join('|');
}

/**
 * How far into the window a column must travel, as a share of the window's width from the edge it arrives at, for
 * it to stand complete. Its coins are laid on one by one over that run, so the reader sees each column stacked as
 * the tape brings it in, and taken down again if they scroll it back out.
 */
export const BUILD_RUN = 0.4;

/**
 * How built a column is, 0 to 1, from where it stands in the window: `x` px from the window's physical left edge in
 * a window `width` px wide. A column arrives from the right (or from the left under RTL, where the tape runs the
 * other way); it is complete once it is `BUILD_RUN` of the window in, and stays complete past that.
 */
export function buildFor(x: number, width: number, rtl = false): number {
  if (!(width > 0)) return 1;
  const s = x / width;
  const inward = rtl ? s : 1 - s;
  return Math.min(1, Math.max(0, inward / BUILD_RUN));
}

/** Ease out, cubic: fast in, settling at 1. */
export function easeOut(t: number): number {
  const c = Math.min(1, Math.max(0, t));
  return 1 - (1 - c) ** 3;
}

/** How far a coin falls to its place, in coin pitches. */
export const DROP = 2.6;

/**
 * Coin `index` of a column of `count` coins (a fraction counts as a coin) at build `b`: how far it has come, 0 (not
 * yet laid) to 1 (in place). The coins are laid in order, each starting one share of the build after the one under
 * it and taking two and a half shares to land, so about three are in the air at once and the last lands at b = 1.
 */
export function coinArrival(b: number, count: number, index: number): number {
  if (!(count > 0)) return 1;
  const n = Math.ceil(count - 1e-9);
  const share = 1 / (n + 1.5);
  return easeOut((b - index * share) / (2.5 * share));
}

/** Points of a horizontal circle (for a glass coin's rim), as line segments: x, y, z per vertex. */
export function ringSegments(radius: number, y: number, segments = 48): number[] {
  const out: number[] = [];
  for (let i = 0; i < segments; i++) {
    const a0 = (i / segments) * Math.PI * 2;
    const a1 = ((i + 1) / segments) * Math.PI * 2;
    out.push(Math.cos(a0) * radius, y, Math.sin(a0) * radius, Math.cos(a1) * radius, y, Math.sin(a1) * radius);
  }
  return out;
}
