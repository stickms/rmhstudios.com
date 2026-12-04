/**
 * The wireframe solids (Sprint 16, 16): placement down a column and its alternation, the trackball turning a held
 * solid, a throw decaying to the idle turn, the rebound off a slot's edges, the tile that faces the camera, the depth
 * sort, and the family's lifecycle against a synthetic margin. Synthetic planes in node; what needs a browser is in
 * `testing/e2e/flyover.mjs --case wireframe-solids`.
 */
import { afterEach, describe, expect, it } from 'vitest';
import { matrixOf, quat } from '../../trackball';
import { READ_HALF, READ_TAPER, SOLID_SIZE, SOLID_STEP } from '../constants';
import { family } from '../families/solids';
import { geometry } from '../geometry';
import {
  DAMPING,
  HEAD_OFFSET,
  HEAD_SCALE,
  IDLE_DEG_PER_S,
  LABEL_H,
  MAX_LIVE,
  MAX_SPIN,
  PHONE_STEP,
  PRIORITY,
  REBOUND,
  SLOT_TILE,
  createBody,
  diameter,
  dragTo,
  extraSpin,
  grab,
  makeProjected,
  oppositeSide,
  projectMesh,
  release,
  room,
  slide,
  slotHeight,
  solidSlots,
  step,
  tilePose,
  turn,
} from '../solids/dynamics';
import { SOLID_IDS, meshFor } from '../solids/meshes';
import type { Camera, DrawingPlane, Viewport } from '../types';
import { desktop, fakeContext, frame, phoneVp, type FakeOptions } from './marks-fake';

const DEG = Math.PI / 180;

/** The angle of the rotation `q` carries, degrees. */
const angleOf = (q: Float64Array): number => (2 * Math.acos(Math.min(1, Math.abs(q[0] as number)))) / DEG;

describe('placement', () => {
  const slots = solidSlots(100, 20000, 0, 1600, false);

  it('puts a larger solid beside the head and the others every SOLID_STEP px', () => {
    expect(slots[0]?.head).toBe(true);
    expect(slots[0]?.y).toBe(100 + HEAD_OFFSET);
    expect(slots[0]?.d).toBeCloseTo(SOLID_SIZE * 1600 * HEAD_SCALE, 6);
    expect(slots[1]?.head).toBe(false);
    expect(slots[1]?.d).toBeCloseTo(SOLID_SIZE * 1600, 6);
    expect((slots[1]?.y ?? 0) - (slots[0]?.y ?? 0)).toBe(SOLID_STEP);
    expect(slots[0]?.h).toBeCloseTo(slotHeight((slots[0]?.d ?? 0) * SLOT_TILE), 6);
  });

  it('goes round the ten forms in order', () => {
    const wide = solidSlots(0, 40000, 18000, 800, false);
    expect(wide.map((s) => s.id)).toEqual(wide.map((s) => SOLID_IDS[s.index % 10]));
  });

  it('takes the side opposite the nearest formula, so a formula and a solid never share a lane', () => {
    // The formulas stand every 700 px from 360 under the top, the first on the start side, then alternating.
    expect(oppositeSide(100 + 360, 100)).toBe('end');
    expect(oppositeSide(100 + 360 + 700, 100)).toBe('start');
    expect(oppositeSide(100 + 360 + 1400, 100)).toBe('end');
    expect(oppositeSide(100 + 360 + 400, 100)).toBe('start');
    for (const s of solidSlots(100, 30000, 6000, 800, false)) {
      const nearest = Math.max(0, Math.round((s.y + s.h / 2 - 100 - 360) / 700));
      expect(s.side).toBe(nearest % 2 === 0 ? 'end' : 'start');
    }
  });

  it('keeps an index’s side and form as the window slides', () => {
    const a = solidSlots(100, 30000, 3000, 800, false).find((s) => s.index === 2);
    const b = solidSlots(100, 30000, 3500, 800, false).find((s) => s.index === 2);
    expect(a).toBeDefined();
    expect(b).toEqual(a);
  });

  it(`has at most ${MAX_LIVE} in the window, the nearest the viewport's middle`, () => {
    const tall = solidSlots(0, 60000, 20000, 3000, false);
    expect(tall.length).toBeLessThanOrEqual(MAX_LIVE);
    const mid = 20000 + 1500;
    const nearest = [...tall].sort((x, y) => Math.abs(x.y - mid) - Math.abs(y.y - mid))[0];
    expect(nearest).toBeDefined();
    expect(solidSlots(0, 60000, 20000, 800, false).length).toBeLessThanOrEqual(MAX_LIVE);
  });

  it('puts one on a phone every 4000 px', () => {
    const phone = solidSlots(100, 30000, 0, 844, true);
    expect(PHONE_STEP).toBe(2 * SOLID_STEP);
    for (let i = 1; i < phone.length; i += 1) expect((phone[i]?.y ?? 0) - (phone[i - 1]?.y ?? 0)).toBe(PHONE_STEP);
    expect(phone.length).toBeLessThanOrEqual(2);
  });

  it('makes none where the column is empty or the viewport has no height', () => {
    expect(solidSlots(100, 100, 0, 800, false)).toEqual([]);
    expect(solidSlots(100, 5000, 0, 0, false)).toEqual([]);
    expect(diameter(800, true)).toBeGreaterThan(diameter(800, false));
  });
});

