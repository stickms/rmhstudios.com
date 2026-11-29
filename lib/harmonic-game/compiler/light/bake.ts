/**
 * The lightmap bake (H5.1). Runs on a finished `BspFile` and fills in what the renderer already
 * reads: per-face `lightOfs` / luxel mins and size / styles, the `lighting` lump (ColorRGBExp32),
 * a texinfo per luxel scale, and per-leaf ambient cubes (`leafAmbientLdr`) for entity models.
 *
 * Per luxel (Source layout: luxel `i` sits at lightmap coordinate `mins + i`):
 *   direct   point/spot lights, `N·L × falloff × shadow ray`; the sun when a ray reaches the sky
 *   indirect sky dome (hemisphere rays), the level fill times ambient occlusion, and each
 *            light's `bounce` (probes lifted off the surface), blurred 3x3 to hide the ray pattern
 *
 * Shadows trace the compiled collision world (`MapCollision`, `MASK_OPAQUE`), world model only:
 * doors, phase layers and other brush entities receive light but cast none.
 *
 * Deterministic: fixed direction sets, a low-discrepancy per-luxel rotation, no clocks or RNG.
 * Environment-agnostic: no DOM.
 */
import type { BspFile, BspTexInfo } from '../../../tf2-game/formats/bsp';
import { MapCollision } from '../../../tf2-game/world/map-collision';
import { emptyTrace, type TraceResult } from '../../../tf2-game/core/types';
import { CONTENTS_SOLID, MASK_OPAQUE } from '../../../tf2-game/core/constants';
import {
  BUMP_LIGHT_CAP,
  BUMP_LIGHT_GAIN,
  bumpBasisWorld,
  bumpTangentFrame,
} from '../../../tf2-game/render/bump';
import type { EnvironmentLight, LevelLights, PointLight, BakeSettings } from './types';

// SURF_* (lib/tf2-game/core/constants.ts).
const SURF_SKY2D = 0x2;
const SURF_SKY = 0x4;
const SURF_TRIGGER = 0x40;
const SURF_NODRAW = 0x80;
const SURF_NOLIGHT = 0x400;
const SURF_BUMPLIGHT = 0x800;
const NO_BAKE = SURF_SKY | SURF_SKY2D | SURF_TRIGGER | SURF_NODRAW | SURF_NOLIGHT;

/** Lift of a luxel sample off its surface, so its rays start in open air. */
const SAMPLE_LIFT = 1.5;
/** How far off the surface a bounce probe starts. */
const BOUNCE_LIFT = 40;
/** Longest ray toward the sky. */
const SKY_RAY_MAX = 9000;
/** Sky is brighter toward the zenith: dome(z) = SKY_HORIZON + (1 - SKY_HORIZON) * z. */
const SKY_HORIZON = 0.7;
/** Values above this are pointless (the renderer clamps at 4). */
const MAX_LUXEL = 8;
/** Contributions below this are skipped. */
const NEGLIGIBLE = 0.003;
/** Coarsest luxel multiplier. */
const MAX_LUXEL_SCALE = 256;

const R2_A = 0.7548776662466927;
const R2_B = 0.5698402909980532;
const GOLDEN = 0.6180339887498949;

export interface BakeStats {
  faces: number;
  luxels: number;
  bytes: number;
  rays: number;
  leafSamples: number;
}

// --- tracing -----------------------------------------------------------------------------

class Tracer {
  private readonly a = { x: 0, y: 0, z: 0 };
  private readonly b = { x: 0, y: 0, z: 0 };
  private readonly tr: TraceResult = emptyTrace();
  rays = 0;
  constructor(private readonly col: MapCollision) {}

  cast(ax: number, ay: number, az: number, bx: number, by: number, bz: number): TraceResult {
    this.a.x = ax;
    this.a.y = ay;
    this.a.z = az;
    this.b.x = bx;
    this.b.y = by;
    this.b.z = bz;
    this.rays++;
    return this.col.traceLine(this.a, this.b, MASK_OPAQUE, null, this.tr);
  }

  /** True when something opaque lies between the points. */
  blocked(ax: number, ay: number, az: number, bx: number, by: number, bz: number): boolean {
    return this.cast(ax, ay, az, bx, by, bz).fraction < 1;
  }

  /**
   * Whether a ray from p along d (unit) reaches the sky, and how far it flew before hitting
   * (`dist`, Infinity when it did not). Sky = no hit, a sky surface, or a hit above `skyAbove`.
   */
  sky(
    px: number,
    py: number,
    pz: number,
    dx: number,
    dy: number,
    dz: number,
    skyAbove: number,
    maxLen: number,
    out: { dist: number; sky: boolean },
  ): void {
    let len = maxLen;
    if (dz > 0.02 && Number.isFinite(skyAbove)) len = Math.min(len, (skyAbove - pz) / dz + 16);
    if (len < 1) len = 1;
    const t = this.cast(px, py, pz, px + dx * len, py + dy * len, pz + dz * len);
    if (t.fraction >= 1) {
      out.dist = Infinity;
      out.sky = true;
      return;
    }
    out.dist = t.fraction * len;
    out.sky = (t.surfaceFlags & SURF_SKY) !== 0 || t.endPos.z >= skyAbove - 4;
  }
}

// --- directions --------------------------------------------------------------------------

