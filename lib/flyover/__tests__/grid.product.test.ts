/// <reference types="node" />
/**
 * The grid floor (Sprint 16, 05; REF-F16, F17; V-17): major and minor placement for the three strip widths, the
 * spacing cull, ink steps by distance, the pool's extent, and the family on synthetic planes (hairlines, caps, redraws).
 */
import { describe, expect, it } from 'vitest';
import { GRID_MAJORS, GRID_MINORS, GRID_MIN_SPACING, INK_FAR, INK_NEAR, SEGMENTS } from '../constants';
import { createGrid } from '../families/grid';
import {
  cellSize,
  fogDistance,
  gridPaths,
  halfReach,
  inPool,
  inkStep,
  poolFocus,
  poolRange,
  spacingVisible,
  tileHeight,
  tileRows,
  type GridSpec,
} from '../families/floor-math';
import { desktop, frame, makeCtx, type FakeNode } from './floor-fakes';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const verticals = (d: string): number[] =>
  [...d.matchAll(/M(-?[\d.]+) 0V/g)].map((m) => Number(m[1])).sort((a, b) => a - b);
const horizontals = (d: string): number[] =>
  [...d.matchAll(/M0 (-?[\d.]+)H/g)].map((m) => Number(m[1])).sort((a, b) => a - b);

function spec(over: Partial<GridSpec> & { stripW: number }): GridSpec {
  const { stripW, ...rest } = over;
  const cell = stripW / GRID_MAJORS;
  // A tile exactly as wide as the strip, whose left edge is the strip's.
  return {
    x: 100,
    y: 400,
    w: stripW,
    h: 60,
    originX: 100,
    originY: 0,
    cell,
    pool: false,
    step: 0,
    minorCols: true,
    minorRows: true,
    ...rest,
  };
}

describe('major and minor placement', () => {
  for (const stripW of [343, 640, 1152]) {
    it(`strip ${stripW}: ${GRID_MAJORS} majors across the width, ${GRID_MINORS} minors to a major`, () => {
      const s = spec({ stripW });
      const p = gridPaths(s);
      const cell = stripW / GRID_MAJORS;
      const majors = verticals(p.major);
      // Lines at 0, cell, 2·cell … 6·cell (both strip edges), so GRID_MAJORS + 1 inclusive of the right edge.
      expect(majors).toHaveLength(GRID_MAJORS + 1);
      majors.forEach((x, i) => expect(x).toBeCloseTo(i * cell, 0));
      // Nine minors between each pair of majors.
      const minors = verticals(p.minor);
      expect(minors).toHaveLength(GRID_MAJORS * (GRID_MINORS - 1));
      const between = minors.filter((x) => x > majors[0]! + 0.5 && x < majors[1]! - 0.5);
      expect(between).toHaveLength(GRID_MINORS - 1);
      between.forEach((x, i) => expect(x).toBeCloseTo(((i + 1) * cell) / GRID_MINORS, 0));
    });

    it(`strip ${stripW}: rows sit on fixed document rows from the strip's top`, () => {
      const cell = stripW / GRID_MAJORS;
      const p = gridPaths(spec({ stripW, y: 0, h: cell * 2 + 1 }));
      const rows = horizontals(p.major);
      expect(rows).toHaveLength(3);
      expect(rows[1]).toBeCloseTo(cell, 0);
    });
  }

  it('puts diagonals through the major crossings', () => {
    const s = spec({ stripW: 640, y: 0, h: 107 });
    const d = gridPaths(s).diag;
    // The strip's top-left crossing is (100, 0): a +1 diagonal starts at tile-local x = 0 at y = 0.
    expect(d).toContain('M0 0L');
    expect(d.match(/M/g)!.length).toBeGreaterThan(6);
  });

  it('extends past the document width: a tile wider than the strip still carries the lattice (V-17)', () => {
    const wide = gridPaths(spec({ stripW: 640, x: -1000, w: 3000 }));
    const xs = verticals(wide.major);
    expect(xs.length).toBeGreaterThan(20);
    const gaps = xs.slice(1).map((x, i) => x - xs[i]!);
    gaps.forEach((g) => expect(g).toBeCloseTo(640 / GRID_MAJORS, 0));
  });
});

