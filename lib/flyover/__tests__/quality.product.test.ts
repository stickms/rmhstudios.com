/**
 * Measured quality (25): the governor's step-down and step-up rules, the ceiling, the fallback, the driver decision, the
 * canvas-tile refine and the plane cap. The clock is injected, so every case is deterministic.
 */
import { describe, expect, it } from 'vitest';
import {
  BOUNCE_MS,
  CALM_P95_MS,
  capPlanes,
  chooseDriver,
  createGovernor,
  createQuality,
  createRefine,
  DROP_P95_MS,
  FALLBACK_AFTER_MS,
  FALLBACK_P95_MS,
  LONG_COUNT,
  LONG_MS,
  MAX_POSED,
  percentile,
  RAISE_AFTER_MS,
  REFINE_SETTLE_MS,
  REFINE_SPEED,
  tileDpr,
  windowP95,
} from '../quality';
import type { QualityTier } from '../types';

function rig(ceiling: QualityTier = 3) {
  let t = 0;
  const quality = createQuality(ceiling);
  let fallbacks = 0;
  const tiers: QualityTier[] = [];
  quality.on((x) => tiers.push(x));
  const gov = createGovernor({ quality, now: () => t, onFallback: () => (fallbacks += 1) });
  /** Active frames every 16 ms for `ms`, each costing `cost`. */
  const run = (ms: number, cost: number | ((i: number) => number)): void => {
    const end = t + ms;
    let i = 0;
    while (t < end) {
      t += 16;
      gov.frame(typeof cost === 'function' ? cost(i) : cost);
      i += 1;
    }
  };
  return {
    quality,
    gov,
    tiers,
    run,
    advance: (ms: number) => (t += ms),
    now: () => t,
    fallbacks: () => fallbacks,
  };
}

describe('percentile', () => {
  it('reads the nearest rank', () => {
    expect(percentile([], 0.95)).toBe(0);
    expect(percentile([1, 2, 3, 4, 5, 6, 7, 8, 9, 10], 0.5)).toBe(5);
    expect(percentile([1, 2, 3, 4, 5, 6, 7, 8, 9, 10], 0.95)).toBe(10);
  });
});

describe('windowP95', () => {
  it('is the nearest rank from 20 frames, and never the single slowest below that', () => {
    const twenty = Array.from({ length: 20 }, (_, i) => i + 1);
    expect(windowP95(twenty)).toBe(19);
    expect(windowP95([1, 2, 3, 40])).toBe(3);
    expect(windowP95([1, 2, 30, 40])).toBe(30);
    expect(windowP95([5])).toBe(5);
    expect(windowP95([])).toBe(0);
  });

  it('is never below the p50 of the same window, whatever its length', () => {
    for (let n = 1; n <= 40; n += 1) {
      const sorted = Array.from({ length: n }, (_, i) => (i + 1) * 1.5);
      expect(windowP95(sorted)).toBeGreaterThanOrEqual(percentile(sorted, 0.5));
    }
  });

  it('reads a window of one frame as that frame in the stats, and the governor does not act on it', () => {
    const r = rig();
    r.gov.frame(DROP_P95_MS * 4);
    const st = r.gov.stats();
    expect(st.p50).toBe(DROP_P95_MS * 4);
    expect(st.p95).toBe(DROP_P95_MS * 4);
    expect(r.tiers).toEqual([]);
  });
});

