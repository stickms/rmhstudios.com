/**
 * Architecture helpers: a `Builder` that collects a piece's geometry per material and merges it, and the few shapes every room
 * is made of (walls with openings, floors, ceilings, ribbons, rails, boxes, door frames). Everything is authored in the
 * piece's own frame with `(x, y, f)`: x to the right, y up, f forward (the engine's z is `-f`), then moved into the world once.
 * Static geometry only: one mesh per material per piece, no per-frame work.
 */
import {
  BoxGeometry,
  BufferGeometry,
  CatmullRomCurve3,
  CylinderGeometry,
  Float32BufferAttribute,
  Group,
  Matrix4,
  Mesh,
  ShapeUtils,
  TorusGeometry,
  TubeGeometry,
  Vector2,
  Vector3,
  type Material,
} from 'three';
import { mergeGeometries } from 'three/examples/jsm/utils/BufferGeometryUtils.js';
import { FLOOR, type Aperture, type V2 } from './route';

export type RGB = readonly [number, number, number];
export const WHITE: RGB = [1, 1, 1];

const smoothstep = (a: number, b: number, x: number) => {
  const k = Math.min(1, Math.max(0, (x - a) / (b - a)));
  return k * k * (3 - 2 * k);
};

/** Collects geometry per material, in the piece's frame, and merges it into one mesh per material in the world. */
export class Builder {
  readonly parts = new Map<Material, BufferGeometry[]>();
  readonly order = new Map<Material, number>();
  constructor(readonly world: Matrix4) {}

  /** Adds a geometry that is already in the piece's frame as three sees it (z = -f). The builder takes ownership. */
  add(material: Material, g: BufferGeometry, local?: Matrix4, renderOrder = 0): void {
    if (local) g.applyMatrix4(local);
    g.applyMatrix4(this.world);
    const flat = g.index ? g.toNonIndexed() : g;
    if (flat !== g) g.dispose();
    for (const name of Object.keys(flat.attributes)) if (!['position', 'normal', 'uv', 'color'].includes(name)) flat.deleteAttribute(name);
    const n = flat.attributes.position!.count;
    if (!flat.attributes.uv) flat.setAttribute('uv', new Float32BufferAttribute(new Float32Array(n * 2), 2));
    if ((material as { vertexColors?: boolean }).vertexColors && !flat.attributes.color) {
      flat.setAttribute('color', new Float32BufferAttribute(new Float32Array(n * 3).fill(1), 3));
    }
    if (!(material as { vertexColors?: boolean }).vertexColors && flat.attributes.color) flat.deleteAttribute('color');
    const list = this.parts.get(material) ?? [];
    list.push(flat);
    this.parts.set(material, list);
    if (renderOrder) this.order.set(material, renderOrder);
  }

  /** An axis box centred at `(x, y, f)` with sizes `(sx, sy, sf)`, turned `rot` radians in the plan (counter-clockwise from +x). */
  box(material: Material, x: number, y: number, f: number, sx: number, sy: number, sf: number, rot = 0, renderOrder = 0) {
    const g = new BoxGeometry(sx, sy, sf);
    const m = new Matrix4().makeRotationY(rot).setPosition(x, y, -f);
    this.add(material, g, m, renderOrder);
  }

  /** A cylinder standing on the floor axis at `(x, f)` from `y0` to `y1`. */
  post(material: Material, x: number, f: number, y0: number, y1: number, r: number, seg = 12) {
    const g = new CylinderGeometry(r, r, y1 - y0, seg);
    this.add(material, g, new Matrix4().setPosition(x, (y0 + y1) / 2, -f));
  }

  /** A flat ring lying in the plan (floor line, ceiling ring) of tube radius `tube`, centred at `(x, y, f)`. */
  ring(material: Material, x: number, y: number, f: number, radius: number, tube: number, seg = 64, flat = true) {
    const g = new TorusGeometry(radius, tube, 6, seg);
    if (flat) g.rotateX(Math.PI / 2);
    this.add(material, g, new Matrix4().setPosition(x, y, -f));
  }

