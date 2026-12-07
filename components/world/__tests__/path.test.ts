// @vitest-environment node
/**
 * The world's path (components/world/path.ts, docs/world.md "The path wanders"): drawn from its seed alone, straight at
 * the start, turning at most 135 degrees at a time through eased turns, at a constant speed, never over itself; and the
 * tiles laid along it (`makeWalk`): never turned, the page itself until the first turn, spaced by their footprint in
 * the direction of travel, and never over one another.
 */
import { describe, expect, it } from 'vitest';
import { mulberry32 } from '@/lib/core/rng';
import { APART, firstAt, GAP, insertByRow, isAcross, makePath, makeWalk, MAX_TURN, STEP, type Laid, type PathOptions, type Tile } from '../path';

const H = 800;
const opts = (seed: number): PathOptions => ({ seed, start: 2000, startBand: 680, band: 480, view: H });
const walk = (seed: number, stretches: number) => {
  const path = makePath(opts(seed));
  while (path.stretches.length < stretches) path.ensure(path.stretches.length ? path.stretches.at(-1)!.a0 + path.stretches.at(-1)!.length + 1 : 3000);
  return path;
};

describe('the path', () => {
  it('is drawn from its seed alone: the same seed lays the same path, another seed another', () => {
    const a = walk(7, 12);
    const b = walk(7, 12);
    const c = walk(8, 12);
    const end = a.stretches.at(-1)!.a0;
    for (let s = 0; s < end; s += 97) expect(b.at(s)).toEqual(a.at(s));
    expect(c.stretches.map((s) => s.to)).not.toEqual(a.stretches.map((s) => s.to));
  });
  it('runs straight down the page until its start, and on for a viewport past it', () => {
    const p = walk(3, 2);
    for (const s of [-500, 0, 1200, 2000, 2000 + H - STEP]) expect(p.at(s)).toMatchObject({ x: 0, r: s, heading: 0 });
    expect(p.stretches[0].a0).toBeGreaterThanOrEqual(2000 + H - 1e-6);
  });
  it('heads in the eight directions, turning at most 135 degrees, and never on the spot', () => {
    for (let seed = 1; seed <= 10; seed++) {
      for (const s of walk(seed, 40).stretches) {
        const turn = Math.abs(s.to - s.from);
        expect(turn).toBeGreaterThan(0.1);
        expect(turn).toBeLessThanOrEqual(MAX_TURN + 1e-9);
        expect(((s.to / (Math.PI / 4)) % 1 + 1) % 1).toBeCloseTo(0, 9);
      }
    }
  });
  it('on a phone upright (`across` off) never runs straight across the page, still wanders, and never over itself', { timeout: 120_000 }, () => {
    // A phone: the layer 390 by 794, the column 354 wide.
    const phone = { seed: 0, start: 2000, startBand: 390 / 2 + 18, band: 360, view: 794, across: false };
    let diagonals = 0;
    let ups = 0;
    for (let seed = 1; seed <= 10; seed++) {
      const p = makePath({ ...phone, seed });
      while (p.stretches.length < 40) p.ensure(p.stretches.length ? p.stretches.at(-1)!.a0 + p.stretches.at(-1)!.length + 1 : 3000);
      for (const st of p.stretches) {
        expect(isAcross(st.to), `seed ${seed}`).toBe(false);
        expect(Math.abs(st.to - st.from)).toBeLessThanOrEqual(MAX_TURN + 1e-9);
        if (Math.abs(Math.sin(st.to)) > 0.5) diagonals++;
        if (Math.cos(st.to) < -0.5) ups++;
      }
      const end = p.stretches.at(-1)!.a0 + p.stretches.at(-1)!.length;
      // Sampled every 128 px: allow the chord between samples.
      for (let a = 0; a <= end; a += 128) {
        const q = p.at(a);
        for (let b = 0; b < a - APART * 360; b += 128) {
          const o = p.at(b);
          expect(Math.max(Math.abs(q.x - o.x), Math.abs(q.r - o.r)) - p.widthAt(a) - p.widthAt(b), `seed ${seed}`).toBeGreaterThan(-128);
        }
      }
    }
    expect(diagonals).toBeGreaterThan(50);
    expect(ups).toBeGreaterThan(10);
  });
  it('knows a heading straight across the page', () => {
    expect(isAcross(Math.PI / 2)).toBe(true);
    expect(isAcross((-5 * Math.PI) / 2)).toBe(true);
    expect(isAcross(0)).toBe(false);
    expect(isAcross(Math.PI / 4)).toBe(false);
    expect(isAcross(Math.PI)).toBe(false);
  });
  it('never runs over itself, across 200 stretches for 50 seeds', { timeout: 120_000 }, () => {
    for (let seed = 1; seed <= 50; seed++) {
      const p = walk(seed, 200);
      const end = p.stretches.at(-1)!.a0 + p.stretches.at(-1)!.length;
      const pts: [number, number, number][] = [];
      for (let a = 0; a <= end; a += 64) {
        const q = p.at(a);
        pts.push([q.x, q.r, a]);
      }
      // Bucketed, as two points closer than their two widths are in the same or a neighbouring bucket.
      const cell = 2 * 680;
      const grid = new Map<string, [number, number, number][]>();
      for (const q of pts) {
        const k = `${Math.floor(q[0] / cell)},${Math.floor(q[1] / cell)}`;
        (grid.get(k) ?? grid.set(k, []).get(k)!).push(q);
      }
      let worst = Infinity;
      for (const [x, r, a] of pts) {
        for (let i = -1; i <= 1; i++) {
          for (let j = -1; j <= 1; j++) {
            for (const [x2, r2, a2] of grid.get(`${Math.floor(x / cell) + i},${Math.floor(r / cell) + j}`) ?? []) {
              if (a - a2 < APART * 680) continue;
              // Each point holds the square a tile laid there may cover.
              worst = Math.min(worst, Math.max(Math.abs(x - x2), Math.abs(r - r2)) - p.widthAt(a) - p.widthAt(a2));
            }
          }
        }
      }
      // Sampled 4x coarser than the generator checks: allow the chord between samples.
      expect(worst, `seed ${seed}`).toBeGreaterThan(-64);
    }
  });
  it('moves one pixel of arc per pixel, and its curvature eases with no jump at a join', () => {
    const p = walk(11, 20);
    const end = p.stretches.at(-1)!.a0;
    let worstSpeed = 0;
    let worstJerk = 0;
    let prevK = 0;
    for (let a = 2000; a < end; a += 4) {
      const q0 = p.at(a);
      const q1 = p.at(a + 4);
      worstSpeed = Math.max(worstSpeed, Math.abs(Math.hypot(q1.x - q0.x, q1.r - q0.r) / 4 - 1));
      const k = (q1.heading - q0.heading) / 4;
      worstJerk = Math.max(worstJerk, Math.abs(k - prevK));
      prevK = k;
    }
    expect(worstSpeed).toBeLessThan(0.002);
    // Curvature changes by less than a thousandth of a radian per px between 4px samples: no corner anywhere.
    expect(worstJerk).toBeLessThan(1e-4);
  });
});

