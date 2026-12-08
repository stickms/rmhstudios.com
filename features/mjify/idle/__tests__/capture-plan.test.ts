import { describe, expect, it } from 'vitest';
import {
  alphaOf,
  applyCover,
  baseOverLayer,
  collapsedMargin,
  coverHidesLayer,
  faceIdentity,
  firstLetterHosts,
  fontFaceRules,
  fontFamilyNames,
  hitGrid,
  hitPoint,
  isCover,
  keepsScale,
  keepsWhole,
  GRID_PROBE_SIZES,
  laidOutInDevicePixels,
  layoutPx,
  layoutSizesIn,
  measuredOffset,
  withVariables,
  measuredPx,
  nearSide,
  localReferences,
  marginPins,
  movedBy,
  nestedSelector,
  paintOrder,
  partInFront,
  pastGrid,
  rotateOf,
  scaleOf,
  shadowReach,
  probeText,
  probeWeight,
  projects,
  reachesBehindViewer,
  renderingMarks,
  shieldInnerReferences,
  wholePictureSide,
  numberLineHeightUnits,
  familiesNotDrawn,
  familyList,
  leadingWebFamilies,
  showsBack,
  stickyBudget,
  unicodeRanges,
  withFailedFontFaces,
  type FlowChild,
} from '../capture-plan';

