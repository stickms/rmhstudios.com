/**
 * The company arc in three dimensions, as plain numbers (no three here, so it is tested on its own and the still
 * can share it). The ribbon follows the 2D arc of `ui/arc-math.ts`: flat before the first station, rising steeply
 * and then flattening toward the last, with a gentle sway in depth so it reads as a strip of paper laid on a table.
 *
 * World units: x runs along the stations (STEP apart, centred on 0), y is the rise (0 to RISE), z the sway.
 */
import { ARC_HIGH, ARC_LOW, arcY } from '../../ui/arc-math';

export type Vec3 = [number, number, number];

export const STEP = 2.2;
export const RISE = 2.4;
export const SWAY = 0.55;
/** How far the paper runs past the first and last stations, in stations. */
export const OVERHANG = 0.65;
export const RIBBON_WIDTH = 0.62;
export const RIBBON_THICKNESS = 0.028;

/** 0 at the first station to 1 at the last, eased as the 2D arc is (a quarter sine). */
export function riseAt(s: number, count: number): number {
  const last = Math.max(1, count - 1);
  return (ARC_LOW - arcY(s, last)) / (ARC_LOW - ARC_HIGH);
}

/** The ribbon's centre line at station parameter `s` (0 = first station, count - 1 = last). */
export function ribbonPoint(s: number, count: number): Vec3 {
  const mid = (count - 1) / 2;
  return [(s - mid) * STEP, riseAt(s, count) * RISE, SWAY * Math.sin(s * 0.95)];
}

const sub = (a: Vec3, b: Vec3): Vec3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const add = (a: Vec3, b: Vec3): Vec3 => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
const scale = (a: Vec3, k: number): Vec3 => [a[0] * k, a[1] * k, a[2] * k];
const cross = (a: Vec3, b: Vec3): Vec3 => [
  a[1] * b[2] - a[2] * b[1],
  a[2] * b[0] - a[0] * b[2],
  a[0] * b[1] - a[1] * b[0],
];
function norm(a: Vec3): Vec3 {
  const l = Math.hypot(a[0], a[1], a[2]) || 1;
  return [a[0] / l, a[1] / l, a[2] / l];
}

/** The unit tangent at `s` (a central difference). */
export function ribbonTangent(s: number, count: number): Vec3 {
  const h = 1e-3;
  return norm(sub(ribbonPoint(s + h, count), ribbonPoint(s - h, count)));
}

/** How far the paper is banked toward the viewer about its own length, in radians (55 degrees). */
export const BANK = (55 * Math.PI) / 180;

/**
 * The ribbon's frame at `s`. The level frame (`side` perpendicular to the tangent and to world up) is banked by
 * BANK about the tangent, the same everywhere, so the paper never twists and its face turns toward a camera in
 * front (+z) instead of showing its edge. `up` is the paper's face normal.
 */
export function ribbonFrame(s: number, count: number): { point: Vec3; tangent: Vec3; side: Vec3; up: Vec3 } {
  const tangent = ribbonTangent(s, count);
  const side0 = norm(cross(tangent, [0, 1, 0]));
  const up0 = norm(cross(side0, tangent));
  const c = Math.cos(BANK);
  const k = Math.sin(BANK);
  const side = norm(add(scale(side0, c), scale(up0, -k)));
  const up = norm(add(scale(side0, k), scale(up0, c)));
  return { point: ribbonPoint(s, count), tangent, side, up };
}

/** Where station `i` sits on the paper (its centre, on the top face). */
export function stationPoint(i: number, count: number): Vec3 {
  return ribbonPoint(i, count);
}

/** How far ahead of the ridden station the camera looks, in stations. */
export const RIDE_LEAD = 0.35;

/**
 * The station parameter the camera looks at for station `s`: 0.35 of a station ahead, and, when the host shows only
 * `span` stations, held far enough from the paper's ends that the ribbon still runs into the fade at both sides of
 * the host (at the first and the last business the view stops panning and the token moves off centre instead, so the
 * host never shows a bare stretch of ground past the end of the paper). The live scene and the still share it.
 */
