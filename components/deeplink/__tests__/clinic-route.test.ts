/**
 * The clinic walk's floor plan (`stage/route.ts`): the rooms are where the walk says they are, the route turns, the pieces do
 * not overlap, the camera stays clear of the walls (it passes only through the openings), and the heading turns gently.
 * Pure data and arithmetic; no three.js, no canvas.
 */
import { describe, expect, it } from 'vitest';
import { CLINIC_ROOMS } from '../clinic/rooms';
import { cameraAt, metresAt, PIECES, PLINTH_AHEAD, ROUTE_LENGTH, STATIONS, toWorld, walkToS, type Placed } from '../clinic/stage/route';

type P = [number, number];
const polyOf = (p: Placed): P[] => p.def.poly.map(([x, f]) => toWorld(p.pose, x, f) as P);

function segCross(a: P, b: P, c: P, d: P) {
  const o = (p: P, q: P, r: P) => (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
  const d1 = o(a, b, c);
  const d2 = o(a, b, d);
  const d3 = o(c, d, a);
  const d4 = o(c, d, b);
  const eps = 1e-6;
  return d1 * d2 < -eps && d3 * d4 < -eps;
}
function inside(pt: P, poly: P[]) {
  let c = false;
  for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) {
    const [xi, zi] = poly[i]!;
    const [xj, zj] = poly[j]!;
    if (zi > pt[1] !== zj > pt[1] && pt[0] < ((xj - xi) * (pt[1] - zi)) / (zj - zi) + xi) c = !c;
  }
  return c;
}
const distToSeg = (p: P, a: P, b: P) => {
  const dx = b[0] - a[0];
  const dz = b[1] - a[1];
  const t = Math.max(0, Math.min(1, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dz) / (dx * dx + dz * dz)));
  return Math.hypot(p[0] - (a[0] + t * dx), p[1] - (a[1] + t * dz));
};

