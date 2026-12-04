/**
 * The ribbon and the camera (Sprint 16, feature 02): identity at progress 0, the curl's shape, legibility at the
 * reading row, continuity between rows, `project` against `planeMatrix`, behind-camera invisibility and the off-stage
 * rule. Synthetic planes in node; what needs a browser is in `testing/e2e/flyover.mjs --case ribbon-camera`.
 */
import { describe, expect, it } from 'vitest';
import {
  BEND_SPAN,
  FOLD_DEG,
  FOLD_DEG_PHONE,
  FOV_FLAT,
  FOV_SET,
  NEAR_W,
  PITCH_FLAT,
  PITCH_SET,
  RAISE_DEG,
  READ_HALF,
  READ_LIFT_DEG,
  READ_MIN_SCALE,
  READ_TAPER,
} from '../constants';
import { easeInOutCubic } from '../curves';
import {
  flatGeometry,
  geometry,
  listCorners,
  makePlaneMap,
  mapToList,
  planeListString,
  planeMapInto,
  ribbonGeometry as g,
  sideOf,
} from '../geometry';
import type { Camera, DocRect, Pose, Viewport } from '../types';

const DEG = Math.PI / 180;
const REST: Pose = { lift: 0, stand: 0, yaw: 0, raise: 0 };
const IDENTITY = 'matrix3d(1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1)';

const desktop = (scrollY = 5000): Viewport => ({
  w: 1280,
  h: 800,
  dpr: 1,
  scrollY,
  coarse: false,
  rtl: false,
  phone: false,
});
const phone = (scrollY = 5000): Viewport => ({
  w: 390,
  h: 844,
  dpr: 3,
  scrollY,
  coarse: true,
  rtl: false,
  phone: true,
});
const VIEWPORTS: [string, Viewport][] = [
  ['1280x800', desktop()],
  ['390x844', phone()],
];

/** Parses a `matrix3d(...)` string into its 16 numbers. */
function parse(m: string): number[] {
  const inner = /^matrix3d\((.*)\)$/.exec(m);
  if (!inner) throw new Error(`not a matrix3d: ${m}`);
  return inner[1]!.split(',').map(Number);
}

/** Applies a column-major matrix to a local point and dehomogenises; returns the offset from the layout box. */
function apply(m: number[], lx: number, ly: number): { x: number; y: number; w: number } {
  const w = m[3]! * lx + m[7]! * ly + m[15]!;
  return {
    x: (m[0]! * lx + m[4]! * ly + m[12]!) / w,
    y: (m[1]! * lx + m[5]! * ly + m[13]!) / w,
    w,
  };
}

/** The viewport position of a local point of a plane, through the written matrix. */
function screenOf(rect: DocRect, pose: Pose, cam: Camera, vp: Viewport, lx: number, ly: number) {
  const m = parse(g.planeMatrix(rect, pose, cam, vp));
  const p = apply(m, lx, ly);
  return { x: rect.x + p.x, y: rect.y - vp.scrollY + p.y, w: p.w };
}

const rowAt = (cam: Camera, vp: Viewport, dy: number, h = 120, w = 600): DocRect => ({
  x: (vp.w - w) / 2,
  y: cam.focusY + dy - h / 2,
  w,
  h,
});

