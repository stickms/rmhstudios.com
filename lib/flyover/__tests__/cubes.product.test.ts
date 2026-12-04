/**
 * The tumbling cubes (Sprint 16, 17): the roll state machine (inside the patch, never into an occupied cell, a quarter
 * turn about the leading bottom edge), the pause distribution, the knock (its shove and its two-roll cap), the seeding,
 * the cube's corners and hidden edges, the screen-to-tile map, the drawing on a recording context and the family's
 * lifecycle against a synthetic margin.
 */
import { afterEach, describe, expect, it } from 'vitest';
import { mulberry32 } from '@/lib/core/rng';
import { CUBE_KNOCK, CUBE_KNOCKS, CUBE_ODD, CUBE_PATCH, CUBE_PAUSE } from '../constants';
import {
  EDGES,
  KNOCK_RADIUS,
  ODD_FACTOR,
  ROLL_S,
  SHIFTS_H,
  candidateRows,
  centerOf,
  createPatch,
  cubeCorners,
  drawPatch,
  drawPause,
  family,
  ground,
  hashSeed,
  hoverIndex,
  invertQuad,
  knockPatch,
  leanPatch,
  patchTile,
  stepPatch,
  targetOf,
  view,
  visibleFaces,
  wanted,
  type Cube,
  type CubeContext,
  type Patch,
  type Quad,
} from '../families/cubes';
import type { HitRegion } from '../types';
import { flatGeometry } from '../geometry';
import { defaultGrant, desktop, fakeContext, frame } from './marks-fake';

afterEach(() => family.unmount());

const [COLS, ROWS] = CUBE_PATCH;

/** Every invariant of a patch: cubes inside, one cell each (two while rolling), the occupancy table in step with them. */
function check(patch: Patch): void {
  const seen = new Map<number, number>();
  patch.cubes.forEach((c, i) => {
    for (const cell of c.rolling ? [c, targetOf(c)] : [c]) {
      const inside = cell.x >= 0 && cell.y >= 0 && cell.x < patch.cols && cell.y < patch.rows;
      const at = cell.y * patch.cols + cell.x;
      // Plain conditions: this runs after every step of every seed.
      if (!inside) expect.fail(`cube ${i} left the patch at ${cell.x},${cell.y}`);
      if (seen.has(at)) expect.fail(`cell ${at} held by cubes ${seen.get(at)} and ${i}`);
      seen.set(at, i);
      if (patch.occ[at] !== i + 1) expect.fail(`occupancy of cell ${at} is ${patch.occ[at]}, not ${i + 1}`);
    }
  });
  expect(patch.occ.filter((n) => n !== 0)).toHaveLength(seen.size);
}

const snapshot = (patch: Patch): string =>
  JSON.stringify(patch.cubes.map((c) => [c.x, c.y, c.rolling, Math.round(c.p * 1000), Math.round(c.wait * 1000)]));

describe('the pause', () => {
  it('is uniform over the reference range: the mean of 10 000 draws is within 5 % of 1.5 s', () => {
    const rng = mulberry32(7);
    let sum = 0;
    let min = Infinity;
    let max = -Infinity;
    const n = 10000;
    for (let i = 0; i < n; i += 1) {
      const { base } = drawPause(rng);
      sum += base;
      min = Math.min(min, base);
      max = Math.max(max, base);
    }
    expect(Math.abs(sum / n - 1.5) / 1.5).toBeLessThan(0.05);
    expect(min).toBeGreaterThanOrEqual(CUBE_PAUSE[0]);
    expect(max).toBeLessThanOrEqual(CUBE_PAUSE[1]);
  });

  it('is odd 12 % of the time (± 1 %), an odd one lasting 2.5 times its draw', () => {
    const rng = mulberry32(11);
    let odd = 0;
    const n = 10000;
    for (let i = 0; i < n; i += 1) {
      const p = drawPause(rng);
      if (p.odd) odd += 1;
      expect(p.seconds).toBeCloseTo(p.odd ? p.base * ODD_FACTOR : p.base, 12);
    }
    expect(Math.abs(odd / n - CUBE_ODD)).toBeLessThan(0.01);
    expect(ODD_FACTOR).toBe(2.5);
  });
});

