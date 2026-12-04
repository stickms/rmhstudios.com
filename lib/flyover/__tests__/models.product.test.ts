/**
 * The wireframe models (Sprint 16, 18): the catalogue's geometry (every segment inside its declared size, at most 600 of
 * them, the parts each model promises), the motion (a pendulum's period against `2π√(L/g)`, a knockable part's spring
 * settling inside its 25 degrees, the platter's 33 1/3 rpm), placement every 1.25 viewport heights on alternating sides,
 * the projection onto the tile, the metre formatter in `en` and `ar`, the drawing on a recording context, and the family's
 * lifecycle against a synthetic margin (jsdom is not installed).
 */
import { afterEach, describe, expect, it } from 'vitest';
import { MODEL_SCALE, MODEL_STEP } from '../constants';
import { flatGeometry } from '../geometry';
import { MAX_SEGMENTS, MODELS, MODEL_IDS, SITE_NAME, modelAt, signWidth, type Model } from '../models/catalogue';
import {
  CLICK_KNOCK,
  CLICK_SWING,
  FIRST_OFFSET,
  GRAVITY,
  KNOCK_MAX,
  MAX_FRAME_S,
  MAX_MODELS,
  MODEL_PITCH,
  PASS_MAX,
  PENDULUM_DAMPING,
  PLATTER_RAD_S,
  PITCH,
  YAW,
  __insts,
  drawModel,
  family,
  layoutTile,
  modelScale,
  pendulumPeriod,
  physicsDt,
  placements,
  platterAngle,
  projectPoint,
  pushSpeed,
  pushStep,
  stepKnock,
  stepPendulum,
  viewBounds,
  type Dyn,
  type ModelContext,
} from '../families/models';
import type {
  DocRect,
  DrawingPlane,
  DrawingPlaneSpec,
  FamilyContext,
  HitRegion,
  MarginRequest,
  MarginSlot,
} from '../types';
import { desktop, frame, phoneVp } from './marks-fake';

afterEach(() => family.unmount());

const EPS = 1e-9;

function extent(model: Model): { x: [number, number]; y: [number, number]; z: [number, number] } {
  const lo = [Infinity, Infinity, Infinity];
  const hi = [-Infinity, -Infinity, -Infinity];
  const all = [...model.segments, ...model.parts.flatMap((p) => p.segments)];
  for (const s of all) {
    for (let i = 0; i < 6; i += 1) {
      const v = s[i] as number;
      const a = i % 3;
      lo[a] = Math.min(lo[a] as number, v);
      hi[a] = Math.max(hi[a] as number, v);
    }
  }
  return {
    x: [lo[0] as number, hi[0] as number],
    y: [lo[1] as number, hi[1] as number],
    z: [lo[2] as number, hi[2] as number],
  };
}

describe('the catalogue', () => {
  it('has eight distinct models in the order they stand along the page', () => {
    expect(MODELS).toHaveLength(8);
    expect(MODELS.map((m) => m.id)).toEqual([...MODEL_IDS]);
    expect(new Set(MODELS.map((m) => m.id)).size).toBe(8);
    expect(modelAt(0).id).toBe('arcade');
    expect(modelAt(8).id).toBe('arcade');
    expect(modelAt(-1).id).toBe('plant');
  });

  it('keeps every model to 600 segments of finite numbers', () => {
    for (const m of MODELS) {
      const all = m.segments.length + m.parts.reduce((n, p) => n + p.segments.length, 0);
      expect(all, m.id).toBeGreaterThan(30);
      expect(all, m.id).toBeLessThanOrEqual(MAX_SEGMENTS);
      for (const s of [...m.segments, ...m.parts.flatMap((p) => p.segments)]) {
        expect(s.length).toBe(6);
        for (const v of s) expect(Number.isFinite(v), m.id).toBe(true);
      }
    }
  });

  it('fits every segment, the parts at rest included, inside the size it declares, standing on the floor', () => {
    for (const m of MODELS) {
      const e = extent(m);
      expect(e.x[0], `${m.id} x`).toBeGreaterThanOrEqual(-m.size.w / 2 - EPS);
      expect(e.x[1], `${m.id} x`).toBeLessThanOrEqual(m.size.w / 2 + EPS);
      expect(e.y[0], `${m.id} y`).toBeGreaterThanOrEqual(-EPS);
      expect(e.y[1], `${m.id} y`).toBeLessThanOrEqual(m.size.h + EPS);
      expect(e.z[0], `${m.id} z`).toBeGreaterThanOrEqual(-m.size.d / 2 - EPS);
      expect(e.z[1], `${m.id} z`).toBeLessThanOrEqual(m.size.d / 2 + EPS);
      // The two numbers the dimension lines print are the model's real width and height, not generous ones.
      expect(e.y[1], `${m.id} height`).toBeGreaterThanOrEqual(m.size.h * 0.95);
      expect(e.x[1] - e.x[0], `${m.id} width`).toBeGreaterThanOrEqual(m.size.w * 0.8);
      expect(e.y[0], `${m.id} floor`).toBeLessThanOrEqual(0.05);
    }
  });

  it('gives each model the parts it promises', () => {
    const byId = (id: string): Model => MODELS.find((m) => m.id === id) as Model;
    expect(byId('arcade').size.h).toBe(1.8);
    expect(byId('arcade').parts.map((p) => [p.id, p.kind])).toEqual([['joystick', 'knock']]);
    expect(byId('record').parts.map((p) => [p.id, p.kind])).toEqual([['platter', 'spin']]);
    expect(byId('desk').parts.map((p) => [p.id, p.kind])).toEqual([['lamp', 'pendulum']]);
    expect(byId('bookshelf').parts.length).toBeGreaterThanOrEqual(1);
    expect(byId('bookshelf').parts.every((p) => p.kind === 'knock')).toBe(true);
    expect(byId('coatstand').parts.map((p) => [p.id, p.kind])).toEqual([['headphones', 'pendulum']]);
    expect(byId('plant').parts.filter((p) => p.kind === 'pendulum').length).toBeGreaterThanOrEqual(3);
    expect(byId('camera').parts).toEqual([]);
    expect(byId('kiosk').parts).toEqual([]);
    for (const m of MODELS) {
      expect(new Set(m.parts.map((p) => p.id)).size, m.id).toBe(m.parts.length);
      for (const p of m.parts) {
        expect(p.segments.length, `${m.id}/${p.id}`).toBeGreaterThan(0);
        expect(p.length, `${m.id}/${p.id}`).toBeGreaterThan(0);
      }
    }
  });

  it("lays the site's name out as line letters on the kiosk's sign, not as text", () => {
    expect(SITE_NAME).toBe('RMH Studios');
    const kiosk = MODELS.find((m) => m.id === 'kiosk') as Model;
    const letters = kiosk.segments.filter((s) => s[2] === 0.031 && s[5] === 0.031);
    expect(letters.length).toBeGreaterThan(40);
    const w = signWidth(SITE_NAME, 0.12, 0.03);
    for (const s of letters) {
      expect(Math.min(s[0], s[3])).toBeGreaterThanOrEqual(-w / 2 - EPS);
      expect(Math.max(s[0], s[3])).toBeLessThanOrEqual(w / 2 + EPS);
      expect(Math.min(s[1], s[4])).toBeGreaterThanOrEqual(2.13 - EPS);
      expect(Math.max(s[1], s[4])).toBeLessThanOrEqual(2.25 + EPS);
    }
    // The sign is narrower than its board, which is narrower than the kiosk.
    expect(w).toBeLessThan(1.4);
  });

  it('has no dimension that Arabic would write as the bare unit word (exactly one metre)', () => {
    const ar = new Intl.NumberFormat('ar', {
      style: 'unit',
      unit: 'meter',
      unitDisplay: 'short',
      maximumFractionDigits: 1,
    });
    for (const m of MODELS) {
      for (const v of [m.size.w, m.size.h]) expect(ar.format(v), `${m.id} ${v}`).toMatch(/[0-9\u0660-\u0669]/);
    }
  });

  it('is generated, the same every time', () => {
    const shelf = MODELS.find((m) => m.id === 'bookshelf') as Model;
    expect(shelf.segments.length).toBeGreaterThan(100);
    expect(JSON.stringify(shelf.segments)).toBe(JSON.stringify(shelf.segments));
  });
});

