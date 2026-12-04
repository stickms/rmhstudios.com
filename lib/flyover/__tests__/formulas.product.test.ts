/**
 * The formulas with live plots (Sprint 16, 14): every catalogue function over its domain and parameter range, the plot
 * sampler, placement (spacing, alternation, the cap), the parameter's clock (ambient, and the scroll when ambient is off),
 * the inspector's numbers, the locale's digits, the drawing on a recording context and the family's lifecycle against a
 * synthetic margin.
 */
import { afterEach, describe, expect, it } from 'vitest';
import { BEND_SPAN, FOLD_DEG, FORMULA_OFFSET, FORMULA_STEP, SHARPNESS } from '../constants';
import {
  COBWEB_VERTICES,
  FIRST_OFFSET,
  FORMULAS,
  MAX_FORMULAS,
  MAX_POINTS,
  PHONE_STEP,
  PLOT_H,
  PLOT_W,
  SCROLL_PX_PER_S,
  bendDeg,
  cobwebVertex,
  fillTemplate,
  formatFixed,
  inspect,
  liftAt,
  paramAt,
  placements,
  plotClock,
  samplePlot,
  stepFor,
} from '../formulas/catalogue';
import { drawPlot, family, markRect, markSize, snap, type PlotContext } from '../families/formulas';
import { defaultGrant, desktop, fakeContext, frame, phoneVp, row } from './marks-fake';

afterEach(() => family.unmount());

describe('the catalogue', () => {
  it('has twelve distinct formulas, each with a symbol for its parameter and left-to-right text', () => {
    expect(FORMULAS).toHaveLength(12);
    expect(new Set(FORMULAS.map((f) => f.id)).size).toBe(12);
    for (const f of FORMULAS) {
      expect(f.param.name.length).toBeGreaterThan(0);
      expect(f.param.max).toBeGreaterThan(f.param.min);
      expect(f.param.rate).toBeGreaterThan(0);
      expect(f.text.split('\n').length).toBeLessThanOrEqual(2);
      expect(f.points ?? MAX_POINTS).toBeLessThanOrEqual(MAX_POINTS);
    }
  });

  it('is finite over its domain and its whole parameter range', () => {
    for (const f of FORMULAS) {
      for (let k = 0; k <= 20; k += 1) {
        const p = f.param.min + ((f.param.max - f.param.min) * k) / 20;
        for (let i = 0; i <= 200; i += 1) {
          const x = f.domain[0] + ((f.domain[1] - f.domain[0]) * i) / 200;
          const v = f.sample(x, p);
          const parts = typeof v === 'number' ? [v] : v;
          for (const n of parts) expect(Number.isFinite(n), `${f.id} at x=${x} p=${p}`).toBe(true);
        }
      }
    }
  });

  it("the bend's formula is the engine's curl and the reading lift's is a raised cosine", () => {
    expect(bendDeg(0)).toBe(0);
    expect(bendDeg(1)).toBeCloseTo(FOLD_DEG, 9);
    expect(bendDeg(0.5)).toBeCloseTo((FOLD_DEG * Math.expm1(SHARPNESS * 0.5)) / Math.expm1(SHARPNESS), 9);
    expect(bendDeg(2)).toBeCloseTo(FOLD_DEG, 9);
    expect(liftAt(0, 0.8)).toBe(1);
    expect(liftAt(0.8, 0.8)).toBe(0);
    expect(liftAt(-0.4, 0.8)).toBeCloseTo(0.5, 9);
  });

  it('walks the logistic cobweb vertex by vertex', () => {
    const r = 3.2;
    const f1 = r * 0.2 * 0.8;
    expect(cobwebVertex(0, r)).toEqual([0.2, 0]);
    expect(cobwebVertex(1, r)).toEqual([0.2, f1]);
    expect(cobwebVertex(2, r)).toEqual([f1, f1]);
    const [x3, y3] = cobwebVertex(3, r);
    expect(x3).toBeCloseTo(f1, 12);
    expect(y3).toBeCloseTo(r * f1 * (1 - f1), 12);
  });
});