/** Cosine-weighted hemisphere directions about +Z (x, y, z triplets). */
function hemisphere(n: number): Float64Array {
  const out = new Float64Array(n * 3);
  for (let i = 0; i < n; i++) {
    const u1 = (i + 0.5) / n;
    const u2 = (i * GOLDEN) % 1;
    const r = Math.sqrt(u1);
    const phi = u2 * Math.PI * 2;
    out[i * 3] = r * Math.cos(phi);
    out[i * 3 + 1] = r * Math.sin(phi);
    out[i * 3 + 2] = Math.sqrt(1 - u1);
  }
  return out;
}

/** Evenly spread directions over the sphere. */
function sphere(n: number): Float64Array {
  const out = new Float64Array(n * 3);
  for (let i = 0; i < n; i++) {
    const z = 1 - (2 * (i + 0.5)) / n;
    const r = Math.sqrt(Math.max(0, 1 - z * z));
    const phi = i * Math.PI * (3 - Math.sqrt(5));
    out[i * 3] = r * Math.cos(phi);
    out[i * 3 + 1] = r * Math.sin(phi);
    out[i * 3 + 2] = z;
  }
  return out;
}

const dome = (z: number): number => SKY_HORIZON + (1 - SKY_HORIZON) * Math.max(0, z);

// --- light terms -------------------------------------------------------------------------

/** Falloff times the radius window, 0..1. */
function attenuation(l: PointLight, dist: number): number {
  const q = dist / l.radius;
  if (q >= 1) return 0;
  const w = 1 - q * q;
  const k = dist / l.falloff;
  return (w * w) / (1 + k * k);
}

/** Spot cone factor (1 for a point light). `ux,uy,uz` is the unit vector from the light to the surface. */
function coneFactor(l: PointLight, ux: number, uy: number, uz: number): number {
  if (!l.spotDir) return 1;
  const c = l.spotDir.x * ux + l.spotDir.y * uy + l.spotDir.z * uz;
  const lo = l.cosOuter!;
  const hi = l.cosInner!;
  if (c <= lo) return 0;
  if (c >= hi) return 1;
  const t = (c - lo) / (hi - lo);
  return t * t * (3 - 2 * t);
}

/** Offsets on the unit sphere for soft shadows (index 0 is the centre). */
const SOFT_OFFSETS = (() => {
  const s = sphere(16);
  const out = new Float64Array(17 * 3);
  out.set(s, 3);
  return out;
})();

// --- encoding ----------------------------------------------------------------------------

/** ColorRGBExp32 for a luxel: mantissas such that `c = m * 2^e / 255`. */
function encodeLuxel(r: number, g: number, b: number, out: Uint8Array, o: number): void {
  const m = Math.min(MAX_LUXEL, Math.max(r, g, b));
  if (!(m > 1e-6)) {
    out[o] = out[o + 1] = out[o + 2] = out[o + 3] = 0;
    return;
  }
  let e = Math.ceil(Math.log2(m));
  if (e < -126) e = -126;
  const s = 255 / Math.pow(2, e);
  out[o] = Math.min(255, Math.round(Math.min(MAX_LUXEL, r) * s));
  out[o + 1] = Math.min(255, Math.round(Math.min(MAX_LUXEL, g) * s));
  out[o + 2] = Math.min(255, Math.round(Math.min(MAX_LUXEL, b) * s));
  out[o + 3] = e & 255;
}

/** ColorRGBExp32 for an ambient cube face: `c = m * 2^e` (the cube decode has the 255 built in). */
function encodeCube(r: number, g: number, b: number, out: Uint8Array, o: number): void {
  const m = Math.min(MAX_LUXEL, Math.max(r, g, b));
  if (!(m > 1e-6)) {
    out[o] = out[o + 1] = out[o + 2] = 0;
    out[o + 3] = 0;
    return;
  }
  let e = Math.ceil(Math.log2(m / 255));
  if (e < -127) e = -127;
  const s = 1 / Math.pow(2, e);
  out[o] = Math.min(255, Math.round(Math.min(MAX_LUXEL, r) * s));
  out[o + 1] = Math.min(255, Math.round(Math.min(MAX_LUXEL, g) * s));
  out[o + 2] = Math.min(255, Math.round(Math.min(MAX_LUXEL, b) * s));
  out[o + 3] = e & 255;
}

// --- faces -------------------------------------------------------------------------------

interface FacePlan {
  fi: number;
  /** Polygon vertices, xyz. */
  verts: Float64Array;
  nx: number;
  ny: number;
  nz: number;
  d: number;
  /** Unit in-plane luxel axes. */
  sx: number;
  sy: number;
  sz: number;
  tx: number;
  ty: number;
  tz: number;
  /** Luxels per unit along each axis (1 / (luxelSize * scale)). */
  ks: number;
  kt: number;
  minS: number;
  minT: number;
  w: number;
  h: number;
  ofs: number;
  /**
   * Bumped face (SURF_BUMPLIGHT): four luxel blocks per style (flat, then the three basis
   * lightmaps — SDK layout); `bn` holds the three basis directions in world space.
   */
  bump: boolean;
  bn: Float64Array;
}

/** Floor on the cosine in the sky estimator's ratio (see the sky dome). */
const BUMP_SKY_MIN_COS = 0.1;

function polygonOf(bsp: BspFile, first: number, count: number): Float64Array {
  const out = new Float64Array(count * 3);
  for (let i = 0; i < count; i++) {
    const se = bsp.surfEdges[first + i];
    const v = se >= 0 ? bsp.edges[se * 2] : bsp.edges[-se * 2 + 1];
    out[i * 3] = bsp.vertexes[v * 3];
    out[i * 3 + 1] = bsp.vertexes[v * 3 + 1];
    out[i * 3 + 2] = bsp.vertexes[v * 3 + 2];
  }
  return out;
}