describe('the clinic route', () => {
  it('has a station for every room, in order, with the plinth on alternate sides', () => {
    expect(STATIONS).toHaveLength(CLINIC_ROOMS.length);
    STATIONS.forEach((s, k) => {
      expect(s.room).toBe(k);
      expect(s.side).toBe(k % 2 === 0 ? 1 : -1);
      if (k > 0) expect(s.s).toBeGreaterThan(STATIONS[k - 1]!.s);
    });
  });

  it('turns at least four times, in both directions, with no two consecutive transitions alike', () => {
    const turns = PIECES.flatMap((p) => p.def.path.filter((c) => 'arc' in c).map((c) => Math.sign((c as { arc: number }).arc)));
    expect(turns.length).toBeGreaterThanOrEqual(4);
    expect(turns).toContain(1);
    expect(turns).toContain(-1);
    const kinds = PIECES.map((p) => p.def.kind);
    kinds.forEach((k, i) => i > 0 && expect(k, `piece ${i}`).not.toBe(kinds[i - 1]));
  });

  it('keeps the camera at rest on a straight run, with the plinth row ahead of it', () => {
    for (const st of STATIONS) {
      const p = st.piece;
      // The path is straight from the piece's start to the first bend or the rest point plus a little.
      const first = p.def.path[0]!;
      expect('line' in first && first.line >= (p.def.rest ?? 0) + 1.2, p.def.id).toBe(true);
      const a = cameraAt(STATIONS.indexOf(st));
      expect(a.h).toBeCloseTo(st.rest.h, 6);
      expect(PLINTH_AHEAD).toBeGreaterThan(3);
    }
  });

  it('does not overlap itself: no two pieces cross, and a piece is not inside another', () => {
    const polys = PIECES.map(polyOf);
    for (let a = 0; a < polys.length; a++) {
      for (let b = a + 1; b < polys.length; b++) {
        const A = polys[a]!;
        const B = polys[b]!;
        for (let i = 0; i < A.length; i++) {
          for (let j = 0; j < B.length; j++) {
            expect(segCross(A[i]!, A[(i + 1) % A.length]!, B[j]!, B[(j + 1) % B.length]!), `${PIECES[a]!.def.id} x ${PIECES[b]!.def.id}`).toBe(false);
          }
        }
        // A corner of one strictly inside the other (touching along the shared door line does not count).
        const shrink = (poly: P[]): P[] => {
          const cx = poly.reduce((s, p) => s + p[0], 0) / poly.length;
          const cz = poly.reduce((s, p) => s + p[1], 0) / poly.length;
          return poly.map(([x, z]) => [x + (cx - x) * 0.02, z + (cz - z) * 0.02]);
        };
        for (const pt of shrink(A)) expect(inside(pt, B), `${PIECES[a]!.def.id} in ${PIECES[b]!.def.id}`).toBe(false);
        for (const pt of shrink(B)) expect(inside(pt, A), `${PIECES[b]!.def.id} in ${PIECES[a]!.def.id}`).toBe(false);
      }
    }
  });

  it('keeps the camera inside the building and clear of the walls except through the openings', () => {
    const polys = PIECES.map(polyOf);
    const last = STATIONS.length - 1;
    for (let w = 0; w <= last + 1e-9; w += 0.01) {
      const c = cameraAt(w);
      const pt: P = [c.x, c.z];
      const hit = PIECES.findIndex((p, k) => inside(pt, polys[k]!) && p.s0 - 1e-6 <= c.s);
      expect(hit, `walk ${w.toFixed(2)} is inside a piece`).toBeGreaterThanOrEqual(0);
      const piece = PIECES.find((p) => c.s >= p.s0 && c.s <= p.s1)!;
      const poly = polys[piece.index]!;
      for (let e = 0; e < poly.length; e++) {
        const a = poly[e]!;
        const b = poly[(e + 1) % poly.length]!;
        const d = distToSeg(pt, a, b);
        // Within a door's width of the entry or the exit the wall is open; elsewhere keep 0.5 m clear.
        const nearEntry = c.s - piece.s0 < 1.6 || piece.s1 - c.s < 1.6;
        if (!nearEntry) expect(d, `walk ${w.toFixed(2)} in ${piece.def.id}`).toBeGreaterThan(0.5);
      }
    }
  });

  it('turns the heading gently and counts metres along the route', () => {
    let worst = 0;
    let prev = cameraAt(0);
    for (let w = 0.002; w <= STATIONS.length - 1; w += 0.002) {
      const c = cameraAt(w);
      worst = Math.max(worst, Math.abs(c.h - prev.h) / 0.002);
      prev = c;
    }
    // Radians of heading per walk unit (one scroll screen): a quarter turn over a third of a screen at the quickest.
    expect(worst).toBeLessThan(Math.PI / 2 / 0.3);
    const m = STATIONS.map((_, k) => metresAt(k));
    m.forEach((v, k) => k > 0 && expect(v).toBeGreaterThan(m[k - 1]!));
    expect(m[0]).toBe(0);
    expect(walkToS(STATIONS.length - 1) - walkToS(0)).toBeLessThanOrEqual(ROUTE_LENGTH);
  });

  it('keeps the eye level except on the ramp', () => {
    const levels = new Set<string>();
    for (let w = 0; w <= STATIONS.length - 1; w += 0.01) levels.add(cameraAt(w).level.toFixed(3));
    const ramp = PIECES.find((p) => p.def.ramp)!;
    const inRamp = (w: number) => {
      const s = cameraAt(w).s;
      return s >= ramp.s0 && s <= ramp.s1;
    };
    for (let w = 0; w <= STATIONS.length - 1; w += 0.01) if (!inRamp(w)) expect([0, -0.6]).toContain(Math.round(cameraAt(w).level * 1000) / 1000);
    expect(levels.size).toBeGreaterThan(2);
  });
});