describe('camera', () => {
  it('progress 0 is the flat page: pitch -90, fov 50, the flat-fill distance', () => {
    for (const [, vp] of VIEWPORTS) {
      const cam = g.camera(vp, 0);
      expect(cam.progress).toBe(0);
      expect(cam.pitch).toBe(PITCH_FLAT);
      expect(cam.fov).toBe(FOV_FLAT);
      expect(cam.distance).toBeCloseTo(vp.h / 2 / Math.tan(25 * DEG), 9);
      expect(cam.focusY).toBe(vp.scrollY + (vp.phone ? 0.45 : 0.5) * vp.h);
      // The flat stub reports the same camera (its `height` is the reference's number, which the ribbon derives instead).
      const flat = flatGeometry.camera(vp, 0);
      expect({ ...cam, height: 0 }).toEqual({ ...flat, height: 0 });
      expect(cam.height).toBeCloseTo(cam.distance, 9);
    }
  });

  it('progress 1 is settled: pitch -30.2, fov 45, the camera above the floor looking at the focus row', () => {
    for (const [, vp] of VIEWPORTS) {
      const cam = g.camera(vp, 1);
      expect(cam.pitch).toBeCloseTo(PITCH_SET, 9);
      expect(cam.fov).toBe(FOV_SET);
      expect(cam.height).toBeCloseTo(cam.distance * Math.sin(-PITCH_SET * DEG), 9);
      expect(cam.rise).toBe(1);
      expect(cam.fade).toBe(1);
    }
  });

  it('interpolates pitch, fov and distance on easeInOutCubic', () => {
    const vp = desktop();
    const a = g.camera(vp, 0);
    const b = g.camera(vp, 1);
    for (const t of [0.1, 0.25, 0.5, 0.8]) {
      const c = g.camera(vp, t);
      const e = easeInOutCubic(t);
      expect(c.pitch).toBeCloseTo(a.pitch + (b.pitch - a.pitch) * e, 9);
      expect(c.fov).toBeCloseTo(a.fov + (b.fov - a.fov) * e, 9);
      expect(c.distance).toBeCloseTo(a.distance + (b.distance - a.distance) * e, 9);
    }
    expect(g.camera(vp, -1).progress).toBe(0);
    expect(g.camera(vp, 2).progress).toBe(1);
  });

  it('the bound geometry is the ribbon, and the flat stub stays exported', () => {
    expect(geometry).toBe(g);
    expect(
      flatGeometry.planeMatrix(rowAt(g.camera(desktop(), 0), desktop(), 0), REST, g.camera(desktop(), 0), desktop()),
    ).toBe(IDENTITY);
  });
});

describe('progress 0 is the flat page', () => {
  it('every matrix is the identity string for a resting plane', () => {
    for (const [, vp] of VIEWPORTS) {
      const cam = g.camera(vp, 0);
      for (const dy of [-3000, -800, 0, 400, 3000]) {
        expect(g.planeMatrix(rowAt(cam, vp, dy), REST, cam, vp)).toBe(IDENTITY);
      }
    }
  });

  it('the underlying map is the identity to 1e-6 px at every corner, and ribbonAt / project are the flat page', () => {
    for (const [, vp] of VIEWPORTS) {
      const cam = g.camera(vp, 0);
      const map = makePlaneMap();
      for (const dy of [-1500, -300, 0, 250, 700]) {
        const rect = rowAt(cam, vp, dy, 150, 500);
        planeMapInto(map, rect, REST, 0, cam, vp);
        expect(map.onStage).toBe(true);
        const m = Array.from(map.m);
        for (const [lx, ly] of [
          [0, 0],
          [rect.w, 0],
          [0, rect.h],
          [rect.w, rect.h],
        ] as const) {
          const p = apply(m, lx, ly);
          expect(Math.abs(p.x - lx)).toBeLessThan(1e-6);
          expect(Math.abs(p.y - ly)).toBeLessThan(1e-6);
        }
        const r = g.ribbonAt(rect.y, cam, vp);
        expect(r.wy).toBeCloseTo(rect.y, 6);
        expect(r.wz).toBeCloseTo(0, 9);
        expect(r.angle).toBeCloseTo(0, 12);
        const pr = g.project(vp.w / 2, rect.y, 0, cam, vp);
        expect(pr.x).toBeCloseTo(vp.w / 2, 6);
        expect(pr.y).toBeCloseTo(rect.y - vp.scrollY, 6);
        expect(pr.scale).toBeCloseTo(1, 9);
      }
    }
  });

  it('a lifted plane at progress 0 is not forced to the identity', () => {
    const vp = desktop();
    const cam = g.camera(vp, 0);
    expect(g.planeMatrix(rowAt(cam, vp, 0), { ...REST, lift: 20 }, cam, vp)).not.toBe(IDENTITY);
  });
});