describe('the trackball', () => {
  it('turns a held solid with the pointer: a drag to the right brings its front toward the right', () => {
    const b = createBody(0, 0);
    b.q.set(quat());
    grab(b, 500, 400, 0);
    dragTo(b, 530, 400, 0.016, 500, 400, 100);
    const m = matrixOf(b.q, new Float64Array(9));
    // The point that faced the viewer, (0, 0, 1), has moved along +x and stayed in front.
    expect(m[2]).toBeGreaterThan(0.2);
    expect(Math.abs(m[5] as number)).toBeLessThan(1e-9);
    expect(m[8]).toBeGreaterThan(0.9);
  });

  it('keeps the point under the pointer under it (the arcball): a drag down tips the front downward', () => {
    const b = createBody(0, 0);
    b.q.set(quat());
    grab(b, 500, 400, 0);
    dragTo(b, 500, 440, 0.016, 500, 400, 100);
    const m = matrixOf(b.q, new Float64Array(9));
    expect(m[5]).toBeGreaterThan(0.2);
    expect(Math.abs(m[2] as number)).toBeLessThan(1e-9);
  });

  it('turns nothing when the pointer has not grabbed or the solid has no radius', () => {
    const b = createBody(0, 0);
    const before = Array.from(b.q);
    dragTo(b, 530, 400, 0.016, 500, 400, 100);
    grab(b, 500, 400, 0);
    dragTo(b, 530, 400, 0.016, 500, 400, 0);
    expect(Array.from(b.q)).toEqual(before);
  });

  it('does not turn by the idle clock while it is held', () => {
    const b = createBody(1, 0);
    const before = Array.from(b.q);
    grab(b, 0, 0, 0);
    expect(step(b, 1 / 60, 1, 50, 50)).toBe(false);
    expect(Array.from(b.q)).toEqual(before);
  });
});

describe('the idle turn', () => {
  it(`is ${IDLE_DEG_PER_S}° a second of the ambient clock, about a tilted axis`, () => {
    const b = createBody(0, 0);
    expect(Math.abs(b.axis[0] as number)).toBeGreaterThan(0.05);
    expect(Math.hypot(b.axis[0] as number, b.axis[1] as number, b.axis[2] as number)).toBeCloseTo(1, 9);
    const start = Float64Array.from(b.q);
    for (let i = 0; i < 100; i += 1) step(b, 0.016, 0.01, 50, 50);
    // One second of the ambient clock: the relative rotation is 12°.
    const rel = quat();
    const inv = Float64Array.from([
      start[0] as number,
      -(start[1] as number),
      -(start[2] as number),
      -(start[3] as number),
    ]);
    // rel = q · start⁻¹ (a view-space turn)
    const q = b.q;
    rel[0] =
      (q[0] as number) * (inv[0] as number) -
      (q[1] as number) * (inv[1] as number) -
      (q[2] as number) * (inv[2] as number) -
      (q[3] as number) * (inv[3] as number);
    rel[1] =
      (q[0] as number) * (inv[1] as number) +
      (q[1] as number) * (inv[0] as number) +
      (q[2] as number) * (inv[3] as number) -
      (q[3] as number) * (inv[2] as number);
    rel[2] =
      (q[0] as number) * (inv[2] as number) -
      (q[1] as number) * (inv[3] as number) +
      (q[2] as number) * (inv[0] as number) +
      (q[3] as number) * (inv[1] as number);
    rel[3] =
      (q[0] as number) * (inv[3] as number) +
      (q[1] as number) * (inv[2] as number) -
      (q[2] as number) * (inv[1] as number) +
      (q[3] as number) * (inv[0] as number);
    expect(angleOf(rel)).toBeCloseTo(IDLE_DEG_PER_S, 1);
  });

  it('stands still when the ambient clock does not advance', () => {
    const b = createBody(3, 0);
    const before = Array.from(b.q);
    for (let i = 0; i < 50; i += 1) expect(step(b, 0.016, 0, 50, 50)).toBe(false);
    expect(Array.from(b.q)).toEqual(before);
  });
});