describe('the spacing cull', () => {
  it('drops minors whose projected spacing falls under GRID_MIN_SPACING, keeps majors', () => {
    expect(spacingVisible(10, 0.6)).toBe(true);
    expect(spacingVisible(10, 0.59)).toBe(false);
    expect(spacingVisible(GRID_MIN_SPACING, 1)).toBe(true);
    const p = gridPaths(spec({ stripW: 640, minorCols: false, minorRows: false }));
    expect(p.minor).toBe('');
    expect(verticals(p.major)).toHaveLength(GRID_MAJORS + 1);
  });
});

describe('ink steps by distance', () => {
  it('is 0 inside INK_NEAR, 1 from INK_NEAR, 2 from INK_FAR', () => {
    expect(inkStep(0)).toBe(0);
    expect(inkStep(INK_NEAR - 0.01)).toBe(0);
    expect(inkStep(INK_NEAR)).toBe(1);
    expect(inkStep(INK_FAR - 0.01)).toBe(1);
    expect(inkStep(INK_FAR)).toBe(2);
    expect(inkStep(40)).toBe(2);
  });

  it("lays the reference fog over the window: the window's far end is INK_FAR", () => {
    expect(fogDistance(0, 800)).toBe(0);
    expect(fogDistance(4 * 800, 800)).toBeCloseTo(INK_FAR, 5);
    expect(inkStep(fogDistance(1 * 800, 800))).toBe(0);
    expect(inkStep(fogDistance(3.6 * 800, 800))).toBe(1);
  });

  it('colours the classes by step: majors muted, then border; far keeps only majors; the pool is the ink', () => {
    const near = gridPaths(spec({ stripW: 640, step: 0 }));
    const mid = gridPaths(spec({ stripW: 640, step: 1 }));
    const far = gridPaths(spec({ stripW: 640, step: 2 }));
    expect(near.major).not.toBe('');
    expect(near.majorFar).toBe('');
    expect(mid.major).toBe('');
    expect(mid.majorFar).not.toBe('');
    expect(mid.minor).not.toBe('');
    expect(far.minor).toBe('');
    expect(far.diag).toBe('');
    expect(far.majorFar).not.toBe('');
    const pool = gridPaths(spec({ stripW: 640, pool: true }));
    expect(pool.poolMajor).not.toBe('');
    expect(pool.poolMinor).not.toBe('');
    expect(pool.major).toBe('');
    expect(pool.minor).toBe('');
  });
});

describe('the pool', () => {
  it('spans ±0.35 H of the focus row', () => {
    expect(poolRange(1000, 800)).toEqual({ top: 720, bottom: 1280 });
    expect(inPool({ y: 1000, h: 10 }, 1000, 800)).toBe(true);
    expect(inPool({ y: 1290, h: 10 }, 1000, 800)).toBe(false);
    expect(inPool({ y: 700, h: 10 }, 1000, 800)).toBe(false);
  });

  it('moves in steps of 0.1 H, so a small scroll redraws nothing', () => {
    expect(poolFocus(1000, 800)).toBe(poolFocus(1030, 800));
    expect(poolFocus(1000, 800)).not.toBe(poolFocus(1100, 800));
  });
});

describe('tiles', () => {
  it('SEGMENTS rows cover the window with slack; no more than SEGMENTS at once', () => {
    const rows = tileRows(desktop, -1e6, 1e6);
    expect(rows).toHaveLength(SEGMENTS);
    const segH = tileHeight(desktop.h);
    expect(rows[0]!.y).toBeLessThanOrEqual(desktop.scrollY - 3 * desktop.h);
    expect(rows[rows.length - 1]!.y + segH).toBeGreaterThanOrEqual(desktop.scrollY + 2 * desktop.h);
    expect(new Set(rows.map((r) => r.slot)).size).toBe(SEGMENTS);
  });

  it('keeps a row in its slot as the window moves', () => {
    const a = tileRows(desktop, -1e6, 1e6);
    const b = tileRows({ ...desktop, scrollY: desktop.scrollY + 300 }, -1e6, 1e6);
    const kA = a[30]!;
    const same = b.find((r) => r.k === kA.k)!;
    expect(same.slot).toBe(kA.slot);
  });

  it('reaches to the viewport edges in the far field', () => {
    expect(halfReach(1280, 1)).toBe(640);
    expect(halfReach(1280, 0.5)).toBeGreaterThanOrEqual(1280);
    expect(halfReach(1280, 0.01)).toBe(4 * 1280);
    expect(cellSize({ left: 0, right: 600, top: 0, bottom: 1 })).toBe(100);
  });
});