/** A feed's tiles from page row `y`: posts the column's width, some narrower, some tall picture posts, small gaps. */
function feed(seed: number, y: number, n: number): Tile[] {
  const rng = mulberry32(seed);
  const out: Tile[] = [];
  for (let i = 0; i < n; i++) {
    const tall = rng() < 0.15;
    const h = tall ? 500 + rng() * 400 : 60 + rng() * 220;
    const narrow = rng() < 0.1;
    out.push({ x0: -300, x1: narrow ? 60 : 300, y0: y, y1: y + h });
    y += h + (rng() < 0.5 ? 0 : rng() * 24);
  }
  return out;
}

/** Tiles laid along a path from `seed` until it has drawn `stretches` stretches, added a page at a time as a feed loads. */
function lay(seed: number, stretches: number) {
  const path = makePath(opts(seed));
  const walk = makeWalk(path);
  let y = 0;
  let k = 0;
  while (path.stretches.length < stretches) {
    const page = feed(seed * 1000 + k++, y, 40);
    walk.add(page);
    y = page.at(-1)!.y1;
  }
  return { path, walk };
}

const placed = (t: Laid) => ({ x0: t.x0 + t.dx, x1: t.x1 + t.dx, r0: t.y0 + t.dr, r1: t.y1 + t.dr });