describe('a throw', () => {
  /** Hold the solid, drag it fast to the right and let go while still moving. */
  function thrown(): ReturnType<typeof createBody> {
    const b = createBody(0, 0);
    b.q.set(quat());
    grab(b, 500, 400, 0);
    for (let i = 1; i <= 6; i += 1) dragTo(b, 500 + 12 * i, 400, 0.016 * i, 500, 400, 100);
    release(b, 0.016 * 6 + 0.01);
    return b;
  }

  it('gives the release velocity to a spin and a slide', () => {
    const b = thrown();
    expect(b.held).toBe(false);
    expect(extraSpin(b)).toBeGreaterThan(100);
    expect(extraSpin(b)).toBeLessThanOrEqual(MAX_SPIN + 1e-9);
    expect(b.vx).toBeGreaterThan(50);
  });

  it('throws nothing when the pointer had stopped before it let go', () => {
    const b = createBody(0, 0);
    grab(b, 500, 400, 0);
    for (let i = 1; i <= 6; i += 1) dragTo(b, 500 + 12 * i, 400, 0.016 * i, 500, 400, 100);
    release(b, 1);
    expect(extraSpin(b)).toBe(0);
    expect(b.vx).toBe(0);
    expect(b.vy).toBe(0);
  });

  it(`decays at ${DAMPING} a second and settles to the idle turn, then stops asking for frames`, () => {
    const b = thrown();
    const first = extraSpin(b);
    step(b, 1, 0, 1000, 1000);
    // One second of damping: the spin keeps exp(−1.6) of itself (before the settle snap).
    expect(extraSpin(b)).toBeCloseTo(first * Math.exp(-DAMPING), 3);
    let frames = 0;
    while (step(b, 1 / 60, 0, 1000, 1000) && frames < 60 * 30) frames += 1;
    expect(frames).toBeLessThan(60 * 12);
    expect(extraSpin(b)).toBe(0);
    expect(b.vx).toBe(0);
    // Settled, only the idle turn is left: 12° a second.
    const before = Float64Array.from(b.q);
    expect(step(b, 1, 1, 1000, 1000)).toBe(false);
    let dot = 0;
    for (let i = 0; i < 4; i += 1) dot += (before[i] as number) * (b.q[i] as number);
    expect((2 * Math.acos(Math.min(1, Math.abs(dot)))) / DEG).toBeCloseTo(IDLE_DEG_PER_S, 1);
  });

  it('caps a violent throw', () => {
    const b = createBody(0, 0);
    grab(b, 500, 400, 0);
    dragTo(b, 700, 400, 0.005, 500, 400, 100);
    release(b, 0.006);
    expect(extraSpin(b)).toBeLessThanOrEqual(MAX_SPIN + 1e-9);
    expect(Math.hypot(b.vx, b.vy)).toBeLessThanOrEqual(900 + 1e-9);
  });

  it('turns by the idle clock and the throw together', () => {
    const b = thrown();
    const spin = extraSpin(b);
    step(b, 0.1, 0.1, 1000, 1000);
    expect(extraSpin(b)).toBeLessThan(spin);
    expect(extraSpin(b)).toBeGreaterThan(0);
  });
});

