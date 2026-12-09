import { describe, expect, it } from 'vitest';
import {
  DEFAULT_PALETTE,
  PULL,
  composite,
  contrast,
  falloff,
  parseColor,
  pulledMix,
  reactedColor,
  worstContrast,
  worstReactedContrast,
} from '../ink/palette';
import { HOLD, REACH_MIN, easeTo, pointerSettling, pointerWants, reachPx, stepPointer } from '../ink/pointer';
import {
  BLEED_EM,
  blendSafe,
  canvasBox,
  copyRect,
  createsStackingContext,
  fieldLayout,
  heroRect,
  paintsGround,
  runFrame,
} from '../ink/registry';
import { FIELD_LOOK, HERO_LOOK, INK_FRAGMENT } from '../ink/shaders';

describe('ink palette parsing', () => {
  it('reads hex in every length', () => {
    expect(parseColor('#0a6b4a')).toEqual([10, 107, 74]);
    expect(parseColor(' #6FE3B5 ')).toEqual([111, 227, 181]);
    expect(parseColor('#0a6')).toEqual([0, 170, 102]);
    expect(parseColor('#0a6b4aff')).toEqual([10, 107, 74]);
  });
  it('reads rgb() in comma, space and slash forms, and color(srgb)', () => {
    expect(parseColor('rgb(10, 107, 74)')).toEqual([10, 107, 74]);
    expect(parseColor('rgba(10, 107, 74, 0.5)')).toEqual([10, 107, 74]);
    expect(parseColor('rgb(10 107 74 / 1)')).toEqual([10, 107, 74]);
    expect(parseColor('rgb(100% 0% 50%)')).toEqual([255, 0, 128]);
    expect(parseColor('color(srgb 0.0392 0.4196 0.2902)')).toEqual([10, 107, 74]);
  });
  it('refuses what it cannot read', () => {
    for (const bad of ['', '  ', 'var(--rc-mint)', 'emerald', '#12', '#zzzzzz', 'rgb(1, 2)', 'color(display-p3 1 0 0)', null, undefined]) {
      expect(parseColor(bad)).toBeNull();
    }
  });
});

describe('ink contrast at the worst frame', () => {
  const { paper, deep, grounds } = DEFAULT_PALETTE;
  it('composites like the CSS: multiply on a light ground, screen on deep', () => {
    expect(composite([255, 255, 255], grounds.paper, 'multiply')).toEqual(grounds.paper.map((c) => c));
    expect(composite([0, 0, 0], grounds.deep, 'screen')).toEqual(grounds.deep.map((c) => c));
  });
  it('keeps 4.5:1 on paper, the tint and deep for every mix the clamped shader can reach', () => {
    for (const look of [FIELD_LOOK, HERO_LOOK]) {
      expect(worstContrast(paper, grounds.paper, 'multiply', look.light).min).toBeGreaterThanOrEqual(4.5);
      expect(worstContrast(paper, grounds.tint, 'multiply', look.light).min).toBeGreaterThanOrEqual(4.5);
      expect(worstContrast(deep, grounds.deep, 'screen', look.light).min).toBeGreaterThanOrEqual(4.5);
    }
    // The hero's glow lifts toward white: more contrast on deep, never less.
    expect(worstContrast(deep, grounds.deep, 'screen', HERO_LOOK.light, 0.32).min).toBeGreaterThanOrEqual(
      worstContrast(deep, grounds.deep, 'screen', HERO_LOOK.light, 0).min,
    );
  });
  it('rates contrast as WCAG does', () => {
    expect(contrast([0, 0, 0], [255, 255, 255])).toBeCloseTo(21, 5);
    expect(contrast([10, 107, 74], [238, 240, 235])).toBeGreaterThan(5.5);
  });
});