describe('the sampler', () => {
  it('takes at most 96 points, inside the tile', () => {
    const out = new Float32Array(2 * MAX_POINTS);
    for (const f of FORMULAS) {
      const n = samplePlot(f, (f.param.min + f.param.max) / 2, PLOT_W, PLOT_H, out);
      expect(n).toBeLessThanOrEqual(MAX_POINTS);
      expect(n).toBe(f.points ?? MAX_POINTS);
      for (let i = 0; i < n; i += 1) {
        expect(out[2 * i]).toBeGreaterThanOrEqual(0);
        expect(out[2 * i]).toBeLessThanOrEqual(PLOT_W);
        expect(out[2 * i + 1]).toBeGreaterThanOrEqual(0);
        expect(out[2 * i + 1]).toBeLessThanOrEqual(PLOT_H);
      }
    }
  });

  it('maps a scalar curve left to right with y up, and a cobweb to exactly its vertices', () => {
    const sine = FORMULAS.find((f) => f.id === 'sine');
    expect(sine).toBeDefined();
    const out: number[] = [];
    const n = samplePlot(sine!, 0, 96, 40, out);
    expect(out[0]).toBe(0);
    expect(out[2 * (n - 1)]).toBe(96);
    // sin(0) is the middle of a symmetric window; sin(π/2) is near the top (y small).
    expect(out[1]).toBeCloseTo(20, 5);
    expect(Math.min(...out.filter((_, i) => i % 2 === 1))).toBeLessThan(3);
    const web = FORMULAS.find((f) => f.id === 'logistic')!;
    expect(samplePlot(web, 3, 96, 40, out)).toBe(COBWEB_VERTICES);
  });

  it('clamps a non-finite sample to the tile instead of drawing it', () => {
    const odd = { ...FORMULAS[0]!, sample: () => Number.NaN };
    const out: number[] = [];
    samplePlot(odd, 0, 96, 40, out);
    expect(out[1]).toBe(20);
  });
});

describe('placement', () => {
  const top = 200;
  const all = placements(top, 20000, 0, 800, 400, FORMULA_STEP);

  it('is one formula every FORMULA_STEP px, alternating sides', () => {
    expect(all.length).toBeGreaterThan(1);
    for (let i = 1; i < all.length; i += 1) {
      expect(all[i]!.y - all[i - 1]!.y).toBe(FORMULA_STEP);
      expect(all[i]!.side).not.toBe(all[i - 1]!.side);
      expect(all[i]!.index).toBe(all[i - 1]!.index + 1);
    }
    expect(all[0]).toEqual({ index: 0, y: top + FIRST_OFFSET, side: 'start' });
  });

  it('keeps an index, its side and its place as the window slides', () => {
    const later = placements(top, 20000, 2500, 800, 2900, FORMULA_STEP);
    for (const s of later) {
      expect(s.y).toBe(top + FIRST_OFFSET + s.index * FORMULA_STEP);
      expect(s.side).toBe(s.index % 2 === 0 ? 'start' : 'end');
    }
    expect(later[0]!.index).toBeGreaterThan(0);
  });

  it('never makes more than the cap, and drops what is farthest from the reading row', () => {
    const many = placements(0, 100000, 4000, 20000, 14000, 100);
    expect(many).toHaveLength(MAX_FORMULAS);
    const nearest = many.map((s) => Math.abs(s.y - 14000));
    expect(Math.max(...nearest)).toBeLessThan(600);
  });

  it('thins out by tier and on a phone', () => {
    expect(stepFor(false, 3)).toBe(FORMULA_STEP);
    expect(stepFor(false, 2)).toBe(2 * FORMULA_STEP);
    // Tier 1 is the phone's density on any device: a low-memory laptop draws what a phone draws.
    expect(stepFor(false, 1)).toBe(PHONE_STEP);
    expect(stepFor(true, 1)).toBe(PHONE_STEP);
    expect(stepFor(true, 3)).toBe(1400);
    expect(PHONE_STEP).toBe(1400);
    expect(placements(0, 1000, 0, 800, 400, 0)).toEqual([]);
    expect(placements(100, 100, 0, 800, 400, 700)).toEqual([]);
  });

  it('puts a mark FORMULA_OFFSET out from the strip, hugging it on a phone, and none where it does not fit', () => {
    const size = { w: 164, h: 60 };
    const strip = { left: 300, right: 900 };
    // Left lane, the slot's inner edge against the strip: pushed out by the offset.
    const left = markRect({ x: 0, y: 500, w: 300, h: 60 }, size, strip, false)!;
    expect(strip.left - (left.x + left.w)).toBe(FORMULA_OFFSET);
    const right = markRect({ x: 900, y: 500, w: 300, h: 60 }, size, strip, false)!;
    expect(right.x - strip.right).toBe(FORMULA_OFFSET);
    // A slot already 56 px out (past the rulers) needs only the rest.
    expect(strip.left - (markRect({ x: 0, y: 0, w: 244, h: 60 }, size, strip, false)!.x + 164)).toBe(FORMULA_OFFSET);
    // Less room than the offset: the mark takes what there is and keeps its width.
    expect(markRect({ x: 100, y: 0, w: 200, h: 60 }, size, strip, false)).toMatchObject({ x: 100, w: 164 });
    expect(markRect({ x: 100, y: 0, w: 120, h: 60 }, size, strip, false)).toBeNull();
    const phone = markRect({ x: 0, y: 0, w: 300, h: 60 }, size, strip, true)!;
    expect(phone.x + phone.w).toBe(300);
  });

  it("sets a phone's mark in the 40 px edge band, read downward: one row of text, plot and readout turned a quarter", () => {
    const lines = FORMULAS.find((f) => f.id === 'bend')!.text.split('\n');
    const v = markSize(lines, true, true);
    expect(v.vertical).toBe(true);
    expect(v.w).toBe(PLOT_H + 0);
    expect(v.h).toBe(v.textW + 4 + PLOT_W + 8 + 60);
    expect(v.plotLeft).toBe(v.textW + 4);
    // The text's lines stack inside the plot's height, so the turned mark is no wider than the plot.
    expect(lines.length * 15).toBeLessThanOrEqual(PLOT_H);
    expect(markSize(['r = cos(kθ)'], false, true).h).toBeLessThan(v.h);
  });

  it('sizes a mark from its text lines and the plot', () => {
    const one = markSize(['y = sin(2πx + φ)'], true);
    expect(one.w).toBe(PLOT_W + 8 + 60);
    expect(one.plotTop).toBe(19);
    const two = markSize(FORMULAS.find((f) => f.id === 'bend')!.text.split('\n'), true);
    expect(two.h).toBeGreaterThan(one.h);
    expect(two.w).toBeGreaterThanOrEqual(one.w);
  });
});