describe('the roll', () => {
  it('stays inside the patch and never meets another cube, over many seeds and 60 s each', { timeout: 60000 }, () => {
    for (let seed = 1; seed <= 20; seed += 1) {
      const patch = createPatch(seed * 7919);
      check(patch);
      let rolls = 0;
      let wasRolling = 0;
      for (let t = 0; t < 60; t += 1 / 30) {
        stepPatch(patch, 1 / 30, true);
        check(patch);
        const now = patch.cubes.filter((c) => c.rolling).length;
        if (now > wasRolling) rolls += now - wasRolling;
        wasRolling = now;
      }
      expect(rolls, `seed ${seed} rolled`).toBeGreaterThan(5);
    }
  });

  it('is a quarter turn over ROLL_S that lands one cell away', () => {
    const patch = createPatch(3, COLS, ROWS, 1);
    const c = patch.cubes[0] as Cube;
    const from = { x: c.x, y: c.y };
    c.wait = 0;
    stepPatch(patch, 0.001, true);
    expect(c.rolling).toBe(true);
    const to = targetOf(c);
    expect(Math.abs(to.x - from.x) + Math.abs(to.y - from.y)).toBe(1);
    stepPatch(patch, ROLL_S * 0.5, true);
    expect(c.rolling).toBe(true);
    stepPatch(patch, ROLL_S * 0.6, true);
    expect(c.rolling).toBe(false);
    expect({ x: c.x, y: c.y }).toEqual(to);
    expect(c.wait).toBeGreaterThanOrEqual(CUBE_PAUSE[0]);
    expect(c.wait).toBeLessThanOrEqual(CUBE_PAUSE[1] * ODD_FACTOR);
  });

  it('waits out its pause: no roll starts sooner than 0.6 s after the last one landed', () => {
    const patch = createPatch(21, COLS, ROWS, 1);
    const c = patch.cubes[0] as Cube;
    let landed: number | null = null;
    let t = 0;
    let wasRolling = c.rolling;
    const gaps: number[] = [];
    for (let i = 0; i < 30 * 120; i += 1) {
      stepPatch(patch, 1 / 30, true);
      t += 1 / 30;
      if (wasRolling && !c.rolling) landed = t;
      if (!wasRolling && c.rolling && landed !== null) gaps.push(t - landed);
      wasRolling = c.rolling;
    }
    expect(gaps.length).toBeGreaterThan(10);
    expect(Math.min(...gaps)).toBeGreaterThanOrEqual(CUBE_PAUSE[0] - 1 / 30);
  });

  it('does nothing without the ambient clock, and a blocked cube waits instead of rolling', () => {
    const patch = createPatch(5);
    const before = snapshot(patch);
    for (let i = 0; i < 300; i += 1) stepPatch(patch, 1 / 30, false);
    expect(snapshot(patch)).toBe(before);
    // A full patch has nowhere to roll: every cube keeps its cell.
    const full = createPatch(5, 3, 2, 6);
    for (let i = 0; i < 300; i += 1) stepPatch(full, 1 / 30, true);
    expect(full.cubes.every((c) => !c.rolling)).toBe(true);
    check(full);
  });

  it('is the same on every visit: one seed, one patch and one story; another seed, another patch', () => {
    const a = createPatch(hashSeed('/'));
    const b = createPatch(hashSeed('/'));
    const c = createPatch(hashSeed('/u/someone'));
    expect(snapshot(a)).toBe(snapshot(b));
    expect(snapshot(a)).not.toBe(snapshot(c));
    for (let i = 0; i < 900; i += 1) {
      stepPatch(a, 1 / 30, true);
      stepPatch(b, 1 / 30, true);
    }
    expect(snapshot(a)).toBe(snapshot(b));
    expect(a.cubes.length).toBe(Math.round(COLS * ROWS * 0.4));
  });
});