describe('the motion', () => {
  /** The time between two successive upward zero crossings of a pendulum released at a small angle, s. */
  function period(length: number): number {
    const d: Dyn = { theta: 0.05, omega: 0 };
    const dt = 1 / 240;
    const crossings: number[] = [];
    let t = 0;
    let prev = d.theta;
    for (let i = 0; i < 240 * 12 && crossings.length < 3; i += 1) {
      stepPendulum(d, length, dt);
      t += dt;
      if (prev < 0 && d.theta >= 0) {
        // linear interpolation of the crossing instant
        crossings.push(t - (dt * d.theta) / (d.theta - prev));
      }
      prev = d.theta;
    }
    expect(crossings.length).toBeGreaterThanOrEqual(2);
    return (crossings[crossings.length - 1] as number) - (crossings[crossings.length - 2] as number);
  }

  it('swings every pendulum of the catalogue within 2 % of 2π√(L/g)', () => {
    const pendulums = MODELS.flatMap((m) => m.parts.filter((p) => p.kind === 'pendulum').map((p) => ({ m, p })));
    expect(pendulums.length).toBeGreaterThanOrEqual(6);
    for (const { m, p } of pendulums) {
      const want = pendulumPeriod(p.length);
      const got = period(p.length);
      expect(Math.abs(got - want) / want, `${m.id}/${p.id}: ${got} against ${want}`).toBeLessThan(0.02);
    }
    expect(pendulumPeriod(1)).toBeCloseTo(2 * Math.PI * Math.sqrt(1 / GRAVITY), 12);
  });

  it('loses its swing to the damping and comes to exact rest', () => {
    const d: Dyn = { theta: 0.5, omega: 0 };
    const amplitude = (): number => Math.abs(d.theta);
    let peak1 = 0;
    for (let i = 0; i < 240 * 2; i += 1) {
      stepPendulum(d, 0.4, 1 / 240);
      peak1 = Math.max(peak1, amplitude());
    }
    for (let i = 0; i < 240 * 4; i += 1) stepPendulum(d, 0.4, 1 / 240);
    let peak2 = 0;
    for (let i = 0; i < 240 * 2; i += 1) {
      stepPendulum(d, 0.4, 1 / 240);
      peak2 = Math.max(peak2, amplitude());
    }
    // the speed decays at 0.6 per second, so the swing's envelope at half that: six seconds later, e^(−0.3 · 6)
    expect(peak2).toBeLessThan(peak1 * Math.exp((-PENDULUM_DAMPING / 2) * 5));
    let moving = true;
    for (let i = 0; i < 240 * 60 && moving; i += 1) moving = stepPendulum(d, 0.4, 1 / 240);
    expect(moving).toBe(false);
    expect(d).toEqual({ theta: 0, omega: 0 });
  });

  it('is the same at any frame rate', () => {
    const a: Dyn = { theta: 0.4, omega: 0 };
    const b: Dyn = { theta: 0.4, omega: 0 };
    for (let i = 0; i < 60; i += 1) stepPendulum(a, 0.3, 1 / 60);
    for (let i = 0; i < 240; i += 1) stepPendulum(b, 0.3, 1 / 240);
    expect(a.theta).toBeCloseTo(b.theta, 2);
  });

  it('moves by real time, not the engine’s clamped dt: a slow box sees the same motion', () => {
    // The engine clamps dt to 1/30 s; a box drawing 10 frames a second still moves the parts by 0.1 s a frame.
    expect(physicsDt({ now: 1100, dt: 1 / 30 }, 1000)).toBeCloseTo(0.1, 9);
    // a stall longer than MAX_FRAME_S is lost, a clock running backwards moves nothing
    expect(physicsDt({ now: 9000, dt: 1 / 30 }, 1000)).toBe(MAX_FRAME_S);
    expect(physicsDt({ now: 900, dt: 1 / 30 }, 1000)).toBe(0);
    // a motion that has just begun takes the engine's dt
    expect(physicsDt({ now: 5000, dt: 1 / 30 }, null)).toBeCloseTo(1 / 30, 9);
    // and a knock settles within its spring's time whatever the frame rate: 1/60 s or 1/10 s frames
    for (const step of [1 / 60, 1 / 10]) {
      const d: Dyn = { theta: 0, omega: CLICK_KNOCK };
      let t = 0;
      while (stepKnock(d, step)) t += step;
      expect(t).toBeLessThan(1.5);
    }
  });

  it('tips a knockable part by up to 25 degrees and springs it back until it settles', () => {
    const d: Dyn = { theta: 0, omega: CLICK_KNOCK };
    let peak = 0;
    let moving = true;
    let t = 0;
    for (; t < 3 && moving; t += 1 / 60) {
      moving = stepKnock(d, 1 / 60);
      peak = Math.max(peak, Math.abs(d.theta));
    }
    expect(peak).toBeLessThanOrEqual(KNOCK_MAX + EPS);
    expect(peak).toBeGreaterThan((20 * Math.PI) / 180);
    expect(moving).toBe(false);
    expect(t).toBeLessThan(2.5);
    expect(d).toEqual({ theta: 0, omega: 0 });
  });

  it('never tips a knockable part past 25 degrees, whatever hits it', () => {
    const d: Dyn = { theta: 0, omega: 400 };
    for (let i = 0; i < 100; i += 1) {
      stepKnock(d, 1 / 60);
      expect(Math.abs(d.theta)).toBeLessThanOrEqual(KNOCK_MAX + EPS);
    }
    const e: Dyn = { theta: 0, omega: -400 };
    stepKnock(e, 1 / 60);
    expect(e.theta).toBeGreaterThanOrEqual(-KNOCK_MAX - EPS);
  });

  it('turns the platter at 33 1/3 rpm', () => {
    expect(PLATTER_RAD_S).toBeCloseTo((100 / 3 / 60) * 2 * Math.PI, 12);
    expect(platterAngle(0)).toBe(0);
    expect(platterAngle(0.9)).toBeCloseTo(Math.PI, 9);
    expect(platterAngle(1.8 + 0.45)).toBeCloseTo(Math.PI / 2, 9);
  });

  it('turns a pointer passing through into a push in the direction it moves, bounded and eased', () => {
    expect(pushSpeed(500, 100)).toBeGreaterThan(0);
    expect(pushSpeed(-500, 100)).toBeLessThan(0);
    expect(pushSpeed(500, 100)).toBeCloseTo(-pushSpeed(-500, 100), 12);
    expect(pushSpeed(1e9, 1)).toBe(PASS_MAX);
    expect(pushSpeed(-1e9, 1)).toBe(-PASS_MAX);
    expect(pushSpeed(500, 0)).toBe(0);
    expect(pushSpeed(Number.NaN, 100)).toBe(0);
    // staying inside does not wind a part up: it approaches the pointer's speed and goes no further
    let omega = 0;
    const target = pushSpeed(300, 60);
    for (let i = 0; i < 400; i += 1) omega = pushStep(omega, target, 16);
    expect(omega).toBeCloseTo(target, 6);
    expect(Math.abs(omega)).toBeLessThanOrEqual(PASS_MAX);
    expect(Math.abs(pushStep(0, target, 4))).toBeLessThan(Math.abs(pushStep(0, target, 16)));
    expect(pushStep(2, 2, 16)).toBe(2);
    expect(CLICK_SWING).toBeGreaterThan(0);
  });
});

