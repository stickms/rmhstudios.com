/**
 * What a solid does (Sprint 16, 16; E15, E30): where the solids go down a surface, how a body turns, is grabbed, thrown
 * and kept in its slot, and how a mesh is posed on the screen. Pure and framework-free: the family
 * (`families/solids.ts`) only wires it to the planes, the hit regions and the clock.
 *
 * A body turns about a tilted axis at `IDLE_DEG_PER_S` on the ambient clock. Grabbing it rotates it with the pointer
 * (the globe's trackball, `lib/trackball.ts`); releasing it hands the pointer's velocity to an extra spin and a
 * translation that decay at `DAMPING` per second until only the idle turn is left, and a translation rebounds off the
 * edges of the room the slot gives it, so a throw never carries a solid out of its slot.
 */
import {
  dragRotvec,
  matrixOf,
  mulQuat,
  normalizeQuat,
  quat,
  quatFromRotvec,
  type Mat3,
  type Quat,
} from '../../trackball';
import { SOLID_FLOAT, SOLID_SIZE, SOLID_STEP } from '../constants';
import type { DocRect, Geometry, Camera, Viewport } from '../types';
import { MAX_EDGES, solidAt, type Mesh, type SolidId } from './meshes';

const DEG = Math.PI / 180;

/** The idle turn, degrees per second of the ambient clock. */
export const IDLE_DEG_PER_S = 12;
/** An extra spin and a translation decay by `exp(−DAMPING · t)`. */
export const DAMPING = 1.6;
/** The fastest a throw may spin, degrees per second. */
export const MAX_SPIN = 720;
/** The fastest a throw may travel, px per second. */
export const MAX_SLIDE = 900;
/** The share of the pointer's speed a throw translates at. */
export const SLIDE_SHARE = 0.5;
/** The share of its speed a solid keeps off a slot's edge. */
export const REBOUND = 0.65;
/** Below these a throw has settled: degrees per second, px per second. */
export const SPIN_EPS = 1;
export const SLIDE_EPS = 3;
/** A release this long (s) after the last move throws nothing: the pointer had stopped. */
export const STILL_AFTER = 0.1;

/** The beside-the-head solid is this much larger. */
export const HEAD_SCALE = 1.4;
/** The head's solid sits this far under the column's top, px. */
export const HEAD_OFFSET = 140;
/** A phone has one solid every this many px (twice the desktop's step). */
export const PHONE_STEP = 2 * SOLID_STEP;
/** The slot (and the tile) is this many times the solid's diameter wide: the room a throw travels in. */
export const SLOT_TILE = 1.5;
/** The two label lines' room under the tile, px. */
export const LABEL_H = 34;
/** The smallest solid worth drawing, px: desktop, phone. */
export const MIN_D = 48;
export const MIN_D_PHONE = 30;
/** Solids are made from this far above the viewport to this far below, in viewport heights. */
export const ABOVE = 0.9;
export const BELOW = 1.6;
/** At most this many are live. */
export const MAX_LIVE = 4;
/** Margin priority: below the formulas (30), the callouts (50) and the rulers (90). */
export const PRIORITY = 20;

// ── Placement ───────────────────────────────────────────────────────────────────────────────────────────────────

export interface SolidSlot {
  /** Absolute index down the column: a solid keeps its side and its form as the window slides. */
  index: number;
  /** Where its slot starts, document px. */
  y: number;
  side: 'start' | 'end';
  head: boolean;
  id: SolidId;
  /** The nominal diameter, px. */
  d: number;
  /** The slot's height, px. */
  h: number;
}

/** The nominal diameter of a solid, px (`SOLID_SIZE · H`; the head's is `HEAD_SCALE` times larger). */
export function diameter(vpH: number, head: boolean): number {
  return SOLID_SIZE * vpH * (head ? HEAD_SCALE : 1);
}

/** The slot's height for a tile `w` wide: the tile and the label under it. */
export const slotHeight = (w: number): number => w + LABEL_H;

/**
 * The side of the nearest formula's opposite. The formulas (14) stand every 700 px from 360 px under the column's top,
 * the first on the start side; a solid takes the other, so the two never share a lane.
 */
export function oppositeSide(y: number, stripTop: number): 'start' | 'end' {
  const i = Math.max(0, Math.round((y - stripTop - 360) / 700));
  return i % 2 === 0 ? 'end' : 'start';
}

