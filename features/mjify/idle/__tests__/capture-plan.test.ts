import { describe, expect, it } from 'vitest';
import {
  alphaOf,
  applyCover,
  collapsedMargin,
  coverHidesLayer,
  fontFamilyNames,
  hitPoint,
  isCover,
  keepsScale,
  keepsWhole,
  marginPins,
  paintOrder,
  stickyBudget,
  type FlowChild,
} from '../capture-plan';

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

const block = (top: number, bottom: number, marginTop = 0, marginBottom = 0, still = true): FlowChild => ({
  kind: 'block',
  still,
  top,
  bottom,
  marginTop,
  marginBottom,
});
const other = (kind: 'inline' | 'out' | 'stop'): FlowChild => ({
  kind,
  still: false,
  top: 0,
  bottom: 0,
  marginTop: 0,
  marginBottom: 0,
});

describe('collapsedMargin', () => {
  it('keeps the larger of two positive margins', () => expect(collapsedMargin(12, 0)).toBe(12));
  it('does not add positive margins', () => expect(collapsedMargin(12, 8)).toBe(12));
  it('subtracts a negative margin from the largest positive one', () => expect(collapsedMargin(12, -4)).toBe(8));
  it('takes the most negative when both are negative', () => expect(collapsedMargin(-6, -4)).toBe(-6));
  it('is zero for no margins', () => expect(collapsedMargin(0, 0)).toBe(0));
});

describe('marginPins', () => {
  it('pins a margin lost after a block', () =>
    expect(marginPins(0, [block(0, 93), block(105, 500)])).toEqual([
      { index: 0, marginBottom: 0 },
      { index: 1, marginTop: 12 },
    ]));

  it('leaves alone a gap the two margins explain', () => {
    expect(marginPins(0, [block(0, 50, 0, 12), block(62, 100)])).toEqual([]);
    expect(marginPins(0, [block(0, 50, 0, 12), block(62, 100, 8, 0)])).toEqual([]);
    expect(marginPins(0, [block(0, 50, 0, 12), block(58, 100, -4, 0)])).toEqual([]);
  });

  it('measures the first child against the content edge', () => {
    expect(marginPins(10, [block(10, 40, 16, 0)])).toEqual([]);
    expect(marginPins(10, [block(26, 40, 16, 0)])).toEqual([]);
    expect(marginPins(10, [block(30, 40, 16, 0)])).toEqual([{ index: 0, marginTop: 20 }]);
  });

  it('loses the edge at a line of text and starts a new one at the next block', () =>
    expect(marginPins(0, [block(0, 50), other('inline'), block(70, 90), block(100, 120)])).toEqual([
      { index: 2, marginBottom: 0 },
      { index: 3, marginTop: 10 },
    ]));

  it('neither pins nor measures from a box that is not in place', () =>
    expect(marginPins(0, [block(0, 50), block(60, 80, 0, 0, false), block(95, 120)])).toEqual([]));

  it('does not take a box with no height as the edge', () => {
    expect(marginPins(0, [block(0, 50, 0, 8), block(58, 58), block(66, 100, 16, 0)])).toEqual([]);
    expect(marginPins(0, [block(0, 50, 0, 8), block(58, 58), block(70, 100, 16, 0)])).toEqual([
      { index: 0, marginBottom: 0 },
      { index: 2, marginTop: 20 },
    ]);
  });

  it('skips out-of-flow children', () =>
    expect(marginPins(0, [block(0, 93), other('out'), block(105, 500)])).toEqual([
      { index: 0, marginBottom: 0 },
      { index: 2, marginTop: 12 },
    ]));

  it('pins nothing past a stop', () =>
    expect(marginPins(0, [block(0, 93), other('stop'), block(105, 500)])).toEqual([]));

  it('counts a bottom margin already pinned to zero as zero afterwards', () =>
    expect(marginPins(0, [block(0, 50, 0, 20), block(60, 60), block(70, 100)])).toEqual([
      { index: 0, marginBottom: 0 },
      { index: 1, marginTop: 10 },
      { index: 2, marginTop: 20 },
    ]));

  it('leaves alone a gap within the tolerance of the collapsed margin', () =>
    expect(marginPins(0, [block(0, 50, 0, 12), block(62.04, 100)])).toEqual([]));

  it('pins a gap just past the tolerance of the collapsed margin', () =>
    expect(marginPins(0, [block(0, 50, 0, 12), block(62.06, 100)]).map((p) => p.index)).toEqual([0, 1]));
});