  /** A tube along a polyline of `(x, y, f)` points. */
  tube(material: Material, pts: readonly (readonly [number, number, number])[], r: number, seg = 6) {
    const curve = new CatmullRomCurve3(pts.map(([x, y, f]) => new Vector3(x, y, -f)), false, 'centripetal');
    this.add(material, new TubeGeometry(curve, Math.max(2, (pts.length - 1) * 2), r, seg, false));
  }

  /** Merges everything into meshes in a group. `keep` registers the merged geometries for disposal. */
  finish(keep: <T extends { dispose(): void }>(x: T) => T): Group {
    const group = new Group();
    for (const [material, list] of this.parts) {
      const merged = mergeGeometries(list, false);
      list.forEach((g) => g.dispose());
      if (!merged) continue;
      keep(merged);
      const mesh = new Mesh(merged, material);
      mesh.renderOrder = this.order.get(material) ?? 0;
      group.add(mesh);
    }
    return group;
  }
}

// ---------------------------------------------------------------------------------------------------------------------
// Walls

export interface Opening {
  /** Index of the polygon edge the opening is cut in, its centre's distance from the edge's start, its width. */
  edge: number;
  c: number;
  w: number;
  /** World Y of the top, and of the bottom (a sill) when it is a window and not a door. */
  top: number;
  sill?: number;
}

/** A polygon given as `(x, f)` corners, in the piece's frame, with its edges' geometry worked out once. */
export class Plan {
  readonly P: V2[]; // (x, z) with z = -f
  readonly n: number;
  readonly normals: [number, number][]; // inward, per edge
  readonly lens: number[];
  readonly area: number;
  constructor(poly: readonly V2[]) {
    this.P = poly.map(([x, f]) => [x, -f] as V2);
    this.n = this.P.length;
    let a = 0;
    for (let i = 0; i < this.n; i++) {
      const p = this.P[i]!;
      const q = this.P[(i + 1) % this.n]!;
      a += p[0] * q[1] - q[0] * p[1];
    }
    this.area = a / 2;
    this.normals = [];
    this.lens = [];
    for (let i = 0; i < this.n; i++) {
      const p = this.P[i]!;
      const q = this.P[(i + 1) % this.n]!;
      const dx = q[0] - p[0];
      const dz = q[1] - p[1];
      const len = Math.hypot(dx, dz);
      this.lens.push(len);
      // With positive area the interior is on the left of the direction (-dz, dx), in (x, z) algebra.
      this.normals.push(this.area > 0 ? [-dz / len, dx / len] : [dz / len, -dx / len]);
    }
  }
  /** The point on edge `i` at distance `t` from its start, as `(x, z)`. */
  at(i: number, t: number): [number, number] {
    const p = this.P[i]!;
    const q = this.P[(i + 1) % this.n]!;
    const k = t / this.lens[i]!;
    return [p[0] + (q[0] - p[0]) * k, p[1] + (q[1] - p[1]) * k];
  }
  /** The edge that holds the point `(x, f)` and its distance along, or null. */
  edgeAt(x: number, f: number, tol = 0.05): { edge: number; t: number } | null {
    const z = -f;
    for (let i = 0; i < this.n; i++) {
      const p = this.P[i]!;
      const q = this.P[(i + 1) % this.n]!;
      const dx = q[0] - p[0];
      const dz = q[1] - p[1];
      const len = this.lens[i]!;
      const t = ((x - p[0]) * dx + (z - p[1]) * dz) / len;
      const off = ((x - p[0]) * -dz + (z - p[1]) * dx) / len;
      if (Math.abs(off) <= tol && t >= -tol && t <= len + tol) return { edge: i, t };
    }
    return null;
  }
  /** Normals at both ends of edge `i`, smoothed with the neighbour when the corner is shallow (a round room's facets). */
  endNormals(i: number, smooth: boolean): [[number, number], [number, number]] {
    const own = this.normals[i]!;
    const prev = this.normals[(i + this.n - 1) % this.n]!;
    const next = this.normals[(i + 1) % this.n]!;
    const blend = (a: [number, number], b: [number, number]): [number, number] => {
      if (!smooth || a[0] * b[0] + a[1] * b[1] < 0.9) return a;
      const x = a[0] + b[0];
      const z = a[1] + b[1];
      const l = Math.hypot(x, z);
      return [x / l, z / l];
    };
    return [blend(own, prev), blend(own, next)];
  }
}