/**
 * The solids the window needs: the head's, then one every `SOLID_STEP` px (`PHONE_STEP` on a phone), each on the side
 * opposite the nearest formula, within the window around the viewport and the column, the `MAX_LIVE` nearest the
 * viewport's middle when more would be live.
 */
export function solidSlots(
  stripTop: number,
  stripBottom: number,
  scrollY: number,
  vpH: number,
  phone: boolean,
): SolidSlot[] {
  if (!(stripBottom > stripTop) || !(vpH > 0)) return [];
  const step = phone ? PHONE_STEP : SOLID_STEP;
  const from = Math.max(stripTop, scrollY - ABOVE * vpH);
  const to = Math.min(stripBottom, scrollY + BELOW * vpH);
  const out: SolidSlot[] = [];
  for (let k = 0; ; k += 1) {
    const head = k === 0;
    const d = diameter(vpH, head);
    const h = slotHeight(d * SLOT_TILE);
    const y = stripTop + HEAD_OFFSET + k * step;
    if (y > to) break;
    if (y + h < from || y + h > stripBottom) continue;
    out.push({ index: k, y, side: oppositeSide(y + h / 2, stripTop), head, id: solidAt(k), d, h });
  }
  if (out.length > MAX_LIVE) {
    const mid = scrollY + vpH / 2;
    out.sort((a, b) => Math.abs(a.y + a.h / 2 - mid) - Math.abs(b.y + b.h / 2 - mid));
    out.length = MAX_LIVE;
    out.sort((a, b) => a.index - b.index);
  }
  return out;
}

// ── The body ────────────────────────────────────────────────────────────────────────────────────────────────────

export interface Body {
  /** The orientation (unit quaternion, view-space increments compose on the left). */
  q: Quat;
  /** The idle turn's axis in view space (unit). */
  axis: Float64Array;
  /** The extra spin a throw gives, view space, degrees per second. */
  spin: Float64Array;
  /** The offset from the tile's centre, tile px (x right, y down), and its velocity, px per second. */
  ox: number;
  oy: number;
  vx: number;
  vy: number;
  held: boolean;
  /** The ambient clock at the last step. */
  time: number;
  /** The last pointer sample while held. */
  px: number;
  py: number;
  /** The pointer's smoothed rotation rate (degrees per second) and travel speed (px per second), and when it moved. */
  rate: Float64Array;
  speedX: number;
  speedY: number;
  movedAt: number;
}

/** A body at rest on its slot, posed and tilted by its index so neighbours do not turn in step. */
export function createBody(index: number, time: number): Body {
  const q = quatFromRotvec(18 + 9 * index, 34 + 17 * index, 6 * (index % 3), quat());
  const tilt = (0.28 + 0.05 * (index % 4)) * (index % 2 === 0 ? 1 : -1);
  const axis = new Float64Array([Math.sin(tilt), -Math.cos(tilt), 0.18 * (index % 2 === 0 ? -1 : 1)]);
  const n = Math.hypot(axis[0] as number, axis[1] as number, axis[2] as number);
  for (let i = 0; i < 3; i += 1) axis[i] = (axis[i] as number) / n;
  return {
    q,
    axis,
    spin: new Float64Array(3),
    ox: 0,
    oy: 0,
    vx: 0,
    vy: 0,
    held: false,
    time,
    px: 0,
    py: 0,
    rate: new Float64Array(3),
    speedX: 0,
    speedY: 0,
    movedAt: Number.NEGATIVE_INFINITY,
  };
}

const scratch = quat();

/** Turn a body by the rotation vector `(x, y, z)` in view space, degrees. */
export function turn(b: Body, x: number, y: number, z: number): void {
  quatFromRotvec(x, y, z, scratch);
  mulQuat(scratch, b.q, b.q);
  normalizeQuat(b.q);
}

/** Where a body has room to move, tile px from the centre: half the tile less the solid's radius, each way. */
export function room(tile: number, d: number): number {
  return Math.max(0, (tile - d) / 2);
}