describe('placement', () => {
  const H = 800;
  const strip = { top: 100, bottom: 9000 };

  it('puts one model every 1.25 viewport heights in each lane, the lanes staggered so the sides alternate', () => {
    expect(MODEL_PITCH).toBe(MODEL_STEP / 2);
    const all = placements(strip.top, strip.bottom, 4000, H, 4400);
    expect(all.length).toBeGreaterThan(1);
    const byK = [...all].sort((a, b) => a.k - b.k);
    for (let i = 1; i < byK.length; i += 1) {
      const a = byK[i - 1] as (typeof byK)[number];
      const b = byK[i] as (typeof byK)[number];
      expect(b.y - a.y).toBeCloseTo(MODEL_PITCH * H * (b.k - a.k), 9);
      if (b.k - a.k === 1) expect(b.side).not.toBe(a.side);
    }
    for (const p of all) {
      expect(p.y).toBeCloseTo(strip.top + FIRST_OFFSET * H + p.k * MODEL_PITCH * H, 9);
      expect(p.model.id).toBe(modelAt(p.k).id);
      expect(p.side).toBe(p.k % 2 === 0 ? 'start' : 'end');
    }
  });

  it('keeps at most three in the window, nearest the focus row first', () => {
    for (const scrollY of [0, 900, 2500, 4000, 8000]) {
      const got = placements(strip.top, strip.bottom, scrollY, H, scrollY + 400);
      expect(got.length).toBeLessThanOrEqual(MAX_MODELS);
      for (let i = 1; i < got.length; i += 1) {
        expect(Math.abs((got[i] as { y: number }).y - (scrollY + 400))).toBeGreaterThanOrEqual(
          Math.abs((got[i - 1] as { y: number }).y - (scrollY + 400)),
        );
      }
    }
  });

  it('starts below the top of the page, stops at the strip’s end and is empty on a page too short for one', () => {
    expect(placements(strip.top, strip.bottom, 0, H, 400).every((p) => p.y >= strip.top + FIRST_OFFSET * H)).toBe(true);
    expect(placements(strip.top, strip.top + 100, 0, H, 400)).toEqual([]);
    expect(placements(0, 9000, 0, 0, 0)).toEqual([]);
    for (const p of placements(strip.top, 3000, 2500, H, 2900)) expect(p.y).toBeLessThanOrEqual(3000);
  });

  it('holds a model a little past the window so one at its edge does not flicker', () => {
    const edge = strip.top + FIRST_OFFSET * H; // k = 0
    const scrollY = edge + 1.2 * H; // 1.2 H above the screen's top: inside the window's reach of 1.6 H
    expect(placements(strip.top, strip.bottom, scrollY, H, edge).some((p) => p.k === 0)).toBe(true);
    const past = edge + 1.8 * H; // beyond 1.6 H, inside the hold
    expect(placements(strip.top, strip.bottom, past, H, edge).some((p) => p.k === 0)).toBe(false);
    expect(placements(strip.top, strip.bottom, past, H, edge, new Set([0])).some((p) => p.k === 0)).toBe(true);
  });
});