describe('stepping down', () => {
  it('drops one tier within 2 s of sustained p95 over the budget, and says nothing else', () => {
    const r = rig();
    r.run(1900, DROP_P95_MS + 6);
    expect(r.quality.tier()).toBe(2);
    expect(r.tiers).toEqual([2]);
  });

  it('keeps the tier while the p95 is within the budget, even with a slow frame in a while', () => {
    const r = rig();
    r.run(6000, (i) => (i % 40 === 0 ? 40 : 8));
    expect(r.quality.tier()).toBe(3);
  });

  it('one slow frame in a sparse window (ambient at 15 Hz) is not a p95', () => {
    const r = rig();
    for (let i = 0; i < 30; i += 1) {
      r.advance(66);
      r.gov.frame(i === 12 ? 45 : 4);
    }
    expect(r.quality.tier()).toBe(3);
    // Two in the same window are: the device is overrunning.
    for (let i = 0; i < 30; i += 1) {
      r.advance(66);
      r.gov.frame(i === 3 || i === 9 ? 45 : 4);
    }
    expect(r.quality.tier()).toBe(2);
  });

  it('judges a very slow device on its few frames (8x throttling: one every half second)', () => {
    const r = rig();
    for (let i = 0; i < 4; i += 1) {
      r.advance(550);
      r.gov.frame(120);
    }
    expect(r.quality.tier()).toBe(2);
  });

  it('reads nothing from a handful of frames (a tap is not evidence)', () => {
    const r = rig();
    r.run(16 * 5, 60);
    expect(r.quality.tier()).toBe(3);
  });

  it('drops again only after a fresh window at the new tier (the evidence is cleared)', () => {
    const r = rig();
    r.run(1100, 30);
    expect(r.quality.tier()).toBe(2);
    r.run(900, 30);
    expect(r.quality.tier()).toBe(2);
    r.run(400, 30);
    expect(r.quality.tier()).toBe(1);
  });

  it('counts long animation frames: more than three in the window drop a tier, three do not', () => {
    const r = rig();
    r.run(600, 6);
    for (let i = 0; i < LONG_COUNT; i += 1) r.gov.longFrame(LONG_MS + 10);
    expect(r.quality.tier()).toBe(3);
    r.gov.longFrame(LONG_MS + 10);
    expect(r.quality.tier()).toBe(2);
    r.gov.longFrame(LONG_MS - 1);
    expect(r.quality.tier()).toBe(2);
  });

  it('a long frame is one over 50 ms: exactly 50 does not count', () => {
    const r = rig();
    r.run(600, 6);
    for (let i = 0; i < LONG_COUNT + 2; i += 1) r.gov.longFrame(LONG_MS);
    expect(r.gov.stats().long).toBe(0);
    expect(r.quality.tier()).toBe(3);
  });

  it("counts only the long frames an engine frame ran in, not the page's own while the flyover rests", () => {
    const r = rig();
    r.run(600, 6);
    const lastFrame = r.now();
    r.advance(1000);
    // Four long frames of the page's own (a route render) with no measured frame inside: the tier stays.
    for (let i = 0; i < LONG_COUNT + 1; i += 1) r.gov.longFrame(LONG_MS + 30, r.now() - 300 + i * 70);
    expect(r.gov.stats().long).toBe(0);
    expect(r.quality.tier()).toBe(3);
    // Four long frames that hold an engine frame but whose length is another script's (the engine's frame cost 6 ms and
    // the style, layout and paint after it 10 ms): the tier stays.
    for (let i = 0; i < LONG_COUNT + 1; i += 1) r.gov.longFrame(LONG_MS + 30, lastFrame - 40, 10);
    expect(r.gov.stats().long).toBe(0);
    expect(r.quality.tier()).toBe(3);
    // The same four, each holding one of the engine's frames and long in the rendering, drop a tier.
    for (let i = 0; i < LONG_COUNT; i += 1) r.gov.longFrame(LONG_MS + 30, lastFrame - 40, 50);
    expect(r.quality.tier()).toBe(3);
    r.gov.longFrame(LONG_MS + 30, lastFrame - 40, 50);
    expect(r.quality.tier()).toBe(2);
    r.quality.setTier(3);
    r.gov.reset();
    r.run(600, 6);
    const again = r.now();
    // Without a render split (an older long-animation-frame shape), holding an engine frame is enough.
    for (let i = 0; i < LONG_COUNT + 1; i += 1) r.gov.longFrame(LONG_MS + 30, again - 40);
    expect(r.quality.tier()).toBe(2);
  });

  it('forgets long frames older than the window', () => {
    const r = rig();
    for (let i = 0; i < LONG_COUNT; i += 1) r.gov.longFrame(80);
    r.advance(2100);
    r.gov.longFrame(80);
    expect(r.quality.tier()).toBe(3);
  });
});

