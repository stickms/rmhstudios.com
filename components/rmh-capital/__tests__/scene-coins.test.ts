// @vitest-environment node
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import {
  BUILD_RUN,
  COIN_FILL,
  COIN_MAX,
  PITCH_DEG,
  buildFor,
  cameraFor,
  coinArrival,
  coinColor,
  coinCount,
  coinSizes,
  coinsFor,
  columnX,
  faceRy,
  pairKey,
  project,
  pulse,
  ringSegments,
} from '../scene/coins/coin-math';
import type { CoinColumnSpec } from '../scene/coins/coin-math';
import { CoinColumns } from '../scene/coins/CoinColumns';
import { CoinStill } from '../scene/coins/CoinStill';
import { ARC_FROM, ARC_TO } from '../ui/arc-math';

const DEALS: CoinColumnSpec[] = [
  { id: 'rmh-studios', amount: 50, at: Math.log10(50) / 13 },
  { id: 'tibetan-buddhism', amount: 35e6, at: Math.log10(35e6) / 13 },
  { id: 'university-of-minnesota', amount: 225e6, at: Math.log10(225e6) / 13 },
  { id: 'nvidiamd', amount: 955e9, at: Math.log10(955e9) / 13 },
  { id: 'combined', amount: 6.4e12, at: Math.log10(6.4e12) / 13, ghost: true },
];

describe('coins per amount', () => {
  it('is one coin per power of ten', () => {
    expect(coinCount(50)).toBeCloseTo(1.699, 3);
    expect(coinCount(955e9)).toBeCloseTo(11.98, 2);
    expect(coinCount(6.4e12)).toBeCloseTo(12.806, 3);
    expect(coinCount(1e13)).toBe(COIN_MAX);
  });

  it('has none for a dollar or less, or nonsense', () => {
    for (const v of [1, 0.5, 0, -10, Number.NaN, Number.POSITIVE_INFINITY]) expect(coinCount(v)).toBe(0);
    expect(coinsFor(1)).toEqual([]);
  });

  it('stacks whole coins and a thinner coin for the fraction', () => {
    const coins = coinsFor(50);
    expect(coins.map((c) => c.size)).toEqual([1, expect.closeTo(0.699, 3)]);
    expect(coins.map((c) => c.bottom)).toEqual([0, 1]);
    const big = coinsFor(955e9);
    expect(big).toHaveLength(12);
    expect(big[11]!.size).toBeCloseTo(0.98, 2);
    // A whole number of powers of ten has no sliver on top.
    expect(coinsFor(1e6)).toHaveLength(6);
    expect(coinsFor(1e6).every((c) => c.size === 1)).toBe(true);
  });

  it('leaves out a sliver under a twentieth of a coin', () => {
    expect(coinsFor(10 ** 3.03)).toHaveLength(3);
    expect(coinsFor(10 ** 3.06)).toHaveLength(4);
  });

  it('sums to the amount', () => {
    for (const d of DEALS) {
      const total = coinsFor(d.amount).reduce((s, c) => s + c.size, 0);
      expect(total).toBeCloseTo(coinCount(d.amount), 6);
    }
  });
});

describe('where a column stands', () => {
  it('maps its fraction along the strip, mirrored under RTL', () => {
    expect(columnX(0.25, 800)).toBe(200);
    expect(columnX(0.25, 800, true)).toBe(600);
    expect(columnX(-1, 800)).toBe(0);
    expect(columnX(2, 800)).toBe(800);
  });
});

describe('coin sizes', () => {
  it('fits the tallest column, its lift and the floor in the strip', () => {
    for (const h of [104, 167, 247, 317, 320]) {
      const s = coinSizes(h);
      expect(COIN_MAX * s.pitch + s.lift + s.floor).toBeLessThanOrEqual(h);
      expect(s.radius).toBeGreaterThan(s.pitch);
    }
    expect(coinSizes(-5).pitch).toBe(0);
  });
});