export function rideStation(s: number, count: number, span?: number): number {
  const at = s + RIDE_LEAD;
  if (!span || !(span > 0)) return Math.min(count - 1 + OVERHANG, at);
  const half = Math.min((count - 1) / 2 + OVERHANG, (span / 2) * 0.85);
  return Math.min(count - 1 + OVERHANG - half, Math.max(-OVERHANG + half, at));
}

export interface CameraPose {
  position: Vec3;
  target: Vec3;
}

/** The camera's offset from the point it rides: behind, to the side and above, scaled by `distance`. */
export const CAMERA_OFFSET: Vec3 = [-1.1, 1.25, 4.6];

/**
 * The camera riding the ribbon. `p` is 0 at the first station and 1 at the last (clamped); `distance` scales the
 * offset. At 1 the camera rides close and looks 0.35 of a station ahead, so the next station is always in view.
 * From 1 to 1.5 it blends into an overview: it looks at the middle of the ribbon's rise and pans only 25% of the
 * way toward the ridden station, so the whole ribbon stays framed while the view still turns to `p`. `blend` (0 to
 * 1) sets that overview weight directly instead, so a far camera can still ride the station (`spanDistance`).
 * `span` holds the ridden point clear of the paper's ends (`rideStation`).
 */
export function cameraOnRibbon(p: number, count: number, distance = 1, blend?: number, span?: number): CameraPose {
  const u = Math.min(1, Math.max(0, Number.isFinite(p) ? p : 0));
  const s = u * (count - 1);
  const lead = ribbonPoint(rideStation(s, count, span), count);
  const ride: Vec3 = add(lead, [0, 0.15, 0]);
  const overview: Vec3 = [ride[0] * 0.25, RISE * 0.42, 0];
  const w = Math.min(1, Math.max(0, blend ?? (distance - 1) / 0.5));
  const target: Vec3 = [
    ride[0] + (overview[0] - ride[0]) * w,
    ride[1] + (overview[1] - ride[1]) * w,
    ride[2] + (overview[2] - ride[2]) * w,
  ];
  return { position: add(target, scale(CAMERA_OFFSET, distance)), target };
}

const OFFSET_LENGTH = Math.hypot(...CAMERA_OFFSET);

/**
 * The camera distance to use for a host of `aspect` (width / height) with a vertical field of view of `fovDeg`.
 * Up to 1.2 the camera rides close and only tall hosts are pulled back a little. Above that the caller asked for an
 * overview: the distance grows, if needed, until the whole ribbon and its overhang fit across the host.
 */
export function fitDistance(distance: number, aspect: number, count: number, fovDeg = 30): number {
  const a = Number.isFinite(aspect) && aspect > 0 ? aspect : 1;
  const tall = a < 1.4 ? 1.35 : 1;
  if (distance <= 1.2) return distance * tall;
  // The overview pans up to 25% of the half span toward an end, so frame the span plus that pan.
  const halfSpan = ((count - 1) / 2 + OVERHANG + 0.2) * STEP * 1.25;
  const tanV = Math.tan(((fovDeg / 2) * Math.PI) / 180);
  const wide = halfSpan / (tanV * a) / OFFSET_LENGTH;
  const high = (RISE * 0.5 + 0.7) / tanV / OFFSET_LENGTH;
  return Math.max(distance * tall, wide, high);
}

/**
 * The camera distance at which a host of `aspect` (width / height) shows about `span` stations across its width
 * around the ridden point: the same stretch of ribbon whatever the host's shape, so a tall aside does not zoom in on
 * one station and a wide one does not shrink them all. Use it with `cameraOnRibbon(p, count, d, 0)`. Never under 0.6.
 */
