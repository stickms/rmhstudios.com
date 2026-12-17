import { describe, expect, it } from 'vitest';
import { arrowPath, blobPath, blobPoints, boltPath, jitterPolygonCss, polygonCss, ribbonPath, scribblePath, splatCss, splatPath, starburstCss, starburstPath, tapeCss, tornRectPath, wobbleLine } from '../organic';

const commands = (d: string) => d.match(/[A-Za-z]/g) ?? [];

describe('organic shapes', () => {
  it('are the same for a seed and differ between seeds', () => {
    expect(blobPath({ seed: 3, cx: 50, cy: 50, r: 40 })).toBe(blobPath({ seed: 3, cx: 50, cy: 50, r: 40 }));
    expect(blobPath({ seed: 3, cx: 50, cy: 50, r: 40 })).not.toBe(blobPath({ seed: 4, cx: 50, cy: 50, r: 40 }));
  });

  it('draw a blob from many straight steps, never an arc or a curve', () => {
    const d = blobPath({ seed: 7, cx: 0, cy: 0, r: 100 });
    const cmds = commands(d);
    expect(cmds.filter((c) => c === 'L').length).toBeGreaterThanOrEqual(96);
    expect(cmds.join('')).not.toMatch(/[ACQSTHVacqsthv]/);
    expect(d.endsWith('Z')).toBe(true);
  });

  it('never draw a circle: the radius wanders by at least 8 per cent', () => {
    const pts = blobPoints({ seed: 11, cx: 0, cy: 0, r: 100 });
    const radii = pts.map(([x, y]) => Math.hypot(x, y));
    expect(Math.max(...radii) - Math.min(...radii)).toBeGreaterThanOrEqual(8);
  });

  it('move when t moves, and stay closed', () => {
    const a = blobPath({ seed: 2, cx: 0, cy: 0, r: 50, t: 0 });
    const b = blobPath({ seed: 2, cx: 0, cy: 0, r: 50, t: 0.5 });
    expect(a).not.toBe(b);
    expect(commands(b).filter((c) => c === 'L').length).toBe(commands(a).filter((c) => c === 'L').length);
  });

  it('tear the four sides of a sheet with at least 40 points a side', () => {
    const d = tornRectPath({ seed: 5, w: 300, h: 200 });
    expect(commands(d).filter((c) => c === 'L').length).toBeGreaterThanOrEqual(160);
    expect(commands(d).join('')).not.toMatch(/[ACQSTHV]/i);
  });

  it('wobble a stroke between two points without ever drawing it straight', () => {
    const d = wobbleLine({ seed: 1, x1: 0, y1: 0, x2: 200, y2: 0 });
    const ys = [...d.matchAll(/[ML]\s*(-?[\d.]+)[ ,](-?[\d.]+)/g)].map((m) => Number(m[2]));
    expect(ys.length).toBeGreaterThanOrEqual(20);
    expect(new Set(ys.map((y) => y.toFixed(1))).size).toBeGreaterThan(5);
  });

  it('write CSS polygons with at least 60 vertices in percentages', () => {
    const p = polygonCss({ seed: 9 });
    expect(p.startsWith('polygon(')).toBe(true);
    expect(p.split(',').length).toBeGreaterThanOrEqual(60);
    for (const v of p.slice(8, -1).split(',')) expect(v.trim()).toMatch(/^-?[\d.]+% -?[\d.]+%$/);
    const j = jitterPolygonCss({ seed: 9 });
    expect(j.split(',').length).toBeGreaterThanOrEqual(60);
  });

  it('draw the second-pass families from straight steps only, deterministic per seed', () => {
    const paths = [
      starburstPath({ seed: 1, cx: 0, cy: 0, r: 80 }),
      splatPath({ seed: 2, cx: 0, cy: 0, r: 60 }),
      boltPath({ seed: 3, x1: 0, y1: 0, x2: 300, y2: 40, w: 14 }),
      ribbonPath({ seed: 4, x1: 0, y1: 0, x2: 400, y2: 0, w: 40 }),
      scribblePath({ seed: 5, x: 0, y: 0, w: 200, h: 60 }),
      arrowPath({ seed: 6, x1: 0, y1: 0, x2: 200, y2: 80 }),
    ];
    for (const d of paths) {
      expect(commands(d).join('')).not.toMatch(/[ACQSTHVacqsthv]/);
      expect(commands(d).filter((c) => c === 'L').length).toBeGreaterThanOrEqual(30);
      expect(d).not.toMatch(/NaN/);
    }
    expect(starburstPath({ seed: 1, cx: 0, cy: 0, r: 80 })).toBe(paths[0]);
    for (const c of [starburstCss({ seed: 7 }), splatCss({ seed: 8 }), tapeCss({ seed: 9 })]) {
      expect(c).toMatch(/^polygon\(/);
      expect(c).not.toMatch(/NaN/);
    }
  });
});