/** One axis of a translation that rebounds off `±max`: the position and the velocity after `dt`. */
export function slide(o: number, v: number, dt: number, max: number): [number, number] {
  let p = o + v * dt;
  let s = v * Math.exp(-DAMPING * dt);
  if (p > max) {
    p = Math.max(-max, 2 * max - p);
    s = -Math.abs(s) * REBOUND;
  } else if (p < -max) {
    p = Math.min(max, -2 * max - p);
    s = Math.abs(s) * REBOUND;
  }
  return [Math.max(-max, Math.min(max, p)), s];
}

/**
 * Advance a body. `idle` is the ambient clock's advance since the last step (s; 0 while ambient motion is not
 * permitted), `dt` the frame's (s). Returns true while a throw is still spinning or travelling.
 */
export function step(b: Body, dt: number, idle: number, maxX: number, maxY: number): boolean {
  if (b.held) return false;
  if (idle > 0)
    turn(b, b.axis[0]! * IDLE_DEG_PER_S * idle, b.axis[1]! * IDLE_DEG_PER_S * idle, b.axis[2]! * IDLE_DEG_PER_S * idle);
  let moving = false;
  const spin = Math.hypot(b.spin[0] as number, b.spin[1] as number, b.spin[2] as number);
  if (spin > 0) {
    if (spin < SPIN_EPS) b.spin.fill(0);
    else {
      turn(b, b.spin[0]! * dt, b.spin[1]! * dt, b.spin[2]! * dt);
      const k = Math.exp(-DAMPING * dt);
      for (let i = 0; i < 3; i += 1) b.spin[i] = (b.spin[i] as number) * k;
      moving = true;
    }
  }
  if (Math.hypot(b.vx, b.vy) > 0) {
    if (Math.hypot(b.vx, b.vy) < SLIDE_EPS) {
      b.vx = 0;
      b.vy = 0;
    } else {
      [b.ox, b.vx] = slide(b.ox, b.vx, dt, maxX);
      [b.oy, b.vy] = slide(b.oy, b.vy, dt, maxY);
      moving = true;
    }
  }
  return moving;
}

/** A pointer went down on the body at time `t` (s). */
export function grab(b: Body, x: number, y: number, t: number): void {
  b.held = true;
  b.px = x;
  b.py = y;
  b.spin.fill(0);
  b.vx = 0;
  b.vy = 0;
  b.rate.fill(0);
  b.speedX = 0;
  b.speedY = 0;
  b.movedAt = t;
}

const drag = new Float64Array(3);

/**
 * The pointer moved to `(x, y)` (viewport px) at time `t` (s) while the body, whose middle is at `(cx, cy)` and whose
 * screen radius is `r`, is held: rotate it with the trackball and keep the pointer's smoothed velocity for a throw.
 */
export function dragTo(b: Body, x: number, y: number, t: number, cx: number, cy: number, r: number): void {
  if (!b.held || !(r > 0)) return;
  dragRotvec((b.px - cx) / r, (b.py - cy) / r, (x - cx) / r, (y - cy) / r, drag);
  turn(b, drag[0] as number, drag[1] as number, drag[2] as number);
  const dt = Math.max(t - b.movedAt, 0.004);
  const a = 1 - Math.exp(-dt / 0.05);
  for (let i = 0; i < 3; i += 1)
    b.rate[i] = (b.rate[i] as number) + ((drag[i] as number) / dt - (b.rate[i] as number)) * a;
  b.speedX += ((x - b.px) / dt - b.speedX) * a;
  b.speedY += ((y - b.py) / dt - b.speedY) * a;
  b.px = x;
  b.py = y;
  b.movedAt = t;
}

/** The pointer was released at time `t` (s): a throw when it was still moving, nothing when it had stopped. */
export function release(b: Body, t: number): void {
  if (!b.held) return;
  b.held = false;
  if (t - b.movedAt > STILL_AFTER) {
    b.spin.fill(0);
    b.vx = 0;
    b.vy = 0;
    return;
  }
  const spin = Math.hypot(b.rate[0] as number, b.rate[1] as number, b.rate[2] as number);
  const k = spin > MAX_SPIN ? MAX_SPIN / spin : 1;
  for (let i = 0; i < 3; i += 1) b.spin[i] = (b.rate[i] as number) * k;
  const speed = Math.hypot(b.speedX, b.speedY) * SLIDE_SHARE;
  const s = speed > MAX_SLIDE ? MAX_SLIDE / speed : 1;
  b.vx = b.speedX * SLIDE_SHARE * s;
  b.vy = b.speedY * SLIDE_SHARE * s;
}

