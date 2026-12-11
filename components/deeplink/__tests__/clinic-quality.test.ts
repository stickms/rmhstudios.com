/**
 * The clinic stage's quality ladder and visibility rules (`stage/quality.ts`, `stage/route.ts`): the tier a machine starts on,
 * the pixel budget, how the governor moves, and which pieces can be seen from where. Pure arithmetic; no three.js, no canvas.
 */
import { describe, expect, it } from 'vitest';
import { dprFor, LEVELS, levelOf, QualityGovernor, TIERS, tierFor, wantsAntialias } from '../clinic/stage/quality';
import { PIECES, ROUTE_LENGTH, STATIONS, visiblePieces } from '../clinic/stage/route';

describe('tier choice', () => {
  it('starts a capable desktop on high and weak signals lower', () => {
    expect(tierFor({ memory: 8, cores: 8, mobile: false, pixels: 2e6 })).toBe('high');
    expect(tierFor({ cores: 8, mobile: false, pixels: 2e6 })).toBe('high');
    expect(tierFor({ memory: 4, cores: 8, mobile: false, pixels: 2e6 })).toBe('medium');
    expect(tierFor({ memory: 8, cores: 4, mobile: false, pixels: 2e6 })).toBe('medium');
    expect(tierFor({ memory: 8, cores: 8, mobile: true, pixels: 1e6 })).toBe('medium');
    expect(tierFor({ memory: 8, cores: 8, mobile: false, pixels: 1.2e7 })).toBe('medium');
    expect(tierFor({ memory: 2, cores: 8, mobile: false, pixels: 2e6 })).toBe('low');
    expect(tierFor({ memory: 8, cores: 2, mobile: false, pixels: 2e6 })).toBe('low');
  });

  it('orders the ladder best first, two steps a tier', () => {
    expect(LEVELS.map((l) => `${l.tier}${l.sub}`)).toEqual(['high0', 'high1', 'medium0', 'medium1', 'low0', 'low1']);
    expect(levelOf('medium')).toBe(2);
    expect(TIERS.low.idleFps).toBe(0);
    expect(TIERS.high.idleFps).toBeLessThanOrEqual(30);
  });
});

describe('pixel budget', () => {
  const canvasPixels = (spec: (typeof TIERS)['high'], w: number, h: number, real: number, sub = 0) => {
    const d = dprFor(spec, w, h, real, sub);
    return w * h * d * d;
  };
  it('caps the ratio at 1.5 on desktop and the canvas at the tier budget on any screen', () => {
    expect(dprFor(TIERS.high, 1280, 800, 3, 0)).toBeCloseTo(1.5 > Math.sqrt(2.5e6 / (1280 * 800)) ? Math.sqrt(2.5e6 / (1280 * 800)) : 1.5, 5);
    for (const [w, h, real] of [[1280, 800, 2], [1440, 900, 2], [1920, 1080, 1], [2560, 1440, 2], [3840, 2160, 2], [390, 844, 3]] as const) {
      expect(canvasPixels(TIERS.high, w, h, real)).toBeLessThanOrEqual(2.5e6 + 1);
      expect(canvasPixels(TIERS.medium, w, h, real)).toBeLessThanOrEqual(1.6e6 + 1);
      expect(canvasPixels(TIERS.low, w, h, real)).toBeLessThanOrEqual(0.9e6 + 1);
    }
    expect(dprFor(TIERS.low, 1280, 800, 2, 0)).toBeLessThanOrEqual(1);
  });
  it('the second step has fewer pixels', () => {
    expect(canvasPixels(TIERS.high, 1280, 800, 2, 1)).toBeLessThan(canvasPixels(TIERS.high, 1280, 800, 2, 0));
  });
  it('multisamples only a small, low-ratio canvas', () => {
    expect(wantsAntialias(TIERS.high, 1280, 800, 1)).toBe(true);
    expect(wantsAntialias(TIERS.high, 1280, 800, 1.5)).toBe(false);
    expect(wantsAntialias(TIERS.high, 2560, 1440, 1)).toBe(false);
    expect(wantsAntialias(TIERS.low, 800, 600, 1)).toBe(false);
  });
});

describe('governor', () => {
  const feed = (g: QualityGovernor, ms: number, seconds: number) => {
    let moved: number | null = null;
    for (let t = 0; t < seconds * 1000; t += ms) moved = g.push(ms) ?? moved;
    return moved;
  };
  it('steps down within a second of slow frames', () => {
    const g = new QualityGovernor(0, 0, 5);
    expect(feed(g, 40, 0.52)).toBe(1);
  });
  it('holds on frames inside the budget', () => {
    const g = new QualityGovernor(0, 0, 5);
    expect(feed(g, 16.7, 30)).toBeNull();
    expect(g.level).toBe(0);
  });
  it('steps back up only after several seconds of good frames, and not past the start', () => {
    const g = new QualityGovernor(0, 0, 5);
    feed(g, 40, 0.52);
    expect(g.level).toBe(1);
    expect(feed(g, 16.7, 3)).toBeNull();
    expect(feed(g, 16.7, 7)).toBe(0);
    feed(g, 16.7, 30);
    expect(g.level).toBe(0);
  });
  it('closes a step that was slow when tried again', () => {
    const g = new QualityGovernor(0, 0, 5);
    feed(g, 40, 0.52);
    feed(g, 16.7, 7);
    expect(g.level).toBe(0);
    feed(g, 40, 0.52);
    expect(g.level).toBe(1);
    feed(g, 16.7, 20);
    expect(g.level).toBe(1);
    feed(g, 16.7, 60);
    expect(g.level).toBe(0);
  });
  it('never steps past the ceiling', () => {
    const g = new QualityGovernor(0, 0, 1);
    feed(g, 80, 10);
    expect(g.level).toBe(1);
  });
});

describe('what can be seen', () => {
  it('always includes the camera\'s own piece first and the next one', () => {
    for (let s = 0; s <= ROUTE_LENGTH; s += 0.5) {
      const seen = visiblePieces(s);
      const here = PIECES.findIndex((p) => s < p.s1);
      const idx = here < 0 ? PIECES.length - 1 : here;
      expect(seen[0]).toBe(idx);
      if (idx < PIECES.length - 1) expect(seen).toContain(idx + 1);
    }
  });
  it('shows fewer pieces than the whole building, and the room\'s own piece at every rest', () => {
    for (const st of STATIONS) {
      const seen = visiblePieces(st.s);
      expect(seen).toContain(st.piece.index);
      expect(seen.length).toBeLessThan(PIECES.length - 5);
    }
  });
  it('is not blocked by a bend: nothing past a turning piece, except the piece itself', () => {
    // From the research bay the junction (which turns) is seen, the scan room beyond its bend is not.
    const research = PIECES.findIndex((p) => p.def.id === 'research');
    const seen = visiblePieces(PIECES[research]!.s0 + 1);
    expect(seen).toContain(research + 1);
    expect(seen).not.toContain(research + 2);
  });
});