/** Luxel extents of a polygon for per-axis luxel scales `ks`, `kt` (luxels per unit). */
function extents(p: FacePlan, ks: number, kt: number): void {
  let smin = Infinity;
  let smax = -Infinity;
  let tmin = Infinity;
  let tmax = -Infinity;
  const n = p.verts.length / 3;
  for (let i = 0; i < n; i++) {
    const x = p.verts[i * 3];
    const y = p.verts[i * 3 + 1];
    const z = p.verts[i * 3 + 2];
    const s = (p.sx * x + p.sy * y + p.sz * z) * ks;
    const t = (p.tx * x + p.ty * y + p.tz * z) * kt;
    if (s < smin) smin = s;
    if (s > smax) smax = s;
    if (t < tmin) tmin = t;
    if (t > tmax) tmax = t;
  }
  p.ks = ks;
  p.kt = kt;
  p.minS = Math.floor(smin + 1e-6);
  p.minT = Math.floor(tmin + 1e-6);
  p.w = Math.max(0, Math.ceil(smax - 1e-6) - p.minS) + 1;
  p.h = Math.max(0, Math.ceil(tmax - 1e-6) - p.minT) + 1;
}

function layoutFace(bsp: BspFile, fi: number, S: BakeSettings): FacePlan | null {
  const face = bsp.faces[fi];
  const ti = bsp.texInfo[face.texInfo];
  if (!ti || ti.flags & NO_BAKE || face.dispInfo >= 0 || face.numEdges < 3) return null;
  const lv = ti.lightmapVecs;
  const sl = Math.hypot(lv[0], lv[1], lv[2]);
  const tl = Math.hypot(lv[4], lv[5], lv[6]);
  if (sl < 1e-9 || tl < 1e-9) return null;
  const pn = face.planeNum;
  const p: FacePlan = {
    fi,
    verts: polygonOf(bsp, face.firstEdge, face.numEdges),
    nx: bsp.planes.normal[pn * 3],
    ny: bsp.planes.normal[pn * 3 + 1],
    nz: bsp.planes.normal[pn * 3 + 2],
    d: bsp.planes.dist[pn],
    sx: lv[0] / sl,
    sy: lv[1] / sl,
    sz: lv[2] / sl,
    tx: lv[4] / tl,
    ty: lv[5] / tl,
    tz: lv[6] / tl,
    ks: 0,
    kt: 0,
    minS: 0,
    minT: 0,
    w: 0,
    h: 0,
    ofs: 0,
    bump: S.bump !== false && (ti.flags & SURF_BUMPLIGHT) !== 0,
    bn: new Float64Array(9),
  };
  if (p.bump) {
    const tv = ti.textureVecs;
    const frame = bumpTangentFrame(
      [tv[0], tv[1], tv[2]],
      [tv[4], tv[5], tv[6]],
      [p.nx, p.ny, p.nz],
    );
    const o: [number, number, number] = [0, 0, 0];
    for (let i = 0; i < 3; i++) {
      bumpBasisWorld(frame, i, o);
      p.bn.set(o, i * 3);
    }
  }
  let ms = 1;
  let mt = 1;
  extents(p, 1 / S.luxelSize, 1 / S.luxelSize);
  // Per-axis cap, then a cap on the whole face: coarsen the longer axis first.
  for (;;) {
    let changed = false;
    if (p.w - 1 > S.maxDim && ms < MAX_LUXEL_SCALE) {
      ms *= 2;
      changed = true;
    }
    if (p.h - 1 > S.maxDim && mt < MAX_LUXEL_SCALE) {
      mt *= 2;
      changed = true;
    }
    if (!changed && p.w * p.h > S.maxFaceLuxels) {
      if (p.w >= p.h && ms < MAX_LUXEL_SCALE) ms *= 2;
      else if (mt < MAX_LUXEL_SCALE) mt *= 2;
      else if (ms < MAX_LUXEL_SCALE) ms *= 2;
      else break;
      changed = true;
    }
    if (!changed) break;
    extents(p, 1 / (S.luxelSize * ms), 1 / (S.luxelSize * mt));
  }
  return p;
}

/** The face's plane basis inverse: world position of a lightmap coordinate. */
interface Basis {
  bxcX: number;
  bxcY: number;
  bxcZ: number;
  cxaX: number;
  cxaY: number;
  cxaZ: number;
  axbX: number;
  axbY: number;
  axbZ: number;
  invDet: number;
}

function basisOf(p: FacePlan): Basis | null {
  const ax = p.sx * p.ks;
  const ay = p.sy * p.ks;
  const az = p.sz * p.ks;
  const bx = p.tx * p.kt;
  const by = p.ty * p.kt;
  const bz = p.tz * p.kt;
  const cx = p.nx;
  const cy = p.ny;
  const cz = p.nz;
  const bxcX = by * cz - bz * cy;
  const bxcY = bz * cx - bx * cz;
  const bxcZ = bx * cy - by * cx;
  const det = ax * bxcX + ay * bxcY + az * bxcZ;
  if (Math.abs(det) < 1e-12) return null;
  return {
    bxcX,
    bxcY,
    bxcZ,
    cxaX: cy * az - cz * ay,
    cxaY: cz * ax - cx * az,
    cxaZ: cx * ay - cy * ax,
    axbX: ay * bz - az * by,
    axbY: az * bx - ax * bz,
    axbZ: ax * by - ay * bx,
    invDet: 1 / det,
  };
}