describe('stepping up and the ceiling', () => {
  it('raises one tier after 30 s of calm windows, never above the ceiling', () => {
    const r = rig(2);
    r.quality.setTier(0);
    r.run(RAISE_AFTER_MS - 1000, CALM_P95_MS - 3);
    expect(r.quality.tier()).toBe(0);
    r.run(2500, CALM_P95_MS - 3);
    expect(r.quality.tier()).toBe(1);
    r.run(RAISE_AFTER_MS + 2000, CALM_P95_MS - 3);
    expect(r.quality.tier()).toBe(2);
    r.run(RAISE_AFTER_MS * 2, CALM_P95_MS - 3);
    expect(r.quality.tier()).toBe(2);
    expect(r.quality.ceiling()).toBe(2);
  });

  it('a window that is not calm restarts the 30 s', () => {
    const r = rig();
    r.quality.setTier(1);
    r.run(RAISE_AFTER_MS - 3000, 5);
    r.run(2500, CALM_P95_MS + 4);
    expect(r.quality.tier()).toBe(1);
    r.run(RAISE_AFTER_MS - 3000, 5);
    expect(r.quality.tier()).toBe(1);
    r.run(6000, 5);
    expect(r.quality.tier()).toBe(2);
  });

  it('counts calm only while frames run: rest between gestures is not 30 s of calm', () => {
    const r = rig();
    r.quality.setTier(1);
    r.run(RAISE_AFTER_MS - 10_000, 5);
    // A reader stops scrolling for a minute: nothing is measured, so nothing is earned.
    r.advance(60_000);
    r.run(5000, 5);
    expect(r.quality.tier()).toBe(1);
    r.run(8000, 5);
    expect(r.quality.tier()).toBe(2);
  });

  it('does not churn: a drop soon after a raise doubles the next wait', () => {
    const r = rig();
    r.quality.setTier(1);
    r.run(RAISE_AFTER_MS + 2500, 5);
    expect(r.quality.tier()).toBe(2);
    // It overruns at the higher tier right away and drops back.
    while (r.quality.tier() === 2) r.run(16, 30);
    expect(r.quality.tier()).toBe(1);
    // The same 32 s that raised it before no longer does.
    r.run(RAISE_AFTER_MS + 2500, 5);
    expect(r.quality.tier()).toBe(1);
    r.run(RAISE_AFTER_MS + 2500, 5);
    expect(r.quality.tier()).toBe(2);
    expect(BOUNCE_MS).toBeGreaterThan(0);
  });
});

describe('the fallback', () => {
  it('is not called while a tier is left to drop', () => {
    const r = rig();
    r.run(1500, FALLBACK_P95_MS + 10);
    expect(r.quality.tier()).toBe(2);
    expect(r.fallbacks()).toBe(0);
  });

  it('is called once when tier 0 still measures p95 > 33 ms for 5 s, with cause budget', () => {
    const r = rig();
    r.quality.setTier(0);
    r.run(FALLBACK_AFTER_MS - 1500, FALLBACK_P95_MS + 6);
    expect(r.fallbacks()).toBe(0);
    r.run(3000, FALLBACK_P95_MS + 6);
    expect(r.fallbacks()).toBe(1);
    expect(r.gov.stats().cause).toBe('budget');
    r.run(3000, FALLBACK_P95_MS + 6);
    expect(r.fallbacks()).toBe(1);
  });

  it('is not called while tier 0 is between 20 and 33 ms: slow but still flying', () => {
    const r = rig();
    r.quality.setTier(0);
    r.run(20_000, 28);
    expect(r.fallbacks()).toBe(0);
  });

  it('is forgiven by one good window', () => {
    const r = rig();
    r.quality.setTier(0);
    r.run(4000, FALLBACK_P95_MS + 6);
    r.run(2200, 10);
    r.run(4000, FALLBACK_P95_MS + 6);
    expect(r.fallbacks()).toBe(0);
  });
});

