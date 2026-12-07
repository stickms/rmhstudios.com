/** The web's physics: a pure simulation that always comes back to the server's layout. */
import { describe, expect, it } from 'vitest';
import { HUB_IDS, TALL_H, TALL_MARGIN, WIDE_H, WIDE_MARGIN, layoutExploreIndex } from '@/lib/explore-index';
import { createSim, pin, reset, step, unpin, type WebSim } from '../web/sim';

const model = layoutExploreIndex(
  HUB_IDS.map((id, h) => ({
    id,
    href: `/${id}`,
    leaves: Array.from({ length: 4 + (h % 3) }, (_, i) => ({ key: `${id}${i}`, title: `${id} ${i}`, href: `/${id}/${i}` })),
  })),
);
const idx = (id: (typeof HUB_IDS)[number]) => model.hubs.findIndex((h) => h.id === id);
const run = (sim: WebSim, seconds: number) => {
  for (let t = 0; t < seconds * 60; t++) step(sim, 1 / 60);
};
const moved = (sim: WebSim, n: number) =>
  Math.hypot(sim.live.x[n]! - sim.home.x[n]!, sim.live.y[n]! - sim.home.y[n]!);
const sameAsHome = (sim: WebSim) =>
  sim.live.x.every((v, i) => v === sim.home.x[i]) && sim.live.y.every((v, i) => v === sim.home.y[i]);