describe('ink copy rectangles', () => {
  const L = fieldLayout(2000, 1120);
  it('sizes the field at a third of the viewport, capped at 720 x 420 per tone, with margins', () => {
    expect(L.mx).toBe(200);
    expect(L.my).toBe(56);
    expect(L.W).toBeLessThanOrEqual(720);
    expect(L.H).toBeLessThanOrEqual(420);
    expect(L.rows).toEqual({ paper: 0, deep: L.H, hero: 2 * L.H });
    expect(L.height).toBe(2 * L.H + L.heroH);
    const small = fieldLayout(390, 844);
    expect(small.scale).toBeCloseTo(0.33, 5);
  });
  it('puts the canvas 2px inside the bleed', () => {
    const b = 0.3 * 100;
    expect(canvasBox({ left: 100, top: 50, width: 400, height: 90 }, b)).toEqual({ left: 72, top: 22, width: 456, height: 146 });
    expect(BLEED_EM).toBe(0.3);
  });
  it('maps a box fully on screen to the same box in the field, in the tone’s rows', () => {
    const op = copyRect({ left: 100, top: 50, width: 400, height: 90 }, 30, L, 'paper')!;
    const s = L.scale;
    expect(op.partial).toBe(false);
    expect(op.sx).toBeCloseTo((72 + L.mx) * s, 6);
    expect(op.sy).toBeCloseTo((22 + L.my) * s, 6);
    expect(op.sw).toBeCloseTo(456 * s, 6);
    expect(op.sh).toBeCloseTo(146 * s, 6);
    expect([op.dx, op.dy]).toEqual([0, 0]);
    expect(op.dw).toBeCloseTo(op.cw, 6);
    expect(op.dh).toBeCloseTo(op.ch, 6);
    expect(op.cw).toBe(Math.round(456 * s));
    const deep = copyRect({ left: 100, top: 50, width: 400, height: 90 }, 30, L, 'deep')!;
    expect(deep.sy - op.sy).toBeCloseTo(L.H, 6);
    expect(deep.sx).toBeCloseTo(op.sx, 6);
  });
  it('clips at the field’s edge and lands the visible part in place', () => {
    // 300px of a 1000px-wide box sit past the field's left margin.
    // canvasBox: left - bleed + inset, width + 2 * bleed - 2 * inset; so the canvas spans -mx - 300 .. -mx + 700.
    const op = copyRect({ left: -L.mx - 300 + 28, top: 100, width: 1000 - 56, height: 200 }, 30, L, 'paper')!;
    expect(op.partial).toBe(true);
    expect(op.sx).toBeCloseTo(0, 6);
    expect(op.dx / op.cw).toBeCloseTo(0.3, 3);
    expect((op.dx + op.dw) / op.cw).toBeCloseTo(1, 6);
  });
  it('skips a box wholly outside the field', () => {
    expect(copyRect({ left: 2000 + L.mx + 50, top: 0, width: 300, height: 100 }, 30, L, 'paper')).toBeNull();
    expect(copyRect({ left: 0, top: 0, width: 0, height: 0 }, 0, L, 'paper')).toBeNull();
  });
  it('gives the hero its own window at three quarters, capped, on the same virtual viewport', () => {
    const h = heroRect({ left: 100, top: 300, width: 1600, height: 300 }, 60, L)!;
    expect(h.full).toEqual({ w: 2000 + 2 * L.mx, h: 1120 + 2 * L.my });
    expect(h.view.left).toBe(100 - 60 + 2 + L.mx);
    expect(h.sy).toBe(L.rows.hero);
    expect(h.cw).toBeLessThanOrEqual(L.heroW);
    expect(h.ch).toBeLessThanOrEqual(L.heroH);
    expect(h.cw / h.ch).toBeCloseTo(h.view.width / h.view.height, 1);
  });
});

describe('ink frame order', () => {
  it('reads every element before it renders, and renders once before any write', () => {
    const log: string[] = [];
    const r = runFrame(
      ['a', 'b', 'c'],
      (e) => {
        log.push(`read ${e}`);
        return e === 'b' ? null : e.toUpperCase();
      },
      (m) => {
        log.push(`render ${m.length}`);
        return 7;
      },
      (e, m, n) => log.push(`write ${e}${m}${n}`),
    );
    expect(r).toBe(7);
    expect(log).toEqual(['read a', 'read b', 'read c', 'render 2', 'write aA7', 'write cC7']);
  });
});

