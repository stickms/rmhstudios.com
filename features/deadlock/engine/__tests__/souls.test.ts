import { describe, expect, it } from 'vitest';
import {
  MAX_SOULS,
  createSoulField,
  drawSoulField,
  resizeSoulField,
  soulAlpha,
  soulCount,
  stepSoulField,
} from '../souls';

describe('the soul field', () => {
  it('follows the area, within its bounds', () => {
    expect(soulCount(100, 100)).toBe(10);
    expect(soulCount(1200, 300)).toBe(24);
    expect(soulCount(4000, 2000)).toBe(MAX_SOULS);
    const field = createSoulField(1200, 300, 7);
    expect(field.count).toBe(24);
    resizeSoulField(field, 300, 300);
    expect(field.count).toBe(10);
  });

  it('rises with no pointer, and stays in the field', () => {
    const field = createSoulField(800, 400, 3);
    const mean = () => field.y.slice(0, field.count).reduce((n, y) => n + y, 0) / field.count;
    // From the start of every life, and for under the shortest one, so no mote respawns at the bottom meanwhile.
    field.age.fill(0);
    const before = mean();
    for (let i = 0; i < 30; i++) stepSoulField(field, 1 / 30, null);
    expect(mean()).toBeLessThan(before);
    for (let i = 0; i < 900; i++) stepSoulField(field, 1 / 30, null);
    for (let i = 0; i < field.count; i++) {
      expect(field.y[i]).toBeGreaterThan(-13);
      expect(field.y[i]).toBeLessThan(400 + 40);
    }
  });

  it('collects a mote that reaches the pointer', () => {
    const field = createSoulField(400, 400, 11);
    const x = field.x[0]!;
    const y = field.y[0]!;
    // The sway is drawn, not stepped: the stepped position is what the pointer meets.
    expect(stepSoulField(field, 1 / 30, { x, y: y - 14 * (1 / 30) })).toBeGreaterThanOrEqual(1);
    expect(field.taken[0]).toBe(1);
  });

  it('pulls near motes toward the pointer and leaves far ones', () => {
    const field = createSoulField(1000, 400, 5);
    field.x[0] = 500;
    field.y[0] = 200;
    field.x[1] = 50;
    field.y[1] = 200;
    stepSoulField(field, 1 / 30, { x: 600, y: 200 });
    expect(field.px[0]).toBeGreaterThan(0);
    expect(field.px[1]).toBe(0);
  });

  it('fades in and out over a life', () => {
    expect(soulAlpha(0, 5)).toBe(0);
    expect(soulAlpha(0.5, 5)).toBeCloseTo(0.5);
    expect(soulAlpha(2.5, 5)).toBe(1);
    expect(soulAlpha(4.5, 5)).toBeCloseTo(0.25);
    expect(soulAlpha(5, 5)).toBe(0);
  });

  it('draws at most one sprite a mote and leaves the alpha as it found it', () => {
    const field = createSoulField(800, 400, 9);
    let draws = 0;
    let clears = 0;
    const ctx = {
      globalAlpha: 1,
      clearRect: () => void clears++,
      drawImage: (_s: string, _x: number, _y: number, w: number) => {
        draws++;
        expect(w).toBeGreaterThan(0);
      },
    };
    drawSoulField(field, ctx, 'sprite', 1.5);
    expect(clears).toBe(1);
    expect(draws).toBeGreaterThan(0);
    expect(draws).toBeLessThanOrEqual(field.count);
    expect(ctx.globalAlpha).toBe(1);
  });
});