describe('the tiles along the path', () => {
  it('are the page itself until the first turn', () => {
    const { path, walk } = lay(5, 3);
    const still = walk.tiles.filter((t) => t.y1 <= path.turnsAt);
    expect(still.length).toBeGreaterThan(3);
    for (const t of still) expect(t).toMatchObject({ dx: 0, dr: 0, arc: (t.y0 + t.y1) / 2, still: true });
    for (const row of [0, 500, 1999]) expect(walk.arcOf(row)).toBeCloseTo(row, 9);
  });
  it('are never turned: each keeps its page size and only moves', () => {
    const { walk } = lay(9, 20);
    for (const t of walk.tiles) {
      // A laid tile is its page rectangle moved by (dx, dr): it carries no angle, so its text stays upright.
      expect(Object.keys(t).sort()).toEqual(['arc', 'dr', 'dx', 'still', 'x0', 'x1', 'y0', 'y1']);
      const p = placed(t);
      expect(p.x1 - p.x0).toBeCloseTo(t.x1 - t.x0, 9);
      expect(p.r1 - p.r0).toBeCloseTo(t.y1 - t.y0, 9);
    }
  });
  it('are laid the same way from the same seed, and map rows to arcs both ways', () => {
    const a = lay(21, 15).walk;
    const b = lay(21, 15).walk;
    expect(b.tiles).toEqual(a.tiles);
    let last = -Infinity;
    for (let row = 0; row < a.tiles.at(-1)!.y1; row += 37) {
      const arc = a.arcOf(row);
      expect(arc).toBeGreaterThan(last);
      last = arc;
      expect(a.rowAt(arc)).toBeCloseTo(row, 6);
    }
  });
  it('stack down the page, run side by side across it, and make a sheared column on a diagonal', () => {
    const seen = new Set<string>();
    let diagonal = 0;
    let tight = 0;
    for (let seed = 1; seed <= 6; seed++) {
      const { path, walk } = lay(seed, 30);
      const t = walk.tiles;
      for (let i = 1; i < t.length; i++) {
        if (t[i].still || t[i - 1].still) continue;
        const h0 = path.at(t[i - 1].arc).heading;
        const h1 = path.at(t[i].arc).heading;
        if (Math.abs(h0 - h1) > 1e-9 || Math.abs(Math.sin(4 * h0)) > 1e-9) continue;
        const a = placed(t[i - 1]);
        const b = placed(t[i]);
        const tx = Math.round(Math.sin(h0));
        const tr = Math.round(Math.cos(h0));
        // Along a straight stretch the next tile is clear of the last by the gap in the direction of travel.
        if (tr === 1 && tx === 0) expect(b.r0 - a.r1).toBeGreaterThanOrEqual(GAP - 1e-6);
        if (tx !== 0 && tr === 0) expect(tx > 0 ? b.x0 - a.x1 : a.x0 - b.x1).toBeGreaterThanOrEqual(GAP - 1e-6);
        // On a diagonal, a sheared column: on by just the gap down (or up) the page, or across it for a tile narrower
        // than it is tall, and sideways by as much as it steps down.
        if (tx !== 0 && tr !== 0) {
          // (Further only where it must clear a tile before the last one too.)
          const gap = Math.max(tr > 0 ? b.r0 - a.r1 : a.r0 - b.r1, tx > 0 ? b.x0 - a.x1 : a.x0 - b.x1);
          expect(gap).toBeGreaterThanOrEqual(GAP - 1e-6);
          diagonal++;
          if (Math.abs(gap - GAP) < 1e-6) tight++;
          const dx = (b.x0 + b.x1 - a.x0 - a.x1) / 2;
          const dr = (b.r0 + b.r1 - a.r0 - a.r1) / 2;
          if (t[i].x0 === t[i - 1].x0 && t[i].x1 === t[i - 1].x1) {
            expect(Math.abs(dx)).toBeCloseTo(Math.abs(dr), 6);
            expect(Math.sign(dx)).toBe(tx);
          }
        }
        seen.add(`${tx},${tr}`);
      }
    }
    expect(tight).toBeGreaterThan(0.8 * diagonal);
    // Every direction comes up: down, across both ways, up, and the diagonals.
    expect([...seen].sort()).toEqual(['-1,-1', '-1,0', '-1,1', '0,-1', '0,1', '1,-1', '1,0', '1,1']);
  });
  it('never overlap one another, across 200 stretches for 50 seeds, tall picture posts included', { timeout: 300_000 }, () => {
    let tiles = 0;
    let tall = 0;
    for (let seed = 1; seed <= 50; seed++) {
      const { path, walk } = lay(seed, 200);
      expect(path.stretches.length).toBeGreaterThanOrEqual(200);
      const all = walk.tiles.map(placed);
      tiles += all.length;
      tall += walk.tiles.filter((t) => t.y1 - t.y0 >= 500).length;
      const cell = 1024;
      const grid = new Map<string, number[]>();
      all.forEach((p, i) => {
        for (let x = Math.floor(p.x0 / cell); x <= Math.floor(p.x1 / cell); x++) {
          for (let r = Math.floor(p.r0 / cell); r <= Math.floor(p.r1 / cell); r++) {
            const k = `${x},${r}`;
            (grid.get(k) ?? grid.set(k, []).get(k)!).push(i);
          }
        }
      });
      let worst = Infinity;
      for (const list of grid.values()) {
        for (let m = 0; m < list.length; m++) {
          for (let n = m + 1; n < list.length; n++) {
            const p = all[list[m]];
            const q = all[list[n]];
            // How far apart the two rectangles are (the larger of the two axes' gaps): negative where they overlap.
            const apart = Math.max(q.x0 - p.x1, p.x0 - q.x1, q.r0 - p.r1, p.r0 - q.r1);
            worst = Math.min(worst, apart);
          }
        }
      }
      expect(worst, `seed ${seed}`).toBeGreaterThanOrEqual(-1e-6);
    }
    expect(tiles).toBeGreaterThan(50 * 400);
    expect(tall).toBeGreaterThan(50 * 50);
  });
});