describe('ink blend safety', () => {
  it('knows what isolates a blend', () => {
    expect(createsStackingContext({ position: 'sticky' })).toBe(true);
    expect(createsStackingContext({ transform: 'matrix(1, 0, 0, 1, 0, -40)' })).toBe(true);
    expect(createsStackingContext({ clipPath: 'inset(0px)' })).toBe(true);
    expect(createsStackingContext({ opacity: '0.99' })).toBe(true);
    expect(createsStackingContext({ position: 'relative', zIndex: '1' })).toBe(true);
    expect(createsStackingContext({ zIndex: '1', parentDisplay: 'flex' })).toBe(true);
    expect(createsStackingContext({ position: 'relative', zIndex: 'auto', transform: 'none', opacity: '1' })).toBe(false);
  });
  it('knows an opaque ground', () => {
    expect(paintsGround({ backgroundColor: 'rgb(238, 240, 235)' })).toBe(true);
    expect(paintsGround({ backgroundColor: 'rgba(0, 0, 0, 0)' })).toBe(false);
    expect(paintsGround({ backgroundColor: 'rgba(10, 31, 26, 0.5)' })).toBe(false);
    expect(paintsGround({ backgroundImage: 'linear-gradient(red, blue)' })).toBe(true);
  });
  it('is safe when a ground is painted before the first isolating ancestor', () => {
    const panel = { backgroundColor: 'rgb(238, 240, 235)' };
    const plain = { backgroundColor: 'rgba(0, 0, 0, 0)' };
    expect(blendSafe([plain, panel])).toBe(true);
    expect(blendSafe([plain, { ...panel, clipPath: 'inset(0px)' }])).toBe(true);
    expect(blendSafe([{ ...plain, position: 'sticky' }, panel])).toBe(false);
    expect(blendSafe([{ ...plain, transform: 'matrix(1, 0, 0, 1, 0, 4)' }, panel])).toBe(false);
    expect(blendSafe([plain, plain])).toBe(true);
  });
});

describe('ink pointer pull', () => {
  const { paper, deep, grounds } = DEFAULT_PALETTE;
  it('falls off smoothly: all at the pointer, nothing from one radius out', () => {
    expect(falloff(0)).toBe(1);
    expect(falloff(1)).toBe(0);
    expect(falloff(3)).toBe(0);
    expect(falloff(0.5)).toBeCloseTo(0.5, 6);
    let prev = 1;
    for (let d = 0.05; d <= 1; d += 0.05) {
      const f = falloff(d);
      expect(f).toBeLessThanOrEqual(prev);
      prev = f;
    }
  });
  it('moves the mix toward the palette point and leaves it alone at zero pull', () => {
    expect(pulledMix(0.2, 0.1, 0)).toEqual([0.2, 0.1]);
    expect(pulledMix(0.2, 0.1, 1)).toEqual([PULL.x, PULL.z]);
    const [x, z] = pulledMix(0.6, 0.4, 0.5);
    expect(Math.abs(x - PULL.x)).toBeLessThan(0.6);
    expect(Math.abs(z - PULL.z)).toBeLessThan(0.4);
    expect(x).toBeCloseTo((0.6 + PULL.x) / 2, 6);
    // never leaves 0..1, whatever k is
    for (const k of [-1, 2]) for (const v of pulledMix(0.9, 0.9, k)) expect(v >= 0 && v <= 1).toBe(true);
  });
  it('writes the same point into the shader', () => {
    expect(INK_FRAGMENT).toContain(PULL.x.toFixed(3));
    expect(INK_FRAGMENT).toContain(PULL.z.toFixed(3));
  });
  it('keeps 4.5:1 on paper and the tint for every pull strength: a shift inside the palette, never toward white', () => {
    for (const look of [FIELD_LOOK, HERO_LOOK]) {
      expect(worstReactedContrast(paper, grounds.paper, 'multiply', look.light).min).toBeGreaterThanOrEqual(4.5);
      expect(worstReactedContrast(paper, grounds.tint, 'multiply', look.light).min).toBeGreaterThanOrEqual(4.5);
      expect(worstReactedContrast(deep, grounds.deep, 'screen', look.light).min).toBeGreaterThanOrEqual(4.5);
    }
    // On paper the reacted colour is never lighter than the palette's lightest mix.
    for (const k of [0, 0.5, 1]) {
      const c = reactedColor(paper, 0.5, 0.5, FIELD_LOOK.light, k, false);
      expect(contrast(composite([Math.round(c[0]), Math.round(c[1]), Math.round(c[2])], grounds.paper, 'multiply'), grounds.paper)).toBeGreaterThanOrEqual(4.5);
    }
  });
  it('may brighten on deep: more contrast, never less', () => {
    const base = worstContrast(deep, grounds.deep, 'screen', FIELD_LOOK.light).min;
    expect(worstReactedContrast(deep, grounds.deep, 'screen', FIELD_LOOK.light).min).toBeGreaterThanOrEqual(base - 1e-9);
  });
});