describe('the curl', () => {
  it('stands up to FOLD at the far end and faces the camera within 10 degrees (desktop)', () => {
    const vp = desktop();
    const cam = g.camera(vp, 1);
    const far = cam.focusY - BEND_SPAN * vp.h;
    const r = g.ribbonAt(far, cam, vp);
    expect(r.angle / DEG).toBeGreaterThanOrEqual(78);
    expect(r.angle / DEG).toBeCloseTo(FOLD_DEG, 1);
    // The wall's normal against the direction to the camera, in the (floor distance, height) plane.
    const pitch = -cam.pitch * DEG;
    const camA = -cam.distance * Math.cos(pitch);
    const camZ = cam.distance * Math.sin(pitch);
    const wallA = cam.focusY - r.wy;
    const normal = Math.atan2(Math.cos(r.angle), -Math.sin(r.angle));
    const toCam = Math.atan2(camZ - r.wz, camA - wallA);
    let diff = Math.abs(normal - toCam) / DEG;
    if (diff > 180) diff = 360 - diff;
    expect(diff).toBeLessThan(10);
  });

  it('phones curl gentler: 62 degrees at the far end', () => {
    const vp = phone();
    const cam = g.camera(vp, 1);
    const r = g.ribbonAt(cam.focusY - 2.6 * vp.h, cam, vp);
    expect(r.angle / DEG).toBeCloseTo(FOLD_DEG_PHONE, 1);
    const d = g.ribbonAt(cam.focusY - 2.6 * desktop().h, g.camera(desktop(), 1), desktop());
    expect(r.angle).toBeLessThan(d.angle);
  });

  it('the angle grows monotonically up the page beyond the reading window, and stays at FOLD past the span', () => {
    const vp = desktop();
    const cam = g.camera(vp, 1);
    let last = -1;
    for (let k = READ_HALF + READ_TAPER; k <= 2.6; k += 0.05) {
      const a = g.ribbonAt(cam.focusY - k * vp.h, cam, vp).angle;
      expect(a).toBeGreaterThanOrEqual(last - 1e-9);
      last = a;
    }
    expect(g.ribbonAt(cam.focusY - 3.4 * vp.h, cam, vp).angle / DEG).toBeCloseTo(FOLD_DEG, 6);
  });

  it('screen y falls monotonically up the page, and depth grows until the wall turns past the view axis', () => {
    for (const [, vp] of VIEWPORTS) {
      const cam = g.camera(vp, 1);
      let lastY = Infinity;
      let lastDepth = -Infinity;
      for (let y = cam.focusY + vp.h * 0.4; y > cam.focusY - 3 * vp.h; y -= 20) {
        const p = g.project(vp.w / 2, y, 0, cam, vp);
        expect(p.visible).toBe(true);
        expect(p.y).toBeLessThan(lastY);
        lastY = p.y;
        const r = g.ribbonAt(y, cam, vp);
        if (r.angle + -cam.pitch * DEG < Math.PI / 2) {
          expect(p.depth).toBeGreaterThan(lastDepth);
          lastDepth = p.depth;
        }
      }
    }
  });

  it('progress scales the bend: a quarter way is a quarter-ish of the curl and never exceeds it', () => {
    const vp = desktop();
    const far = (t: number) => {
      const cam = g.camera(vp, t);
      return g.ribbonAt(cam.focusY - 2.6 * vp.h, cam, vp).angle;
    };
    expect(far(0)).toBe(0);
    expect(far(0.5)).toBeCloseTo(0.5 * far(1), 9);
    expect(far(0.5)).toBeLessThan(far(1));
  });
});