describe('the parameter', () => {
  const sine = FORMULAS.find((f) => f.id === 'sine')!;
  const sigmoid = FORMULAS.find((f) => f.id === 'sigmoid')!;

  it('advances with the ambient clock and wraps', () => {
    const a = paramAt(sine, plotClock(0, 0));
    const b = paramAt(sine, plotClock(1, 0));
    expect(b - a).toBeCloseTo(sine.param.rate, 9);
    const span = sine.param.max - sine.param.min;
    expect(paramAt(sine, span / sine.param.rate)).toBeCloseTo(sine.param.min, 6);
  });

  it('follows the scroll when ambient is off: the clock is frozen and the scroll still moves the plot', () => {
    const frozen = 12.5;
    const here = paramAt(sine, plotClock(frozen, 1000));
    const there = paramAt(sine, plotClock(frozen, 1000 + SCROLL_PX_PER_S));
    expect(there).not.toBeCloseTo(here, 3);
    const span = sine.param.max - sine.param.min;
    expect((((there - here) % span) + span) % span).toBeCloseTo(sine.param.rate, 9);
    // Neither moving: equal (the plots hold still after the idle timeout).
    expect(paramAt(sine, plotClock(frozen, 1000))).toBe(here);
  });

  it('runs there and back for a ping-pong parameter, always inside its range', () => {
    for (let t = -30; t <= 60; t += 0.37) {
      const v = paramAt(sigmoid, t, 3);
      expect(v).toBeGreaterThanOrEqual(sigmoid.param.min - 1e-9);
      expect(v).toBeLessThanOrEqual(sigmoid.param.max + 1e-9);
    }
    const span = sigmoid.param.max - sigmoid.param.min;
    const turn = span / sigmoid.param.rate;
    expect(paramAt(sigmoid, turn)).toBeCloseTo(sigmoid.param.max, 9);
    expect(paramAt(sigmoid, 2 * turn)).toBeCloseTo(sigmoid.param.min, 9);
  });

  it('offsets neighbours so two plots on the screen never agree', () => {
    expect(paramAt(sine, 4, 0)).not.toBeCloseTo(paramAt(sine, 4, 1), 3);
    expect(paramAt(sine, Number.NaN)).toBe(sine.param.min);
  });
});