describe('the numbers the panel and telemetry read', () => {
  it('reports the last window, the tier and the ceiling', () => {
    const r = rig(2);
    r.run(1200, (i) => (i % 10 === 0 ? 18 : 6));
    const s = r.gov.stats();
    expect(s.tier).toBe(2);
    expect(s.ceiling).toBe(2);
    expect(s.frames).toBeGreaterThan(50);
    expect(s.p50).toBe(6);
    expect(s.max).toBe(18);
    expect(s.cause).toBeNull();
    r.gov.reset();
    expect(r.gov.stats().frames).toBe(0);
  });
});

describe('the driver probe', () => {
  it('keeps the ScrollDriver unless its frames measured worse than the FrameDriver, and the FrameDriver once chosen', () => {
    expect(chooseDriver(false, 'scroll', { scrollP95: 1, frameP95: 9 })).toBe('frame');
    expect(chooseDriver(true, 'scroll', { scrollP95: null, frameP95: 9 })).toBe('scroll');
    expect(chooseDriver(true, 'scroll', { scrollP95: 8, frameP95: 9 })).toBe('scroll');
    expect(chooseDriver(true, 'scroll', { scrollP95: 14, frameP95: 9 })).toBe('frame');
    expect(chooseDriver(true, 'frame', { scrollP95: 1, frameP95: 9 })).toBe('frame');
  });
});

describe('the canvas-tile refine', () => {
  it('draws at 1x while moving fast and at min(dpr, 2) otherwise', () => {
    expect(tileDpr(3, true)).toBe(1);
    expect(tileDpr(3, false)).toBe(2);
    expect(tileDpr(1.5, false)).toBe(1.5);
    expect(tileDpr(1, false)).toBe(1);
  });

  it('redraws 150 ms after the camera stops, not before, and not at all if it never moved fast', () => {
    const r = createRefine();
    expect(r.step(0, 100)).toBe(false);
    expect(r.moving()).toBe(false);
    expect(r.wakeIn(0)).toBeNull();
    expect(r.step(16, REFINE_SPEED + 500)).toBe(false);
    expect(r.moving()).toBe(true);
    // The settle counts from the last fast frame, so a stop with no frame after it still refines 150 ms later.
    expect(r.wakeIn(16)).toBe(REFINE_SETTLE_MS);
    expect(r.step(32, 0)).toBe(false);
    expect(r.wakeIn(100)).toBe(REFINE_SETTLE_MS - 84);
    expect(r.step(16 + REFINE_SETTLE_MS - 1, 0)).toBe(false);
    expect(r.step(16 + REFINE_SETTLE_MS, 0)).toBe(true);
    expect(r.moving()).toBe(false);
    expect(r.step(400, 0)).toBe(false);
  });

  it('moving again cancels a pending settle', () => {
    const r = createRefine();
    r.step(0, REFINE_SPEED + 1);
    r.step(50, 0);
    r.step(100, REFINE_SPEED + 1);
    expect(r.step(240, 0)).toBe(false);
    expect(r.step(240 + REFINE_SETTLE_MS, 0)).toBe(true);
  });

  it('knows whether a family asked for the scale', () => {
    const r = createRefine();
    expect(r.used()).toBe(false);
    r.markUsed();
    expect(r.used()).toBe(true);
  });
});

describe('the plane cap', () => {
  const plane = (y: number) => ({ rect: { x: 0, y, w: 600, h: 100 } });
  it('keeps everything that fits, and the nearest to the viewport centre when it does not, in order', () => {
    const planes = Array.from({ length: 10 }, (_, i) => plane(i * 200));
    expect(capPlanes(planes, 0, 800, 20)).toBe(planes);
    const kept = capPlanes(planes, 800, 400, 3);
    expect(kept.map((p) => p.rect.y)).toEqual([800, 1000, 1200]);
  });

  it('allows 60 on a phone tier and 120 above', () => {
    expect(MAX_POSED[0]).toBe(60);
    expect(MAX_POSED[1]).toBe(60);
    expect(MAX_POSED[2]).toBe(120);
    expect(MAX_POSED[3]).toBe(120);
  });
});