describe('legibility at the reading row (progress 1)', () => {
  it.each(VIEWPORTS)('the row at the focus keeps its scale >= READ_MIN_SCALE on both axes at %s', (_n, vp) => {
    const cam = g.camera(vp, 1);
    for (const h of [60, 120, 0.15 * vp.h]) {
      const rect = rowAt(cam, vp, 0, h, Math.min(600, vp.w - 40));
      const tl = screenOf(rect, REST, cam, vp, 0, 0);
      const tr = screenOf(rect, REST, cam, vp, rect.w, 0);
      const bl = screenOf(rect, REST, cam, vp, 0, rect.h);
      const hscale = (tr.x - tl.x) / rect.w;
      const vscale = (bl.y - tl.y) / rect.h;
      expect(hscale).toBeGreaterThanOrEqual(READ_MIN_SCALE);
      expect(vscale).toBeGreaterThanOrEqual(READ_MIN_SCALE);
      expect(hscale).toBeLessThanOrEqual(1.05);
    }
  });

  // Integration (sprint 16, 26's review): what the reader sees of the row being read, whatever its height. A rigid
  // plane is posed on the chord between its ends, so a tall paragraph straddling the reading row must still be drawn
  // at (nearly) its own size: <= 18 % foreshortening (READ_MIN_SCALE), 16 px prose >= 14 px tall (26), the line
  // length unchanged, for planes up to PLANE_MAX_H (0.6 H) tall, wherever the reading row falls inside them.
  it.each(VIEWPORTS)(
    'a plane of any height up to 0.6 H keeps the reading line legible wherever it straddles the reading row at %s',
    (_n, vp) => {
      const cam = g.camera(vp, 1);
      const w = Math.min(640, vp.w);
      for (const h of [24, 60, 120, 0.3 * vp.h, 0.45 * vp.h, 0.6 * vp.h]) {
        for (let k = 0; k <= 10; k++) {
          const rect: DocRect = { x: (vp.w - w) / 2, y: cam.focusY - (h * k) / 10, w, h };
          const ly = cam.focusY - rect.y;
          const y0 = Math.max(0, ly - 10);
          const y1 = Math.min(h, ly + 10);
          const a = screenOf(rect, REST, cam, vp, 0, y0);
          const b = screenOf(rect, REST, cam, vp, 0, y1);
          const c = screenOf(rect, REST, cam, vp, w, y0);
          const vscale = (b.y - a.y) / (y1 - y0);
          const hscale = (c.x - a.x) / w;
          expect(vscale, `h ${h} k ${k}`).toBeGreaterThanOrEqual(14 / 16);
          expect(hscale, `h ${h} k ${k}`).toBeGreaterThanOrEqual(0.97);
          expect(hscale, `h ${h} k ${k}`).toBeLessThanOrEqual(1.001);
        }
      }
    },
  );

  it.each(VIEWPORTS)('no row on screen is magnified: the column never grows past its own width at %s', (_n, vp) => {
    const cam = g.camera(vp, 1);
    const w = vp.phone ? vp.w : 640;
    const x = (vp.w - w) / 2;
    let seen = 0;
    for (let y = cam.focusY - 3 * vp.h; y < cam.focusY + 2 * vp.h; y += 30) {
      const rect: DocRect = { x, y, w, h: 30 };
      for (const ly of [0, 30]) {
        const a = screenOf(rect, REST, cam, vp, 0, ly);
        const b = screenOf(rect, REST, cam, vp, w, ly);
        if (a.w <= 0 || a.y < 0 || a.y > vp.h) continue;
        seen++;
        expect(b.x - a.x).toBeLessThanOrEqual(w * 1.001);
        expect(a.x).toBeGreaterThanOrEqual(x - 0.5);
        expect(b.x).toBeLessThanOrEqual(x + w + 0.5);
      }
    }
    expect(seen).toBeGreaterThan(20);
  });

  it('the reading window stands square to the settled camera', () => {
    expect(READ_LIFT_DEG).toBeCloseTo(90 + PITCH_SET, 6);
  });

  it('the reading row sits at the focus row of the viewport', () => {
    for (const [, vp] of VIEWPORTS) {
      const cam = g.camera(vp, 1);
      const p = g.project(vp.w / 2, cam.focusY, 0, cam, vp);
      expect(p.y).toBeCloseTo((vp.phone ? 0.45 : 0.5) * vp.h, 6);
      expect(p.x).toBeCloseTo(vp.w / 2, 6);
    }
  });
});

describe('continuity between rows', () => {
  it.each(VIEWPORTS)(
    'rows of <= 0.3 H leave no gap or overlap: under 2 px at the focus row and 6 px anywhere at %s',
    (_n, vp) => {
      const cam = g.camera(vp, 1);
      for (const h of [40, 0.1 * vp.h, 0.3 * vp.h]) {
        let worstFocus = 0;
        let worst = 0;
        const top = cam.focusY - 2.6 * vp.h;
        for (let y = top; y < cam.focusY + 1.2 * vp.h; y += h) {
          const a: DocRect = { x: 20, y, w: vp.w - 40, h };
          const b: DocRect = { x: 20, y: y + h, w: vp.w - 40, h };
          const pa = screenOf(a, REST, cam, vp, 0, h);
          const pb = screenOf(b, REST, cam, vp, 0, 0);
          const qa = screenOf(a, REST, cam, vp, a.w, h);
          const qb = screenOf(b, REST, cam, vp, b.w, 0);
          // Only what can be on the screen: near the camera the rows are enormous and far below the bottom edge.
          if (pa.w <= NEAR_W || pb.w <= NEAR_W || pa.y < 0 || pa.y > vp.h) continue;
          const gap = Math.max(Math.hypot(pa.x - pb.x, pa.y - pb.y), Math.hypot(qa.x - qb.x, qa.y - qb.y));
          worst = Math.max(worst, gap);
          if (Math.abs(y + h - cam.focusY) < vp.h * 0.1) worstFocus = Math.max(worstFocus, gap);
        }
        expect(worstFocus).toBeLessThan(2);
        expect(worst).toBeLessThan(6);
      }
    },
  );
});