describe('the inspector readouts', () => {
  it("reads the bend's angle and the exponent at the same probe", () => {
    // Half way along the bend: BEND_SPAN viewport heights of 800 px.
    const i = inspect(0.5 * BEND_SPAN * 800, 800, SHARPNESS, FOLD_DEG);
    expect(i.u).toBeCloseTo(0.5, 9);
    expect(i.arg).toBeCloseTo(SHARPNESS * 0.5, 9);
    expect(i.exp).toBeCloseTo(Math.exp(i.arg), 9);
    expect(i.deg).toBeCloseTo(bendDeg(0.5), 9);
    expect(inspect(-5, 800, SHARPNESS, FOLD_DEG).u).toBe(0);
    expect(inspect(5000, 800, SHARPNESS, FOLD_DEG).deg).toBeCloseTo(FOLD_DEG, 9);
  });
});

describe('numbers', () => {
  it('formats exactly the digits asked for, in the page locale', () => {
    expect(formatFixed(4.789, 2, 'en')).toBe('4.79');
    expect(formatFixed(12, 1, 'en')).toBe('12.0');
    expect(formatFixed(4.789, 2, 'ar-EG')).toBe(
      new Intl.NumberFormat('ar-EG', { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(4.789),
    );
    expect(formatFixed(4.789, 2, 'ar-EG')).not.toBe('4.79');
    expect(formatFixed(Number.NaN, 2, 'en')).toBe('0.00');
    expect(formatFixed(1, 2, 'not a locale!!')).toBe('1.00');
  });

  it("fills a label's template and leaves an unknown variable as it is", () => {
    expect(fillTemplate('Y = {{deg}}°', { deg: '12.0' })).toBe('Y = 12.0°');
    expect(fillTemplate('exp({{ arg }}) ≈ {{value}}', { arg: '2.10' })).toBe('exp(2.10) ≈ {{value}}');
  });
});

describe('drawing', () => {
  const recorder = (): { g: PlotContext; ops: string[] } => {
    const ops: string[] = [];
    const g: PlotContext = {
      strokeStyle: '',
      lineWidth: 0,
      clearRect: (...a) => ops.push(`clear ${a.join(',')}`),
      beginPath: () => ops.push('begin'),
      moveTo: (x, y) => ops.push(`m ${x},${y}`),
      lineTo: (x, y) => ops.push(`l ${x},${y}`),
      stroke: () => ops.push(`stroke ${String(g.strokeStyle)} ${g.lineWidth}`),
    };
    return { g, ops };
  };

  it('draws the 4 × 2 grid in the border ink, then the curve in the text ink, one pixel wide', () => {
    const { g, ops } = recorder();
    const n = drawPlot(g, FORMULAS[1]!, 1, 1, { text: '#111', border: '#ddd' });
    expect(n).toBe(MAX_POINTS);
    const strokes = ops.filter((o) => o.startsWith('stroke'));
    expect(strokes).toEqual(['stroke #ddd 1', 'stroke #111 1']);
    // 5 vertical + 3 horizontal hairlines, then the curve.
    expect(ops.filter((o) => o.startsWith('m ')).length).toBe(8 + 1);
    expect(ops.filter((o) => o.startsWith('l ')).length).toBe(8 + (MAX_POINTS - 1));
    expect(ops[0]).toBe(`clear 0,0,${PLOT_W},${PLOT_H}`);
  });

  it('adds a cross at the probe when asked', () => {
    const { g, ops } = recorder();
    drawPlot(g, FORMULAS[6]!, SHARPNESS, 1, { text: '#111', border: '#ddd' }, { x: 0.5, y: 5 });
    expect(ops.filter((o) => o.startsWith('stroke'))).toHaveLength(3);
  });

  it('keeps hairlines on whole device pixels', () => {
    expect(snap(24, 1)).toBe(24.5);
    expect(snap(24.4, 1)).toBe(24.5);
    expect(snap(24, 2)).toBe(24);
    expect((snap(24.3, 2) * 2) % 1).toBe(0);
    // dpr 1.5 rounds the device line to 2 px: centred on a device pixel boundary.
    expect((snap(10, 1.5) * 1.5) % 1).toBe(0);
  });
});

describe('the family', () => {
  const labels = { 'formulas-readout-angle': 'Y = {{deg}}°', 'formulas-readout-exp': 'exp({{arg}}) ≈ {{value}}' };

  it('is an ambient family from tier 1, registered as `formulas`', () => {
    expect(family.id).toBe('formulas');
    expect(family.ambient).toBe(true);
    expect(family.minTier).toBe(1);
  });

  it('makes a svg and a canvas per formula in the margin layer, below the callouts, released on unmount', () => {
    const { ctx, made } = fakeContext({ labels });
    family.mount(ctx);
    family.frame(frame({ tier: 3 }));
    const formulas = made.requests.filter((r) => r.priority === 30);
    expect(formulas.length).toBeGreaterThan(0);
    expect(formulas.every((r) => r.family === 'formulas' && r.priority < 50)).toBe(true);
    expect(new Set(formulas.map((r) => r.side)).size).toBe(formulas.length > 1 ? 2 : 1);
    expect(made.planes.every((p) => p.spec.layer === 'margin')).toBe(true);
    expect(made.planes.filter((p) => p.spec.kind === 'canvas')).toHaveLength(formulas.length);
    // Settled: another frame asks for nothing and makes nothing.
    const planes = made.planes.length;
    const requests = made.requests.length;
    family.frame(frame({ tier: 3 }));
    expect(made.planes).toHaveLength(planes);
    expect(made.requests).toHaveLength(requests);
    family.unmount();
    expect(made.planes.every((p) => p.removed)).toBe(true);
    expect(made.slots.every((s) => s.released)).toBe(true);
  });

  it('draws nothing where the margin grants nothing, and asks again when the picture is re-measured', () => {
    let grant = false;
    const { ctx, made } = fakeContext({ labels, grant: (req) => (grant ? defaultGrant(req) : null) });
    family.mount(ctx);
    family.frame(frame({ tier: 3 }));
    expect(made.planes).toHaveLength(0);
    grant = true;
    family.layout?.(frame({ tier: 3 }));
    family.frame(frame({ tier: 3 }));
    expect(made.planes.length).toBeGreaterThan(0);
  });

  it('draws one formula per 1400 px at tier 1 on a laptop as on a phone, with no inspector', () => {
    const rows = [row(1, 300, 'a', 200), row(2, 520, 'b', 200), row(3, 740, 'c', 200)];
    const lowDesktop = fakeContext({ labels });
    family.mount(lowDesktop.ctx);
    family.frame(
      frame({
        tier: 1,
        planes: rows,
        vp: { ...desktop, scrollY: 800 },
        strip: { left: 300, right: 900, top: 100, bottom: 9000 },
      }),
    );
    const low = lowDesktop.made.requests.filter((r) => r.priority === 30).map((r) => r.y);
    expect(low.length).toBeGreaterThan(1);
    for (let i = 1; i < low.length; i += 1) expect(low[i]! - low[i - 1]!).toBe(1400);
    expect(lowDesktop.made.requests.filter((r) => r.priority === 35)).toHaveLength(0);
    family.unmount();
    const phone = fakeContext({ labels });
    family.mount(phone.ctx);
    family.frame(frame({ tier: 1, vp: phoneVp, strip: { left: 0, right: 390, top: 100, bottom: 9000 } }));
    const ys = phone.made.requests.map((r) => r.y);
    expect(ys.length).toBeGreaterThan(0);
    // The edge band is 40 px: a phone's mark is exactly that wide and as long as its turned row.
    expect(phone.made.requests.every((r) => r.w === PLOT_H && r.minW === PLOT_H && r.side === 'either')).toBe(true);
    for (let i = 1; i < ys.length; i += 1) expect(ys[i]! - ys[i - 1]!).toBe(1400);
  });

  it('puts the inspector readouts beside the reading row on a desktop only, and moves them with the row', () => {
    const rows = [row(1, 300, 'a', 200), row(2, 520, 'b', 200), row(3, 740, 'c', 200), row(4, 960, 'd', 200)];
    const { ctx, made } = fakeContext({ labels });
    family.mount(ctx);
    family.frame(frame({ tier: 3, planes: rows }));
    const inspector = () => made.requests.filter((r) => r.priority === 35);
    expect(inspector()).toHaveLength(1);
    expect(inspector()[0]).toMatchObject({ side: 'either', y: 300 });
    // The reading row (the viewport's middle, 400 px down) is the first; scrolled to the third, the readout moves.
    const scrolled = { ...desktop, scrollY: 400 };
    family.frame(frame({ tier: 3, planes: rows, vp: scrolled }));
    expect(inspector().map((r) => r.y)).toEqual([300, 740]);
    // A phone has no inspector.
    family.unmount();
    const phone = fakeContext({ labels });
    family.mount(phone.ctx);
    family.frame(frame({ tier: 2, planes: rows, vp: phoneVp, strip: { left: 0, right: 390, top: 100, bottom: 9000 } }));
    expect(phone.made.requests.filter((r) => r.priority === 35)).toHaveLength(0);
  });
});