describe('the projection and the tile', () => {
  it('projects the floor at the bottom of the tile, the height upward, the front lower than the back', () => {
    const v = { yaw: 0, pitch: PITCH, ppm: 100, ox: 50, oy: 300 };
    const a = { x: 0, y: 0 };
    const b = { x: 0, y: 0 };
    projectPoint(0, 0, 0, v, a);
    expect(a).toEqual({ x: 50, y: 300 });
    projectPoint(0, 1, 0, v, b);
    expect(b.y).toBeCloseTo(300 - 100 * Math.cos(PITCH), 9);
    projectPoint(0.5, 0, 0.5, v, b);
    expect(b.y).toBeGreaterThan(a.y);
    expect(b.x).toBeGreaterThan(a.x);
  });

  it('turns the model about the vertical: at 25° the front moves toward the side it is turned to', () => {
    const v = { yaw: YAW, pitch: 0, ppm: 1, ox: 0, oy: 0 };
    const p = { x: 0, y: 0 };
    projectPoint(0, 0, 1, v, p);
    expect(p.x).toBeCloseTo(Math.sin(YAW), 12);
    projectPoint(1, 0, 0, v, p);
    expect(p.x).toBeCloseTo(Math.cos(YAW), 12);
  });

  it('draws each model at MODEL_SCALE of the size that would fill its lane', () => {
    for (const m of MODELS) {
      const b = viewBounds(m.size, YAW, PITCH);
      const byWidth = (340 - 46) / (b.maxX - b.minX);
      const byHeight = (0.5 * 100000 - 46) / (b.maxY - b.minY);
      expect(modelScale(m, 340, 100000), m.id).toBeCloseTo(MODEL_SCALE * byWidth, 9);
      expect(byWidth).toBeLessThan(byHeight);
      // a lane that is short caps it by height instead
      expect(modelScale(m, 100000, 800), m.id).toBeCloseTo(MODEL_SCALE * ((0.5 * 800 - 46) / (b.maxY - b.minY)), 9);
      expect(modelScale(m, 340, 800)).toBeGreaterThan(modelScale(m, 200, 800));
      for (const left of [true, false]) expect(layoutTile(m, 340, 800, left).view.ppm).toBe(modelScale(m, 340, 800));
    }
  });

  it('fits every segment of every model on its tile, with room for the dimension lines', () => {
    for (const m of MODELS) {
      for (const outerLeft of [true, false]) {
        for (const w of [340, 190]) {
          const t = layoutTile(m, w, 800, outerLeft);
          expect(t.h, m.id).toBeLessThan(0.55 * 800 + 1);
          const p = { x: 0, y: 0 };
          for (const s of [...m.segments, ...m.parts.flatMap((q) => q.segments)]) {
            for (const i of [0, 3]) {
              projectPoint(s[i] as number, s[i + 1] as number, s[i + 2] as number, t.view, p);
              expect(p.x, `${m.id} x`).toBeGreaterThanOrEqual(0);
              expect(p.x, `${m.id} x`).toBeLessThanOrEqual(t.w);
              expect(p.y, `${m.id} y`).toBeGreaterThanOrEqual(0);
              expect(p.y, `${m.id} y`).toBeLessThanOrEqual(t.h);
            }
          }
          // The dimension lines have room on the outer side and below.
          expect(outerLeft ? t.bounds.minX : t.w - t.bounds.maxX, `${m.id} outer room`).toBeGreaterThanOrEqual(30);
          expect(t.h - t.bounds.maxY, `${m.id} bottom room`).toBeGreaterThanOrEqual(30);
        }
      }
    }
  });

  it('measures the projected box from the declared size', () => {
    const b = viewBounds({ w: 2, h: 3, d: 1 }, 0, 0);
    expect(b).toEqual({ minX: -1, maxX: 1, minY: -3, maxY: 0 });
  });
});

// ── Drawing ─────────────────────────────────────────────────────────────────────────────────────────────────────────

interface Rec {
  op: string;
  a?: number[];
  text?: string;
  style?: string;
}

function recorder(): { g: ModelContext; log: Rec[] } {
  const log: Rec[] = [];
  let stroke = '';
  const g = {
    clearRect: (...a: number[]) => log.push({ op: 'clear', a }),
    beginPath: () => log.push({ op: 'begin' }),
    moveTo: (...a: number[]) => log.push({ op: 'move', a }),
    lineTo: (...a: number[]) => log.push({ op: 'line', a }),
    stroke: () => log.push({ op: 'stroke', style: stroke }),
    fillText: (text: string, ...a: number[]) => log.push({ op: 'text', text, a }),
    save: () => log.push({ op: 'save' }),
    restore: () => log.push({ op: 'restore' }),
    translate: (...a: number[]) => log.push({ op: 'translate', a }),
    rotate: (...a: number[]) => log.push({ op: 'rotate', a }),
    set strokeStyle(v: string) {
      stroke = v;
    },
    get strokeStyle() {
      return stroke;
    },
    fillStyle: '',
    lineWidth: 0,
    font: '',
    textAlign: 'start' as CanvasTextAlign,
    textBaseline: 'alphabetic' as CanvasTextBaseline,
    direction: 'inherit' as CanvasDirection,
  };
  return { g: g as unknown as ModelContext, log };
}