// --- the bake ----------------------------------------------------------------------------

export function bakeLighting(bsp: BspFile, lights: LevelLights, S: BakeSettings): BakeStats {
  const col = new MapCollision(bsp);
  for (let m = 1; m < col.modelCount; m++) col.setModelSolid(m, false);
  const tracer = new Tracer(col);

  // 1. Layout.
  const plans: FacePlan[] = [];
  let bytes = 0;
  for (let fi = 0; fi < bsp.faces.length; fi++) {
    const p = layoutFace(bsp, fi, S);
    if (!p) continue;
    p.ofs = bytes;
    bytes += p.w * p.h * 4 * (p.bump ? 4 : 1);
    plans.push(p);
  }
  const lighting = new Uint8Array(bytes);

  // 2. Luxels.
  const skyDirs = hemisphere(S.skyRays);
  const aoDirs = hemisphere(S.aoRays);
  const env = lights.env;
  const scaledTexInfo = new Map<string, number>();
  let luxels = 0;
  const hit = { dist: 0, sky: false };
  const hasFill = lights.fill[0] + lights.fill[1] + lights.fill[2] > 1e-6;

  for (const p of plans) {
    const basis = basisOf(p);
    if (!basis) continue;
    const face = bsp.faces[p.fi];
    const { w, h } = p;
    const n = w * h;
    // Block 0 is the flat lightmap; bumped faces add the three basis blocks after it.
    const nb = p.bump ? 4 : 1;
    const direct = new Float32Array(n * 3 * nb);
    const indirect = new Float32Array(n * 3 * nb);
    const bs = p.bn;
    const dB = [0, 0, 0, 0, 0, 0, 0, 0, 0];
    const sB = [0, 0, 0];

    // Face bounds, to cull lights.
    let bmnx = Infinity;
    let bmny = Infinity;
    let bmnz = Infinity;
    let bmxx = -Infinity;
    let bmxy = -Infinity;
    let bmxz = -Infinity;
    const nv = p.verts.length / 3;
    const poly2 = new Float64Array(nv * 2);
    for (let i = 0; i < nv; i++) {
      const x = p.verts[i * 3];
      const y = p.verts[i * 3 + 1];
      const z = p.verts[i * 3 + 2];
      bmnx = Math.min(bmnx, x);
      bmny = Math.min(bmny, y);
      bmnz = Math.min(bmnz, z);
      bmxx = Math.max(bmxx, x);
      bmxy = Math.max(bmxy, y);
      bmxz = Math.max(bmxz, z);
      poly2[i * 2] = (p.sx * x + p.sy * y + p.sz * z) * p.ks;
      poly2[i * 2 + 1] = (p.tx * x + p.ty * y + p.tz * z) * p.kt;
    }
    let area2 = 0;
    for (let i = 0; i < nv; i++) {
      const j = (i + 1) % nv;
      area2 += poly2[i * 2] * poly2[j * 2 + 1] - poly2[j * 2] * poly2[i * 2 + 1];
    }
    const orient = area2 >= 0 ? 1 : -1;

    const near: PointLight[] = [];
    for (const l of lights.points) {
      if (p.nx * l.origin.x + p.ny * l.origin.y + p.nz * l.origin.z - p.d <= 0.01) continue;
      const cx = Math.max(bmnx, Math.min(l.origin.x, bmxx)) - l.origin.x;
      const cy = Math.max(bmny, Math.min(l.origin.y, bmxy)) - l.origin.y;
      const cz = Math.max(bmnz, Math.min(l.origin.z, bmxz)) - l.origin.z;
      if (cx * cx + cy * cy + cz * cz >= l.radius * l.radius) continue;
      near.push(l);
    }
    const sunCos = env ? p.nx * env.sunDir.x + p.ny * env.sunDir.y + p.nz * env.sunDir.z : 0;

    for (let j = 0; j < h; j++) {
      for (let i = 0; i < w; i++) {
        let ls = p.minS + i;
        let lt = p.minT + j;
        // Keep the sample on the polygon (a luxel at the border can lie inside the neighbour wall).
        let inside = true;
        for (let e = 0; e < nv && inside; e++) {
          const f = (e + 1) % nv;
          const cross =
            (poly2[f * 2] - poly2[e * 2]) * (lt - poly2[e * 2 + 1]) -
            (poly2[f * 2 + 1] - poly2[e * 2 + 1]) * (ls - poly2[e * 2]);
          if (cross * orient < -1e-9) inside = false;
        }
        if (!inside) {
          let best = Infinity;
          let bs = ls;
          let bt = lt;
          for (let e = 0; e < nv; e++) {
            const f = (e + 1) % nv;
            const ex = poly2[f * 2] - poly2[e * 2];
            const ey = poly2[f * 2 + 1] - poly2[e * 2 + 1];
            const len2 = ex * ex + ey * ey;
            let u = len2 > 0 ? ((ls - poly2[e * 2]) * ex + (lt - poly2[e * 2 + 1]) * ey) / len2 : 0;
            u = Math.max(0, Math.min(1, u));
            const qs = poly2[e * 2] + ex * u;
            const qt = poly2[e * 2 + 1] + ey * u;
            const dd = (qs - ls) * (qs - ls) + (qt - lt) * (qt - lt);
            if (dd < best) {
              best = dd;
              bs = qs;
              bt = qt;
            }
          }
          ls = bs;
          lt = bt;
        }
        const k = basis.invDet;
        const px = (ls * basis.bxcX + lt * basis.cxaX + p.d * basis.axbX) * k;
        const py = (ls * basis.bxcY + lt * basis.cxaY + p.d * basis.axbY) * k;
        const pz = (ls * basis.bxcZ + lt * basis.cxaZ + p.d * basis.axbZ) * k;
        const ox = px + p.nx * SAMPLE_LIFT;
        const oy = py + p.ny * SAMPLE_LIFT;
        const oz = pz + p.nz * SAMPLE_LIFT;
        const idx = (j * w + i) * 3;

        // Local frame for hemisphere rays, rotated per luxel.
        const rot = (((i + 1) * R2_A + (j + 1) * R2_B) % 1) * Math.PI * 2;
        const cr = Math.cos(rot);
        const sr = Math.sin(rot);
        const bnx = p.ny * p.tz - p.nz * p.ty;
        const bny = p.nz * p.tx - p.nx * p.tz;
        const bnz = p.nx * p.ty - p.ny * p.tx;
        const ray = (dirs: Float64Array, r: number, out: number[]): void => {
          const lx = dirs[r * 3] * cr - dirs[r * 3 + 1] * sr;
          const ly = dirs[r * 3] * sr + dirs[r * 3 + 1] * cr;
          const lz = dirs[r * 3 + 2];
          out[0] = p.sx * lx + bnx * ly + p.nx * lz;
          out[1] = p.sy * lx + bny * ly + p.ny * lz;
          out[2] = p.sz * lx + bnz * ly + p.nz * lz;
        };
        const dir = [0, 0, 0];

        // Ambient occlusion of the fill.
        let ao = 1;
        if (S.aoRays > 0) {
          let occ = 0;
          for (let r = 0; r < S.aoRays; r++) {
            ray(aoDirs, r, dir);
            const t = tracer.cast(
              ox,
              oy,
              oz,
              ox + dir[0] * S.aoRadius,
              oy + dir[1] * S.aoRadius,
              oz + dir[2] * S.aoRadius,
            );
            if (t.fraction < 1) occ += 1 - t.fraction * 0.6;
          }
          ao = 1 - occ / S.aoRays;
        }
        let ir = 0;
        let ig = 0;
        let ib = 0;
        let skyF = 0;
        if (hasFill) {
          ir += lights.fill[0] * ao;
          ig += lights.fill[1] * ao;
          ib += lights.fill[2] * ao;
        }

        // Sky dome.
        if (env && S.skyRays > 0) {
          let sum = 0;
          if (p.bump) sB[0] = sB[1] = sB[2] = 0;
          for (let r = 0; r < S.skyRays; r++) {
            ray(skyDirs, r, dir);
            tracer.sky(ox, oy, oz, dir[0], dir[1], dir[2], env.skyAbove, SKY_RAY_MAX, hit);
            if (hit.sky) {
              const dm = dome(dir[2]);
              sum += dm;
              if (p.bump) {
                // The rays are cosine-weighted about the normal; re-weight by the basis cosine.
                const inv =
                  dm / Math.max(dir[0] * p.nx + dir[1] * p.ny + dir[2] * p.nz, BUMP_SKY_MIN_COS);
                for (let b = 0; b < 3; b++) {
                  sB[b] +=
                    inv *
                    Math.max(
                      0,
                      dir[0] * bs[b * 3] + dir[1] * bs[b * 3 + 1] + dir[2] * bs[b * 3 + 2],
                    );
                }
              }
            }
          }
          skyF = sum / S.skyRays;
          ir += env.sky[0] * skyF;
          ig += env.sky[1] * skyF;
          ib += env.sky[2] * skyF;
        }

        // Sun.
        let dr = 0;
        let dg = 0;
        let db = 0;
        if (p.bump) dB.fill(0);
        if (env && sunCos > 0.001) {
          tracer.sky(
            ox,
            oy,
            oz,
            env.sunDir.x,
            env.sunDir.y,
            env.sunDir.z,
            env.skyAbove,
            SKY_RAY_MAX * 2,
            hit,
          );
          if (hit.sky) {
            dr += env.sun[0] * sunCos;
            dg += env.sun[1] * sunCos;
            db += env.sun[2] * sunCos;
            if (p.bump) {
              for (let b = 0; b < 3; b++) {
                const c = bumpCos(env.sunDir.x, env.sunDir.y, env.sunDir.z, bs, b);
                dB[b * 3] += env.sun[0] * c;
                dB[b * 3 + 1] += env.sun[1] * c;
                dB[b * 3 + 2] += env.sun[2] * c;
              }
            }
          }
        }

        // Point and spot lights.
        for (const l of near) {
          let vx = ox - l.origin.x;
          let vy = oy - l.origin.y;
          let vz = oz - l.origin.z;
          const dist = Math.hypot(vx, vy, vz);
          if (dist < 1e-3) continue;
          vx /= dist;
          vy /= dist;
          vz /= dist;
          const att = attenuation(l, dist) * coneFactor(l, vx, vy, vz);
          const peak = Math.max(l.color[0], l.color[1], l.color[2]) * l.intensity * att;
          if (peak < NEGLIGIBLE) continue;
          const cos = -(vx * p.nx + vy * p.ny + vz * p.nz);
          if (cos > 0.001) {
            let vis = 0;
            const soft = l.size > 0 ? S.softShadowRays : 1;
            for (let r = 0; r < soft; r++) {
              const lx = l.origin.x + SOFT_OFFSETS[r * 3] * l.size;
              const ly = l.origin.y + SOFT_OFFSETS[r * 3 + 1] * l.size;
              const lz = l.origin.z + SOFT_OFFSETS[r * 3 + 2] * l.size;
              if (!tracer.blocked(ox, oy, oz, lx, ly, lz)) vis++;
            }
            vis /= soft;
            if (vis > 0) {
              const e = l.intensity * att * cos * vis;
              dr += l.color[0] * e;
              dg += l.color[1] * e;
              db += l.color[2] * e;
              if (p.bump) {
                const ke = l.intensity * att * vis;
                for (let b = 0; b < 3; b++) {
                  const c = bumpCos(-vx, -vy, -vz, bs, b) * ke;
                  dB[b * 3] += l.color[0] * c;
                  dB[b * 3 + 1] += l.color[1] * c;
                  dB[b * 3 + 2] += l.color[2] * c;
                }
              }
            }
          }
          if (l.bounce > 0) {
            // Probes lifted off the surface: a luxel behind a pillar still sees the room.
            let pv = 0;
            for (let q = 0; q < S.bounceProbes; q++) {
              const qx =
                ox + p.nx * BOUNCE_LIFT * (q === 0 ? 1 : 0.5) + (q === 0 ? 0 : p.sx * BOUNCE_LIFT);
              const qy =
                oy + p.ny * BOUNCE_LIFT * (q === 0 ? 1 : 0.5) + (q === 0 ? 0 : p.sy * BOUNCE_LIFT);
              const qz =
                oz + p.nz * BOUNCE_LIFT * (q === 0 ? 1 : 0.5) + (q === 0 ? 0 : p.sz * BOUNCE_LIFT);
              if (!tracer.blocked(qx, qy, qz, l.origin.x, l.origin.y, l.origin.z)) pv++;
            }
            if (pv > 0) {
              const e = ((l.intensity * att * l.bounce * pv) / S.bounceProbes) * (0.35 + 0.65 * ao);
              ir += l.color[0] * e;
              ig += l.color[1] * e;
              ib += l.color[2] * e;
            }
          }
        }
        direct[idx] = dr;
        direct[idx + 1] = dg;
        direct[idx + 2] = db;
        indirect[idx] = ir;
        indirect[idx + 1] = ig;
        indirect[idx + 2] = ib;
        if (p.bump && env) {
          // Same fill, bounce and traces; only the sky term and the direct cosines differ.
          for (let b = 0; b < 3; b++) {
            const o = (b + 1) * n * 3 + idx;
            const k = sB[b] / S.skyRays;
            direct[o] = dB[b * 3];
            direct[o + 1] = dB[b * 3 + 1];
            direct[o + 2] = dB[b * 3 + 2];
            indirect[o] = ir - env.sky[0] * skyF + env.sky[0] * k;
            indirect[o + 1] = ig - env.sky[1] * skyF + env.sky[1] * k;
            indirect[o + 2] = ib - env.sky[2] * skyF + env.sky[2] * k;
          }
        } else if (p.bump) {
          for (let b = 0; b < 3; b++) {
            const o = (b + 1) * n * 3 + idx;
            direct[o] = dB[b * 3];
            direct[o + 1] = dB[b * 3 + 1];
            direct[o + 2] = dB[b * 3 + 2];
            indirect[o] = ir;
            indirect[o + 1] = ig;
            indirect[o + 2] = ib;
          }
        }
      }
    }

    // Blocks: flat first, then (bumped) the three basis lightmaps.
    for (let blk = 0; blk < nb; blk++) {
      const base = blk * n * 3;
      const ind =
        S.blur && n > 1
          ? blur(indirect.subarray(base, base + n * 3), w, h)
          : indirect.subarray(base, base + n * 3);
      for (let q = 0; q < n; q++) {
        encodeLuxel(
          direct[base + q * 3] + ind[q * 3],
          direct[base + q * 3 + 1] + ind[q * 3 + 1],
          direct[base + q * 3 + 2] + ind[q * 3 + 2],
          lighting,
          p.ofs + (blk * n + q) * 4,
        );
      }
    }
    luxels += n * nb;

    // The face: lightmap layout, and a texinfo whose lightmapVecs match the luxel scale.
    const tkey = `${face.texInfo}|${p.ks}|${p.kt}`;
    let tiIdx = scaledTexInfo.get(tkey);
    if (tiIdx === undefined) {
      const src: BspTexInfo = bsp.texInfo[face.texInfo];
      tiIdx = bsp.texInfo.length;
      bsp.texInfo.push({
        textureVecs: src.textureVecs,
        lightmapVecs: new Float32Array([
          p.sx * p.ks,
          p.sy * p.ks,
          p.sz * p.ks,
          0,
          p.tx * p.kt,
          p.ty * p.kt,
          p.tz * p.kt,
          0,
        ]),
        flags: src.flags,
        texData: src.texData,
      });
      scaledTexInfo.set(tkey, tiIdx);
    }
    face.texInfo = tiIdx;
    face.lightOfs = p.ofs;
    face.styles = [0, 255, 255, 255];
    face.lightmapTextureMinsInLuxels = [p.minS, p.minT];
    face.lightmapTextureSizeInLuxels = [w - 1, h - 1];
  }
  bsp.lighting = lighting;

  const leafSamples = bakeLeafAmbient(bsp, lights, S, col, tracer);
  return { faces: plans.length, luxels, bytes, rays: tracer.rays, leafSamples };
}