describe('keepsWhole', () => {
  const B = { display: 'block', alignItems: 'normal' };
  const div = { tag: 'DIV', display: 'block', alignSelf: 'auto', hasChildren: true };

  it('keeps an inline-level box with children', () =>
    expect(keepsWhole({ tag: 'BUTTON', display: 'inline-flex', alignSelf: 'auto', hasChildren: true }, B)).toBe(true));
  it('empties an inline box with no children', () =>
    expect(keepsWhole({ tag: 'SPAN', display: 'inline', alignSelf: 'auto', hasChildren: false }, B)).toBe(false));
  it('empties a replaced element', () =>
    expect(keepsWhole({ tag: 'IMG', display: 'inline', alignSelf: 'auto', hasChildren: true }, B)).toBe(false));
  it('matches replaced tags in any case', () =>
    expect(keepsWhole({ tag: 'svg', display: 'inline', alignSelf: 'auto', hasChildren: true }, B)).toBe(false));
  it('empties a plain block', () => expect(keepsWhole(div, B)).toBe(false));
  it('keeps an item of a baseline-aligned flex container', () =>
    expect(keepsWhole(div, { display: 'flex', alignItems: 'baseline' })).toBe(true));
  it('empties an item of a centered flex container', () =>
    expect(keepsWhole(div, { display: 'flex', alignItems: 'center' })).toBe(false));
  it('keeps an item that aligns itself to the baseline', () =>
    expect(keepsWhole({ ...div, alignSelf: 'baseline' }, { display: 'grid', alignItems: 'start' })).toBe(true));
  it('empties an item that aligns itself elsewhere', () =>
    expect(keepsWhole({ ...div, alignSelf: 'center' }, { display: 'flex', alignItems: 'baseline' })).toBe(false));
  it('ignores align-self outside flex and grid', () =>
    expect(keepsWhole({ ...div, alignSelf: 'baseline' }, B)).toBe(false));
});

describe('fontFamilyNames', () => {
  it('splits a font stack into unquoted lower-case names', () =>
    expect(fontFamilyNames(`'DM Sans', "DM Sans Fallback", system-ui, sans-serif`)).toEqual([
      'dm sans',
      'dm sans fallback',
      'system-ui',
      'sans-serif',
    ]));
  it('drops empty entries', () => expect(fontFamilyNames(' , Menlo,')).toEqual(['menlo']));
  it('has no names for an empty value', () => expect(fontFamilyNames('')).toEqual([]));
});

describe('keepsScale', () => {
  const plain = { transform: 'none', rotate: 'none', scale: 'none', zoom: '1' };
  it('keeps the scale of a plain box', () => expect(keepsScale(plain)).toBe(true));
  it('keeps the scale where the browser has none of the properties', () =>
    expect(keepsScale({ transform: '', rotate: '', scale: '', zoom: '' })).toBe(true));
  it('keeps the scale under a move', () =>
    expect(keepsScale({ ...plain, transform: 'matrix(1, 0, 0, 1, 12, -40.5)' })).toBe(true));
  it('does not keep the scale under a scaling matrix', () =>
    expect(keepsScale({ ...plain, transform: 'matrix(0.5, 0, 0, 0.5, 0, 0)' })).toBe(false));
  it('does not keep the scale under a 3d matrix', () =>
    expect(keepsScale({ ...plain, transform: 'matrix3d(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1)' })).toBe(
      false,
    ));
  it('does not keep the scale under scale', () => expect(keepsScale({ ...plain, scale: '0.5' })).toBe(false));
  it('does not keep the scale under rotate', () => expect(keepsScale({ ...plain, rotate: '10deg' })).toBe(false));
  it('does not keep the scale under zoom', () => expect(keepsScale({ ...plain, zoom: '1.5' })).toBe(false));
});
