/**
 * Hidden-face removal (H5.2). A world brush side that lies against (or inside) another opaque solid
 * brush can never be seen, so the compiler need not draw it: floor tops under walls, wall ends inside
 * other walls, the bottom of a pillar standing on the floor. Only the RENDER faces change; the brush
 * sides the collision reads are untouched.
 *
 * Method: for each candidate side polygon, subtract every opaque brush that touches or overlaps it
 * (convex polygon minus convex brush = at most one piece per brush plane). A side whose pieces would
 * explode (more than `MAX_PIECES`) is left whole: over-drawing a hidden area is harmless, extra faces
 * are not. Pure maths on `CompiledBrush`, deterministic, no engine imports.
 */
import type { CompiledBrush, Plane3 } from './brush';
import { polygonArea } from './brush';
import type { Vec3 } from './types';

/** Distance within which a vertex counts as lying on a plane. */
const EPS = 1e-3;
/** Pieces smaller than this are dropped (numerical slivers). */
const MIN_PIECE_AREA = 0.01;
/** A side that would split into more pieces than this is kept whole. */
export const MAX_PIECES = 4;

/**
 * `off` keeps every side. `covered` drops sides that are fully hidden. `trim` (the default) also
 * replaces a partly hidden side by its single visible piece. `split` also accepts up to `MAX_PIECES`
 * visible pieces (a floor with a pillar standing on it becomes a ring of strips: less area, more faces).
 */
export type CullMode = 'off' | 'covered' | 'trim' | 'split';

export interface CullInput {
  brush: CompiledBrush;
  /** Faces are drawn for this brush (false: triggers, clip, ladders: no candidates). */
  candidate: boolean;
  /** Hides what is behind it (solid, no translucent/sky side). */
  opaque: boolean;
}

export interface CullStats {
  /** Candidate sides before / after (a split side counts each piece). */
  before: number;
  after: number;
}

/** `[brush][nonBevelSideIndex]` -> the polygons to draw for that side (empty = fully hidden). */
export type CullResult = { pieces: Vec3[][][][]; stats: CullStats };

const dist = (p: Plane3, v: Vec3): number => p.nx * v.x + p.ny * v.y + p.nz * v.z - p.d;

/** Splits a convex polygon by `plane`: `out` = the part with dist > 0, `inside` = dist <= 0. */
function splitPoly(poly: Vec3[], plane: Plane3): { out: Vec3[] | null; inside: Vec3[] | null } {
  const n = poly.length;
  const d = poly.map((v) => dist(plane, v));
  let anyOut = false;
  let anyIn = false;
  for (const x of d) {
    if (x > EPS) anyOut = true;
    else if (x < -EPS) anyIn = true;
  }
  if (!anyOut) return { out: null, inside: poly };
  if (!anyIn) return { out: poly, inside: null };
  const out: Vec3[] = [];
  const inside: Vec3[] = [];
  for (let i = 0; i < n; i++) {
    const j = (i + 1) % n;
    const a = poly[i];
    const b = poly[j];
    const da = d[i];
    const db = d[j];
    if (da > EPS) out.push(a);
    else if (da < -EPS) inside.push(a);
    else {
      out.push(a);
      inside.push(a);
    }
    if ((da > EPS && db < -EPS) || (da < -EPS && db > EPS)) {
      const t = da / (da - db);
      const p = { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t, z: a.z + (b.z - a.z) * t };
      out.push(p);
      inside.push(p);
    }
  }
  return {
    out: out.length >= 3 && polygonArea(out) >= MIN_PIECE_AREA ? out : null,
    inside: inside.length >= 3 && polygonArea(inside) >= MIN_PIECE_AREA ? inside : null,
  };
}

/**
 * Subtracts `b` from `pieces`. Returns the new list and whether anything changed. `null` plane
 * lists mean `b` cannot hide any of the polygon (kept as is).
 */
function subtract(pieces: Vec3[][], planes: Plane3[]): Vec3[][] {
  const result: Vec3[][] = [];
  for (const piece of pieces) {
    let rest: Vec3[] | null = piece;
    for (const q of planes) {
      if (!rest) break;
      const s = splitPoly(rest, q);
      if (s.out) result.push(s.out);
      rest = s.inside;
    }
    // `rest` is inside every plane: covered, dropped.
  }
  return result;
}

/**
 * The planes of `b` that actually cut `poly` (on the plane `plane`), or null when `b` cannot hide any
 * of it. A plane the polygon lies wholly inside is dropped; wholly outside rules the brush out.
 */