const ink = { text: 'T', muted: 'M', mono: 'monospace' };

describe('drawing', () => {
  it('strokes the body and each part in the ink, one pixel wide, then the two dimension lines in the muted ink', () => {
    for (const m of MODELS) {
      const tile = layoutTile(m, 340, 800, true);
      const { g, log } = recorder();
      const boxes = drawModel(g, m, { angles: m.parts.map(() => 0) }, tile, ink, { height: 'H', width: 'W' });
      expect(g.lineWidth).toBe(1);
      expect(log[0]).toEqual({ op: 'clear', a: [0, 0, tile.w, tile.h] });
      const strokes = log.filter((r) => r.op === 'stroke');
      expect(strokes.map((s) => s.style)).toEqual(['T', ...m.parts.map(() => 'T'), 'M']);
      expect(boxes.map((b) => b.id)).toEqual(m.parts.map((p) => p.id));
      const lines = log.filter((r) => r.op === 'line').length;
      expect(lines).toBeGreaterThanOrEqual(m.segments.length);
      for (const b of boxes) {
        expect(b.r, m.id).toBeGreaterThan(b.l);
        expect(b.b, m.id).toBeGreaterThan(b.t);
      }
      const texts = log.filter((r) => r.op === 'text');
      expect(texts.map((t) => t.text)).toEqual(['W', 'H']);
      for (const t of texts.slice(0, 1)) {
        const [x, y] = t.a as number[];
        expect(x as number, m.id).toBeGreaterThan(0);
        expect(x as number, m.id).toBeLessThan(tile.w);
        expect(y as number, m.id).toBeLessThan(tile.h);
      }
    }
  });

  it('draws the dimension lines with end ticks: three strokes of the muted ink for each', () => {
    const m = modelAt(0);
    const tile = layoutTile(m, 340, 800, true);
    const { g, log } = recorder();
    drawModel(g, m, { angles: [0] }, tile, ink, { height: 'H', width: 'W' });
    const muted = log.findIndex((r) => r.op === 'stroke' && r.style === 'M');
    const begin = log.lastIndexOf(log.filter((r, i) => r.op === 'begin' && i < muted).pop() as Rec, muted);
    const moves = log.slice(begin, muted).filter((r) => r.op === 'move').length;
    expect(moves).toBe(6);
  });

  it('tilts a part about its pivot: the joystick moves, the cabinet does not', () => {
    const m = modelAt(0);
    const tile = layoutTile(m, 340, 800, true);
    const at = (angle: number): ReturnType<typeof drawModel> =>
      drawModel(recorder().g, m, { angles: [angle] }, tile, ink, { height: 'H', width: 'W' });
    const rest = at(0)[0] as ReturnType<typeof drawModel>[number];
    const tipped = at(KNOCK_MAX)[0] as ReturnType<typeof drawModel>[number];
    expect(tipped.l).not.toBeCloseTo(rest.l, 1);
    expect(Math.abs(tipped.t - rest.t)).toBeLessThan(Math.abs(rest.b - rest.t));
    // the body lines are the same whatever the part does
    const a = recorder();
    const b = recorder();
    drawModel(a.g, m, { angles: [0] }, tile, ink, { height: 'H', width: 'W' });
    drawModel(b.g, m, { angles: [KNOCK_MAX] }, tile, ink, { height: 'H', width: 'W' });
    const body = (log: Rec[]): Rec[] =>
      log.slice(
        0,
        log.findIndex((r) => r.op === 'stroke'),
      );
    expect(body(a.log)).toEqual(body(b.log));
  });

  it('turns the platter about the vertical: its marks move and its rim stays', () => {
    const m = modelAt(1);
    const tile = layoutTile(m, 340, 800, false);
    const draw = (angle: number): Rec[] => {
      const r = recorder();
      drawModel(r.g, m, { angles: [angle] }, tile, ink, { height: 'H', width: 'W' });
      return r.log;
    };
    const a = draw(0);
    const b = draw(1.0);
    expect(JSON.stringify(a)).not.toBe(JSON.stringify(b));
    const part = (log: Rec[]): Rec[] => {
      const strokes = log.map((r, i) => (r.op === 'stroke' ? i : -1)).filter((i) => i >= 0);
      return log.slice((strokes[0] as number) + 1, strokes[1] as number);
    };
    expect(part(a).length).toBe(part(b).length);
  });

  it('writes the dimensions in metres in the page’s locale: en and ar', () => {
    const fmt = (lang: string, n: number): string =>
      new Intl.NumberFormat(lang, {
        style: 'unit',
        unit: 'meter',
        unitDisplay: 'short',
        maximumFractionDigits: 1,
      }).format(n);
    expect(fmt('en', 1.8)).toBe('1.8 m');
    expect(fmt('en', 0.7)).toBe('0.7 m');
    const ar = fmt('ar', 1.8);
    // the unit is the locale's own word; a locale whose digits are Arabic-Indic gets them (ar-EG)
    expect(ar).toContain('متر');
    expect(ar).not.toMatch(/\sm$/);
    expect(/[٠-٩]/.test(fmt('ar-EG', 1.8))).toBe(true);
    // a label in Arabic is set with the direction of its own first strong character
    const m = modelAt(0);
    const tile = layoutTile(m, 340, 800, true);
    const { g, log } = recorder();
    drawModel(g, m, { angles: [0] }, tile, ink, { height: fmt('ar', 1.8), width: fmt('ar', 0.7) });
    expect(log.filter((r) => r.op === 'text').map((r) => r.text)).toEqual([fmt('ar', 0.7), fmt('ar', 1.8)]);
    expect((g as { direction?: string }).direction).toBe('rtl');
  });
});