describe('the rebound', () => {
  it('flips and weakens the velocity off an edge and keeps the position inside', () => {
    const [p, v] = slide(48, 300, 0.1, 50);
    expect(p).toBeLessThanOrEqual(50);
    expect(p).toBeCloseTo(22, 9);
    expect(v).toBeLessThan(0);
    expect(Math.abs(v)).toBeLessThan(300 * REBOUND + 1e-9);
    const [p2, v2] = slide(-48, -300, 0.1, 50);
    expect(p2).toBeGreaterThanOrEqual(-50);
    expect(v2).toBeGreaterThan(0);
  });

  it('never lets a hard throw carry a solid out of its slot, however long it travels', () => {
    const b = createBody(2, 0);
    const tile = 300;
    const d = 200;
    const max = room(tile, d);
    expect(max).toBe(50);
    b.vx = 900;
    b.vy = -700;
    let bounced = false;
    let lastVx = b.vx;
    for (let i = 0; i < 60 * 8; i += 1) {
      step(b, 1 / 60, 0, max, max);
      expect(Math.abs(b.ox)).toBeLessThanOrEqual(max + 1e-9);
      expect(Math.abs(b.oy)).toBeLessThanOrEqual(max + 1e-9);
      if (Math.sign(b.vx) !== Math.sign(lastVx) && b.vx !== 0) bounced = true;
      lastVx = b.vx;
    }
    expect(bounced).toBe(true);
    // It came to rest inside the slot.
    expect(b.vx).toBe(0);
    expect(b.vy).toBe(0);
  });

  it('has no room to move in a tile no larger than the solid', () => {
    expect(room(200, 200)).toBe(0);
    expect(room(100, 200)).toBe(0);
    const b = createBody(0, 0);
    b.vx = 500;
    step(b, 0.1, 0, 0, 0);
    expect(Math.abs(b.ox)).toBe(0);
  });
});

describe('the tile that faces the camera', () => {
  const vp = (scrollY: number): Viewport => ({ ...desktop, scrollY });

  /** The 2D linear part of a `matrix3d(...)` string: the images of the tile's x axis and y axis. */
  function axes(matrix: string): { x: [number, number]; y: [number, number] } {
    const n = matrix
      .replace(/^matrix3d\(|\)$/g, '')
      .split(',')
      .map(Number);
    return { x: [n[0] as number, n[1] as number], y: [n[4] as number, n[5] as number] };
  }

  for (const scrollY of [0, 2500, 9000]) {
    for (const y of [350, 500, 700]) {
      it(`is square on the screen at scroll ${scrollY}, ${y} px down the viewport`, () => {
        const v = vp(scrollY);
        const cam: Camera = geometry.camera(v, 1);
        const w = 276;
        const pose = tilePose(geometry, cam, v, 400, scrollY + y, w, 88);
        const m = geometry.planeMatrix(pose.rect, { lift: pose.lift, stand: pose.stand, yaw: 0, raise: 0 }, cam, v);
        const a = axes(m);
        const lx = Math.hypot(...a.x);
        const ly = Math.hypot(...a.y);
        // The tile is not sheared (its axes are at right angles) and is not foreshortened beyond a few per cent.
        expect(Math.abs(a.x[0] * a.y[0] + a.x[1] * a.y[1]) / (lx * ly)).toBeLessThan(0.08);
        expect(Math.abs(lx - ly) / lx).toBeLessThan(0.12);
      });
    }
  }

  it('lies flat when the camera looks straight down, and stands up as it settles', () => {
    const v = vp(3000);
    // A row where the read part lies back as a floor, above the reading window (which already faces the camera).
    const yc = 3000 + 400 - Math.round((READ_HALF + READ_TAPER) * v.h);
    const flat = tilePose(geometry, geometry.camera(v, 0), v, 400, yc, 276, 88);
    expect(flat.stand).toBeCloseTo(0, 6);
    expect(flat.lift).toBeCloseTo(88, 6);
    const settled = tilePose(geometry, geometry.camera(v, 1), v, 400, yc, 276, 88);
    expect(settled.stand).toBeGreaterThan(0.2);
    expect(settled.stand).toBeLessThan(Math.PI / 2);
    // Its middle is the float above the sheet and over the row.
    expect(settled.lift + (276 / 2) * settled.sin).toBeCloseTo(88, 6);
    expect(settled.rect.y + settled.rect.h - (276 / 2) * settled.cos).toBeCloseTo(yc, 6);
    expect(settled.rect.x + settled.rect.w / 2).toBe(400);
  });
});