describe('the knock', () => {
  /** A patch with cubes at the given cells, all idle. */
  function arranged(cells: Array<[number, number]>, cols = COLS, rows = ROWS): Patch {
    const patch = createPatch(1, cols, rows, 0);
    for (const [x, y] of cells) {
      const base = createPatch(1, 1, 1, 1).cubes[0] as Cube;
      patch.cubes.push({ ...base, x, y, wait: 99 });
      patch.occ[y * cols + x] = patch.cubes.length;
    }
    return patch;
  }

  it('shoves each cube within two cells CUBE_KNOCK of a cell away from the pointer, and no other', () => {
    const patch = arranged([
      [0, 1],
      [2, 1],
      [4, 3],
    ]);
    // The pointer is on the middle of cell (1, 1): the first two are one cell from it, the third is 3.6 away.
    const knocked = knockPatch(patch, 1.5, 1.5);
    expect(knocked.sort()).toEqual([0, 1]);
    const [left, right, far] = patch.cubes as [Cube, Cube, Cube];
    expect(Math.hypot(left.kx, left.ky)).toBeCloseTo(CUBE_KNOCK, 9);
    expect(left.kx).toBeLessThan(0);
    expect(Math.hypot(right.kx, right.ky)).toBeCloseTo(CUBE_KNOCK, 9);
    expect(right.kx).toBeGreaterThan(0);
    expect(far.kx).toBe(0);
    expect(far.forced).toBe(false);
    expect(KNOCK_RADIUS).toBe(2);
  });

  it('rolls a cube at most CUBE_KNOCKS cells, away from the pointer along its longer axis, at once', () => {
    const patch = arranged([[1, 1]]);
    const c = patch.cubes[0] as Cube;
    knockPatch(patch, 0.5, 1.5);
    expect(c.rolling).toBe(true);
    expect({ dx: c.dx, dy: c.dy }).toEqual({ dx: 1, dy: 0 });
    // Ambient motion is off: the answer to the knock runs on anyway.
    for (let i = 0; i < 90; i += 1) stepPatch(patch, 1 / 30, false);
    expect(c.rolling).toBe(false);
    expect(c.x - 1).toBe(CUBE_KNOCKS);
    expect(c.y).toBe(1);
    expect(c.knocked).toBe(CUBE_KNOCKS);
    expect(c.forced).toBe(false);
    expect(c.kx).toBe(0);
    check(patch);
    // The pause that follows is a real one.
    expect(c.wait).toBeGreaterThanOrEqual(CUBE_PAUSE[0]);
  });

  it('stops at the patch edge and at another cube, and never starts a third roll', () => {
    const edge = arranged([[COLS - 2, 0]]);
    knockPatch(edge, COLS - 2 + 0.5 - 1, 0.5);
    for (let i = 0; i < 90; i += 1) stepPatch(edge, 1 / 30, false);
    expect((edge.cubes[0] as Cube).x).toBe(COLS - 1);
    expect((edge.cubes[0] as Cube).knocked).toBe(1);
    check(edge);
    // Two cubes in a row, the pointer behind them: the far one clears the way for the near one.
    const row = arranged([
      [1, 2],
      [2, 2],
    ]);
    knockPatch(row, 0.5, 2.5);
    for (let i = 0; i < 120; i += 1) {
      stepPatch(row, 1 / 30, false);
      check(row);
    }
    expect(row.cubes.map((c) => c.x)).toEqual([3, 4]);
    expect(row.cubes.every((c) => c.knocked <= CUBE_KNOCKS)).toBe(true);
  });

  it('lets a cube that is mid-roll land first, then answers the knock', () => {
    const patch = createPatch(9, COLS, ROWS, 1);
    const c = patch.cubes[0] as Cube;
    c.wait = 0;
    stepPatch(patch, 0.001, true);
    expect(c.rolling).toBe(true);
    const px = c.x + 0.5 - 1.2 * c.dx;
    const py = c.y + 0.5 - 1.2 * c.dy;
    knockPatch(patch, px, py);
    expect(c.forced).toBe(true);
    expect(c.queued).toBe(CUBE_KNOCKS);
    for (let i = 0; i < 150; i += 1) {
      stepPatch(patch, 1 / 30, false);
      check(patch);
    }
    expect(c.forced).toBe(false);
    expect(c.knocked).toBeLessThanOrEqual(CUBE_KNOCKS);
  });

  it('picks a direction when the pointer is exactly on the cube', () => {
    const patch = arranged([[2, 2]]);
    knockPatch(patch, 2.5, 2.5);
    const c = patch.cubes[0] as Cube;
    expect(Math.hypot(c.kx, c.ky)).toBeCloseTo(CUBE_KNOCK, 9);
    expect(Math.abs(c.qdx) + Math.abs(c.qdy)).toBe(1);
  });
});