export interface WallStyle {
  tint: RGB;
  /** The floor and ceiling the shading is measured between. */
  yFloor: number;
  yCeil: number;
  /** Optional extra light factor at a point of the wall. */
  shade?: (x: number, y: number, z: number) => number;
  /** Round-room facets are shaded smooth. */
  smooth?: boolean;
  /** Panel size: 1 is a 3 m tile, 2 is twice as large. */
  panel?: number;
}

/** Vertical light falloff baked into the wall's vertex colours: dark at the foot, bright at the middle, a little dim under the ceiling. */
export function wallLight(v: number) {
  return (0.62 + 0.38 * smoothstep(0, 0.3, v)) * (1 - 0.16 * smoothstep(0.78, 1, v)) * (0.9 + 0.1 * smoothstep(0.3, 0.7, v));
}

/** One rectangle of wall along edge `i` from distance `t0` to `t1`, between two height functions, facing into the room. */
function wallRect(
  b: Builder,
  material: Material,
  plan: Plan,
  i: number,
  t0: number,
  t1: number,
  yBot: (x: number, z: number) => number,
  yTop: (x: number, z: number) => number,
  st: WallStyle,
) {
  if (t1 - t0 < 1e-3) return;
  const nu = Math.max(1, Math.ceil((t1 - t0) / 1.4));
  const nv = 6;
  const [nA, nB] = plan.endNormals(i, !!st.smooth);
  const pos: number[] = [];
  const nor: number[] = [];
  const uv: number[] = [];
  const col: number[] = [];
  const H = st.yCeil - st.yFloor;
  for (let a = 0; a <= nu; a++) {
    const t = t0 + ((t1 - t0) * a) / nu;
    const [x, z] = plan.at(i, t);
    const k = t / plan.lens[i]!;
    let nx = nA[0] * (1 - k) + nB[0] * k;
    let nz = nA[1] * (1 - k) + nB[1] * k;
    const nl = Math.hypot(nx, nz);
    nx /= nl;
    nz /= nl;
    const y0 = yBot(x, z);
    const y1 = yTop(x, z);
    for (let r = 0; r <= nv; r++) {
      const y = y0 + ((y1 - y0) * r) / nv;
      pos.push(x, y, z);
      nor.push(nx, 0, nz);
      uv.push(t / (3 * (st.panel ?? 1)), (y - st.yFloor) / (1.65 * (st.panel ?? 1)));
      const v = Math.min(1, Math.max(0, (y - st.yFloor) / H));
      const l = wallLight(v) * (st.shade ? st.shade(x, y, z) : 1);
      col.push(st.tint[0] * l, st.tint[1] * l, st.tint[2] * l);
    }
  }
  const idx: number[] = [];
  const [dx, dz] = [plan.P[(i + 1) % plan.n]![0] - plan.P[i]![0], plan.P[(i + 1) % plan.n]![1] - plan.P[i]![1]];
  // Triangle (p00, p10, p11) has the normal along x up = (-dz, 0, dx): keep its order when that faces into the room, else flip.
  const front = -dz * plan.normals[i]![0] + dx * plan.normals[i]![1] > 0;
  const stride = nv + 1;
  for (let a = 0; a < nu; a++) {
    for (let r = 0; r < nv; r++) {
      const p00 = a * stride + r;
      const p10 = (a + 1) * stride + r;
      const p11 = (a + 1) * stride + r + 1;
      const p01 = a * stride + r + 1;
      if (front) idx.push(p00, p10, p11, p00, p11, p01);
      else idx.push(p00, p11, p10, p00, p01, p11);
    }
  }
  const g = new BufferGeometry();
  g.setAttribute('position', new Float32BufferAttribute(pos, 3));
  g.setAttribute('normal', new Float32BufferAttribute(nor, 3));
  g.setAttribute('uv', new Float32BufferAttribute(uv, 2));
  g.setAttribute('color', new Float32BufferAttribute(col, 3));
  g.setIndex(idx);
  b.add(material, g);
}