describe('drawing a mesh', () => {
  it('sorts the edges farthest first and keeps every vertex near the ball', () => {
    for (const id of SOLID_IDS) {
      const mesh = meshFor(id);
      const out = makeProjected(mesh);
      const body = createBody(0, 0);
      turn(body, 20, 35, 5);
      projectMesh(mesh, body.q, 150, 150, 80, 1200, out);
      for (let i = 1; i < out.order.length; i += 1) {
        expect(out.keys[out.order[i - 1] as number] as number).toBeLessThanOrEqual(
          out.keys[out.order[i] as number] as number,
        );
      }
      for (let i = 0; i < mesh.vertexCount; i += 1) {
        const x = out.xyz[3 * i] as number;
        const y = out.xyz[3 * i + 1] as number;
        expect(Math.hypot(x - 150, y - 150)).toBeLessThan(80 * 1.2);
      }
    }
  });

  it('draws a nearer vertex larger than a far one (the local perspective)', () => {
    const mesh = meshFor('tesseract');
    const out = makeProjected(mesh);
    projectMesh(mesh, quat(), 0, 0, 100, 600, out);
    // At identity z is the vertex's own z: the near cube (z = +1 · 0.577) is spread wider than the far one.
    const spread = (z: number): number => {
      let m = 0;
      for (let i = 0; i < mesh.vertexCount; i += 1)
        if (Math.abs((out.xyz[3 * i + 2] as number) - z) < 1e-6) m = Math.max(m, Math.abs(out.xyz[3 * i] as number));
      return m;
    };
    const zs = Array.from({ length: mesh.vertexCount }, (_, i) => out.xyz[3 * i + 2] as number);
    const near = Math.max(...zs);
    const far = Math.min(...zs);
    expect(spread(near)).toBeGreaterThan(spread(far));
  });
});