const layer = (
  name: string,
  o: { fixed?: boolean; z?: number; order?: number; covers?: boolean; under?: boolean } = {},
) => ({
  name,
  fixed: o.fixed ?? true,
  z: o.z ?? 0,
  order: o.order ?? 0,
  covers: o.covers ?? false,
  under: o.under ?? false,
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

  it('puts the layers the page paints over before the base, after the negative fixed ones', () => {
    const { below, above } = paintOrder([
      layer('underSticky', { fixed: false, z: 0, order: 3, under: true }),
      layer('underFixed', { z: 0, order: 4, under: true }),
      layer('neg', { z: -1, order: 5 }),
      layer('plain', { fixed: false, z: 0, order: 1 }),
    ]);
    expect(below.map((l) => l.name)).toEqual(['neg', 'underSticky', 'underFixed']);
    expect(above.map((l) => l.name)).toEqual(['plain']);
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

describe('hitGrid', () => {
  const square = { left: 240, top: 0, size: 800 };

  it('is a 3 x 3 grid of centers over a rect inside the square, row by row', () => {
    const pts = hitGrid({ left: 300, top: 60, right: 600, bottom: 360 }, square);
    expect(pts).toHaveLength(9);
    expect(pts[0]).toEqual({ x: 350, y: 110 });
    expect(pts[1]).toEqual({ x: 450, y: 110 });
    expect(pts[4]).toEqual({ x: 450, y: 210 });
    expect(pts[8]).toEqual({ x: 550, y: 310 });
  });

  it('is clipped to the square for a rect that overhangs it', () => {
    const pts = hitGrid({ left: 0, top: 0, right: 1280, bottom: 90 }, square);
    expect(pts).toHaveLength(9);
    expect(pts[0]).toEqual({ x: 240 + 800 / 6, y: 15 });
    expect(pts[8]).toEqual({ x: 1040 - 800 / 6, y: 75 });
  });

  it('is empty when the rect misses the square', () => {
    expect(hitGrid({ left: 0, top: 0, right: 240, bottom: 50 }, square)).toEqual([]);
  });
});

describe('baseOverLayer', () => {
  const inLayer = (e: string) => e.startsWith('layer');
  const inBase = (e: string) => e.startsWith('base');
  const baseFirst = ['base-text', 'layer', 'html'];
  const layerFirst = ['layer', 'base-text', 'html'];
  const run = (samples: string[][]) => baseOverLayer(samples, inLayer, inBase);

  it('is true when every sample lists the base first', () => {
    expect(run(Array(9).fill(baseFirst))).toBe(true);
  });

  it('is false when every sample lists the layer first', () => {
    expect(run(Array(9).fill(layerFirst))).toBe(false);
  });

  it('follows a 5 to 4 majority either way', () => {
    expect(run([...Array(5).fill(baseFirst), ...Array(4).fill(layerFirst)])).toBe(true);
    expect(run([...Array(4).fill(baseFirst), ...Array(5).fill(layerFirst)])).toBe(false);
  });

  it('does not count a sample that does not list the layer', () => {
    expect(run([...Array(8).fill(['base-text', 'html']), layerFirst])).toBe(false);
    expect(run([...Array(8).fill(['base-text', 'html']), baseFirst])).toBe(true);
  });

  it('does not count a sample that lists the layer and nothing of the base', () => {
    // Rows that scroll over a sticky stage cover a third of it; the rest of the stage shows no row.
    expect(run([...Array(6).fill(['layer', 'html']), ...Array(3).fill(baseFirst)])).toBe(true);
    expect(run([['layer', 'html'], ['layer'], layerFirst])).toBe(false);
    expect(run([['layer', 'html'], ['layer']])).toBe(false);
  });

  it('keeps the layer in place on a tie or with no samples', () => {
    expect(run([baseFirst, layerFirst])).toBe(false);
    expect(run([])).toBe(false);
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

  it('does not measure the first child where the content edge is not known', () => {
    // A cell under a collapsed border, or one that centers its content: the box starts below the edge.
    expect(marginPins(null, [block(30.5, 50.5), block(50.5, 64.5)])).toEqual([]);
    expect(marginPins(null, [block(30, 50), block(62, 100)])).toEqual([
      { index: 0, marginBottom: 0 },
      { index: 1, marginTop: 12 },
    ]);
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

describe('fontFaceRules', () => {
  const sans = `@font-face { font-family: "DM Sans"; font-style: normal; font-display: swap; font-weight: 100 1000; src: url("data:font/woff2;base64,AAAA") }`;
  const script = `@font-face{font-family:'Pinyon Script';font-style:italic;src:url(data:font/woff2;base64,BBBB)}`;
  const css = `.a { color: red }\n${sans}\n${script}\n.b { margin: 0 }`;

  it('reads the family, style, weight and range of each rule', () => {
    expect(fontFaceRules(css)).toEqual([
      { text: sans, family: 'DM Sans', style: 'normal', weight: '100 1000', range: '' },
      { text: script, family: 'Pinyon Script', style: 'italic', weight: '400', range: '' },
    ]);
    expect(
      fontFaceRules(`@font-face{font-family:Inter;src:url(a.woff2);unicode-range:U+0400-045F,U+0490}`)[0],
    ).toMatchObject({
      range: 'U+0400-045F,U+0490',
    });
  });
  it('finds nothing in a stylesheet without fonts', () => expect(fontFaceRules('.a { color: red }')).toEqual([]));

  it('leaves the rules it is told to without a font to load, and the rest of the text as it was', () =>
    expect(withFailedFontFaces(css, (rule) => rule.family === 'Pinyon Script')).toBe(
      `.a { color: red }\n${sans}\n@font-face { font-family: "Pinyon Script"; font-style: italic; font-weight: 400; src: local("mjify-unapplied"); }\n.b { margin: 0 }`,
    ));
  it('keeps the characters and the width a failed face covers', () => {
    const ranged = `@font-face { font-family: Cormorant; font-style: italic; font-weight: 300 700; font-stretch: 75% 100%; src: url("data:font/woff2;base64,CCCC") format("woff2-variations"); unicode-range: U+0-FF, U+131; }`;
    expect(withFailedFontFaces(ranged, () => true)).toBe(
      `@font-face { font-family: "Cormorant"; font-style: italic; font-weight: 300 700; font-stretch: 75% 100%; unicode-range: U+0-FF, U+131; src: local("mjify-unapplied"); }`,
    );
  });
  it('returns the text unchanged when no face failed', () => expect(withFailedFontFaces(css, () => false)).toBe(css));
  it('makes a face the page draws with wait for its font', () => {
    const optional = `@font-face { font-family: "Sofia Sans"; font-display: optional; font-weight: 1 1000; src: url("data:font/woff2;base64,DDDD"); }`;
    const fallback = optional.replace('optional', 'fallback').replace('Sofia Sans', 'Familjen');
    expect(withFailedFontFaces(`${optional}\n${fallback}`, () => false)).toBe(
      `${optional.replace('optional', 'block')}\n${fallback.replace('fallback', 'block')}`,
    );
  });
});

describe('localReferences', () => {
  it('reads the ids of quoted and bare local urls, each once', () =>
    expect(localReferences(`fill: url("#rc-gold"); stroke: url(#rc-gold); filter: url( '#soft' )`)).toEqual([
      'rc-gold',
      'soft',
    ]));
  it('ignores urls that are not local', () =>
    expect(localReferences(`background-image: url("data:image/png;base64,AAAA"), url(/a.svg#b)`)).toEqual([]));
  it('finds nothing in a text without urls', () => expect(localReferences('fill: red')).toEqual([]));
});

describe('firstLetterHosts', () => {
  it('names the boxes of the selectors that end in the pseudo-element', () =>
    expect(firstLetterHosts('.prose > p:first-of-type::first-letter, .lede, .x:is(a, b):first-letter')).toEqual([
      '.prose > p:first-of-type',
      '.x:is(a, b)',
    ]));
  it('reads a bare pseudo-element as every element', () => {
    expect(firstLetterHosts('::first-letter')).toEqual(['*']);
    expect(firstLetterHosts('.a > ::first-letter')).toEqual(['.a > *']);
    expect(firstLetterHosts('.a ::first-letter')).toEqual(['.a *']);
  });
  it('has no hosts for other rules', () => expect(firstLetterHosts('p::first-line, p::before')).toEqual([]));
  it('names the boxes of any pseudo-element', () =>
    expect(firstLetterHosts('.sp-range input::-webkit-slider-thumb, .a::before', '::-webkit-slider-thumb')).toEqual([
      '.sp-range input',
    ]));
  it('names the boxes whose first line a rule styles', () => {
    expect(firstLetterHosts('.ch-article::first-line, p::first-letter, .x:first-line', '::first-line')).toEqual([
      '.ch-article',
      '.x',
    ]);
    expect(firstLetterHosts('.a > ::first-line', '::first-line')).toEqual(['.a > *']);
  });
});

describe('nestedSelector', () => {
  it('returns a top-level selector as it is', () => expect(nestedSelector('.a, .b', '')).toBe('.a, .b'));
  it('puts the parent where the nested selector names it', () =>
    expect(nestedSelector('&::first-letter, .dark &', '.a, .b')).toBe(':is(.a, .b)::first-letter, .dark :is(.a, .b)'));
  it('reads a selector without one as a descendant of the parent', () =>
    expect(nestedSelector('p', '.a')).toBe(':is(.a) p'));
});

describe('probeWeight', () => {
  it('uses a single weight as it is', () => expect(probeWeight('700')).toBe('700'));
  it('takes 400 from a range that contains it', () => expect(probeWeight('100 1000')).toBe('400'));
  it('takes the nearest end of a range that does not', () => {
    expect(probeWeight('500 900')).toBe('500');
    expect(probeWeight('100 300')).toBe('300');
  });
  it('reads the keywords', () => {
    expect(probeWeight('normal')).toBe('400');
    expect(probeWeight('bold')).toBe('700');
  });
  it('falls back to 400 for anything else', () => expect(probeWeight('')).toBe('400'));
});

describe('projects', () => {
  it('is false for a plain box and for a move in the plane', () => {
    expect(projects({ transform: 'none', perspective: 'none' })).toBe(false);
    expect(projects({ transform: 'matrix(1, 0, 0, 1, 12, -40.5)', perspective: 'none' })).toBe(false);
    expect(projects({ transform: '', perspective: '' })).toBe(false);
  });
  it('is true under a 3D transform', () =>
    expect(
      projects({
        transform: 'matrix3d(1, 0, 0, 0, 0, 0.53, 0.85, 0, 0, -0.85, 0.53, 0, 0, 0, 0, 1)',
        perspective: 'none',
      }),
    ).toBe(true));
  it('is true for a box that gives its children perspective', () =>
    expect(projects({ transform: 'none', perspective: '900px' })).toBe(true));
});

describe('layoutPx', () => {
  it('raises a size that was rounded down to the next six-digit value', () => {
    // 39007/64 = 609.484375 reads back from 609.484 as 39006/64.
    expect(layoutPx('609.484px')).toBe('609.485px');
    expect(layoutPx('1234.67px')).toBe('1234.68px');
  });
  it('leaves a size that was rounded up or is exact', () => {
    expect(layoutPx('274.141px')).toBeNull();
    expect(layoutPx('317.344px')).toBeNull();
    expect(layoutPx('120px')).toBeNull();
    expect(layoutPx('12.5px')).toBeNull();
  });
  it('leaves a size too large for six digits to hold the step', () => expect(layoutPx('12345.2px')).toBeNull());
  it('leaves anything that is not a px length', () => {
    expect(layoutPx('auto')).toBeNull();
    expect(layoutPx('50.5%')).toBeNull();
    expect(layoutPx('')).toBeNull();
  });
  it('reads a size laid out at a zoom on the finer grid of that zoom', () => {
    // 1945/128 = 15.1953125 reads back from 15.1953 as 1944/128 where two device pixels make a CSS one.
    expect(layoutPx('15.1953px', 128)).toBe('15.1954px');
    // The same value sits between two steps of the plain grid, nearer the lower: nothing to raise.
    expect(layoutPx('15.1953px')).toBeNull();
    expect(layoutPx('10.3984px', 128)).toBe('10.3985px');
    expect(layoutPx('389.516px', 128)).toBeNull();
  });
});

describe('layoutSizesIn', () => {
  const rule = (body: string) => `.a::before {\n  content: '';\n  ${body}\n}\n`;
  it('raises the sizes of a generated box that were rounded down, physical and logical', () => {
    // 121 device pixels at three to the CSS pixel: 7744/192 = 40.33333 reads back from 40.3333 as 7743/192.
    const css = rule('width: 40.3333px;\n  height: 40.3333px;\n  inline-size: 40.3333px;\n  block-size: 40.3333px;');
    expect(layoutSizesIn(css, 3)).toBe(css.replaceAll('40.3333px', '40.3334px'));
  });
  it('leaves a size that is exact, and one that is exact on a plain screen', () => {
    const css = rule('width: 40px;\n  height: 12.5px;');
    expect(layoutSizesIn(css, 3)).toBe(css);
    // 40.3333 is nearer 2581/64 = 40.328125 below it: nothing to raise where a CSS pixel is 64 steps.
    expect(layoutSizesIn(rule('width: 40.3333px;'), 1)).toBe(rule('width: 40.3333px;'));
  });
  it('raises a border of whole device pixels that six digits cut short, and none on a plain screen', () => {
    const css = rule('border-top-width: 1.33333px;\n  border-block-start-width: 1.33333px;');
    expect(layoutSizesIn(css, 3)).toBe(css.replaceAll('1.33333px', '1.33334px'));
    expect(layoutSizesIn(css, 1)).toBe(css);
  });
  it('leaves every other property, whatever its name ends in', () => {
    const css = rule(
      'min-width: 40.3333px;\n  max-height: 40.3333px;\n  left: 40.3333px;\n  outline-width: 1.33333px;\n  line-height: 40.3333px;',
    );
    expect(layoutSizesIn(css, 3)).toBe(css);
  });
  it('reads a rule written on one line, and a value marked important', () => {
    expect(layoutSizesIn('.a::after{width:40.3333px;height:40.3333px !important}', 3)).toBe(
      '.a::after{width:40.3334px;height:40.3334px !important}',
    );
  });
});

describe('withVariables', () => {
  const vars: Record<string, string> = { '--ink': '#111', '--accent': ' rgb(0, 150, 160)', '--pad': 'var(--gap)' };
  const read = (name: string) => vars[name] ?? '';
  it('writes the values in for the variables', () =>
    expect(withVariables('background: var(--accent); border: 2px solid var(--ink);', read)).toBe(
      'background: rgb(0, 150, 160); border: 2px solid #111;',
    ));
  it('takes the fallback of a variable that is not set, and of one inside it', () =>
    expect(withVariables('width: var(--none, calc(var(--ink2, 3px) * 2));', read)).toBe('width: calc(3px * 2);'));
  it('leaves a value whose variable is neither set nor given a fallback', () =>
    expect(withVariables('color: var(--none);', read)).toBe('color: var(--none);'));
});

describe('measuredOffset', () => {
  it('gives the place of a box whose offset on the grid is reported rounded down', () => {
    // 23028/64 = 359.8125 is reported as 359.812px, which reads back as 23027/64.
    const exact = measuredOffset('359.812px', 23028 / 64);
    expect(Math.floor(Number.parseFloat(exact!) * 64)).toBe(23028);
  });
  it('leaves an offset that reads back as the place', () => {
    expect(measuredOffset('359.813px', 23028 / 64)).toBeNull();
    expect(measuredOffset('0px', 0)).toBeNull();
  });
  it('leaves an offset off the grid, which the copy cuts down as the page did', () =>
    // 3.4cqw of 1162.5px is 39.525px, laid out at 2529/64 = 39.515625.
    expect(measuredOffset('39.525px', 2529 / 64)).toBeNull());
  it('leaves an offset measured from another box than the one it is given from', () =>
    expect(measuredOffset('359.812px', 23028 / 64 + 12)).toBeNull());
  it('leaves a negative offset', () => expect(measuredOffset('-359.812px', -23028 / 64)).toBeNull());
});

describe('measuredPx', () => {
  it('gives the size the page laid out where six digits report it a step short', () => {
    // 216845/192 = 1129.40104 is reported as 1129.4px, which reads back as 216844/192.
    const exact = measuredPx('1129.4px', 216845 / 192, 192);
    expect(exact).toBe('1129.40234px');
    expect(Math.floor(Number.parseFloat(exact!) * 192)).toBe(216845);
    // Past ten thousand pixels a report has one decimal, and the plain grid is finer than that too.
    const long = measuredPx('12345.7px', 790123 / 64);
    expect(Math.floor(Number.parseFloat(long!) * 64)).toBe(790123);
  });
  it('lowers a size whose report was rounded up past a step', () => {
    // 790115/64 = 12345.547 is reported as 12345.5px, which reads back as 790112/64.
    const exact = measuredPx('12345.5px', 790115 / 64);
    expect(Math.floor(Number.parseFloat(exact!) * 64)).toBe(790115);
    // 790110/64 = 12345.469 is reported as 12345.5px too.
    expect(Math.floor(Number.parseFloat(measuredPx('12345.5px', 790110 / 64)!) * 64)).toBe(790110);
  });
  it('leaves a report that reads back as the size laid out', () => {
    expect(measuredPx('1130px', 1130, 192)).toBeNull();
    // 216844/192 = 1129.39583 is reported as 1129.4px as well, and reads back as itself.
    expect(measuredPx('1129.4px', 216844 / 192, 192)).toBeNull();
  });
  it('leaves a size that six digits can carry', () => {
    expect(measuredPx('609.484px', 39007 / 64)).toBeNull();
    expect(measuredPx('1234.67px', 79019 / 64)).toBeNull();
    expect(measuredPx('999.995px', 191999 / 192, 192)).toBeNull();
  });
  it('leaves a measure that is not of the reported size', () => {
    // A box drawn at 90% of its size, and one whose measure counts a scrollbar.
    expect(measuredPx('1129.4px', 1016.46, 192)).toBeNull();
    expect(measuredPx('1129.4px', 1144.4, 192)).toBeNull();
    expect(measuredPx('1129.4px', Number.NaN, 192)).toBeNull();
  });
  it('leaves anything that is not a px length', () => {
    expect(measuredPx('auto', 1129.4, 192)).toBeNull();
    expect(measuredPx('100%', 1129.4, 192)).toBeNull();
  });
});

describe('nearSide', () => {
  it('keeps the offset that six digits report finely', () => {
    expect(nearSide('1084.4px', '-1px', 192)).toBe(1);
    expect(nearSide('-1px', '1084.4px', 192)).toBe(0);
    expect(nearSide('12000px', '40.5px')).toBe(1);
    expect(nearSide('-1084.4px', '2213.8px', 64)).toBeNull();
  });
  it('is null where both or neither are reported finely', () => {
    expect(nearSide('40px', '700.25px', 192)).toBeNull();
    expect(nearSide('1084.4px', '2213.8px', 192)).toBeNull();
    // On the plain grid a thousand pixels still have digits to spare.
    expect(nearSide('1084.4px', '-1px')).toBeNull();
  });
  it('is null where either is not a length', () => {
    expect(nearSide('auto', '1084.4px', 192)).toBeNull();
    expect(nearSide('1084.4px', 'auto', 192)).toBeNull();
    expect(nearSide('1084.4px', '10%', 192)).toBeNull();
  });
});

describe('laidOutInDevicePixels', () => {
  // What a browser that lays out in device pixels reports for the probe sizes: cut down to 1/64 of a device pixel.
  const device = (ratio: number) => GRID_PROBE_SIZES.map((size) => Math.floor(size * ratio * 64) / 64 / ratio);
  // What one that lays out in CSS pixels reports, on a grid of 64 or of 60 to the pixel, whatever the screen.
  const css = (grid: number) => GRID_PROBE_SIZES.map((size) => Math.floor(size * grid) / grid);

  it('is true where sizes sit on the device grid', () => {
    for (const ratio of [1.25, 1.5, 2, 2.625, 3, 3.5]) expect(laidOutInDevicePixels(device(ratio), ratio)).toBe(true);
  });
  it('is false where sizes sit on a CSS grid on a dense screen', () => {
    for (const ratio of [1.25, 1.5, 2, 3]) {
      expect(laidOutInDevicePixels(css(64), ratio)).toBe(false);
      expect(laidOutInDevicePixels(css(60), ratio)).toBe(false);
    }
  });
  it('is false on a plain screen, and with nothing measured', () => {
    expect(laidOutInDevicePixels(device(1), 1)).toBe(false);
    expect(laidOutInDevicePixels([], 2)).toBe(false);
    expect(laidOutInDevicePixels([0, 0], 2)).toBe(false);
  });
});

describe('pastGrid', () => {
  it('is what is left after the last whole CSS pixel at one step to the pixel', () => {
    expect(pastGrid(84.83, 1)).toBeCloseTo(0.83, 9);
    expect(pastGrid(84, 1)).toBe(0);
    expect(pastGrid(-0.25, 1)).toBeCloseTo(0.75, 9);
  });
  it('is what is left after the last whole device pixel at a zoom', () => {
    // 84.83 CSS pixels are 169.66 device pixels at two to one: 0.66 of a device pixel, 0.33 of a CSS one.
    expect(pastGrid(84.83, 2)).toBeCloseTo(0.33, 9);
    expect(pastGrid(84.5, 2)).toBe(0);
    expect(pastGrid(10.4, 3)).toBeCloseTo(0.2 / 3, 9);
  });
});

describe('wholePictureSide', () => {
  it('keeps a side that is already whole pixels at that many, as the library cuts it', () => {
    for (const [length, scale] of [
      [390, 2],
      [100, 1.25],
      [126.5, 2],
    ] as const) {
      expect(Math.floor(wholePictureSide(length, scale) * scale)).toBe(length * scale);
    }
  });
  it('takes a measured side a hair under a whole number of pixels as that number', () => {
    // 1907 device pixels at a ratio of 1.25, as a rectangle reports it.
    expect(Math.floor(wholePictureSide(1525.5999755859375, 1.25) * 1.25)).toBe(1907);
  });
  it('widens a side that ends between two pixels to the next whole one, as the library cuts it', () => {
    for (const [length, scale] of [
      [101, 1.25],
      [333, 1.5],
      [217, 2.625],
      [640, 1.7066666666666668],
    ] as const) {
      const side = wholePictureSide(length, scale);
      expect(side).toBeGreaterThan(length);
      expect(Math.floor(side * scale)).toBe(Math.ceil(length * scale));
    }
  });
});

describe('reachesBehindViewer', () => {
  const flat = { m13: 0, m23: 0, m33: 1, m43: 0, m14: 0, m24: 0, m34: 0, m44: 1 };
  // rotateX of about 58 degrees: a point `y` below the origin comes 0.848 * y toward the viewer.
  const tilted = { ...flat, m23: 0.848048, m33: 0.529919 };
  const top = { x: 952.5, y: 0, z: 0 };

  it('is false for a box in its own plane', () =>
    expect(reachesBehindViewer(flat, top, { width: 1905, height: 1382 }, 900)).toBe(false));
  it('is false for a tilted box that stays in front of the eye', () =>
    expect(reachesBehindViewer(tilted, top, { width: 1905, height: 864 }, 900)).toBe(false));
  it('is true for a tilted box whose far edge passes the eye', () =>
    expect(reachesBehindViewer(tilted, top, { width: 1905, height: 1382 }, 900)).toBe(true));
  it('is false for the same box with no perspective', () =>
    expect(reachesBehindViewer(tilted, top, { width: 1905, height: 1382 }, null)).toBe(false));
  it('is true where a transform of its own puts a corner behind the eye', () =>
    expect(reachesBehindViewer({ ...flat, m24: -1 / 500 }, top, { width: 100, height: 600 }, null)).toBe(true));
  it('adds the depth of the origin back once per unit of w', () => {
    // perspective(300px) of its own and an origin 200px toward the viewer: a corner ends at z 133 with w 1.667.
    const own = { ...flat, m34: -1 / 300 };
    const deep = { x: 50, y: 50, z: 200 };
    expect(reachesBehindViewer(own, deep, { width: 100, height: 100 }, 50)).toBe(true);
    expect(reachesBehindViewer(own, deep, { width: 100, height: 100 }, 500)).toBe(false);
  });
});

describe('partInFront', () => {
  const flat = { m13: 0, m23: 0, m33: 1, m43: 0, m14: 0, m24: 0, m34: 0, m44: 1 };
  // rotateX of about 58 degrees: a point `y` below the origin comes 0.848 * y toward the viewer.
  const tilted = { ...flat, m23: 0.848048, m33: 0.529919 };
  const size = { width: 1905, height: 1382 };
  const top = { x: 952.5, y: 0, z: 0 };

  it('keeps the rows of a ceiling hung from its top edge that stay in front of the eye', () =>
    // 0.98 of the way to the eye: 0.98 * 900 / 0.848048 = 1040.04.
    expect(partInFront(tilted, top, size, 900)).toEqual({ x: 0, y: 0, width: 1905, height: 1040 }));
  it('keeps the far rows of a plane hinged at its bottom edge', () =>
    expect(partInFront({ ...tilted, m23: -0.848048 }, { x: 952.5, y: 1382, z: 0 }, size, 900)).toEqual({
      x: 0,
      y: 342,
      width: 1905,
      height: 1040,
    }));
  it('keeps the columns of a wall turned about its left edge', () =>
    expect(partInFront({ ...flat, m13: 0.848048, m33: 0.529919 }, { x: 0, y: 691, z: 0 }, size, 900)).toEqual({
      x: 0,
      y: 0,
      width: 1040,
      height: 1382,
    }));
  it('reads a perspective the transform carries itself', () =>
    // m24 of -1/500 brings w to the margin at y = 490.
    expect(partInFront({ ...flat, m24: -1 / 500 }, { x: 50, y: 0, z: 0 }, { width: 100, height: 600 }, null)).toEqual({
      x: 0,
      y: 0,
      width: 100,
      height: 490,
    }));
  it('is null where the box crosses the plane of the eye at a slant', () =>
    expect(partInFront({ ...tilted, m13: 0.3 }, top, size, 900)).toBeNull());
  it('is null for a box that is behind the eye all over', () =>
    expect(partInFront({ ...flat, m43: 2000 }, top, size, 900)).toBeNull());
  it('is null where less than a pixel is left in front', () =>
    expect(partInFront({ ...tilted, m43: 899 }, top, size, 900)).toBeNull());
  it('cuts at whole pixels inside the part in front, whichever side of a half the edge falls', () => {
    // 0.98 * 904 / 0.848048 = 1044.66: the last whole row in front is 1044, where rounding would keep 1045.
    expect(partInFront(tilted, top, size, 904)).toEqual({ x: 0, y: 0, width: 1905, height: 1044 });
    // Hinged at the bottom the edge is at 1382 - 1044.66 = 337.34: the first whole row in front is 338, not 337.
    expect(partInFront({ ...tilted, m23: -0.848048 }, { x: 952.5, y: 1382, z: 0 }, size, 904)).toEqual({
      x: 0,
      y: 338,
      width: 1905,
      height: 1044,
    });
  });
  it('keeps a single row and drops a part of a row', () => {
    // The depth falls by 0.848048 / 900 a row. m43 of 880.7 leaves the margin 1.54 rows down, 881.5 leaves it 0.59.
    expect(partInFront({ ...tilted, m43: 880.7 }, top, size, 900)).toEqual({ x: 0, y: 0, width: 1905, height: 1 });
    expect(partInFront({ ...tilted, m43: 881.5 }, top, size, 900)).toBeNull();
  });
});

describe('unicodeRanges', () => {
  it('reads single points, intervals and wildcards', () =>
    expect(unicodeRanges('U+0131, U+0152-0153, u+4??')).toEqual([
      [0x131, 0x131],
      [0x152, 0x153],
      [0x400, 0x4ff],
    ]));
  it('ends at the last code point', () => expect(unicodeRanges('U+10FF00-11FFFF')).toEqual([[0x10ff00, 0x10ffff]]));
  it('sorts and merges what touches', () =>
    expect(unicodeRanges('U+20-7E, U+0-1F, U+100')).toEqual([
      [0, 0x7e],
      [0x100, 0x100],
    ]));
  it('is empty for none, for every code point and for what is not a range', () => {
    expect(unicodeRanges('')).toEqual([]);
    expect(unicodeRanges('U+0-10FFFF')).toEqual([]);
    expect(unicodeRanges('latin')).toEqual([]);
    expect(unicodeRanges('U+110000-11FFFF')).toEqual([]);
  });
});

describe('faceIdentity', () => {
  it('gives a stylesheet rule and the browser record of the same face one name', () =>
    expect(
      faceIdentity({ family: '"Schibsted Grotesk"', style: 'normal', weight: '400 900', range: 'U+0000-00FF,U+0131' }),
    ).toBe(faceIdentity({ family: 'Schibsted Grotesk', style: 'normal', weight: '400 900', range: 'U+0-FF, U+131' })));
  it('reads a weight keyword as its number and no range as every code point', () =>
    expect(faceIdentity({ family: 'Inter', style: 'italic', weight: 'bold', range: '' })).toBe(
      faceIdentity({ family: 'inter', style: 'italic', weight: '700', range: 'U+0-10FFFF' }),
    ));
  it('tells the subsets of one family apart', () =>
    expect(faceIdentity({ family: 'Inter', style: 'normal', weight: '400', range: 'U+0000-00FF' })).not.toBe(
      faceIdentity({ family: 'Inter', style: 'normal', weight: '400', range: 'U+0400-045F' }),
    ));
});

describe('probeText', () => {
  const base = 'AaBb01 fi';
  const points = (text: string) => new Set([...text].map((ch) => ch.codePointAt(0)!));
  const page = points('Tier one \u2192 \u0416\u0438\u0432\u043e \u00e9');

  it('is the base text for a face of every code point on a Latin page', () =>
    expect(probeText('', base, points('Plain text'))).toBe(base));
  it('adds the page text beyond Latin for a face of every code point', () =>
    expect(probeText('', base, page)).toBe(`${base}\u2192\u0416\u0438\u0432\u043e`));
  it('measures a face with the page characters it covers, and only those', () => {
    expect(probeText('U+0000-00FF,U+0131', base, page)).toBe('Tieron\u00e9');
    expect(probeText('U+0400-045F', base, page)).toBe('\u0416\u0438\u0432\u043e');
    expect(probeText('U+2190-21FF', base, page)).toBe('\u2192');
  });
  it('falls back to the base and a sample of the range where the page has none of its characters', () => {
    const text = probeText('U+E000-E0FF', base, page);
    expect(text.startsWith(base)).toBe(true);
    expect(text).toContain('\ue000');
    expect(text).toContain('\ue0ff');
  });
  it('leaves out of the sample what draws nothing', () => {
    expect(probeText('U+0300-036F', base, [])).toBe(base);
    expect(probeText('U+0020,U+200B,U+2192', base, points(' \u200b'))).toBe(`${base}\u2192`);
  });
  it('takes at most 32 page characters', () =>
    expect([
      ...probeText(
        'U+0400-04FF',
        base,
        Array.from({ length: 80 }, (_, i) => 0x400 + i),
      ),
    ]).toHaveLength(32));
});

describe('movedBy', () => {
  const plain = { transform: 'none', translate: 'none', rotate: 'none', scale: 'none' };
  it('is no move for a plain box', () => expect(movedBy(plain)).toEqual({ x: 0, y: 0 }));
  it('is no move where the browser has none of the properties', () =>
    expect(movedBy({ transform: '', translate: '', rotate: '', scale: '' })).toEqual({ x: 0, y: 0 }));
  it('reads a 2D move (what translate3d(-256px, 0, 0) computes to)', () =>
    expect(movedBy({ ...plain, transform: 'matrix(1, 0, 0, 1, -256, 0)' })).toEqual({ x: -256, y: 0 }));
  it('adds the translate property', () =>
    expect(movedBy({ ...plain, transform: 'matrix(1, 0, 0, 1, 4, 10)', translate: '6px 2.5px' })).toEqual({
      x: 10,
      y: 12.5,
    }));
  it('reads a translate with one value', () =>
    expect(movedBy({ ...plain, translate: '-8px' })).toEqual({ x: -8, y: 0 }));
  it('is null under a scale, a turn or a 3D matrix', () => {
    expect(movedBy({ ...plain, transform: 'matrix(0.5, 0, 0, 0.5, 0, 0)' })).toBeNull();
    expect(movedBy({ ...plain, transform: 'matrix3d(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 40, 1)' })).toBeNull();
    expect(movedBy({ ...plain, rotate: '10deg' })).toBeNull();
    expect(movedBy({ ...plain, scale: '1.1' })).toBeNull();
  });
  it('reads a 3D matrix whose only other terms act on depth as a move (the perspective of a flyover row)', () => {
    const tilt = 'matrix3d(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, -0.00125, 0, 0, 0, 1)';
    expect(movedBy({ ...plain, transform: tilt })).toEqual({ x: 0, y: 0 });
    const moved = 'matrix3d(1, 0, 0, 0, 0, 1, 0, 0, 0.2, 0.1, 0.9, -0.00125, 12, -4.5, 0, 1)';
    expect(movedBy({ ...plain, transform: moved, translate: '1px 2px' })).toEqual({ x: 13, y: -2.5 });
  });
  it('is null for a 3D matrix that moves, tilts or divides the plane of the box', () => {
    // Out of the plane by depth, by a tilt and by a perspective that reaches the plane itself.
    expect(movedBy({ ...plain, transform: 'matrix3d(1, 0, 0.2, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1)' })).toBeNull();
    expect(movedBy({ ...plain, transform: 'matrix3d(1, 0, 0, 0.001, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1)' })).toBeNull();
    expect(movedBy({ ...plain, transform: 'matrix3d(1, 0.1, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1)' })).toBeNull();
    expect(movedBy({ ...plain, transform: 'matrix3d(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0)' })).toBeNull();
  });
  it('is null for a translate it cannot place', () => {
    expect(movedBy({ ...plain, translate: '50% 0px' })).toBeNull();
    expect(movedBy({ ...plain, translate: '0px 0px 30px' })).toBeNull();
  });
});

describe('shadowReach', () => {
  const none = { top: 0, right: 0, bottom: 0, left: 0 };
  it('is nothing without a shadow', () => {
    expect(shadowReach('none')).toEqual(none);
    expect(shadowReach('')).toEqual(none);
  });
  it('is the blur and the spread, moved by the offset', () =>
    expect(shadowReach('rgba(0, 0, 0, 0.12) 0px 8px 24px 0px')).toEqual({ top: 16, right: 24, bottom: 32, left: 24 }));
  it('takes the furthest of several shadows on each side', () =>
    expect(shadowReach('rgba(0, 0, 0, 0.1) 0px 20px 25px -5px, rgba(0, 0, 0, 0.1) -30px 0px 4px 2px')).toEqual({
      top: 6,
      right: 20,
      bottom: 40,
      left: 36,
    }));
  it('does not read the numbers of a color function as lengths', () =>
    expect(shadowReach('color(srgb 0.1 0.2 0.3 / 0.5) 2px 4px 6px 0px')).toEqual({
      top: 2,
      right: 8,
      bottom: 10,
      left: 4,
    }));
  it('leaves out an inset shadow', () => {
    expect(shadowReach('rgb(0, 0, 0) 0px 0px 0px 4px inset')).toEqual(none);
    expect(shadowReach('rgb(0, 0, 0) 0px 0px 0px 4px inset, rgb(0, 0, 0) 0px 0px 0px 3px')).toEqual({
      top: 3,
      right: 3,
      bottom: 3,
      left: 3,
    });
  });
  it('never reaches inward', () =>
    expect(shadowReach('rgb(0, 0, 0) 10px 0px 0px -4px')).toEqual({ top: 0, right: 6, bottom: 0, left: 0 }));
});

describe('rotateOf', () => {
  it('is null for no rotation', () => {
    expect(rotateOf('none')).toBeNull();
    expect(rotateOf('')).toBeNull();
  });
  it('reads a bare angle as a turn about z', () =>
    expect(rotateOf('45deg')).toEqual({ x: 0, y: 0, z: 1, degrees: 45 }));
  it('reads a named axis', () => {
    expect(rotateOf('y 180deg')).toEqual({ x: 0, y: 1, z: 0, degrees: 180 });
    expect(rotateOf('x -90deg')).toEqual({ x: 1, y: 0, z: 0, degrees: -90 });
  });
  it('reads an axis given as three numbers', () =>
    expect(rotateOf('1 1 0 30deg')).toEqual({ x: 1, y: 1, z: 0, degrees: 30 }));
  it('reads the other angle units', () => {
    expect(rotateOf('y 0.5turn')).toEqual({ x: 0, y: 1, z: 0, degrees: 180 });
    expect(rotateOf('200grad')).toEqual({ x: 0, y: 0, z: 1, degrees: 180 });
    expect(rotateOf('3.141592653589793rad')?.degrees).toBeCloseTo(180, 9);
  });
  it('is null for a value it cannot read', () => {
    expect(rotateOf('y')).toBeNull();
    expect(rotateOf('w 10deg')).toBeNull();
    expect(rotateOf('1 1 10deg')).toBeNull();
    expect(rotateOf('calc(1turn / 2)')).toBeNull();
  });
});

describe('scaleOf', () => {
  it('is null for no scale', () => expect(scaleOf('none')).toBeNull());
  it('reads one factor for both axes', () => expect(scaleOf('2')).toEqual({ x: 2, y: 2, z: 1 }));
  it('reads a mirror', () => expect(scaleOf('-1 1')).toEqual({ x: -1, y: 1, z: 1 }));
  it('reads three factors and percentages', () => {
    expect(scaleOf('1 1 2')).toEqual({ x: 1, y: 1, z: 2 });
    expect(scaleOf('50% 200%')).toEqual({ x: 0.5, y: 2, z: 1 });
  });
  it('is null for a value it cannot read', () => {
    expect(scaleOf('big')).toBeNull();
    expect(scaleOf('1 1 1 1')).toBeNull();
  });
});

describe('showsBack', () => {
  const flat = { m11: 1, m12: 0, m13: 0, m21: 0, m22: 1, m23: 0, m31: 0, m32: 0, m33: 1 };
  const turnY = (deg: number) => {
    const a = (deg * Math.PI) / 180;
    return { ...flat, m11: Math.cos(a), m13: -Math.sin(a), m31: Math.sin(a), m33: Math.cos(a) };
  };
  const turnX = (deg: number) => {
    const a = (deg * Math.PI) / 180;
    return { ...flat, m22: Math.cos(a), m23: Math.sin(a), m32: -Math.sin(a), m33: Math.cos(a) };
  };
  it('shows the front of a box that is not turned', () => expect(showsBack(flat)).toBe(false));
  it('shows the back of a card turned over', () => {
    expect(showsBack(turnY(180))).toBe(true);
    expect(showsBack(turnX(180))).toBe(true);
    expect(showsBack(turnY(120))).toBe(true);
  });
  it('shows the front of a card turned less than a quarter', () => {
    expect(showsBack(turnY(60))).toBe(false);
    expect(showsBack(turnX(-80))).toBe(false);
  });
  it('shows the front of a mirrored box', () => {
    expect(showsBack({ ...flat, m11: -1 })).toBe(false);
    expect(showsBack({ ...flat, m22: -1 })).toBe(false);
  });
  it('shows the back of a mirrored card turned over', () =>
    expect(showsBack({ ...turnY(180), m21: 0, m22: -1 })).toBe(true));
  it('shows the front of a box turned in its own plane', () =>
    expect(showsBack({ ...flat, m11: -1, m22: -1 })).toBe(false));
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

describe('shieldInnerReferences', () => {
  const svg = (ref: string) =>
    `url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg'%3E%3Crect filter='${ref}'/%3E%3C/svg%3E")`;

  it('encodes the brackets of a reference inside an inline SVG image', () => {
    expect(shieldInnerReferences(svg('url(%23grain)'))).toBe(svg('url%28%23grain%29'));
  });

  it('keeps the quotes of a quoted reference', () => {
    const value = `url('data:image/svg+xml,%3Crect fill="url("%23g")"/%3E')`;
    expect(shieldInnerReferences(value)).toBe(`url('data:image/svg+xml,%3Crect fill="url%28"%23g"%29"/%3E')`);
  });

  it('shields every reference and leaves the other layers alone', () => {
    const value = `${svg('url(%23a)')}, linear-gradient(red, blue), ${svg('url(%23b)')}`;
    expect(shieldInnerReferences(value)).toBe(
      `${svg('url%28%23a%29')}, linear-gradient(red, blue), ${svg('url%28%23b%29')}`,
    );
  });

  it('decodes back to the reference the image was written with', () => {
    const inner = shieldInnerReferences(svg('url(%23grain)')).slice('url("data:image/svg+xml,'.length, -2);
    expect(decodeURIComponent(inner)).toContain("filter='url(#grain)'");
  });

  it('leaves a value with no inline SVG image as it is', () => {
    for (const value of ['none', 'url("/a.png")', 'url(https://x.test/a.svg)', 'url("data:image/png;base64,AAAA")']) {
      expect(shieldInnerReferences(value)).toBe(value);
    }
  });
});

describe('renderingMarks', () => {
  const box = (parent: number, rendering: string, unmoved: boolean) => ({ parent, rendering, unmoved });

  it('writes the precise mode on every box in a font it does not move, since a clone may name the page mode', () => {
    expect([...renderingMarks([box(-1, 'auto', true), box(0, 'auto', true), box(1, 'auto', true)])]).toEqual([
      [0, 'geometricPrecision'],
      [1, 'geometricPrecision'],
      [2, 'geometricPrecision'],
    ]);
  });
  it('writes nothing where every font is moved by it', () => {
    expect(renderingMarks([box(-1, 'auto', false), box(0, 'auto', false)]).size).toBe(0);
  });
  it('gives a box in a moved font the page mode back, which its children in that font then inherit', () => {
    const marks = renderingMarks([
      box(-1, 'auto', true),
      box(0, 'auto', false),
      box(1, 'auto', false),
      box(1, 'auto', true),
      box(0, 'auto', true),
    ]);
    expect([...marks]).toEqual([
      [0, 'geometricPrecision'],
      [1, 'auto'],
      [3, 'geometricPrecision'],
      [4, 'geometricPrecision'],
    ]);
  });
  it('overrides a mode the page names, except the one that sets text without kerning', () => {
    const marks = renderingMarks([
      box(-1, 'optimizelegibility', true),
      box(0, 'optimizelegibility', true),
      box(1, 'optimizespeed', true),
      box(1, 'optimizelegibility', false),
    ]);
    expect([...marks]).toEqual([
      [0, 'geometricPrecision'],
      [1, 'geometricPrecision'],
      [2, 'optimizespeed'],
      [3, 'optimizelegibility'],
    ]);
  });
  it('treats a box whose parent is not in the list as the first of its own', () => {
    expect([...renderingMarks([box(-1, 'auto', false), box(-1, 'auto', true)])]).toEqual([[1, 'geometricPrecision']]);
  });
});

describe('familyList', () => {
  it('keeps each name as written', () => {
    expect(familyList('"JetBrains Mono", ui-monospace, monospace')).toEqual([
      '"JetBrains Mono"',
      'ui-monospace',
      'monospace',
    ]);
  });
  it('does not end a quoted name at its comma', () => {
    expect(familyList(`"Font, The", 'Other, One', serif`)).toEqual(['"Font, The"', "'Other, One'", 'serif']);
  });
  it('reads an escaped quote as part of the name', () => {
    expect(familyList('"A \\" B, C", serif')).toEqual(['"A \\" B, C"', 'serif']);
  });
  it('has nothing for an empty value', () => {
    expect(familyList('')).toEqual([]);
  });
});

describe('leadingWebFamilies', () => {
  const web = new Set(['eb garamond', 'jetbrains mono', 'dm sans']);
  it('counts the web families at the head of the list', () => {
    expect(leadingWebFamilies(['"EB Garamond"', 'Georgia', 'serif'], web, 3)).toBe(1);
    expect(leadingWebFamilies(['"DM Sans"', "'JetBrains Mono'", 'sans-serif'], web, 3)).toBe(2);
  });
  it('stops at the first family that is not a web font', () => {
    expect(leadingWebFamilies(['Georgia', '"EB Garamond"', 'serif'], web, 3)).toBe(0);
  });
  it('never counts the whole list, nor more than the bound', () => {
    expect(leadingWebFamilies(['"DM Sans"'], web, 3)).toBe(0);
    expect(leadingWebFamilies(['"DM Sans"', '"EB Garamond"'], web, 3)).toBe(1);
    expect(leadingWebFamilies(['"DM Sans"', '"EB Garamond"', '"JetBrains Mono"', 'serif'], web, 2)).toBe(2);
  });
});

describe('familiesNotDrawn', () => {
  it('is none where the text changes without its first family', () => {
    expect(familiesNotDrawn([false])).toBe(0);
    expect(familiesNotDrawn([])).toBe(0);
  });
  it('is the longest cut that leaves the text as it is', () => {
    expect(familiesNotDrawn([true])).toBe(1);
    expect(familiesNotDrawn([true, true, false])).toBe(2);
  });
  it('skips a shorter cut that a font loaded since would be drawn in', () => {
    expect(familiesNotDrawn([false, true])).toBe(2);
  });
});

describe('numberLineHeightUnits', () => {
  // Each case is a line measured in the browser, in units of 1/64 device pixel.
  it('rounds the font size to a unit before it multiplies', () => {
    // 14.08px on a screen with three pixels to the CSS pixel: 42.24px is 2703 units, times 1.62 is 4378.86.
    expect(numberLineHeightUnits(1.62, 14.08, 192)).toBe(4378);
    // The size rounds up: 28.8px is 5529.6 units, laid out as 5530.
    expect(numberLineHeightUnits(1, 28.8, 192)).toBe(5530);
    expect(numberLineHeightUnits(1.1, 28.8, 192)).toBe(6083);
  });
  it('cuts the product down to a unit', () => {
    expect(numberLineHeightUnits(1.62, 13.12, 192)).toBe(4080);
    expect(numberLineHeightUnits(1.1, 15.2, 128)).toBe(2140);
    expect(numberLineHeightUnits(1.2, 13.12, 64)).toBe(1008);
    expect(numberLineHeightUnits(1.3, 13.12, 80)).toBe(1365);
  });
  it('keeps a whole product whole', () => {
    expect(numberLineHeightUnits(1.5, 16, 64)).toBe(1536);
    expect(numberLineHeightUnits(1.25, 16, 128)).toBe(2560);
  });
});