/** All the walls of a plan, with openings cut. Edges in `skip` get no wall (glass, or open to the next space). */
export function walls(
  b: Builder,
  material: Material,
  plan: Plan,
  openings: readonly Opening[],
  floorY: (x: number, z: number) => number,
  ceilY: number,
  st: WallStyle,
  skip: ReadonlySet<number> = new Set(),
) {
  for (let i = 0; i < plan.n; i++) {
    if (skip.has(i)) continue;
    const len = plan.lens[i]!;
    const ops = openings.filter((o) => o.edge === i).sort((a, c) => a.c - c.c);
    let t = 0;
    const top = () => ceilY;
    for (const o of ops) {
      const a = Math.max(0, o.c - o.w / 2);
      const c = Math.min(len, o.c + o.w / 2);
      wallRect(b, material, plan, i, t, a, floorY, top, st);
      wallRect(b, material, plan, i, a, c, () => o.top, top, st);
      if (o.sill !== undefined) wallRect(b, material, plan, i, a, c, floorY, () => o.sill!, st);
      t = c;
    }
    wallRect(b, material, plan, i, t, len, floorY, top, st);
  }
}

// ---------------------------------------------------------------------------------------------------------------------
// Floors and ceilings

function polyPlane(
  b: Builder,
  material: Material,
  pts: readonly V2[],
  y: (x: number, z: number) => number,
  up: boolean,
  color: (x: number, z: number) => number,
  tint: RGB,
  uvScale: [number, number],
) {
  const contour = pts.map(([x, z]) => new Vector2(x, z));
  const tris = ShapeUtils.triangulateShape(contour, []);
  const pos: number[] = [];
  const nor: number[] = [];
  const uv: number[] = [];
  const col: number[] = [];
  for (const [a, c, d] of tris) {
    const ids = [a!, c!, d!];
    // Orient so the face points the wanted way: the cross product of the edges in (x, z) decides.
    const p = ids.map((k) => pts[k]!);
    const area = (p[1]![0] - p[0]![0]) * (p[2]![1] - p[0]![1]) - (p[2]![0] - p[0]![0]) * (p[1]![1] - p[0]![1]);
    // With y up and a triangle (a, b, c) laid out in (x, z), area > 0 means the normal points down (-y).
    const faceUp = area < 0;
    const order = faceUp === up ? ids : [ids[0]!, ids[2]!, ids[1]!];
    for (const k of order) {
      const [x, z] = pts[k]!;
      pos.push(x, y(x, z), z);
      nor.push(0, up ? 1 : -1, 0);
      uv.push(x / uvScale[0], z / uvScale[1]);
      const l = color(x, z);
      col.push(tint[0] * l, tint[1] * l, tint[2] * l);
    }
  }
  const g = new BufferGeometry();
  g.setAttribute('position', new Float32BufferAttribute(pos, 3));
  g.setAttribute('normal', new Float32BufferAttribute(nor, 3));
  g.setAttribute('uv', new Float32BufferAttribute(uv, 2));
  g.setAttribute('color', new Float32BufferAttribute(col, 3));
  b.add(material, g);
}