describe('ink pointer follow', () => {
  const rest = { x: 0, y: 0, pull: 0 };
  it('reaches a third of the width, never less than the floor', () => {
    expect(reachPx(1600)).toBeCloseTo(528, 6);
    expect(reachPx(390)).toBe(REACH_MIN);
  });
  it('pulls only while the pointer is in the window and has moved lately', () => {
    const s = { x: 400, y: 300, at: 1000, gone: false };
    expect(pointerWants(s, 1000 + HOLD - 1)).toBe(true);
    expect(pointerWants(s, 1000 + HOLD + 1)).toBe(false);
    expect(pointerWants({ ...s, gone: true }, 1100)).toBe(false);
    expect(pointerWants({ x: -1, y: -1, at: 0, gone: false }, 100)).toBe(false);
  });
  it('starts at the pointer, then eases after it', () => {
    const s = { x: 400, y: 300, at: 1000, gone: false };
    const a = stepPointer(rest, s, 1010, 1 / 60);
    expect([a.x, a.y]).toEqual([400, 300]);
    expect(a.pull).toBeGreaterThan(0);
    const moved = { ...s, x: 1000, at: 1100 };
    const b = stepPointer(a, moved, 1110, 1 / 60);
    expect(b.x).toBeGreaterThan(400);
    expect(b.x).toBeLessThan(1000);
    let c = b;
    for (let i = 0; i < 120; i++) c = stepPointer(c, { ...moved, at: 1100 + i * 16 }, 1110 + i * 16, 1 / 60);
    expect(c.x).toBeCloseTo(1000, 0);
    expect(c.pull).toBeGreaterThan(0.99);
  });
  it('lets go after the hold and settles at nothing', () => {
    const s = { x: 400, y: 300, at: 1000, gone: false };
    let st = stepPointer(rest, s, 1010, 1 / 60);
    for (let i = 0; i < 60; i++) st = stepPointer(st, s, 1010 + i * 16, 1 / 60);
    expect(st.pull).toBeGreaterThan(0.9);
    const later = 1000 + HOLD + 50;
    expect(pointerSettling(st, s, later)).toBe(true);
    for (let i = 0; i < 400; i++) st = stepPointer(st, s, later + i * 16, 1 / 60);
    expect(st.pull).toBe(0);
    expect(pointerSettling(st, s, later + 9000)).toBe(false);
  });
  it('lets go at once when the pointer leaves, and a fresh move does not sweep in from the old place', () => {
    const s = { x: 400, y: 300, at: 1000, gone: false };
    let st = stepPointer(rest, s, 1010, 1 / 60);
    for (let i = 0; i < 40; i++) st = stepPointer(st, s, 1010 + i * 16, 1 / 60);
    const off = { ...s, gone: true };
    expect(pointerSettling(st, off, 1700)).toBe(true);
    for (let i = 0; i < 400; i++) st = stepPointer(st, off, 1700 + i * 16, 1 / 60);
    expect(st.pull).toBe(0);
    const back = stepPointer(st, { x: 1500, y: 800, at: 9000, gone: false }, 9010, 1 / 60);
    expect([back.x, back.y]).toEqual([1500, 800]);
  });
  it('eases toward a target at the rate of its time constant', () => {
    expect(easeTo(0, 1, 0.1, 0.1)).toBeCloseTo(1 - Math.exp(-1), 6);
    expect(easeTo(5, 5, 0.1, 0.1)).toBe(5);
  });
});