describe('the hover', () => {
  it('lights the nearest cube within its radius, and leans it toward the pointer by CUBE_LEAN_DEG', () => {
    const patch = createPatch(1, COLS, ROWS, 0);
    const base = createPatch(1, 1, 1, 1).cubes[0] as Cube;
    patch.cubes.push({ ...base, x: 2, y: 2, wait: 99 });
    patch.occ[2 * COLS + 2] = 1;
    expect(hoverIndex(patch, 2.5, 2.5)).toBe(0);
    expect(hoverIndex(patch, 2.5, 2.9)).toBe(0);
    expect(hoverIndex(patch, 4.5, 4.5)).toBe(-1);
    // The lean eases in over about a tenth of a second, toward the pointer.
    let active = true;
    for (let i = 0; i < 30 && active; i += 1) active = leanPatch(patch, 0, 3.5, 2.5, 1 / 60);
    const c = patch.cubes[0] as Cube;
    expect(c.lean).toBe(1);
    expect(c.lx).toBeCloseTo(1, 9);
    const out = new Float64Array(24);
    cubeCorners(c, out);
    // The top (corners with z high) leans toward +x by tan(6°) of the cube's height.
    const rest = cubeCorners({ ...c, lean: 0 }, new Float64Array(24));
    const dx = (out[4 * 3] as number) - (rest[4 * 3] as number);
    expect(dx).toBeCloseTo(Math.sin((6 * Math.PI) / 180), 2);
    // Pointing away lets it stand up again.
    for (let i = 0; i < 30; i += 1) leanPatch(patch, -1, 0, 0, 1 / 60);
    expect(c.lean).toBe(0);
  });
});

describe('the cube', () => {
  it('at rest is a unit cube on its cell with three edges hidden', () => {
    const patch = createPatch(1, COLS, ROWS, 1);
    const c = patch.cubes[0] as Cube;
    const out = cubeCorners(c, new Float64Array(24));
    const xs = new Set<number>();
    for (let i = 0; i < 8; i += 1) {
      xs.add(out[i * 3] as number);
      expect([0, 1]).toContain(Math.round(out[i * 3 + 2] as number));
    }
    expect([...xs].sort()).toEqual([c.x, c.x + 1]);
    expect(EDGES).toHaveLength(12);
    const faces = visibleFaces(out);
    const hidden = EDGES.filter(([, , fa, fb]) => !((faces >> fa) & 1) && !((faces >> fb) & 1));
    expect(hidden).toHaveLength(3);
    expect([0, 1, 2, 3, 4, 5].filter((f) => (faces >> f) & 1)).toHaveLength(3);
  });

  it('at the end of a roll has the corners of the cube one cell on, turning about the leading bottom edge', () => {
    const patch = createPatch(1, COLS, ROWS, 1);
    const c = patch.cubes[0] as Cube;
    c.x = 1;
    c.y = 1;
    c.dx = 0;
    c.dy = 1;
    c.rolling = true;
    c.p = 0.5;
    const mid = cubeCorners(c, new Float64Array(24));
    // Half way through, the cube's lowest corner is on the pivot edge (z ≈ 0 along y = 2).
    let low = Infinity;
    for (let i = 0; i < 8; i += 1) low = Math.min(low, mid[i * 3 + 2] as number);
    expect(low).toBeGreaterThanOrEqual(-1e-9);
    c.p = 1;
    const end = cubeCorners(c, new Float64Array(24));
    const next = cubeCorners({ ...c, rolling: false, y: 2, p: 0 }, new Float64Array(24));
    const key = (a: Float64Array): string[] =>
      Array.from({ length: 8 }, (_, i) =>
        [0, 1, 2].map((k) => (a[i * 3 + k] as number).toFixed(6).replace('-0.000000', '0.000000')).join(','),
      ).sort();
    expect(key(end)).toEqual(key(next));
    // The centre is on the way: a cell's width at the end, never behind the start.
    expect(centerOf({ ...c, p: 0 }).y).toBeCloseTo(1.5, 9);
    expect(centerOf({ ...c, p: 1 }).y).toBeCloseTo(2.5, 9);
  });

  it('is seen in a tile that holds a whole patch and its reach', () => {
    const e = 20;
    const tile = patchTile(COLS, ROWS, e);
    for (const [gx, gy, z] of [
      [0, 0, 0],
      [COLS, ROWS, 1.4],
      [0, ROWS, 0],
      [COLS, 0, 1.4],
    ] as const) {
      const v = view(gx, gy, z);
      const px = tile.ox + v.x * e;
      const py = tile.oy + v.y * e;
      expect(px).toBeGreaterThan(0);
      expect(px).toBeLessThan(tile.w);
      expect(py).toBeGreaterThan(0);
      expect(py).toBeLessThan(tile.h);
    }
    // ground() undoes view() at the same height.
    const v = view(2.25, 1.5, 0.5);
    const g = ground(v.x, v.y, 0.5);
    expect(g.x).toBeCloseTo(2.25, 9);
    expect(g.y).toBeCloseTo(1.5, 9);
  });
});