function cuttingPlanes(poly: Vec3[], plane: Plane3, b: CompiledBrush): Plane3[] | null {
  const cut: Plane3[] = [];
  for (const s of b.sides) {
    if (s.bevel) continue;
    const q = s.plane;
    let lo = Infinity;
    let hi = -Infinity;
    for (const v of poly) {
      const x = dist(q, v);
      if (x < lo) lo = x;
      if (x > hi) hi = x;
    }
    if (lo > EPS) return null; // the whole polygon is outside this half-space
    const dot = q.nx * plane.nx + q.ny * plane.ny + q.nz * plane.nz;
    // Coplanar and facing the same way: a duplicate surface, neither hides the other.
    if (dot > 1 - 1e-9 && hi <= EPS && lo >= -EPS) return null;
    if (hi <= EPS) continue; // the whole polygon is inside (or on) this half-space
    cut.push(q);
  }
  return cut;
}

export function cullFaces(inputs: CullInput[], mode: CullMode): CullResult {
  const stats: CullStats = { before: 0, after: 0 };
  const pieces: Vec3[][][][] = [];
  // Opaque brushes, with AABBs in flat arrays for a cheap prefilter.
  const opaque: number[] = [];
  inputs.forEach((c, i) => {
    if (c.opaque) opaque.push(i);
  });
  const lo = new Float64Array(opaque.length * 3);
  const hi = new Float64Array(opaque.length * 3);
  opaque.forEach((bi, k) => {
    const b = inputs[bi].brush;
    lo.set([b.mins.x, b.mins.y, b.mins.z], k * 3);
    hi.set([b.maxs.x, b.maxs.y, b.maxs.z], k * 3);
  });

  inputs.forEach((inp, ai) => {
    const perSide: Vec3[][][] = [];
    pieces.push(perSide);
    // Opaque brushes whose bounds touch this brush's: the only ones that can hide any of its sides.
    const near: number[] = [];
    if (inp.candidate && mode !== 'off') {
      const b = inp.brush;
      for (let k = 0; k < opaque.length; k++) {
        const o = k * 3;
        if (
          opaque[k] === ai ||
          lo[o] > b.maxs.x + EPS ||
          hi[o] < b.mins.x - EPS ||
          lo[o + 1] > b.maxs.y + EPS ||
          hi[o + 1] < b.mins.y - EPS ||
          lo[o + 2] > b.maxs.z + EPS ||
          hi[o + 2] < b.mins.z - EPS
        )
          continue;
        near.push(k);
      }
    }
    for (const s of inp.brush.sides) {
      if (s.bevel) break;
      const poly = s.poly!;
      if (!inp.candidate || mode === 'off') {
        perSide.push([poly]);
        if (inp.candidate) {
          stats.before++;
          stats.after++;
        }
        continue;
      }
      stats.before++;
      let mnx = Infinity;
      let mny = Infinity;
      let mnz = Infinity;
      let mxx = -Infinity;
      let mxy = -Infinity;
      let mxz = -Infinity;
      for (const p of poly) {
        if (p.x < mnx) mnx = p.x;
        if (p.y < mny) mny = p.y;
        if (p.z < mnz) mnz = p.z;
        if (p.x > mxx) mxx = p.x;
        if (p.y > mxy) mxy = p.y;
        if (p.z > mxz) mxz = p.z;
      }
      let cur: Vec3[][] = [poly];
      for (let n = 0; n < near.length && cur.length > 0; n++) {
        const k = near[n];
        const bi = opaque[k];
        const o = k * 3;
        if (
          lo[o] > mxx + EPS ||
          hi[o] < mnx - EPS ||
          lo[o + 1] > mxy + EPS ||
          hi[o + 1] < mny - EPS ||
          lo[o + 2] > mxz + EPS ||
          hi[o + 2] < mnz - EPS
        )
          continue;
        const next: Vec3[][] = [];
        // Cut each current piece by the brush; planes are chosen per piece (they depend on its extent).
        let changed = false;
        for (const piece of cur) {
          const planes = cuttingPlanes(piece, s.plane, inputs[bi].brush);
          if (!planes) {
            next.push(piece);
            continue;
          }
          changed = true;
          for (const r of subtract([piece], planes)) next.push(r);
        }
        if (changed) cur = next;
      }
      const untouched = cur.length === 1 && cur[0] === poly;
      if (cur.length > 0 && !untouched) {
        const keep = mode === 'covered' ? 0 : mode === 'trim' ? 1 : MAX_PIECES;
        if (cur.length > keep) cur = [poly]; // not worth the extra faces: draw the whole side
      }
      perSide.push(cur);
      stats.after += cur.length;
    }
  });
  return { pieces, stats };
}
