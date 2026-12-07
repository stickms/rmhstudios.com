import { describe, expect, it } from 'vitest';
import {
  DRAW_BRUSH_BLACK,
  DRAW_BRUSH_COLOR,
  DRAW_BRUSH_FEATHER,
  DRAW_COLORS,
  DRAW_FORCE_BASE,
  DRAW_FORCE_PER_STROKE,
  DRAW_SIDE,
} from '../constants';
import { brushSegment, createDrawState, drawColorsRgb, drawColorsRgba, strokeForce } from '../draw';

const CELLS = DRAW_SIDE * DRAW_SIDE;

/** Every cell far away except cell 0, which sits at the origin. */
function farPositions(): Float32Array {
  const p = new Float32Array(CELLS * 2).fill(5000);
  p[0] = 0;
  p[1] = 0;
  return p;
}

describe('createDrawState', () => {
  it('starts blank with stroke id 0', () => {
    const s = createDrawState();
    expect(s.colors.length).toBe(CELLS * 3);
    expect(s.colors.every((c) => c === 1)).toBe(true);
    expect(s.strokeIds.every((v) => v === 0)).toBe(true);
    expect(s.strokeCount).toBe(0);
  });
});

describe('brushSegment', () => {
  it('blends a cell at the brush toward black by half, then by half again', () => {
    const s = createDrawState();
    const p = farPositions();
    expect(brushSegment(s, p, null, { x: 0, y: 0 }, DRAW_COLORS[0], 1)).toEqual([0]);
    expect(s.colors[0]).toBe(0.5);
    expect(s.colors[2]).toBe(0.5);
    brushSegment(s, p, null, { x: 0, y: 0 }, DRAW_COLORS[0], 1);
    expect(s.colors[0]).toBe(0.25);
    expect(s.strokeIds[0]).toBe(1);
    expect(s.strokeIds[1]).toBe(0);
    expect(s.colors[3]).toBe(1);
  });

  it('feathers the edge: reach + feather / 2 gets alpha 0.25, reach + feather is untouched', () => {
    const s = createDrawState();
    const p = farPositions();
    p[0] = DRAW_BRUSH_BLACK + DRAW_BRUSH_FEATHER / 2;
    expect(brushSegment(s, p, null, { x: 0, y: 0 }, DRAW_COLORS[0], 1)).toEqual([0]);
    expect(s.colors[0]).toBe(0.75);
    const t = createDrawState();
    p[0] = DRAW_BRUSH_BLACK + DRAW_BRUSH_FEATHER;
    expect(brushSegment(t, p, null, { x: 0, y: 0 }, DRAW_COLORS[0], 1)).toEqual([]);
    expect(t.colors[0]).toBe(1);
    expect(t.strokeIds[0]).toBe(0);
  });

  it('uses the wider reach for colored brushes', () => {
    const s = createDrawState();
    const p = farPositions();
    p[0] = DRAW_BRUSH_BLACK + 2;
    expect(brushSegment(s, p, null, { x: 0, y: 0 }, DRAW_COLORS[1], 1)).toEqual([0]);
    expect(DRAW_BRUSH_COLOR).toBeGreaterThan(DRAW_BRUSH_BLACK);
  });

  it('paints along a segment', () => {
    const s = createDrawState();
    const p = farPositions();
    p[0] = 50;
    p[1] = 3;
    expect(brushSegment(s, p, { x: 0, y: 0 }, { x: 100, y: 0 }, DRAW_COLORS[0], 2)).toEqual([0]);
    expect(brushSegment(createDrawState(), p, { x: 0, y: 0 }, { x: 10, y: 0 }, DRAW_COLORS[0], 2)).toEqual([]);
  });
});

describe('strokeForce', () => {
  it('is the base plus the root of the stroke term', () => {
    expect(strokeForce(1)).toBe(DRAW_FORCE_BASE + Math.sqrt(1 * DRAW_FORCE_PER_STROKE));
    expect(strokeForce(1)).toBe(0.05 + Math.sqrt(0.004));
  });
});

describe('color export', () => {
  it('drawColorsRgb maps 1.0 to 255 and 0.5 to 128', () => {
    const s = createDrawState();
    s.colors[0] = 0.5;
    const rgb = drawColorsRgb(s);
    expect(rgb.length).toBe(CELLS * 3);
    expect(rgb[0]).toBe(128);
    expect(rgb[3]).toBe(255);
  });

  it('drawColorsRgba adds an opaque alpha', () => {
    const s = createDrawState();
    s.colors[0] = 0;
    const rgba = drawColorsRgba(s);
    expect(rgba.length).toBe(CELLS * 4);
    expect([...rgba.subarray(0, 4)]).toEqual([0, 255, 255, 255]);
  });
});