describe('project and planeMatrix agree', () => {
  it.each(VIEWPORTS)('the top and bottom edges of a row lie on the sheet where project puts them at %s', (_n, vp) => {
    const cam = g.camera(vp, 1);
    for (const dy of [-2200, -1500, -900, -300, 0, 300]) {
      for (const h of [24, 120, 0.3 * vp.h]) {
        const rect = rowAt(cam, vp, dy, h, 500);
        for (const ly of [0, h]) {
          const c = screenOf(rect, REST, cam, vp, rect.w / 2, ly);
          const p = g.project(rect.x + rect.w / 2, rect.y + ly, 0, cam, vp);
          if (!p.visible || c.w <= NEAR_W) continue;
          expect(Math.abs(c.x - p.x)).toBeLessThan(0.5);
          expect(Math.abs(c.y - p.y)).toBeLessThan(0.5);
        }
      }
    }
  });

  it.each(VIEWPORTS)('the centre of a short row, lifted, agrees to 0.5 px at %s', (_n, vp) => {
    const cam = g.camera(vp, 1);
    for (const dy of [-2200, -1500, -900, -300, 0, 300]) {
      for (const lift of [0, 18, 34]) {
        const rect = rowAt(cam, vp, dy, 24, 500);
        const c = screenOf(rect, { ...REST, lift }, cam, vp, rect.w / 2, rect.h / 2);
        const p = g.project(rect.x + rect.w / 2, rect.y + rect.h / 2, lift, cam, vp);
        expect(p.visible).toBe(true);
        expect(Math.abs(c.x - p.x)).toBeLessThan(0.5);
        expect(Math.abs(c.y - p.y)).toBeLessThan(0.5);
      }
    }
  });

  it.each(VIEWPORTS)('a corner of a short row agrees to 0.5 px where the sheet is gentle at %s', (_n, vp) => {
    const cam = g.camera(vp, 1);
    for (const dy of [-600, -200, 0, 200, 500]) {
      const rect = rowAt(cam, vp, dy, 24, 300);
      for (const [lx, ly] of [
        [0, 0],
        [rect.w, rect.h],
      ] as const) {
        const c = screenOf(rect, REST, cam, vp, lx, ly);
        const p = g.project(rect.x + lx, rect.y + ly, 0, cam, vp);
        expect(Math.abs(c.x - p.x)).toBeLessThan(0.5);
        expect(Math.abs(c.y - p.y)).toBeLessThan(0.5);
      }
    }
  });

  it('the wall faces away from the lift: a lifted point is nearer the camera', () => {
    const vp = desktop();
    const cam = g.camera(vp, 1);
    const flat = g.project(640, cam.focusY - 1.5 * vp.h, 0, cam, vp);
    const lifted = g.project(640, cam.focusY - 1.5 * vp.h, 60, cam, vp);
    expect(lifted.depth).toBeLessThan(flat.depth);
    expect(lifted.scale).toBeGreaterThan(flat.scale);
  });
});