describe('the screen and the tile', () => {
  it('maps a point of a plane seen in perspective back to the tile', () => {
    // A trapezoid: the far edge shorter than the near one.
    const q: Quad = [100, 100, 220, 100, 260, 200, 60, 200];
    for (const [u, v] of [
      [0, 0],
      [1, 0],
      [1, 1],
      [0, 1],
      [0.5, 0.5],
      [0.25, 0.8],
    ] as const) {
      // Forward map (Heckbert), then back.
      const [x0, y0, x1, y1, x2, y2, x3, y3] = q;
      const sx = x0 - x1 + x2 - x3;
      const sy = y0 - y1 + y2 - y3;
      const dx1 = x1 - x2;
      const dx2 = x3 - x2;
      const dy1 = y1 - y2;
      const dy2 = y3 - y2;
      const den = dx1 * dy2 - dx2 * dy1;
      const g = (sx * dy2 - dx2 * sy) / den;
      const h = (dx1 * sy - sx * dy1) / den;
      const w = g * u + h * v + 1;
      const x = ((x1 - x0 + g * x1) * u + (x3 - x0 + h * x3) * v + x0) / w;
      const y = ((y1 - y0 + g * y1) * u + (y3 - y0 + h * y3) * v + y0) / w;
      const back = invertQuad(q, x, y);
      expect(back?.u).toBeCloseTo(u, 6);
      expect(back?.v).toBeCloseTo(v, 6);
    }
  });

  it('maps a flat (affine) tile too, and gives null for a collapsed one', () => {
    const q: Quad = [10, 20, 110, 20, 110, 70, 10, 70];
    const back = invertQuad(q, 60, 45);
    expect(back?.u).toBeCloseTo(0.5, 9);
    expect(back?.v).toBeCloseTo(0.5, 9);
    expect(invertQuad([5, 5, 5, 5, 5, 5, 5, 5], 5, 5)).toBeNull();
  });
});

describe('the drawing', () => {
  class Rec implements CubeContext {
    strokes: Array<{ style: string; segments: number }> = [];
    cleared = 0;
    lineWidth = 0;
    strokeStyle: string | CanvasGradient | CanvasPattern = '';
    private open = 0;
    clearRect(): void {
      this.cleared += 1;
    }
    beginPath(): void {
      this.open = 0;
    }
    moveTo(): void {}
    lineTo(): void {
      this.open += 1;
    }
    stroke(): void {
      this.strokes.push({ style: String(this.strokeStyle), segments: this.open });
    }
  }
  const ink = { text: 'T', muted: 'M', border: 'B' };

  it('draws twelve edges per cube in at most four strokes: front muted, back in the rule colour', () => {
    const patch = createPatch(2);
    const g = new Rec();
    const tile = patchTile(COLS, ROWS, 20);
    const n = drawPatch(g, patch, tile, 20, ink, -1, false);
    expect(n).toBe(patch.cubes.length * 12);
    expect(g.cleared).toBe(1);
    expect(g.lineWidth).toBe(1);
    expect(g.strokes.length).toBeLessThanOrEqual(4);
    expect(g.strokes.map((s) => s.style).sort()).toEqual(['B', 'M']);
    expect(g.strokes.find((s) => s.style === 'B')?.segments).toBe(patch.cubes.length * 3);
    expect(g.strokes.find((s) => s.style === 'M')?.segments).toBe(patch.cubes.length * 9);
  });

  it('draws the lit cube in the text ink over muted back edges, and a far patch only in the rule colour', () => {
    const patch = createPatch(2);
    const g = new Rec();
    drawPatch(g, patch, patchTile(COLS, ROWS, 20), 20, ink, 0, false);
    expect(g.strokes.find((s) => s.style === 'T')?.segments).toBe(9);
    expect(g.strokes.filter((s) => s.style === 'M').reduce((m, s) => m + s.segments, 0)).toBe(
      (patch.cubes.length - 1) * 9 + 3,
    );
    const far = new Rec();
    drawPatch(far, patch, patchTile(COLS, ROWS, 20), 20, ink, 0, true);
    expect(new Set(far.strokes.map((s) => s.style))).toEqual(new Set(['B']));
  });
});