describe('the family', () => {
  afterEach(() => family.unmount());

  /** A canvas context that records its strokes, for a canvas plane the fake margin makes. */
  function recorder(): {
    g: Record<string, unknown>;
    strokes: Array<{ color: string; width: number; segments: number }>;
  } {
    const strokes: Array<{ color: string; width: number; segments: number }> = [];
    let segments = 0;
    const g: Record<string, unknown> = {
      strokeStyle: '',
      lineWidth: 0,
      clearRect() {},
      beginPath() {
        segments = 0;
      },
      moveTo() {},
      lineTo() {
        segments += 1;
      },
      stroke() {
        strokes.push({ color: String(g.strokeStyle), width: Number(g.lineWidth), segments });
      },
    };
    return { g, strokes };
  }

  function mounted(grant?: FakeOptions['grant']) {
    const made = fakeContext(grant ? { grant } : {});
    const rec = recorder();
    const plane = made.ctx.plane;
    const hits: Array<{ id: string; cursor: string }> = [];
    made.ctx.plane = (spec) => {
      const p: DrawingPlane = plane(spec);
      if (spec.kind === 'canvas') (p as { ctx2d: unknown }).ctx2d = rec.g;
      return p;
    };
    made.ctx.hit = {
      add(region) {
        hits.push({ id: region.id, cursor: region.cursor });
        return () => undefined;
      },
    };
    family.mount(made.ctx);
    return { ...made, rec, hits };
  }

  const ink = { text: 'ink', muted: 'muted', border: '', bg: '', subtle: '', sans: '', mono: '' };

  it('asks the margin for a slot per solid below the formulas, alternating sides, the head larger', () => {
    const { made, hits } = (() => {
      const m = mounted();
      family.frame(frame({ tier: 2, ink }));
      return { made: m.made, hits: m.hits };
    })();
    expect(made.requests.length).toBeGreaterThan(0);
    expect(made.requests.every((r) => r.family === 'solids' && r.priority === PRIORITY && r.priority < 30)).toBe(true);
    const head = made.requests[0];
    expect(head?.y).toBe(100 + HEAD_OFFSET);
    expect(head?.w).toBeCloseTo(SOLID_SIZE * 800 * HEAD_SCALE * SLOT_TILE, 6);
    expect(head?.h).toBeCloseTo((head?.w ?? 0) + LABEL_H, 6);
    expect(head?.side).toBe(oppositeSide((head?.y ?? 0) + (head?.h ?? 0) / 2, 100));
    expect(hits.map((h) => h.cursor)).toEqual(hits.map(() => 'grab'));
    expect(hits.length).toBeGreaterThan(0);
  });

  it('draws a billboard tile in the margin layer and its sheet marks in the under layer', () => {
    const { made, rec } = mounted();
    family.frame(frame({ tier: 2, ink, ambient: true, time: 1 }));
    const layers = made.planes.map((p) => `${p.spec.layer}:${p.spec.kind}`);
    expect(layers).toContain('under:svg');
    expect(layers).toContain('margin:canvas');
    // Every edge is stroked once: the far ones in the muted ink, the near ones in the ink, 1 px.
    const mesh = meshFor('torus');
    const colors = rec.strokes.map((s) => s.color);
    expect(colors.slice(0, 2)).toEqual(['muted', 'ink']);
    expect(rec.strokes[0]?.segments).toBeGreaterThan(0);
    expect((rec.strokes[0]?.segments ?? 0) + (rec.strokes[1]?.segments ?? 0)).toBe(mesh.edgeCount);
    expect(rec.strokes.every((s) => s.width > 0)).toBe(true);
  });

  it('names each solid with a dimension on the sheet, from the page’s labels and numbers', () => {
    const { made } = (() => {
      const m = fakeContext({ labels: { 'solids-torus': 'Torus' }, format: (n) => `#${n}` });
      family.mount(m.ctx);
      family.frame(frame({ tier: 2, ink }));
      return { made: m.made };
    })();
    const sheet = made.planes.find((p) => p.spec.layer === 'under');
    const text = sheet?.svg.children
      .filter((c) => c.localName === 'text')
      .map((c) => c.childNodes.map((n) => (n as { textContent: string }).textContent).join(''));
    expect(text).toEqual(['Torus', 'R #1 · r #0.4']);
  });

  it('draws nothing where the margin has no room, and nothing where the lane is narrower than the smallest solid', () => {
    mounted(() => null);
    family.frame(frame({ tier: 2, ink }));
    family.unmount();
    const narrow = mounted((req) => ({ side: 'start', rect: { x: 100, y: req.y, w: 60, h: req.h } }));
    family.frame(frame({ tier: 2, ink }));
    expect(narrow.made.planes.filter((p) => p.spec.layer === 'margin')).toHaveLength(0);
  });

  it('releases what leaves the window and removes everything on unmount', () => {
    const { made } = mounted();
    family.frame(frame({ tier: 2, ink }));
    const first = made.planes.length;
    expect(first).toBeGreaterThan(0);
    family.frame(frame({ tier: 2, ink, vp: { ...desktop, scrollY: 9000 } }));
    expect(made.planes.some((p) => p.removed)).toBe(true);
    family.unmount();
    expect(made.planes.every((p) => p.removed)).toBe(true);
    expect(made.slots.every((s) => s.released)).toBe(true);
  });

  it('asks for no further frame at rest, and turns only on the ambient clock', () => {
    const { rec } = mounted();
    expect(family.frame(frame({ tier: 2, ink, time: 0, ambient: true }))).toBe(false);
    const strokes = rec.strokes.length;
    // Nothing changed and the clock did not move: nothing is drawn.
    expect(family.frame(frame({ tier: 2, ink, time: 0, ambient: true }))).toBe(false);
    expect(rec.strokes.length).toBe(strokes);
    // The clock moved: redrawn.
    family.frame(frame({ tier: 2, ink, time: 0.5, ambient: true }));
    expect(rec.strokes.length).toBeGreaterThan(strokes);
    // The clock is frozen (ambient off): the same clock value turns nothing.
    const after = rec.strokes.length;
    family.frame(frame({ tier: 2, ink, time: 5, ambient: false }));
    expect(rec.strokes.length).toBe(after);
  });

  it('is an ambient family that a phone (tier 1) keeps and a weak desktop does not', () => {
    expect(family.id).toBe('solids');
    expect(family.minTier).toBe(1);
    const weak = mounted();
    family.frame(frame({ tier: 1, ink }));
    expect(weak.made.requests).toHaveLength(0);
    family.frame(frame({ tier: 1, ink, vp: phoneVp }));
    expect(weak.made.requests.length).toBeGreaterThan(0);
  });

  it('wants the ambient clock only while a solid is drawn on the screen (nothing pending at rest elsewhere)', () => {
    // Unmounted, or mounted before any frame: no solid, no ambient.
    expect(family.ambient).toBe(false);
    const { made } = mounted();
    expect(family.ambient).toBe(false);
    family.frame(frame({ tier: 2, ink }));
    expect(made.planes.some((p) => p.spec.layer === 'margin')).toBe(true);
    expect(family.ambient).toBe(true);
    // Scrolled on past the window: every solid is let go, and the clock is handed back.
    family.frame(frame({ tier: 2, ink, vp: { ...desktop, scrollY: 9000 } }));
    expect(family.ambient).toBe(false);
    family.unmount();
    // A window whose solids get no room draws none and wants nothing.
    mounted(() => null);
    family.frame(frame({ tier: 2, ink }));
    expect(family.ambient).toBe(false);
  });

  it('does not draw a solid that is in the window but off the screen, and wants no clock for it', () => {
    const { made, rec } = mounted();
    // Still in the window (ABOVE · H over the viewport) but scrolled out of view above it.
    const vp = { ...desktop, scrollY: 1300 };
    family.frame(frame({ tier: 2, ink, vp, time: 0, ambient: true }));
    const head = made.planes.find((p) => p.spec.layer === 'margin');
    expect(head).toBeDefined();
    const strokes = rec.strokes.length;
    family.frame(frame({ tier: 2, ink, vp, time: 2, ambient: true }));
    expect(rec.strokes.length).toBe(strokes);
    expect(family.ambient).toBe(false);
  });

  it('looks for other room when its slot meets chrome on the screen, and draws nothing while there is none', () => {
    // A tall box over the screen's right-hand part (the margin column) closes the end lane; then one over the whole width.
    const g = globalThis as { document?: unknown };
    const saved = g.document;
    const box = { left: 760, right: 1280, top: 0, bottom: 800, width: 520, height: 800 };
    g.document = {
      querySelectorAll: (sel: string) => (sel === '.site-margin__group' ? [{ getBoundingClientRect: () => box }] : []),
    };
    try {
      const { made } = mounted();
      family.layout?.(frame({ tier: 2, ink }));
      family.frame(frame({ tier: 2, ink }));
      const tiles = made.planes.filter((p) => p.spec.layer === 'margin' && !p.removed);
      expect(tiles.length).toBeGreaterThan(0);
      // Every tile drawn stands in the start lane (x < 300), whichever side its solid asked for first.
      expect(tiles.every((p) => p.rect.x + p.rect.w <= 300)).toBe(true);
      expect(made.requests.some((r) => r.side === 'end')).toBe(true);
      // Every slot tried and refused was given back.
      expect(made.slots.filter((sl) => !sl.released).length).toBeLessThanOrEqual(tiles.length);
      family.unmount();
      box.left = 0;
      box.width = 1280;
      const blocked = mounted();
      family.layout?.(frame({ tier: 2, ink }));
      family.frame(frame({ tier: 2, ink }));
      expect(blocked.made.planes.filter((p) => p.spec.layer === 'margin')).toHaveLength(0);
      expect(family.ambient).toBe(false);
    } finally {
      g.document = saved;
    }
  });

  it('draws on a phone only where the lane has the room', () => {
    const wide = mounted((req) => ({ side: 'start', rect: { x: 0, y: req.y, w: Math.min(req.w, 300), h: req.h } }));
    family.frame(frame({ tier: 2, ink, vp: phoneVp }));
    expect(wide.made.planes.some((p) => p.spec.layer === 'margin')).toBe(true);
    family.unmount();
    const tight = mounted((req) => ({ side: 'start', rect: { x: 0, y: req.y, w: 24, h: req.h } }));
    family.frame(frame({ tier: 2, ink, vp: phoneVp }));
    expect(tight.made.planes.filter((p) => p.spec.layer === 'margin')).toHaveLength(0);
  });
});