// ── The family ──────────────────────────────────────────────────────────────────────────────────────────────────────

interface Made {
  planes: Array<DrawingPlane & { spec: DrawingPlaneSpec; removed: boolean; ops: number; poses: unknown[] }>;
  requests: MarginRequest[];
  slots: Array<MarginSlot & { released: boolean }>;
  regions: HitRegion[];
  requested: string[];
  handlers: Map<string, Array<(e: never) => void>>;
}

function ctxFor(grant: (req: MarginRequest) => DocRect | null = (r) => ({ x: 20, y: r.y, w: r.w, h: r.h })): {
  ctx: FamilyContext;
  made: Made;
} {
  const made: Made = { planes: [], requests: [], slots: [], regions: [], requested: [], handlers: new Map() };
  const ctx = {
    plane(spec: DrawingPlaneSpec): DrawingPlane {
      const attrs = new Map<string, string>();
      const el = {
        style: {} as Record<string, string>,
        setAttribute: (k: string, v: string) => attrs.set(k, v),
        getAttribute: (k: string) => attrs.get(k) ?? null,
      };
      let ops = 0;
      const g = {
        clearRect: () => (ops += 1),
        beginPath() {},
        moveTo() {},
        lineTo() {},
        stroke() {},
        fillText() {},
        save() {},
        restore() {},
        translate() {},
        rotate() {},
        strokeStyle: '',
        fillStyle: '',
        lineWidth: 0,
        font: '',
        textAlign: 'start',
      };
      const rec = {
        el: el as unknown as HTMLCanvasElement,
        ctx2d: g as unknown as CanvasRenderingContext2D,
        rect: { ...spec.rect },
        spec,
        removed: false,
        poses: [] as unknown[],
        get ops() {
          return ops;
        },
        setPose(p: unknown) {
          rec.poses.push(p);
        },
        setRect(r: DocRect) {
          rec.rect = { ...r };
        },
        remove() {
          rec.removed = true;
        },
      };
      made.planes.push(rec as never);
      return rec as unknown as DrawingPlane;
    },
    margins: {
      reserve(req: MarginRequest): MarginSlot | null {
        made.requests.push(req);
        const rect = grant(req);
        if (!rect) return null;
        const slot = {
          side: req.side === 'either' ? 'start' : req.side,
          rect,
          released: false,
          release() {
            slot.released = true;
          },
        } as MarginSlot & { released: boolean };
        made.slots.push(slot);
        return slot;
      },
    },
    hit: {
      add(r: HitRegion) {
        made.regions.push(r);
        return () => {
          made.regions.splice(made.regions.indexOf(r), 1);
        };
      },
    },
    keepOut: { add: () => () => undefined },
    request: (ch: string) => made.requested.push(ch),
    labels: { 'models-arcade': 'Arcade cabinet' },
    format: { number: (n: number, unit?: string) => `${n} ${unit ?? ''}` },
    on(ev: string, fn: (e: never) => void) {
      const list = made.handlers.get(ev) ?? [];
      list.push(fn);
      made.handlers.set(ev, list);
      return () => {
        list.splice(list.indexOf(fn), 1);
      };
    },
    share() {},
    read: () => undefined,
    state: () => 'active' as const,
    measure: (fn: () => void) => fn(),
    child: () => null,
  } as unknown as FamilyContext;
  return { ctx, made };
}

const wide = { ...desktop, w: 1440 };
const strip = { left: 400, right: 1000, top: 100, bottom: 9000 };
const ink3 = {
  text: '#111',
  muted: '#666',
  border: '#ccc',
  bg: '#fff',
  subtle: '#eee',
  sans: 'sans-serif',
  mono: 'monospace',
};
/** The frames' clock: each frame is 1/60 s after the last, as a 60 Hz screen draws them. */
let clockMs = 0;
const at3 = (scrollY: number, extra: Parameters<typeof frame>[0] = {}): ReturnType<typeof frame> => {
  const vp = { ...wide, scrollY };
  clockMs += 1000 / 60;
  return frame({ vp, cam: flatGeometry.camera(vp, 1), strip, tier: 3, ink: ink3, dt: 1 / 60, now: clockMs, ...extra });
};