describe('where the patches go', () => {
  const strip = { top: 100, bottom: 20000 };
  it('puts one every 2.5 viewport heights, the one in three on the start side, at most three in the window', () => {
    const all = wanted(strip, 0, 800, 100);
    expect(all.length).toBeLessThanOrEqual(3);
    for (let y = 0; y < 15000; y += 500) {
      const list = wanted(strip, y, 800, 100);
      expect(list.length).toBeLessThanOrEqual(3);
      const ks = list.map((w) => w.k).sort((a, b) => a - b);
      ks.slice(1).forEach((k, i) => expect(k - (ks[i] as number)).toBe(1));
      for (const w of list) expect(w.side).toBe(w.k % 3 === 2 ? 'start' : 'end');
    }
    const a = wanted(strip, 4000, 800, 100).sort((p, q) => p.k - q.k);
    if (a.length > 1) expect((a[1] as { y: number }).y - (a[0] as { y: number }).y).toBe(2000);
    expect(wanted(strip, 0, 0, 100)).toEqual([]);
    // Past the end of the page there is none.
    expect(wanted({ top: 100, bottom: 600 }, 0, 800, 100)).toEqual([]);
  });
});

describe('the family', () => {
  const dt = 1 / 30;

  /** A fake context whose hit regions are recorded. */
  function setup(grant = defaultGrant) {
    const fake = fakeContext({ grant });
    const regions: HitRegion[] = [];
    const removed: string[] = [];
    (fake.ctx as { hit: unknown }).hit = {
      add(r: HitRegion) {
        regions.push(r);
        return () => removed.push(r.id);
      },
    };
    return { ...fake, regions, removed };
  }
  // Progress 0 is the flat page: every document point projects onto the screen where it lies.
  // The window is scrolled so that the first patch (at y = 800) is on the screen.
  const vp = { ...desktop, scrollY: 400 };
  const f = (over: Parameters<typeof frame>[0] = {}) =>
    frame({ tier: 2, dt, ambient: true, vp, cam: flatGeometry.camera(over.vp ?? vp, 0), ...over });

  it('is a tier 2 ambient family, registered as `cubes`', () => {
    expect(family.id).toBe('cubes');
    expect(family.minTier).toBe(2);
  });

  it('wants the ambient clock only while a patch is shown', () => {
    const { ctx } = setup();
    family.mount(ctx);
    family.frame(f());
    expect(family.ambient).toBe(true);
    const none = setup(() => null);
    family.unmount();
    family.mount(none.ctx);
    family.frame(f());
    expect(family.ambient).toBe(false);
    family.unmount();
    expect(family.ambient).toBe(false);
  });

  it('asks the margin for one canvas tile per patch at a low priority, and removes everything on unmount', () => {
    const { ctx, made, regions, removed } = setup();
    family.mount(ctx);
    family.frame(f());
    expect(made.requests.length).toBeGreaterThan(0);
    expect(made.requests.every((r) => r.family === 'cubes' && r.priority > 0 && r.priority < 30)).toBe(true);
    expect(made.planes.every((p) => p.spec.layer === 'margin' && p.spec.kind === 'canvas')).toBe(true);
    expect(made.planes.length).toBe(regions.length);
    expect(regions.every((r) => r.cursor === 'pointer')).toBe(true);
    // Settled: another frame asks for nothing and makes nothing.
    const planes = made.planes.length;
    const asked = made.requests.length;
    family.frame(f());
    expect(made.planes).toHaveLength(planes);
    expect(made.requests).toHaveLength(asked);
    family.unmount();
    expect(made.planes.every((p) => p.removed)).toBe(true);
    expect(made.slots.every((s) => s.released)).toBe(true);
    expect(removed.sort()).toEqual(regions.map((r) => r.id).sort());
  });

  it('draws nothing where the margin grants nothing and on a phone, and asks again when re-measured', () => {
    let allow = false;
    const { ctx, made } = setup((req) => (allow ? defaultGrant(req) : null));
    family.mount(ctx);
    family.frame(f());
    expect(made.planes).toHaveLength(0);
    allow = true;
    family.layout?.(f());
    family.frame(f());
    expect(made.planes.length).toBeGreaterThan(0);
    family.unmount();
    const phone = setup();
    family.mount(phone.ctx);
    family.frame(f({ vp: { w: 390, h: 844, dpr: 2, scrollY: 0, coarse: true, rtl: false, phone: true } }));
    expect(phone.made.planes).toHaveLength(0);
    expect(phone.made.requests).toHaveLength(0);
  });

  it('takes the other lane when its own is taken, and gives up when neither is', () => {
    const asked: string[] = [];
    const { ctx, made } = setup((req) => {
      asked.push(req.side);
      return req.side === 'either' ? defaultGrant(req) : null;
    });
    family.mount(ctx);
    family.frame(f());
    expect(asked.slice(0, 2)).toEqual(['end', 'either']);
    expect(made.planes.length).toBeGreaterThan(0);
  });

  it('asks again up and down the sheet when both lanes are taken at its row, nearest first, and keeps the row it got', () => {
    const rows: number[] = [];
    let blocked: number | null = null;
    const { ctx, made } = setup((req) => {
      rows.push(req.y);
      blocked ??= req.y;
      return req.y === blocked ? null : defaultGrant(req);
    });
    family.mount(ctx);
    family.frame(f());
    const wantedRow = blocked as unknown as number;
    // The wanted row on both sides, then the first shift up the sheet, which is granted.
    expect(rows.slice(0, 3)).toEqual([wantedRow, wantedRow, Math.round(wantedRow + (SHIFTS_H[1] as number) * vp.h)]);
    const plane = made.planes.find((pl) => pl.rect.y === Math.round(wantedRow + (SHIFTS_H[1] as number) * vp.h));
    expect(plane).toBeDefined();
    // Settled where it was granted: the next frame asks for nothing.
    const asked = made.requests.length;
    family.frame(f());
    expect(made.requests).toHaveLength(asked);
  });

  it('keeps every candidate row on the strip, the wanted one first, the shifts under half the spacing', () => {
    expect(candidateRows(1000, 140, 800, 0, 5000)).toEqual([1000, 720, 1280, 440, 1560]);
    // Near the strip's top and bottom the shifts that leave it are skipped (the wanted row is always asked).
    expect(candidateRows(100, 140, 800, 50, 5000)).toEqual([100, 380, 660]);
    expect(candidateRows(4800, 140, 800, 0, 5000)).toEqual([4800, 4520, 4240]);
    expect(Math.max(...SHIFTS_H.map(Math.abs)) * 2).toBeLessThan(2.5);
  });

  it('claims a press inside a patch (the page never sees it) and knocks the cubes, but not one outside', () => {
    const { ctx, made, regions } = setup();
    family.mount(ctx);
    family.frame(f());
    const region = regions[0] as HitRegion;
    const plane = made.planes[0];
    expect(plane).toBeDefined();
    // The tile lies flat at progress 1 of the flat geometry: its rectangle is the screen's.
    const r = (plane as { rect: { x: number; y: number; w: number; h: number } }).rect;
    const inside = { x: r.x + r.w / 2, y: r.y + r.h / 2 - vp.scrollY };
    // The flat page: a document point is a viewport point shifted by the scroll.
    expect(region.contains(inside.x, inside.y)).toBe(true);
    expect(region.contains(r.x - 400, r.y - 400 - vp.scrollY)).toBe(false);
    const down = { clientX: inside.x, clientY: inside.y } as PointerEvent;
    expect(region.onDown?.(down)).toBe(true);
    expect(region.onDown?.({ clientX: -9999, clientY: -9999 } as PointerEvent)).toBe(false);
    // The knock keeps frames coming while its cubes answer it.
    expect(family.frame(f({ ambient: false }))).toBe(true);
    let more = true;
    for (let i = 0; i < 90 && more; i += 1) more = family.frame(f({ ambient: false }));
    expect(more).toBe(false);
  });

  it('stands still, and asks for no more frames, when ambient motion is off', () => {
    const { ctx } = setup();
    family.mount(ctx);
    expect(family.frame(f())).toBe(false);
    for (let i = 0; i < 20; i += 1) expect(family.frame(f({ ambient: false }))).toBe(false);
  });
});