export function floorPlane(b: Builder, material: Material, plan: Plan, y: number, tint: RGB, color: (x: number, z: number) => number = () => 1) {
  polyPlane(b, material, plan.P, () => y, true, color, tint, [3, 3]);
}
export function ceilingPlane(b: Builder, material: Material, plan: Plan, y: number, tint: RGB, color: (x: number, z: number) => number = () => 1) {
  polyPlane(b, material, plan.P, () => y, false, color, tint, [3, 3]);
}

/** A floor that follows `y(f)` along its length: a rectangle cut into slices. */
export function slopedFloor(b: Builder, material: Material, x0: number, x1: number, f0: number, f1: number, y: (f: number) => number, tint: RGB, n = 12) {
  const pos: number[] = [];
  const nor: number[] = [];
  const uv: number[] = [];
  const col: number[] = [];
  const push = (x: number, f: number) => {
    const fa = Math.max(f0, f - 0.01);
    const fb = Math.min(f1, f + 0.01);
    const dy = (y(fb) - y(fa)) / (fb - fa);
    // The surface rises by dy per metre of f, and z = -f, so the normal leans toward +z by dy.
    const nl = Math.hypot(dy, 1);
    pos.push(x, y(f), -f);
    nor.push(0, 1 / nl, dy / nl);
    uv.push(x / 3, -f / 3);
    col.push(tint[0] * 0.92, tint[1] * 0.92, tint[2] * 0.92);
  };
  const idx: number[] = [];
  for (let k = 0; k <= n; k++) {
    const f = f0 + ((f1 - f0) * k) / n;
    push(x0, f);
    push(x1, f);
  }
  for (let k = 0; k < n; k++) {
    const a = k * 2;
    // vertices: (a: x0,f_k) (a+1: x1,f_k) (a+2: x0,f_k+1) (a+3: x1,f_k+1). Up-facing winding with z = -f:
    idx.push(a, a + 1, a + 3, a, a + 3, a + 2);
  }
  const g = new BufferGeometry();
  g.setAttribute('position', new Float32BufferAttribute(pos, 3));
  g.setAttribute('normal', new Float32BufferAttribute(nor, 3));
  g.setAttribute('uv', new Float32BufferAttribute(uv, 2));
  g.setAttribute('color', new Float32BufferAttribute(col, 3));
  g.setIndex(idx);
  b.add(material, g);
}

// ---------------------------------------------------------------------------------------------------------------------
// Ribbons, rails and door frames

/** A flat ribbon of half-width `hw` along a polyline of `(x, f)` points at height `y`, facing up. */
export function ribbon(b: Builder, material: Material, pts: readonly V2[], hw: number, y: number | ((x: number, f: number) => number), closed = false, renderOrder = 0) {
  const n = pts.length;
  if (n < 2) return;
  const pos: number[] = [];
  const nor: number[] = [];
  const uv: number[] = [];
  const yy = (x: number, f: number) => (typeof y === 'number' ? y : y(x, f));
  for (let i = 0; i < n; i++) {
    const p = pts[i]!;
    const a = pts[closed ? (i + n - 1) % n : Math.max(0, i - 1)]!;
    const c = pts[closed ? (i + 1) % n : Math.min(n - 1, i + 1)]!;
    // Direction through the point and its left normal, in (x, f).
    let dx = c[0] - a[0];
    let df = c[1] - a[1];
    const l = Math.hypot(dx, df) || 1;
    dx /= l;
    df /= l;
    const nx = -df;
    const nf = dx;
    for (const side of [-1, 1]) {
      const x = p[0] + nx * hw * side;
      const f = p[1] + nf * hw * side;
      pos.push(x, yy(p[0], p[1]), -f);
      nor.push(0, 1, 0);
      uv.push((side + 1) / 2, 0.5);
    }
  }
  const idx: number[] = [];
  const segs = closed ? n : n - 1;
  for (let i = 0; i < segs; i++) {
    const a = i * 2;
    const c = ((i + 1) % n) * 2;
    // a: left(-), a+1: right(+) along +f; with z = -f the up-facing winding is (a, c+1, a+1) and (a, c, c+1) when left = -side.
    idx.push(a, c + 1, a + 1, a, c, c + 1);
  }
  const g = new BufferGeometry();
  g.setAttribute('position', new Float32BufferAttribute(pos, 3));
  g.setAttribute('normal', new Float32BufferAttribute(nor, 3));
  g.setAttribute('uv', new Float32BufferAttribute(uv, 2));
  g.setIndex(idx);
  b.add(material, g, undefined, renderOrder);
}