describe('the family on synthetic planes', () => {
  function run() {
    const ctx = makeCtx();
    const fam = createGrid();
    fam.mount(ctx);
    return { ctx, fam };
  }
  const paths = (n: FakeNode): FakeNode[] => n.children;

  it('is a tier 1 family and draws at most SEGMENTS tiles in the floor layer', () => {
    const { ctx, fam } = run();
    expect(fam.minTier).toBe(1);
    fam.frame(frame());
    const live = ctx.planes.filter((p) => !p.removed);
    expect(live.length).toBeGreaterThan(0);
    expect(live.length).toBeLessThanOrEqual(SEGMENTS);
    expect(live.every((p) => p.layer === 'floor')).toBe(true);
    fam.unmount();
    expect(ctx.layers.floor.children).toHaveLength(0);
  });

  it('draws every line as a hairline class and takes every colour from the ink', () => {
    const { ctx, fam } = run();
    fam.frame(frame());
    const strokes = new Set<string>();
    for (const p of ctx.planes)
      for (const path of paths(p.node)) if (path.getAttribute('stroke')) strokes.add(path.getAttribute('stroke')!);
    for (const s of strokes) expect(s).toMatch(/^ink-(text|muted|border)$/);
    const css = readFileSync(join(__dirname, '../../../components/flyover/grid-floor.css'), 'utf8').replace(
      /\/\*[\s\S]*?\*\//g,
      '',
    );
    expect(css).toMatch(/vector-effect:\s*non-scaling-stroke/);
    expect(css).not.toMatch(/gradient|blur|shadow|filter|mask|@keyframes/);
  });

  it('puts the pool (the ink) only on the tiles within ±0.35 H of the focus row', () => {
    const { ctx, fam } = run();
    const f = frame();
    fam.frame(f);
    const segH = tileHeight(f.vp.h);
    let pooled = 0;
    for (const p of ctx.planes) {
      if (p.node.style.display === 'none') continue;
      const hasPool = (p.node.children[5]?.getAttribute('d') ?? '') !== '';
      const mid = p.rect.y + segH / 2;
      const r = poolRange(f.cam.focusY, f.vp.h);
      if (hasPool) {
        pooled += 1;
        expect(mid).toBeGreaterThan(r.top - 0.1 * f.vp.h - segH);
        expect(mid).toBeLessThan(r.bottom + 0.1 * f.vp.h + segH);
      }
    }
    expect(pooled).toBeGreaterThan(2);
  });

  it('does not redraw at rest, nor for a scroll that moves no tile and not the pool', () => {
    const { ctx, fam } = run();
    const f = frame();
    fam.frame(f);
    const writes = ctx.planes.reduce((n, p) => n + p.node.children.reduce((m, c) => m + c.writes, 0), 0);
    fam.frame(f);
    fam.frame({ ...f, now: 100, dt: 16 });
    const after = ctx.planes.reduce((n, p) => n + p.node.children.reduce((m, c) => m + c.writes, 0), 0);
    expect(after).toBe(writes);
  });

  it('redraws on a theme change', () => {
    const { ctx, fam } = run();
    const f = frame();
    fam.frame(f);
    const before = ctx.planes[0]!.node.children[0]!.writes;
    ctx.emit('theme');
    fam.frame({ ...f, ink: { ...f.ink, border: 'ink-border-2' } });
    expect(ctx.planes[0]!.node.children[0]!.writes).toBeGreaterThan(before);
  });

  it('draws nothing wider than MAX_REACH viewport widths', () => {
    const { ctx, fam } = run();
    fam.frame(frame());
    for (const p of ctx.planes) expect(p.rect.w).toBeLessThanOrEqual(8 * desktop.w);
  });
});