describe('the web simulation', () => {
  for (const layout of ['wide', 'tall'] as const) {
    it(`${layout}: a new sim is asleep and stepping leaves every coordinate at home`, () => {
      const sim = createSim(model, layout);
      expect(sim.awake).toBe(false);
      expect(step(sim, 1 / 60)).toBe(false);
      expect(step(sim, 5)).toBe(false);
      expect(sameAsHome(sim)).toBe(true);
    });
  }

  it('moves a pinned hub`s leaves with it, a tied hub less, and a distant untied hub hardly at all', () => {
    const sim = createSim(model, 'wide');
    const a = idx('games');
    const tie = model.ties.find(([i, j]) => i === a || j === a)!;
    const b = tie[0] === a ? tie[1] : tie[0];
    const far = model.hubs.findIndex((_, i) => i !== a && !model.ties.some(([p, q]) => (p === a && q === i) || (q === a && p === i)));
    const home = sim.home;
    // Drag away from the tied hub, along the tie.
    const dx = home.x[a]! - home.x[b]!;
    const dy = home.y[a]! - home.y[b]!;
    const len = Math.hypot(dx, dy);
    const D = 70;
    const px = home.x[a]! + (dx / len) * D;
    const py = home.y[a]! + (dy / len) * D;
    pin(sim, a, px, py);
    run(sim, 3);
    expect(sim.awake).toBe(true);
    expect(sim.live.x[a]).toBeCloseTo(px, 9);
    expect(sim.live.y[a]).toBeCloseTo(py, 9);
    for (let j = 0; j < home.leafCount[a]!; j++) {
      const l = home.leafStart[a]! + j;
      expect(sim.live.x[l]! - home.x[l]!).toBeCloseTo(px - home.x[a]!, 0);
      expect(sim.live.y[l]! - home.y[l]!).toBeCloseTo(py - home.y[a]!, 0);
    }
    const follow = moved(sim, b) / D;
    expect(follow).toBeGreaterThan(0.15);
    expect(follow).toBeLessThan(0.25);
    expect(moved(sim, far) / D).toBeLessThan(0.1);
    expect(moved(sim, far)).toBeLessThan(moved(sim, b));
  });

  it('moves a hub a little when a leaf of it is pinned', () => {
    const sim = createSim(model, 'wide');
    const a = idx('apps');
    const leaf = sim.home.leafStart[a]!;
    pin(sim, leaf, sim.home.x[leaf]! + 60, sim.home.y[leaf]!);
    run(sim, 3);
    const m = moved(sim, a);
    expect(m).toBeGreaterThan(2);
    expect(m).toBeLessThan(30);
  });

  for (const layout of ['wide', 'tall'] as const) {
    it(`${layout}: after unpin the sim returns exactly to home and sleeps within 6 s`, () => {
      const sim = createSim(model, layout);
      const a = idx('people');
      const leaf = sim.home.leafStart[a]! + 1;
      pin(sim, a, sim.home.x[a]! + 90, sim.home.y[a]! - 80);
      run(sim, 0.7);
      pin(sim, leaf, sim.home.x[leaf]! - 40, sim.home.y[leaf]! + 50);
      run(sim, 0.7);
      unpin(sim);
      let t = 0;
      while (sim.awake && t < 6 * 60) {
        step(sim, 1 / 60);
        t++;
      }
      expect(sim.awake).toBe(false);
      expect(sameAsHome(sim)).toBe(true);
      expect(t / 60).toBeLessThanOrEqual(6);
      expect(sim.pinned).toBe(-1);
    });
  }

  it('settles in about two seconds after a plain release', () => {
    const sim = createSim(model, 'wide');
    const a = idx('library');
    pin(sim, a, sim.home.x[a]! + 100, sim.home.y[a]! + 60);
    run(sim, 1);
    unpin(sim);
    let t = 0;
    while (sim.awake && t < 600) {
      step(sim, 1 / 60);
      t++;
    }
    expect(t / 60).toBeGreaterThan(1);
    expect(t / 60).toBeLessThan(3);
  });

  it('throws a node released in the same frame as its last move', () => {
    const sim = createSim(model, 'wide');
    const a = idx('library');
    pin(sim, a, sim.home.x[a]! + 50, sim.home.y[a]!);
    run(sim, 0.2);
    pin(sim, a, sim.home.x[a]! + 60, sim.home.y[a]!);
    unpin(sim);
    expect(sim.vx[a]!).toBeGreaterThan(0);
  });

  it('is deterministic', () => {
    const play = () => {
      const sim = createSim(model, 'tall');
      const a = idx('tags');
      pin(sim, a, 300, 700);
      run(sim, 0.5);
      pin(sim, a, 420, 640);
      run(sim, 0.5);
      unpin(sim);
      run(sim, 0.8);
      return sim;
    };
    const one = play();
    const two = play();
    expect(Array.from(one.live.x)).toEqual(Array.from(two.live.x));
    expect(Array.from(one.live.y)).toEqual(Array.from(two.live.y));
  });

  it('reset snaps everything home and asleep', () => {
    const sim = createSim(model, 'wide');
    pin(sim, 0, 100, 100);
    run(sim, 0.5);
    reset(sim);
    expect(sim.awake).toBe(false);
    expect(sim.pinned).toBe(-1);
    expect(sameAsHome(sim)).toBe(true);
  });

  for (const layout of ['wide', 'tall'] as const) {
    it(`${layout}: stays finite and inside the bounds for any pin and any dt`, () => {
      const sim = createSim(model, layout);
      const H = layout === 'wide' ? WIDE_H : TALL_H;
      const margin = layout === 'wide' ? WIDE_MARGIN : TALL_MARGIN;
      const inside = () => {
        const n = sim.live;
        for (let i = 0; i < n.count; i++) {
          expect(Number.isFinite(n.x[i]) && Number.isFinite(n.y[i])).toBe(true);
          const m = i < n.hubs + n.leafStart.reduce((s, _, h) => s + n.leafCount[h]!, 0) ? margin : 4;
          expect(n.x[i]).toBeGreaterThanOrEqual(m - 1e-9);
          expect(n.x[i]).toBeLessThanOrEqual(1000 - m + 1e-9);
          expect(n.y[i]).toBeGreaterThanOrEqual(m - 1e-9);
          expect(n.y[i]).toBeLessThanOrEqual(H - m + 1e-9);
        }
      };
      const leaf = sim.home.leafStart[2]!;
      pin(sim, leaf, 1e9, -1e9);
      step(sim, 0);
      inside();
      step(sim, 10);
      inside();
      pin(sim, 3, -5e4, 5e4);
      step(sim, 1 / 60);
      step(sim, Number.NaN);
      step(sim, Infinity);
      inside();
      unpin(sim);
      for (let t = 0; t < 20; t++) step(sim, t % 2 ? 10 : 0);
      inside();
      run(sim, 8);
      expect(sim.awake).toBe(false);
      expect(sameAsHome(sim)).toBe(true);
    });
  }
});