/** Cosine of the angle to basis `b` (world vectors in `bs`), scaled and capped so a flat normal keeps the flat level. */
function bumpCos(lx: number, ly: number, lz: number, bs: ArrayLike<number>, b: number): number {
  const c = Math.max(0, lx * bs[b * 3] + ly * bs[b * 3 + 1] + lz * bs[b * 3 + 2]);
  return Math.min(BUMP_LIGHT_CAP, c * BUMP_LIGHT_GAIN);
}

/** 3x3 [1 2 1] blur, edges renormalised. */
function blur(src: Float32Array, w: number, h: number): Float32Array {
  const tmp = new Float32Array(src.length);
  const out = new Float32Array(src.length);
  for (let j = 0; j < h; j++) {
    for (let i = 0; i < w; i++) {
      for (let c = 0; c < 3; c++) {
        let s = src[(j * w + i) * 3 + c] * 2;
        let wt = 2;
        if (i > 0) {
          s += src[(j * w + i - 1) * 3 + c];
          wt += 1;
        }
        if (i < w - 1) {
          s += src[(j * w + i + 1) * 3 + c];
          wt += 1;
        }
        tmp[(j * w + i) * 3 + c] = s / wt;
      }
    }
  }
  for (let j = 0; j < h; j++) {
    for (let i = 0; i < w; i++) {
      for (let c = 0; c < 3; c++) {
        let s = tmp[(j * w + i) * 3 + c] * 2;
        let wt = 2;
        if (j > 0) {
          s += tmp[((j - 1) * w + i) * 3 + c];
          wt += 1;
        }
        if (j < h - 1) {
          s += tmp[((j + 1) * w + i) * 3 + c];
          wt += 1;
        }
        out[(j * w + i) * 3 + c] = s / wt;
      }
    }
  }
  return out;
}