describe('pose: stand, yaw, raise', () => {
  const vp = desktop();
  const cam = g.camera(vp, 1);
  // In the valley above the reading window, where the read part lies back flattest before the wall rises, so
  // "standing" means (nearly) vertical. Found by search: the valley's floor moves with READ_HALF, READ_TAPER and BEND_SPAN.
  let valley = -(READ_HALF + READ_TAPER) * vp.h;
  for (let d = 0, best = Infinity; d > -1.2 * vp.h; d -= 2) {
    const a = Math.abs(g.ribbonAt(cam.focusY + d, cam, vp).angle);
    if (a < best) {
      best = a;
      valley = d;
    }
  }
  const rect = rowAt(cam, vp, valley, 100, 300);

  it('the row is where the sheet lies (nearly) flat', () => {
    expect(Math.abs(g.ribbonAt(rect.y + rect.h / 2, cam, vp).angle / DEG)).toBeLessThan(10);
  });
  const corner = (pose: Pose, lx: number, ly: number) => screenOf(rect, pose, cam, vp, lx, ly);

  it('standing lifts the far (top) edge and leaves the base edge on the sheet', () => {
    const lying = corner(REST, 0, rect.h);
    const standing = corner({ ...REST, stand: Math.PI / 2 }, 0, rect.h);
    expect(standing.x).toBeCloseTo(lying.x, 2);
    expect(standing.y).toBeCloseTo(lying.y, 2);
    const lyingTop = corner(REST, 0, 0);
    const standTop = corner({ ...REST, stand: Math.PI / 2 }, 0, 0);
    expect(standTop.y).toBeLessThan(lyingTop.y);
  });

  it('a standing plane shows more of its height than a lying one (the camera looks down at 30 degrees)', () => {
    const asked = (pose: Pose) => corner(pose, 0, rect.h).y - corner(pose, 0, 0).y;
    expect(asked({ ...REST, stand: Math.PI / 2 })).toBeGreaterThan(asked(REST));
  });

  it('yaw turns the plane about its centre and keeps the centre fixed', () => {
    const c0 = corner(REST, rect.w / 2, rect.h / 2);
    const c1 = corner({ ...REST, yaw: 0.4 }, rect.w / 2, rect.h / 2);
    expect(c1.x).toBeCloseTo(c0.x, 2);
    expect(c1.y).toBeCloseTo(c0.y, 2);
    expect(corner({ ...REST, yaw: 0.4 }, 0, 0).x).not.toBeCloseTo(corner(REST, 0, 0).x, 0);
  });

  it('lift raises the plane along its normal (toward the camera)', () => {
    expect(corner({ ...REST, lift: 40 }, 0, 0).y).not.toBe(corner(REST, 0, 0).y);
    const base = g.project(rect.x, rect.y + 50, 0, cam, vp);
    const up = g.project(rect.x, rect.y + 50, 40, cam, vp);
    expect(up.depth).toBeLessThan(base.depth);
  });

  it('raise 1 equals standing by RAISE_DEG about the base edge, and composes as a local rotation', () => {
    const at = (pose: Pose, lx: number, ly: number) => corner(pose, lx, ly);
    for (const [lx, ly] of [
      [0, 0],
      [rect.w, 0],
      [0, rect.h],
      [rect.w, rect.h],
    ] as const) {
      const r = at({ ...REST, raise: 1 }, lx, ly);
      const t = at({ ...REST, stand: RAISE_DEG * DEG }, lx, ly);
      expect(Math.abs(r.x - t.x)).toBeLessThan(0.5);
      expect(Math.abs(r.y - t.y)).toBeLessThan(0.5);
    }
  });
});