export function spanDistance(span: number, aspect: number, fovDeg = 30): number {
  const a = Number.isFinite(aspect) && aspect > 0 ? aspect : 1;
  const sp = Number.isFinite(span) && span > 0 ? span : 3;
  const tanV = Math.tan(((fovDeg / 2) * Math.PI) / 180);
  return Math.max(0.6, (sp * STEP) / 2 / (tanV * a) / OFFSET_LENGTH);
}

export interface RibbonMesh {
  positions: number[];
  indices: number[];
  /** Index ranges by material: 0 the paper's faces, 1 its cut edges. */
  groups: { start: number; count: number; materialIndex: 0 | 1 }[];
}

/**
 * A swept strip of paper: its top and bottom faces (material 0) and its two long edges and two ends (material 1),
 * each face with its own vertices so the edges stay crisp. `segments` samples along the length.
 */
export function ribbonMesh(count: number, segments = 180): RibbonMesh {
  const positions: number[] = [];
  const indices: number[] = [];
  const groups: RibbonMesh['groups'] = [];
  const from = -OVERHANG;
  const to = count - 1 + OVERHANG;
  const half = RIBBON_WIDTH / 2;

  // Four rails: top-left, top-right, bottom-right, bottom-left.
  const rails: Vec3[][] = [[], [], [], []];
  for (let i = 0; i <= segments; i++) {
    const s = from + ((to - from) * i) / segments;
    const { point, side, up } = ribbonFrame(s, count);
    const l = add(point, scale(side, -half));
    const r = add(point, scale(side, half));
    const down = scale(up, -RIBBON_THICKNESS);
    rails[0]!.push(l);
    rails[1]!.push(r);
    rails[2]!.push(add(r, down));
    rails[3]!.push(add(l, down));
  }

  const strip = (a: Vec3[], b: Vec3[]) => {
    const base = positions.length / 3;
    for (let i = 0; i <= segments; i++) positions.push(...a[i]!, ...b[i]!);
    for (let i = 0; i < segments; i++) {
      const v = base + i * 2;
      indices.push(v, v + 2, v + 1, v + 1, v + 2, v + 3);
    }
  };
  const quad = (a: Vec3, b: Vec3, c: Vec3, d: Vec3) => {
    const base = positions.length / 3;
    positions.push(...a, ...b, ...c, ...d);
    indices.push(base, base + 1, base + 2, base, base + 2, base + 3);
  };

  let start = indices.length;
  strip(rails[1]!, rails[0]!); // top
  strip(rails[3]!, rails[2]!); // bottom
  groups.push({ start, count: indices.length - start, materialIndex: 0 });
  start = indices.length;
  strip(rails[0]!, rails[3]!); // left edge
  strip(rails[2]!, rails[1]!); // right edge
  quad(rails[0]![0]!, rails[1]![0]!, rails[2]![0]!, rails[3]![0]!);
  const e = segments;
  quad(rails[3]![e]!, rails[2]![e]!, rails[1]![e]!, rails[0]![e]!);
  groups.push({ start, count: indices.length - start, materialIndex: 1 });
  return { positions, indices, groups };
}

/** Sample points of the centre line, lifted just above the paper (the printed ink line). */
export function inkLine(count: number, segments = 140): Vec3[] {
  const out: Vec3[] = [];
  const from = -OVERHANG * 0.6;
  const to = count - 1 + OVERHANG * 0.6;
  for (let i = 0; i <= segments; i++) {
    const s = from + ((to - from) * i) / segments;
    const { point, up } = ribbonFrame(s, count);
    out.push(add(point, scale(up, 0.004)));
  }
  return out;
}

/**
 * The 2D still's projection of the same ribbon: a polyline in a `width` x `height` box, x along the stations and
 * y the rise (SVG y down), with `pad` around it. Stations are at `stillStation(i)`.
 */
export function stillPoint(s: number, count: number, width: number, height: number, pad: number): [number, number] {
  const from = -OVERHANG;
  const to = count - 1 + OVERHANG;
  const x = pad + ((s - from) / (to - from)) * (width - 2 * pad);
  const y = height - pad - riseAt(s, count) * (height - 2 * pad);
  return [x, y];
}