// --- leaf ambient cubes ------------------------------------------------------------------

/** Cube face normals: +X -X +Y -Y +Z -Z. */
const AXES: ReadonlyArray<readonly [number, number, number]> = [
  [1, 0, 0],
  [-1, 0, 0],
  [0, 1, 0],
  [0, -1, 0],
  [0, 0, 1],
  [0, 0, -1],
];

/** Nudges (fractions of a cell) tried when a cell's centre lies inside a brush. */
const CELL_NUDGES: ReadonlyArray<readonly [number, number, number]> = (() => {
  const out: Array<[number, number, number]> = [[0, 0, 0]];
  for (const a of [-0.25, 0.25])
    for (const b of [-0.25, 0.25]) for (const c of [-0.25, 0.25]) out.push([a, b, c]);
  return out;
})();

function bakeLeafAmbient(
  bsp: BspFile,
  lights: LevelLights,
  S: BakeSettings,
  col: MapCollision,
  tracer: Tracer,
): number {
  const L = bsp.leafs;
  const env = lights.env;
  const dirs = sphere(S.leafRays);
  const cubes: number[] = [];
  const positions: number[] = [];
  const index = new Uint16Array(L.count * 2);
  const cube = new Float64Array(18);
  const sumW = new Float64Array(6);
  const skySum = new Float64Array(6);
  const aoSum = new Float64Array(6);
  const hit = { dist: 0, sky: false };
  const probe = { x: 0, y: 0, z: 0 };
  const bytes = new Uint8Array(24);

  const flush = (): void => {
    for (let f = 0; f < 6; f++)
      encodeCube(cube[f * 3], cube[f * 3 + 1], cube[f * 3 + 2], bytes, f * 4);
    for (let i = 0; i < 24; i++) cubes.push(bytes[i]);
  };
  const fillCube = (): void => {
    for (let f = 0; f < 6; f++) {
      cube[f * 3] = lights.fill[0];
      cube[f * 3 + 1] = lights.fill[1];
      cube[f * 3 + 2] = lights.fill[2];
    }
  };

  const sample = (x: number, y: number, z: number): void => {
    cube.fill(0);
    for (const l of lights.points) {
      let ux = x - l.origin.x;
      let uy = y - l.origin.y;
      let uz = z - l.origin.z;
      const dist = Math.hypot(ux, uy, uz);
      if (dist < 1e-3 || dist >= l.radius) continue;
      ux /= dist;
      uy /= dist;
      uz /= dist;
      const att = attenuation(l, dist) * coneFactor(l, ux, uy, uz);
      if (att * l.intensity < NEGLIGIBLE) continue;
      if (tracer.blocked(x, y, z, l.origin.x, l.origin.y, l.origin.z)) continue;
      const e = l.intensity * att;
      for (let f = 0; f < 6; f++) {
        const c = Math.max(0, -(AXES[f][0] * ux + AXES[f][1] * uy + AXES[f][2] * uz));
        // Cosine term plus the light's own bounce, spread over every face.
        const k = e * (c + l.bounce * 0.5);
        cube[f * 3] += l.color[0] * k;
        cube[f * 3 + 1] += l.color[1] * k;
        cube[f * 3 + 2] += l.color[2] * k;
      }
    }
    if (env) {
      tracer.sky(
        x,
        y,
        z,
        env.sunDir.x,
        env.sunDir.y,
        env.sunDir.z,
        env.skyAbove,
        SKY_RAY_MAX * 2,
        hit,
      );
      if (hit.sky) {
        for (let f = 0; f < 6; f++) {
          const c = Math.max(
            0,
            AXES[f][0] * env.sunDir.x + AXES[f][1] * env.sunDir.y + AXES[f][2] * env.sunDir.z,
          );
          cube[f * 3] += env.sun[0] * c;
          cube[f * 3 + 1] += env.sun[1] * c;
          cube[f * 3 + 2] += env.sun[2] * c;
        }
      }
    }
    sumW.fill(0);
    skySum.fill(0);
    aoSum.fill(0);
    const reach = env ? SKY_RAY_MAX : S.aoRadius;
    for (let r = 0; r < S.leafRays; r++) {
      const dx = dirs[r * 3];
      const dy = dirs[r * 3 + 1];
      const dz = dirs[r * 3 + 2];
      tracer.sky(x, y, z, dx, dy, dz, env ? env.skyAbove : Infinity, reach, hit);
      const open = hit.dist >= S.aoRadius ? 1 : hit.dist / S.aoRadius;
      const sky = env && hit.sky ? dome(dz) : 0;
      for (let f = 0; f < 6; f++) {
        const w = Math.max(0, AXES[f][0] * dx + AXES[f][1] * dy + AXES[f][2] * dz);
        sumW[f] += w;
        skySum[f] += w * sky;
        aoSum[f] += w * open;
      }
    }
    for (let f = 0; f < 6; f++) {
      if (sumW[f] <= 0) continue;
      const sk = skySum[f] / sumW[f];
      const ao = aoSum[f] / sumW[f];
      for (let c = 0; c < 3; c++) {
        cube[f * 3 + c] += (env ? env.sky[c] * sk : 0) + lights.fill[c] * ao;
      }
    }
  };

  for (let leaf = 0; leaf < L.count; leaf++) {
    const first = positions.length / 3;
    index[leaf * 2 + 1] = Math.min(65535, first);
    const mnx = L.mins[leaf * 3];
    const mny = L.mins[leaf * 3 + 1];
    const mnz = L.mins[leaf * 3 + 2];
    const ex = L.maxs[leaf * 3] - mnx;
    const ey = L.maxs[leaf * 3 + 1] - mny;
    const ez = L.maxs[leaf * 3 + 2] - mnz;
    let count = 0;
    if (!(L.contents[leaf] & CONTENTS_SOLID) && first < 65000) {
      const nx = Math.max(1, Math.min(S.leafAxisSamples, Math.ceil(ex / S.leafSpacing)));
      const ny = Math.max(1, Math.min(S.leafAxisSamples, Math.ceil(ey / S.leafSpacing)));
      const nz = Math.max(1, Math.min(S.leafAxisSamples, Math.ceil(ez / S.leafSpacing)));
      for (let a = 0; a < nx; a++) {
        for (let b = 0; b < ny; b++) {
          for (let c = 0; c < nz; c++) {
            for (const nudge of CELL_NUDGES) {
              const fx = (a + 0.5 + nudge[0]) / nx;
              const fy = (b + 0.5 + nudge[1]) / ny;
              const fz = (c + 0.5 + nudge[2]) / nz;
              const bx = Math.round(Math.min(1, Math.max(0, fx)) * 255);
              const by = Math.round(Math.min(1, Math.max(0, fy)) * 255);
              const bz = Math.round(Math.min(1, Math.max(0, fz)) * 255);
              probe.x = mnx + (bx / 255) * ex;
              probe.y = mny + (by / 255) * ey;
              probe.z = mnz + (bz / 255) * ez;
              if (col.pointContents(probe) & CONTENTS_SOLID) continue;
              sample(probe.x, probe.y, probe.z);
              flush();
              positions.push(bx, by, bz);
              count++;
              break;
            }
          }
        }
      }
    }
    if (count === 0) {
      // Solid, or no free point found: the fill alone, so a model never draws black.
      fillCube();
      flush();
      positions.push(128, 128, 128);
      count = 1;
    }
    index[leaf * 2] = count;
  }

  const sampleCount = positions.length / 3;
  bsp.leafAmbientLdr = {
    index,
    cubes: Uint8Array.from(cubes),
    positions: Uint8Array.from(positions),
    sampleCount,
  };
  return sampleCount;
}

// --- reading (tests, tools) --------------------------------------------------------------

/**
 * A face's baked luxels as linear RGB (`(w * h * 3)`, w = size[0] + 1), or null when the face has
 * no lightmap. Row-major, luxel (0, 0) first.
 */
export function readFaceLuxels(
  bsp: BspFile,
  faceIndex: number,
): { w: number; h: number; rgb: Float32Array } | null {
  const f = bsp.faces[faceIndex];
  if (f.lightOfs < 0) return null;
  const w = f.lightmapTextureSizeInLuxels[0] + 1;
  const h = f.lightmapTextureSizeInLuxels[1] + 1;
  const rgb = new Float32Array(w * h * 3);
  for (let i = 0; i < w * h; i++) {
    const o = f.lightOfs + i * 4;
    const e = (bsp.lighting[o + 3] << 24) >> 24;
    const s = Math.pow(2, e) / 255;
    rgb[i * 3] = bsp.lighting[o] * s;
    rgb[i * 3 + 1] = bsp.lighting[o + 1] * s;
    rgb[i * 3 + 2] = bsp.lighting[o + 2] * s;
  }
  return { w, h, rgb };
}

export type { EnvironmentLight };