describe('taking the page over costs the rows near the take, not the whole read (the engine’s `feed`)', () => {
  it('finds the stretch that holds an arc by halving: `calm` answers as a look through every stretch would', () => {
    const path = walk(11, 30);
    const down = (h: number) => Math.abs(h - 2 * Math.PI * Math.round(h / (2 * Math.PI))) < 1e-9;
    /** The look through every stretch, as `calm` was written before it halved. */
    const linear = (a0: number, a1: number, cap: number) => {
      if (a1 <= path.turnsAt) return Math.min(cap, path.turnsAt - a1);
      const st = path.stretches;
      for (let i = 0; i < st.length; i++) {
        const s = st[i];
        const z0 = s.a0 + Math.ceil(s.turn / STEP) * STEP;
        const z1 = s.a0 + s.length;
        if (a1 < s.a0) break;
        if (!down(s.to) || a0 < z0 || a1 > z1) continue;
        return Math.min(cap, a0 - z0, i + 1 < st.length ? z1 - a1 : cap);
      }
      return 0;
    };
    const end = path.stretches.at(-2)!.a0;
    const rng = mulberry32(3);
    let held = 0;
    for (let k = 0; k < 4000; k++) {
      const a0 = rng() * end;
      const a1 = a0 + rng() * 2 * H;
      const want = linear(a0, a1, H);
      if (want > 0) held++;
      expect(path.calm(a0, a1, H)).toBe(want);
    }
    // Some of the asks fall in a stretch heading down, so the test covers both answers.
    expect(held).toBeGreaterThan(50);
  });

  it('lays a page added in batches, after the last tile, exactly as a page added at once', () => {
    const rects = feed(21, 0, 400);
    const once = makeWalk(makePath(opts(4)));
    once.add(rects);
    const batched = makeWalk(makePath(opts(4)));
    for (let i = 0; i < rects.length; i += 13) batched.add(rects.slice(i, i + 13));
    expect(batched.tiles.map(placed)).toEqual(once.tiles.map(placed));
  });

  it('keeps the read in order of first rows, and finds where a row starts in it', () => {
    const rects: Tile[] = [];
    for (const y of [300, 100, 200, 100, 0]) insertByRow(rects, { x0: 0, x1: 10, y0: y, y1: y + 50 });
    expect(rects.map((r) => r.y0)).toEqual([0, 100, 100, 200, 300]);
    expect(firstAt(rects, 100)).toBe(1);
    expect(firstAt(rects, 150)).toBe(3);
    expect(firstAt(rects, -Infinity)).toBe(0);
    expect(firstAt(rects, Infinity)).toBe(5);
  });

  it('draws as much path for a take after a read of 4,000 posts as after one of 100 around the same row', () => {
    /** The take at row `view`: the walk holds a window above it to LAY_AHEAD windows past it, as the engine's `show`. */
    const take = (rects: Tile[], view: number) => {
      const path = makePath({ ...opts(6), start: view + 500 + H / 2 });
      const w = makeWalk(path);
      const t0 = performance.now();
      w.add(rects.slice(firstAt(rects, view - H), firstAt(rects, view + 12 * H)));
      return { stretches: path.stretches.length, tiles: w.tiles.length, ms: performance.now() - t0 };
    };
    const long = feed(31, 0, 4000);
    const view = long[2000].y0;
    const short = long.slice(1950, 2050);
    const a = take(long, view);
    const b = take(short, view);
    // The same rows near the take, the same path: the 3,900 posts further off cost nothing.
    expect(a.stretches).toBe(b.stretches);
    expect(a.tiles).toBe(b.tiles);
    expect(a.tiles).toBeLessThan(120);
    // Micro-benchmark, loose so a slow machine passes: a take is a few milliseconds, not the whole read.
    expect(a.ms).toBeLessThan(250);
  });
});