describe('coin colours', () => {
  it('runs from emerald to cobalt, the same coin the same colour everywhere', () => {
    expect(coinColor(0)).toBe(ARC_FROM);
    expect(coinColor(COIN_MAX - 1)).toBe(ARC_TO);
    expect(coinColor(40)).toBe(ARC_TO);
    expect(coinColor(5)).toMatch(/^#[0-9a-f]{6}$/);
  });
});

describe('the camera', () => {
  const cases: [number, number, number][] = [
    [2000, 317, 11],
    [1366, 167, 6],
    [390, 104, 4],
  ];

  it('maps the floor line one to one, at the floor margin above the bottom edge', () => {
    for (const [w, h, floor] of cases) {
      for (const left of [0, 1234.5, 20000]) {
        const cam = cameraFor(left, w, h, floor);
        for (const x of [left, left + w * 0.13, left + w / 2, left + w]) {
          const p = project(cam, left, w, h, [x, 0, 0]);
          expect(p.x).toBeCloseTo(x - left, 6);
          expect(p.y).toBeCloseTo(h - floor, 6);
          expect(p.depth).toBeCloseTo(cam.depth, 6);
        }
      }
    }
  });

  it('looks down by the pitch, with a gentle field of view', () => {
    const cam = cameraFor(0, 1600, 247, 9);
    expect(cam.rotationX).toBeCloseTo((-PITCH_DEG * Math.PI) / 180, 9);
    expect(cam.fov).toBeGreaterThan(1);
    expect(cam.fov).toBeLessThan(20);
    // The camera stands above the floor, and the top of a tall column projects above its foot.
    expect(cam.position[1]).toBeGreaterThan(0);
    const foot = project(cam, 0, 1600, 247, [800, 0, 0]);
    const top = project(cam, 0, 1600, 247, [800, 150, 0]);
    expect(top.y).toBeLessThan(foot.y);
    expect(foot.y - top.y).toBeGreaterThan(140);
  });

  it('follows the window: the same column moves left by exactly what the window moved right', () => {
    const a = project(cameraFor(1000, 1600, 247, 9), 1000, 1600, 247, [1500, 0, 0]);
    const b = project(cameraFor(1100, 1600, 247, 9), 1100, 1600, 247, [1500, 0, 0]);
    expect(a.x - b.x).toBeCloseTo(100, 6);
  });

  it('agrees with the still on the face ellipse', () => {
    expect(faceRy(2)).toBeCloseTo(2 * Math.sin((PITCH_DEG * Math.PI) / 180), 9);
  });
});

describe('the compare pulse', () => {
  it('swells once and comes back to rest', () => {
    expect(pulse(0)).toBe(0);
    expect(pulse(0.5)).toBeCloseTo(1, 9);
    expect(pulse(1)).toBe(0);
    expect(pulse(1.5)).toBe(0);
    expect(pulse(-1)).toBe(0);
  });

  it('keys a pair whatever its order', () => {
    expect(pairKey(['b', 'a'])).toBe(pairKey(['a', 'b']));
    expect(pairKey(null)).toBe('');
    expect(pairKey(undefined)).toBe('');
  });
});

describe('columns build as the tape brings them in', () => {
  it('is empty at the arriving edge, complete a build run in, and stays complete', () => {
    expect(buildFor(1600, 1600)).toBe(0);
    expect(buildFor(1600 * (1 - BUILD_RUN / 2), 1600)).toBeCloseTo(0.5, 9);
    expect(buildFor(1600 * (1 - BUILD_RUN), 1600)).toBe(1);
    expect(buildFor(0, 1600)).toBe(1);
    expect(buildFor(-200, 1600)).toBe(1);
    expect(buildFor(3000, 1600)).toBe(0);
  });

  it('arrives from the left under RTL', () => {
    expect(buildFor(0, 1600, true)).toBe(0);
    expect(buildFor(1600 * BUILD_RUN, 1600, true)).toBe(1);
    expect(buildFor(1600, 1600, true)).toBe(1);
  });

  it('stands complete when there is no width to measure', () => {
    expect(buildFor(10, 0)).toBe(1);
  });

  it('lays the coins bottom first, the last landing as the build completes', () => {
    const count = coinCount(955e9);
    const n = Math.ceil(count);
    for (const b of [0.1, 0.3, 0.6, 0.9]) {
      for (let i = 1; i < n; i++) expect(coinArrival(b, count, i)).toBeLessThanOrEqual(coinArrival(b, count, i - 1));
    }
    expect(coinArrival(0, count, 0)).toBe(0);
    for (let i = 0; i < n; i++) expect(coinArrival(1, count, i)).toBeCloseTo(1, 9);
    expect(coinArrival(0.5, 0, 0)).toBe(1);
  });
});

describe('the glass rims', () => {
  it('draws a closed ring of segments at its height', () => {
    const pts = ringSegments(2, 3, 8);
    expect(pts).toHaveLength(8 * 6);
    for (let i = 0; i < pts.length; i += 3) {
      expect(Math.hypot(pts[i]!, pts[i + 2]!)).toBeCloseTo(2, 9);
      expect(pts[i + 1]).toBe(3);
    }
    expect(pts[pts.length - 3]).toBeCloseTo(pts[0]!, 9);
  });
});

describe('server render', () => {
  it('sends the still, one column per spec, and no canvas', () => {
    const html = renderToString(createElement(CoinColumns, { columns: DEALS, active: 'nvidiamd' }));
    expect(html).toContain('data-rc-scene="coins"');
    expect(html).not.toContain('<canvas');
    expect(html.match(/class="rc-coins-col"/g)).toHaveLength(DEALS.length);
    expect(html.match(/data-ghost=""/g)).toHaveLength(1);
    expect(html.match(/data-active=""/g)).toHaveLength(1);
    expect(html).toContain('aria-hidden="true"');
  });

  it('draws as many coins as each amount has, thinner on top', () => {
    const html = renderToString(createElement(CoinStill, { columns: [DEALS[0]!] }));
    expect(html.match(/rc-coins-face/g)).toHaveLength(2);
    // The ghost is never the active column.
    const ghost = renderToString(createElement(CoinStill, { columns: [DEALS[4]!], active: 'combined' }));
    expect(ghost).not.toContain('data-active');
    expect(COIN_FILL).toBeLessThan(1);
  });
});