/** The extra spin's magnitude, degrees per second (0 once a throw has settled to the idle turn). */
export const extraSpin = (b: Body): number => Math.hypot(b.spin[0] as number, b.spin[1] as number, b.spin[2] as number);

// ── The tile's pose ─────────────────────────────────────────────────────────────────────────────────────────────

export interface TilePose {
  rect: DocRect;
  stand: number;
  lift: number;
  /** The stand angle's cosine and sine: how far along the sheet and how high a step up the tile goes. */
  cos: number;
  sin: number;
}

/**
 * A square tile `w` wide that faces the camera, its middle `float` above the sheet at row `yc` and column `xc`. A plane
 * stands about its bottom edge, so the stand that turns it to face the camera is the quarter turn less the sheet's
 * slope there and the camera's pitch, and the bottom edge lies `w/2 · cos` below the middle's row with the lift made
 * up by what the stand already raises. Flat (the camera straight down) the tile lies on the sheet and the lift is the
 * float.
 */
export function tilePose(
  geometry: Geometry,
  cam: Camera,
  vp: Viewport,
  xc: number,
  yc: number,
  w: number,
  float: number,
): TilePose {
  const slope = geometry.ribbonAt(yc, cam, vp).angle;
  const pitch = -cam.pitch * DEG;
  // Below the reading row the sheet leans back past square (integration), so the stand there is a small lean forward.
  const stand = Math.max(-Math.PI / 2, Math.min(Math.PI / 2, Math.PI / 2 - slope - pitch));
  const cos = Math.cos(stand);
  const sin = Math.sin(stand);
  return {
    rect: { x: xc - w / 2, y: yc + (w / 2) * cos - w, w, h: w },
    stand,
    lift: float - (w / 2) * sin,
    cos,
    sin,
  };
}

export const floatFor = (vpH: number): number => SOLID_FLOAT * vpH;

// ── Drawing ─────────────────────────────────────────────────────────────────────────────────────────────────────

export interface Projected {
  /** Screen x, y, z (z toward the viewer, in radii) per vertex. */
  xyz: Float64Array;
  order: Uint16Array;
  keys: Float64Array;
}

export function makeProjected(mesh: Mesh): Projected {
  if (mesh.edgeCount > MAX_EDGES) throw new Error(`flyover: a solid of ${mesh.edgeCount} edges`);
  return {
    xyz: new Float64Array(mesh.vertexCount * 3),
    order: Uint16Array.from({ length: mesh.edgeCount }, (_, i) => i),
    keys: new Float64Array(mesh.edgeCount),
  };
}

const rot: Mat3 = new Float64Array(9);

/**
 * Rotate the mesh by `q` and project it with a local perspective: about `(cx, cy)`, `radius` px to the unit ball, the
 * eye `depth` px away (the anchor's own depth from `geometry.project`, floored at four radii so the near side never
 * crosses the eye), then sort the edges by the mean depth of their ends, farthest first.
 */
export function projectMesh(
  mesh: Mesh,
  q: Quat,
  cx: number,
  cy: number,
  radius: number,
  depth: number,
  out: Projected,
): void {
  matrixOf(q, rot);
  const eye = Math.max(depth, 4 * radius);
  const v = mesh.verts;
  const o = out.xyz;
  for (let i = 0; i < v.length; i += 3) {
    const x = v[i] as number;
    const y = v[i + 1] as number;
    const z = v[i + 2] as number;
    const X = (rot[0] as number) * x + (rot[1] as number) * y + (rot[2] as number) * z;
    const Y = (rot[3] as number) * x + (rot[4] as number) * y + (rot[5] as number) * z;
    const Z = (rot[6] as number) * x + (rot[7] as number) * y + (rot[8] as number) * z;
    const p = eye / (eye - Z * radius);
    o[i] = cx + X * radius * p;
    o[i + 1] = cy + Y * radius * p;
    o[i + 2] = Z;
  }
  const e = mesh.edges;
  for (let k = 0; k < mesh.edgeCount; k += 1) {
    out.keys[k] = ((o[(e[2 * k] as number) * 3 + 2] as number) + (o[(e[2 * k + 1] as number) * 3 + 2] as number)) / 2;
  }
  const keys = out.keys;
  out.order.sort((a, b) => (keys[a] as number) - (keys[b] as number));
}