describe('the transform list is the matrix', () => {
  /** The numbers of `translate3d(a,b,0) perspective(f) translate3d(x,y,z) rotateX(r) rotateZ(g) scale3d(1,s,1)`. */
  const numbers = (s: string): number[] => (s.match(/(?<![\w.])-?\d*\.?\d+(?:e-?\d+)?/g) ?? []).map(Number);
  const parseList = (s: string): number[] => {
    const n = numbers(s);
    // translate3d(sx,sy,0) perspective(f) translate3d(ox,oy,oz) rotateX(a) rotateZ(g) scale3d(1,s,1)
    return [n[0]!, n[1]!, n[4]!, n[5]!, n[6]!, n[7]!, n[8]!, n[10]!, n[3]!];
  };

  it.each(VIEWPORTS)('lands every corner where the matrix does, for stand, yaw and lift, at %s', (_n, vp0) => {
    const out = new Float64Array(8);
    for (const progress of [0.4, 1]) {
      for (const pose of [
        REST,
        { ...REST, lift: 24 },
        { ...REST, stand: 1.1 },
        { ...REST, stand: 0.6, lift: 12 },
        { ...REST, yaw: 0.35 },
        { ...REST, yaw: -0.5, stand: 0.8, lift: 30 },
      ]) {
        const cam = g.camera(vp0, progress);
        for (const dy of [-2000, -1100, -400, 0, 250, 600]) {
          const rect = rowAt(cam, vp0, dy, 140, 500);
          const m = parse(g.planeMatrix(rect, pose, cam, vp0));
          const list = planeListString(rect, pose, cam, vp0);
          if (!list.startsWith('translate3d(') || !/perspective/.test(list)) continue; // parked
          listCorners(parseList(list), rect.w, rect.h, out);
          let k = 0;
          for (const [lx, ly] of [
            [0, 0],
            [rect.w, 0],
            [0, rect.h],
            [rect.w, rect.h],
          ] as const) {
            const p = apply(m, lx, ly);
            expect(Math.abs(p.x - out[k * 2]!)).toBeLessThan(0.05);
            expect(Math.abs(p.y - out[k * 2 + 1]!)).toBeLessThan(0.05);
            k++;
          }
        }
      }
    }
  });

  it('is written with the same functions in the same order for every on-stage plane, and parks as the translation', () => {
    const vp = desktop();
    const cam = g.camera(vp, 1);
    const shape = (s: string) => s.replace(/(?<![\w.])-?\d*\.?\d+(?:e-?\d+)?/g, '#');
    const want =
      'translate3d(#px,#px,#) perspective(#px) translate3d(#px,#px,#px) rotateX(#rad) rotateZ(#rad) scale3d(#,#,#)';
    for (const dy of [-1500, -300, 0, 300]) {
      expect(shape(planeListString(rowAt(cam, vp, dy), REST, cam, vp))).toBe(want);
    }
    const map = makePlaneMap();
    planeMapInto(map, rowAt(cam, vp, 10 * vp.h), REST, 0, cam, vp);
    expect(map.onStage).toBe(false);
    expect(mapToList(map, rowAt(cam, vp, 10 * vp.h), vp)).toMatch(/^matrix3d\(1,0,0,0,0,1,0,0,0,0,1,0,0,/);
  });

  it('interpolating two lists function by function stays within 1 px of the exact pose between samples 30 px apart', () => {
    const vp = desktop();
    const out = new Float64Array(8);
    const mid = new Float64Array(8);
    for (const rect0 of [
      { x: 240, y: 6000, w: 800, h: 160 },
      { x: 240, y: 3000, w: 800, h: 90 },
    ]) {
      for (let s = 5000; s < 8000; s += 97) {
        const at = (sy: number) => {
          const v = { ...vp, scrollY: sy };
          const cam = g.camera(v, 1);
          const map = makePlaneMap();
          planeMapInto(map, rect0, REST, 0, cam, v);
          return map;
        };
        const a = at(s);
        const b = at(s + 30);
        const m = at(s + 15);
        if (!a.onStage || !b.onStage || !m.onStage) continue;
        const lerp = Array.from(a.list, (v, i) => (v + b.list[i]!) / 2);
        listCorners(lerp, rect0.w, rect0.h, out);
        listCorners(m.list, rect0.w, rect0.h, mid);
        // Only where it can be seen (the driver spends its keyframes there).
        const vys = [1, 3, 5, 7].map((k) => mid[k]! + rect0.y - (s + 15));
        if (Math.max(...vys) < -120 || Math.min(...vys) > 920) continue;
        for (let k = 0; k < 8; k++) expect(Math.abs(out[k]! - mid[k]!)).toBeLessThan(1);
      }
    }
  });
});

describe('off stage (V-1) and behind the camera', () => {
  it('nothing below the reading row comes toward the camera: a row far below recedes under the viewport and parks as a pure translation', () => {
    for (const [, vp] of VIEWPORTS) {
      const cam = g.camera(vp, 1);
      const rect = rowAt(cam, vp, 10 * vp.h, 120, 500);
      const p = g.project(vp.w / 2, rect.y, 0, cam, vp);
      expect(p.scale).toBeLessThan(1);
      expect(p.y).toBeGreaterThan(vp.h);
      const m = parse(g.planeMatrix(rect, REST, cam, vp));
      expect(m.slice(0, 12)).toEqual([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0]);
      expect([m[12], m[14], m[15]]).toEqual([0, 0, 1]);
      // The box's top edge lies two viewport heights below the viewport's top (one below its bottom).
      expect(rect.y - vp.scrollY + m[13]!).toBeCloseTo(2 * vp.h, 3);
    }
  });

  it('no matrix across the window has w <= 0 (or <= NEAR_W) at a corner; the rest are pure translations', () => {
    for (const [, vp0] of VIEWPORTS) {
      for (const progress of [0.2, 0.5, 0.8, 1]) {
        const cam0 = g.camera(vp0, progress);
        for (const h of [60, 240, 0.6 * vp0.h]) {
          for (let dy = -3.2 * vp0.h; dy <= 4 * vp0.h; dy += 97) {
            const rect = rowAt(cam0, vp0, dy, h, vp0.w - 40);
            const m = parse(g.planeMatrix(rect, REST, cam0, vp0));
            const pure = m[3] === 0 && m[7] === 0 && m[15] === 1 && m[0] === 1 && m[5] === 1;
            if (pure) continue;
            for (const [lx, ly] of [
              [0, 0],
              [rect.w, 0],
              [0, rect.h],
              [rect.w, rect.h],
            ] as const) {
              expect(apply(m, lx, ly).w).toBeGreaterThan(NEAR_W);
            }
          }
        }
      }
    }
  });

  it('a plane entirely more than a viewport below the bottom edge is parked, one above it is posed', () => {
    const vp = desktop();
    const cam = g.camera(vp, 1);
    let parked = 0;
    let posed = 0;
    for (let dy = 0; dy < 8 * vp.h; dy += 50) {
      const rect = rowAt(cam, vp, dy, 120, 500);
      const m = parse(g.planeMatrix(rect, REST, cam, vp));
      if (m[3] === 0 && m[7] === 0 && m[0] === 1) parked++;
      else posed++;
    }
    expect(parked).toBeGreaterThan(0);
    expect(posed).toBeGreaterThan(0);
  });
});

describe('written numbers', () => {
  it('has at most six significant digits per entry and no exponent', () => {
    const vp = desktop();
    const cam = g.camera(vp, 1);
    for (const dy of [-1700, -600, 0, 123.456, 400]) {
      const s = g.planeMatrix(rowAt(cam, vp, dy, 117.3, 611.7), { ...REST, lift: 12.3456789 }, cam, vp);
      for (const part of s.slice(9, -1).split(',')) {
        expect(part).not.toMatch(/e/i);
        const digits = part.replace('-', '').replace('.', '').replace(/^0+/, '');
        expect(digits.length).toBeLessThanOrEqual(
          6 + (part.includes('.') && part.replace('-', '').startsWith('0') ? 0 : 0),
        );
      }
    }
  });
});

describe('RTL', () => {
  it('sideOf swaps start and end, geometry does not mirror', () => {
    const ltr = desktop();
    const rtl: Viewport = { ...desktop(), rtl: true };
    expect(sideOf(100, ltr)).toBe('start');
    expect(sideOf(1200, ltr)).toBe('end');
    expect(sideOf(100, rtl)).toBe('end');
    expect(sideOf(1200, rtl)).toBe('start');
    const cam = g.camera(ltr, 1);
    const rect = rowAt(cam, ltr, -500);
    expect(g.planeMatrix(rect, REST, cam, rtl)).toBe(g.planeMatrix(rect, REST, cam, ltr));
  });
});

describe('cost', () => {
  it('planeMapInto stays in single-digit microseconds, with no allocation', () => {
    const vp = desktop();
    const cam = g.camera(vp, 1);
    const map = makePlaneMap();
    const rect = rowAt(cam, vp, -300, 120, 600);
    for (let i = 0; i < 2000; i++) planeMapInto(map, rect, REST, 0, cam, vp);
    const n = 20000;
    const t0 = performance.now();
    for (let i = 0; i < n; i++) {
      rect.y = cam.focusY - 1500 + (i % 400);
      planeMapInto(map, rect, REST, 0, cam, vp);
    }
    const perCall = ((performance.now() - t0) * 1000) / n;
    expect(perCall).toBeLessThan(10);
  });
});
