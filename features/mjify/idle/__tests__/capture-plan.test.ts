import { describe, expect, it } from 'vitest';
import { alphaOf, applyCover, coverHidesLayer, hitPoint, isCover, paintOrder, stickyBudget } from '../capture-plan';

const layer = (name: string, o: { fixed?: boolean; z?: number; order?: number; covers?: boolean } = {}) => ({
  name,
  fixed: o.fixed ?? true,
  z: o.z ?? 0,
  order: o.order ?? 0,
  covers: o.covers ?? false,
});

describe('paintOrder', () => {
  it('puts negative fixed layers before the base, ascending then by document order', () => {
    const { below } = paintOrder([
      layer('b', { z: -1, order: 5 }),
      layer('a', { z: -3, order: 9 }),
      layer('c', { z: -1, order: 2 }),
    ]);
    expect(below.map((l) => l.name)).toEqual(['a', 'c', 'b']);
  });

  it('orders the others by z then document order, auto as 0, fixed and sticky together', () => {
    const { below, above } = paintOrder([
      layer('hi', { z: 10, order: 1 }),
      layer('sticky', { fixed: false, z: 0, order: 4 }),
      layer('auto', { z: 0, order: 2 }),
      layer('negSticky', { fixed: false, z: -2, order: 3 }),
    ]);
    expect(below).toEqual([]);
    expect(above.map((l) => l.name)).toEqual(['negSticky', 'auto', 'sticky', 'hi']);
  });
});

describe('cover rule', () => {
  const full = { canvas: false, containsSquare: true, opacity: 1, backgroundAlpha: 1 };

  it('an opaque layer that contains the square covers', () => {
    expect(isCover(full)).toBe(true);
  });

  it('a canvas, a translucent or a partial layer does not', () => {
    expect(isCover({ ...full, canvas: true })).toBe(false);
    expect(isCover({ ...full, opacity: 0.9 })).toBe(false);
    expect(isCover({ ...full, backgroundAlpha: 0.5 })).toBe(false);
    expect(isCover({ ...full, containsSquare: false })).toBe(false);
  });

  it('drops the base and everything before a cover that comes after it', () => {
    const header = layer('header', { order: 1 });
    const cover = layer('cover', { z: 5, order: 2, covers: true });
    const toast = layer('toast', { z: 9, order: 3 });
    const sticky = layer('sticky', { fixed: false, z: 6, order: 4 });
    const r = applyCover([], paintOrder([header, cover, toast, sticky]).above);
    expect(r.base).toBe(false);
    expect(r.above.map((l) => l.name)).toEqual(['cover', 'toast']);
  });

  it('keeps the base when the cover is a negative layer, and drops what is before the cover', () => {
    const early = layer('early', { z: -5, order: 1 });
    const cover = layer('cover', { z: -1, order: 2, covers: true });
    const { below, above } = paintOrder([early, cover, layer('top', { order: 3 })]);
    const r = applyCover(below, above);
    expect(r.base).toBe(true);
    expect(r.below.map((l) => l.name)).toEqual(['cover']);
    expect(r.above.map((l) => l.name)).toEqual(['top']);
  });

  it('uses the last cover and drops nothing when there is none', () => {
    const a = layer('a', { z: 1, covers: true, order: 1 });
    const b = layer('b', { z: 2, covers: true, order: 2 });
    expect(applyCover([], [a, b]).above.map((l) => l.name)).toEqual(['b']);
    const plain = [layer('x', { order: 1 }), layer('y', { order: 2 })];
    const r = applyCover([], plain);
    expect(r.base).toBe(true);
    expect(r.above).toHaveLength(2);
  });
});

describe('stickyBudget', () => {
  it('fills what is left of the limit in document order', () => {
    expect(stickyBudget(6, ['a', 'b', 'c'], 8)).toEqual(['a', 'b']);
    expect(stickyBudget(8, ['a'], 8)).toEqual([]);
    expect(stickyBudget(0, ['a', 'b'], 8)).toEqual(['a', 'b']);
  });
});

describe('alphaOf', () => {
  it('reads alpha from every form a computed color takes', () => {
    expect(alphaOf('rgb(10, 20, 30)')).toBe(1);
    expect(alphaOf('rgba(0, 0, 0, 0)')).toBe(0);
    expect(alphaOf('rgba(0, 0, 0, 0.5)')).toBe(0.5);
    expect(alphaOf('rgb(0 0 0 / 25%)')).toBe(0.25);
    expect(alphaOf('color(srgb 1 0 0 / 0.4)')).toBe(0.4);
    expect(alphaOf('color(srgb 1 0 0)')).toBe(1);
    expect(alphaOf('oklch(0.5 0.1 200 / 0)')).toBe(0);
    expect(alphaOf('transparent')).toBe(0);
  });
});

describe('hitPoint', () => {
  const square = { left: 240, top: 0, size: 800 };

  it('is the center of the part of the rect inside the square', () => {
    expect(hitPoint({ left: 0, top: 0, right: 1280, bottom: 50 }, square)).toEqual({ x: 640, y: 25 });
    expect(hitPoint({ left: 100, top: 700, right: 500, bottom: 900 }, square)).toEqual({ x: 370, y: 750 });
  });

  it('is null when the rect misses the square', () => {
    expect(hitPoint({ left: 0, top: 0, right: 240, bottom: 50 }, square)).toBeNull();
  });
});

describe('coverHidesLayer', () => {
  const inCover = (e: string) => e.startsWith('cover');
  const inLayer = (e: string) => e.startsWith('layer');

  it('drops the layer when the cover is listed first', () => {
    expect(coverHidesLayer(['cover-child', 'cover', 'layer'], inCover, inLayer)).toBe(true);
  });

  it('keeps the layer when it is listed first', () => {
    expect(coverHidesLayer(['layer-child', 'cover', 'layer'], inCover, inLayer)).toBe(false);
  });

  it('keeps a layer the hit test does not list', () => {
    expect(coverHidesLayer(['cover', 'body'], inCover, inLayer)).toBe(false);
  });

  it('keeps the layer when the cover is not listed', () => {
    expect(coverHidesLayer(['layer', 'body'], inCover, inLayer)).toBe(false);
  });
});