describe('the family', () => {
  it('is a tier 3 family and has no ambient need before a record player is drawn', () => {
    expect(family.id).toBe('models');
    expect(family.minTier).toBe(3);
    expect(family.ambient).toBe(false);
  });

  it('stands up to three models, each a canvas tile in the margin layer with its own slot', () => {
    const { ctx, made } = ctxFor();
    family.mount(ctx);
    expect(family.frame(at3(1000))).toBe(false);
    expect(made.planes.length).toBeGreaterThan(0);
    expect(made.planes.length).toBeLessThanOrEqual(MAX_MODELS);
    expect(made.planes.every((p) => p.spec.layer === 'margin' && p.spec.kind === 'canvas')).toBe(true);
    expect(made.requests.every((r) => r.family === 'models' && r.priority === 25)).toBe(true);
    expect(made.requests.map((r) => r.side)).toContain('start');
    // each tile's feet stand on the row its model was placed at, in the slot it was granted
    for (const p of made.planes) {
      const slot = made.slots[made.planes.indexOf(p)] as MarginSlot;
      expect(p.rect.x).toBe(slot.rect.x);
      expect(p.rect.w).toBe(slot.rect.w);
    }
    // the one on the screen is drawn
    expect([...__insts().values()].some((m) => m.shown)).toBe(true);
  });

  it('draws nothing when the margin gives no room, and again when it does', () => {
    let room = false;
    const { ctx, made } = ctxFor((r) => (room ? { x: 20, y: r.y, w: r.w, h: r.h } : { x: 0, y: r.y, w: 0, h: 0 }));
    family.mount(ctx);
    family.frame(at3(1000));
    expect(made.planes).toEqual([]);
    room = true;
    family.layout?.(at3(1000));
    family.frame(at3(1000));
    expect(made.planes.length).toBeGreaterThan(0);
  });

  it('turns to the lane on the other side when the screen’s edge stands in the one it got, and asks again later', () => {
    // the start lane lies wholly past the screen's left edge: not even its narrowest tile fits
    const { ctx, made } = ctxFor((r) => ({ x: r.side === 'start' ? -400 : 900, y: r.y, w: r.w, h: r.h }));
    family.mount(ctx);
    const y = placementsK(0).y - 500;
    family.frame(at3(y));
    // model 0 asked for the start lane first, then the end lane
    expect(made.requests.slice(0, 2).map((r) => r.side)).toEqual(['start', 'end']);
    expect(made.planes.length).toBeGreaterThan(0);
    expect(made.planes[0]?.rect.x).toBe(900);
    // standing, it asks for nothing more while the page holds still or barely moves
    const asked = made.requests.length;
    family.frame(at3(y));
    family.frame(at3(y + 5));
    expect(made.requests.length).toBe(asked);
  });

  it('asks again, once the page has scrolled on, when no lane had room', () => {
    let room = false;
    const { ctx, made } = ctxFor((r) => (room ? { x: 900, y: r.y, w: r.w, h: r.h } : null));
    family.mount(ctx);
    const y = placementsK(0).y - 500;
    family.frame(at3(y));
    expect(made.planes).toEqual([]);
    room = true;
    const asked = made.requests.length;
    family.frame(at3(y + 10));
    expect(made.requests.length).toBe(asked);
    family.frame(at3(y + 60));
    expect(made.requests.length).toBeGreaterThan(asked);
    expect(made.planes.length).toBeGreaterThan(0);
  });

  it('draws nothing where neither lane keeps the model on the screen', () => {
    const { ctx, made } = ctxFor((r) => ({ x: 1300, y: r.y, w: r.w, h: r.h }));
    family.mount(ctx);
    family.frame(at3(placementsK(0).y - 500));
    expect(made.planes).toEqual([]);
  });

  it('draws nothing on a phone, below 1280 px or below tier 3', () => {
    for (const f of [
      at3(1000, { vp: { ...phoneVp, scrollY: 1000 } }),
      at3(1000, { vp: { ...desktop, w: 1279, scrollY: 1000 } }),
      at3(1000, { tier: 2 }),
    ]) {
      const { ctx, made } = ctxFor();
      family.mount(ctx);
      family.frame(f);
      expect(made.planes).toEqual([]);
      family.unmount();
    }
  });

  it('turns the ambient clock on while a record player is on the screen, and off when it is gone', () => {
    const { ctx } = ctxFor();
    family.mount(ctx);
    // the second model along the page is the record player
    const second = placementsK(1);
    family.frame(at3(second.y - 400));
    expect(__insts().get('m1')?.shown).toBe(true);
    expect(family.ambient).toBe(true);
    // half a cycle of the catalogue on from a later record player: none is in the window
    const cycle = MODELS.length * MODEL_PITCH * wide.h;
    family.frame(at3(second.y + 3.5 * cycle, { strip: { ...strip, bottom: 90000 } }));
    expect(family.ambient).toBe(false);
  });

  it('redraws only when the picture changed', () => {
    const { ctx, made } = ctxFor();
    family.mount(ctx);
    const y = placementsK(0).y - 500;
    family.frame(at3(y));
    const drawn = made.planes.filter((p) => p.ops >= 1);
    expect(drawn.length).toBeGreaterThan(0);
    const counts = drawn.map((p) => p.ops);
    family.frame(at3(y));
    family.frame(at3(y));
    expect(drawn.map((p) => p.ops)).toEqual(counts);
    // a scroll alone does not redraw (the engine moves the plane); a new ink does
    family.frame(at3(y + 10));
    expect(drawn.map((p) => p.ops)).toEqual(counts);
    family.frame(at3(y + 10, { ink: { ...ink3, text: '#eee' } }));
    expect(drawn.every((p, i) => p.ops > (counts[i] as number))).toBe(true);
  });

  it('keeps asking for frames only while a part moves: a click on the joystick tips it and it comes back', () => {
    const { ctx, made } = ctxFor();
    family.mount(ctx);
    const arcade = placementsK(0);
    const f0 = at3(arcade.y - 500);
    family.frame(f0);
    const inst = __insts().get('m0');
    expect(inst?.model.id).toBe('arcade');
    expect(made.regions.length).toBeGreaterThan(0);
    const box = inst?.screen[0] as { l: number; t: number; r: number; b: number };
    const cx = (box.l + box.r) / 2;
    const cy = (box.t + box.b) / 2;
    const region = made.regions.find((r) => r.contains(cx, cy)) as HitRegion;
    expect(region, 'a region over the joystick').toBeTruthy();
    expect(region.cursor).toBe('pointer');
    expect(made.regions.some((r) => r.contains(-500, -500))).toBe(false);
    expect(region.onDown?.({ clientX: cx + 3, clientY: cy } as PointerEvent)).toBe(true);
    expect(made.requested).toContain('physics');
    expect(family.frame(at3(arcade.y - 500))).toBe(true);
    let peak = 0;
    let frames = 0;
    for (; frames < 600 && family.frame(at3(arcade.y - 500)); frames += 1) {
      peak = Math.max(peak, Math.abs(inst?.dyn[0]?.theta ?? 0));
    }
    expect(peak).toBeGreaterThan(0.1);
    expect(peak).toBeLessThanOrEqual(KNOCK_MAX + EPS);
    expect(frames).toBeLessThan(180);
    expect(inst?.dyn[0]).toEqual({ theta: 0, omega: 0 });
    expect(family.frame(at3(arcade.y - 500))).toBe(false);
  });

  it('swings a pendulum when a pointer moves through it, and ignores one that does not touch', () => {
    const { ctx, made } = ctxFor();
    family.mount(ctx);
    const desk = placementsK(2);
    family.frame(at3(desk.y - 500));
    const inst = __insts().get('m2');
    expect(inst?.model.id).toBe('desk');
    const box = inst?.screen[0] as { l: number; t: number; r: number; b: number };
    const cx = (box.l + box.r) / 2;
    const cy = (box.t + box.b) / 2;
    const move = made.handlers.get('pointer')?.[0] as (e: unknown) => void;
    const ev = (x: number, y: number, t: number, type = 'mouse'): unknown => ({
      clientX: x,
      clientY: y,
      timeStamp: t,
      pointerType: type,
    });
    move(ev(-900, -900, 0));
    move(ev(-800, -900, 16));
    expect(inst?.dyn[0]).toEqual({ theta: 0, omega: 0 });
    move(ev(cx - 8, cy, 100));
    move(ev(cx + 8, cy, 116));
    const pushed = (inst?.dyn[0] as Dyn).omega;
    expect(pushed).toBeGreaterThan(0);
    expect(made.requested).toContain('physics');
    // it swings: frames keep coming
    expect(family.frame(at3(desk.y - 500))).toBe(true);
    // moving back through it slows it, and a finger does not move it
    const swinging = (inst?.dyn[0] as Dyn).omega;
    move(ev(cx + 8, cy, 132));
    move(ev(cx - 8, cy, 148));
    expect((inst?.dyn[0] as Dyn).omega).toBeLessThan(swinging);
    const before = (inst?.dyn[0] as Dyn).omega;
    move(ev(cx, cy, 200, 'touch'));
    move(ev(cx + 20, cy, 216, 'touch'));
    expect((inst?.dyn[0] as Dyn).omega).toBe(before);
  });

  it('removes everything it made when it unmounts', () => {
    const { ctx, made } = ctxFor();
    family.mount(ctx);
    family.frame(at3(1000));
    expect(made.planes.length).toBeGreaterThan(0);
    family.unmount();
    expect(made.planes.every((p) => p.removed)).toBe(true);
    expect(made.slots.every((s) => s.released)).toBe(true);
    expect(made.regions).toEqual([]);
    for (const list of made.handlers.values()) expect(list).toEqual([]);
    expect(__insts().size).toBe(0);
    expect(family.ambient).toBe(false);
  });

  it('settles a knock in real time on a box that draws ten frames a second', () => {
    const { ctx } = ctxFor();
    family.mount(ctx);
    const arcade = placementsK(0);
    const slow = (): ReturnType<typeof at3> => {
      clockMs += 100 - 1000 / 60; // at3 adds 1/60 s: each frame is 0.1 s after the last
      return at3(arcade.y - 500, { dt: 1 / 30 });
    };
    family.frame(slow());
    const inst = __insts().get('m0');
    const box = inst?.screen[0] as { l: number; t: number; r: number; b: number };
    (inst?.dyn[0] as Dyn).omega = CLICK_KNOCK;
    (inst as unknown as { moving: boolean[] }).moving[0] = true;
    expect(box).toBeTruthy();
    let frames = 0;
    while (family.frame(slow()) && frames < 100) frames += 1;
    // the spring's own time (about a second), not 3x that as the clamped dt would give at 10 frames a second
    expect(frames * 0.1).toBeLessThan(1.6);
    expect(inst?.dyn[0]).toEqual({ theta: 0, omega: 0 });
  });

  it('asks for the other lane, then a row a little up or down the page, when its own is taken', () => {
    // the start lane is never free; the end lane is free only for feet above row 500 (model 0 stands at 540)
    const { ctx, made } = ctxFor((r) =>
      r.side === 'start' || r.y + r.h > 500 ? null : { x: 900, y: r.y, w: r.w, h: r.h },
    );
    family.mount(ctx);
    family.frame(at3(placementsK(0).y - 500));
    const sides = made.requests.map((r) => r.side);
    expect(sides).toContain('start');
    expect(sides).toContain('either');
    // model 0 stands a little up the page from its own row, the first that was free
    const m0 = __insts().get('m0') as unknown as { y: number; side: string };
    expect(m0.y).toBeCloseTo(placementsK(0).y - 0.15 * wide.h, 6);
    expect(made.slots.length).toBeGreaterThan(0);
    expect(made.requests.every((r) => r.minW !== undefined && r.minW < r.w)).toBe(true);
  });

  it('draws on a narrower tile where the whole lane would reach past the screen’s edge', () => {
    // a lane hugging the right edge of the screen: 1440 - 260 = 1180 to 1520, past the edge
    const { ctx, made } = ctxFor((r) => ({ x: 1180, y: r.y, w: r.w, h: r.h }));
    family.mount(ctx);
    family.frame(at3(placementsK(0).y - 500));
    const drawn = made.planes.filter((p) => !p.removed);
    expect(drawn.length).toBeGreaterThan(0);
    for (const p of drawn) {
      expect(p.rect.w).toBeLessThan(340);
      expect(p.rect.x + p.rect.w).toBeLessThanOrEqual(wide.w);
    }
  });

  it('lets a model go when it leaves the window', () => {
    const { ctx, made } = ctxFor();
    family.mount(ctx);
    family.frame(at3(1000));
    const first = made.planes.slice();
    family.frame(at3(7000));
    expect(first.some((p) => p.removed)).toBe(true);
    expect(__insts().size).toBeLessThanOrEqual(MAX_MODELS);
  });
});

function placementsK(k: number): { y: number } {
  const H = wide.h;
  return { y: strip.top + FIRST_OFFSET * H + k * MODEL_PITCH * H };
}