/** A door frame in the entry plane (`f = 0`): jambs and a lintel proud of the walls, and a thin emissive edge round the opening on both faces. */
export function portalFrame(b: Builder, frame: Material, edge: Material, ap: Aperture, floorY: number) {
  const w = ap.w / 2;
  const top = ap.top;
  const D = 0.3;
  const J = 0.14;
  b.box(frame, -w - J / 2, (top + floorY) / 2, 0, J, top - floorY, D);
  b.box(frame, w + J / 2, (top + floorY) / 2, 0, J, top - floorY, D);
  b.box(frame, 0, top + 0.07, 0, ap.w + J * 2, 0.14, D);
  for (const fz of [-D / 2 - 0.002, D / 2 + 0.002]) {
    b.box(edge, -w - 0.014, (top + floorY) / 2, fz, 0.028, top - floorY, 0.004);
    b.box(edge, w + 0.014, (top + floorY) / 2, fz, 0.028, top - floorY, 0.004);
    b.box(edge, 0, top + 0.014, fz, ap.w + 0.056, 0.028, 0.004);
  }
}

/** Thin boxes laid end to end along a polyline of `(x, f)` points: a light strip, a rail, a trim line. `width` across the plan, `height` tall, centred at `y`. */
export function polyBoxes(b: Builder, material: Material, pts: readonly V2[], y: number | ((x: number, f: number) => number), width: number, height: number, closed = false, renderOrder = 0) {
  const n = closed ? pts.length : pts.length - 1;
  for (let i = 0; i < n; i++) {
    const p = pts[i]!;
    const q = pts[(i + 1) % pts.length]!;
    const len = Math.hypot(q[0] - p[0], q[1] - p[1]);
    if (len < 1e-3) continue;
    const mx = (p[0] + q[0]) / 2;
    const mf = (p[1] + q[1]) / 2;
    const yy = typeof y === 'number' ? y : y(mx, mf);
    b.box(material, mx, yy, mf, len + 0.002, height, width, Math.atan2(q[1] - p[1], q[0] - p[0]), renderOrder);
  }
}

/** The part of edge `i` that is not an opening, as `[t0, t1]` spans, with a margin each side of an opening. */
export function edgeSpans(plan: Plan, i: number, openings: readonly Opening[], margin = 0.06): [number, number][] {
  const ops = openings.filter((o) => o.edge === i).sort((a, c) => a.c - c.c);
  const out: [number, number][] = [];
  let t = 0;
  for (const o of ops) {
    const a = o.c - o.w / 2 - margin;
    if (a > t) out.push([t, a]);
    t = Math.max(t, o.c + o.w / 2 + margin);
  }
  if (t < plan.lens[i]!) out.push([t, plan.lens[i]!]);
  return out;
}

/** An edge's span as `(x, f)` points offset `inset` metres into the room, cut into pieces no longer than `max` (so a long wall can follow a slope). */
export function edgePoints(plan: Plan, i: number, t0: number, t1: number, inset: number, max = 2): V2[] {
  const n = Math.max(1, Math.ceil((t1 - t0) / max));
  const nrm = plan.normals[i]!;
  const out: V2[] = [];
  for (let k = 0; k <= n; k++) {
    const [x, z] = plan.at(i, t0 + ((t1 - t0) * k) / n);
    out.push([x + nrm[0] * inset, -(z + nrm[1] * inset)]);
  }
  return out;
}

export { smoothstep, FLOOR };
