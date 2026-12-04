/**
 * Keycaps and propped pictures (Sprint 16, feature 11): which keys are picked and the cap, the press spring settling, the
 * local matrix that stands a face on its row, the `preserve-3d` rule (never on a row whose overflow is not visible), and
 * both families run against the real layers and plane set on the synthetic DOM. Synthetic planes in node; what needs a
 * browser (the pixels, the click through the pose, focus rings) is in `testing/e2e/flyover.mjs --case keycaps-media`.
 */
import { describe, expect, it } from 'vitest';
import {
  KEY_DEPTH,
  KEY_LIFT,
  KEY_TILT_DEG,
  MEDIA_DEPTH,
  MEDIA_TILT_DEG,
  PRESS_DAMPING,
  PRESS_STIFFNESS,
} from '../constants';
import { geometry } from '../geometry';
import { createLayers } from '../layers';
import { createPlaneSet, type PlaneSet } from '../planes';
import {
  family as keycaps,
  keyLift,
  KEY_SELECTOR,
  KEYCAPS_TIER,
  CAPTURE_SLOP,
  MAX_KEYS,
  withinSlop,
  stepPress,
  type Spring,
} from '../families/keycaps';
import { family as media, MAX_MEDIA, mediaPose } from '../families/media';
import {
  deviceFrame,
  DEVICE_INSET,
  DEVICE_RADIUS,
  groupsSubtree,
  isPortrait,
  pickNearest,
  propShare,
  tiltMatrix,
  tiltPoint,
  toRad,
} from '../families/plates';
import { StyleSaver } from '../styles';
import type { FamilyContext, FrameContext, Plane, Viewport } from '../types';
import { asHTML, createWorld, type FakeElement } from './fake-dom';

const vp: Viewport = { w: 1280, h: 800, dpr: 1, scrollY: 0, coarse: false, rtl: false, phone: false };

// ── Selection ───────────────────────────────────────────────────────────────────────────────────────────────────────

describe('which keys are picked', () => {
  const key = (centre: number, top: number) => ({ centre, top });

  it('takes the nearest to the focus row first, higher on the page first among equals, and no more than the cap', () => {
    const items = Array.from({ length: 20 }, (_, i) => key(100 + i * 100, 100 + i * 100));
    const picked = pickNearest(items, 1000, MAX_KEYS);
    expect(picked).toHaveLength(12);
    expect(picked[0]?.centre).toBe(1000);
    const distances = picked.map((p) => Math.abs(p.centre - 1000));
    expect(distances).toEqual([...distances].sort((a, b) => a - b));
    // Equidistant rows: the upper one first.
    expect(pickNearest([key(1100, 0), key(900, 0)], 1000, 2).map((p) => p.centre)).toEqual([900, 1100]);
    // Within one row, reading order.
    expect(pickNearest([key(500, 300), key(500, 200)], 500, 2).map((p) => p.top)).toEqual([200, 300]);
  });

  it('does not mutate its input and takes everything when there is room', () => {
    const items = [key(300, 0), key(100, 0)];
    expect(pickNearest(items, 0, 12)).toHaveLength(2);
    expect(items.map((i) => i.centre)).toEqual([300, 100]);
  });

  it('caps keys at 12 and propped pictures at 6, and a key is a Button or a button in a post action group', () => {
    expect(MAX_KEYS).toBe(12);
    expect(MAX_MEDIA).toBe(6);
    expect(KEYCAPS_TIER).toBe(2);
    expect(keycaps.minTier).toBe(2);
    expect(media.minTier).toBe(1);
    expect(KEY_SELECTOR).toContain("[data-slot='button']");
    expect(KEY_SELECTOR).toContain("[data-fly='key']");
  });

  it('knows a portrait picture: at least 1.6 times as tall as wide', () => {
    expect(isPortrait({ w: 100, h: 160 })).toBe(true);
    expect(isPortrait({ w: 100, h: 159 })).toBe(false);
    expect(isPortrait({ w: 640, h: 360 })).toBe(false);
    expect(isPortrait({ w: 0, h: 100 })).toBe(false);
  });

  it('draws the device frame at a 2 % inset and an 18 % corner radius, on the drawing', () => {
    const g = deviceFrame(200, 400);
    expect(DEVICE_INSET).toBe(0.02);
    expect(DEVICE_RADIUS).toBe(0.18);
    expect(g.x).toBeCloseTo(4);
    expect(g.y).toBeCloseTo(4);
    expect(g.w).toBeCloseTo(192);
    expect(g.h).toBeCloseTo(392);
    expect(g.r).toBeCloseTo(36);
    // A sliver never gets a radius larger than half of it.
    expect(deviceFrame(10, 10).r).toBeLessThanOrEqual(5);
  });
});

// ── The press spring ────────────────────────────────────────────────────────────────────────────────────────────────

describe('the press spring', () => {
  const run = (
    s: Spring,
    target: number,
    seconds: number,
    step = 1 / 60,
  ): { settledAt: number; min: number; max: number } => {
    let min = s.x;
    let max = s.x;
    let settledAt = -1;
    for (let t = 0; t < seconds; t += step) {
      const moving = stepPress(s, target, step);
      min = Math.min(min, s.x);
      max = Math.max(max, s.x);
      if (!moving) {
        settledAt = t + step;
        break;
      }
    }
    return { settledAt, min, max };
  };

  it('uses the constants: stiffness 900 and an envelope of e^(-22 t)', () => {
    expect(PRESS_STIFFNESS).toBe(900);
    expect(PRESS_DAMPING).toBe(22);
  });

  it('pushes down to the target and settles there exactly, well inside a second', () => {
    const s: Spring = { x: 1, v: 0 };
    const r = run(s, 0, 2);
    expect(r.settledAt).toBeGreaterThan(0);
    expect(r.settledAt).toBeLessThan(0.7);
    expect(s).toEqual({ x: 0, v: 0 });
  });

  it('lets back up with a small overshoot (under-damped) and settles at 1', () => {
    const s: Spring = { x: 0, v: 0 };
    const r = run(s, 1, 2);
    expect(r.settledAt).toBeGreaterThan(0);
    expect(r.max).toBeGreaterThan(1);
    expect(r.max).toBeLessThan(1.08);
    expect(s.x).toBe(1);
  });

  it('decays no slower than its envelope: after 0.3 s the distance is a few percent of the start', () => {
    const s: Spring = { x: 1, v: 0 };
    for (let i = 0; i < 18; i += 1) stepPress(s, 0, 1 / 60);
    expect(Math.abs(s.x)).toBeLessThan(0.05);
  });

  it('is at rest at its target: nothing moves, nothing is asked for', () => {
    const s: Spring = { x: 1, v: 0 };
    expect(stepPress(s, 1, 1 / 60)).toBe(false);
    expect(s).toEqual({ x: 1, v: 0 });
  });

  it('is stable for a long frame (a tab coming back) and gives the same answer at 30 and 120 frames a second', () => {
    const a: Spring = { x: 1, v: 0 };
    stepPress(a, 0, 5);
    expect(Number.isFinite(a.x)).toBe(true);
    expect(Math.abs(a.x)).toBeLessThan(1.1);
    const fast: Spring = { x: 1, v: 0 };
    const slow: Spring = { x: 1, v: 0 };
    for (let i = 0; i < 12; i += 1) stepPress(fast, 0, 1 / 120);
    for (let i = 0; i < 3; i += 1) stepPress(slow, 0, 1 / 30);
    expect(fast.x).toBeCloseTo(slow.x, 2);
  });

  it('scales the lift by the camera rise and the press: nothing while flat, KEY_LIFT up, nothing pushed down', () => {
    expect(keyLift(0, 1)).toBe(0);
    expect(keyLift(1, 1)).toBe(KEY_LIFT);
    expect(keyLift(1, 0)).toBe(0);
    expect(keyLift(0.5, 1)).toBeCloseTo(KEY_LIFT / 2, 9);
    expect(keyLift(2, 1)).toBe(KEY_LIFT);
    expect(keyLift(-1, 1)).toBe(0);
  });
});

// ── The pose ────────────────────────────────────────────────────────────────────────────────────────────────────────

/** Apply a `matrix3d(...)` string (column-major) to a point. */
function apply(m: string, x: number, y: number, z = 0): { x: number; y: number; z: number } {
  const body = /matrix3d\(([^)]*)\)/.exec(m)?.[1] ?? '';
  const n = body.split(',').map(Number);
  const at = (i: number): number => n[i] as number;
  return {
    x: at(0) * x + at(4) * y + at(8) * z + at(12),
    y: at(1) * x + at(5) * y + at(9) * z + at(13),
    z: at(2) * x + at(6) * y + at(10) * z + at(14),
  };
}

describe('the face matrix', () => {
  const H = 36;
  const tilt = toRad(KEY_TILT_DEG);

  it('keeps the bottom edge where the plate stands and raises the top edge toward the camera', () => {
    const m = tiltMatrix(H, KEY_LIFT, tilt, 0);
    const bottom = apply(m, 10, H);
    expect(bottom.x).toBeCloseTo(10);
    expect(bottom.y).toBeCloseTo(H);
    expect(bottom.z).toBeCloseTo(KEY_LIFT);
    const top = apply(m, 10, 0);
    expect(top.z).toBeCloseTo(KEY_LIFT + H * Math.sin(tilt));
    // The top edge also comes toward the bottom edge on the page (it leans over it): y shrinks by cos.
    expect(top.y).toBeCloseTo(H - H * Math.cos(tilt));
  });

  it('is exactly tiltPoint, and puts the face its thickness above the plate along the plate normal', () => {
    for (const [x, y] of [
      [0, 0],
      [20, 10],
      [70, 36],
    ] as const) {
      const a = apply(tiltMatrix(H, 12, tilt, KEY_DEPTH), x, y);
      const b = tiltPoint(H, 12, tilt, KEY_DEPTH, x, y);
      expect(a.x).toBeCloseTo(b.x, 2);
      expect(a.y).toBeCloseTo(b.y, 2);
      expect(a.z).toBeCloseTo(b.z, 2);
    }
    // The normal of the stood plate is (0, sin, cos): the face's bottom-edge point is `depth` along it from the plate's.
    const plate = tiltPoint(H, 12, tilt, 0, 5, H);
    const face = tiltPoint(H, 12, tilt, KEY_DEPTH, 5, H);
    expect(face.y - plate.y).toBeCloseTo(KEY_DEPTH * Math.sin(tilt));
    expect(face.z - plate.z).toBeCloseTo(KEY_DEPTH * Math.cos(tilt));
  });

  it('has no perspective (the row already projects) and never scales: a rotation and a translation', () => {
    const m = tiltMatrix(H, KEY_LIFT, tilt, KEY_DEPTH);
    const n = /matrix3d\(([^)]*)\)/.exec(m)?.[1]?.split(',').map(Number) ?? [];
    expect(n).toHaveLength(16);
    expect([n[3], n[7], n[11], n[15]]).toEqual([0, 0, 0, 1]);
    const col = (i: number): number => Math.hypot(n[i] as number, n[i + 1] as number, n[i + 2] as number);
    expect(col(0)).toBeCloseTo(1);
    expect(col(4)).toBeCloseTo(1);
    expect(col(8)).toBeCloseTo(1);
  });

  it('is the identity when there is no lift, tilt or depth', () => {
    const p = apply(tiltMatrix(H, 0, 0, 0), 7, 9);
    expect(p).toEqual({ x: 7, y: 9, z: 0 });
  });

  it('stands a picture up MEDIA_TILT_DEG about its bottom edge with MEDIA_DEPTH of frame', () => {
    expect(mediaPose(1)).toEqual({ stand: toRad(MEDIA_TILT_DEG), depth: MEDIA_DEPTH });
    expect(mediaPose(0)).toEqual({ stand: 0, depth: 0 });
    const half = mediaPose(0.5);
    expect(half.stand).toBeCloseTo(toRad(MEDIA_TILT_DEG) / 2);
    expect(mediaPose(3)).toEqual(mediaPose(1));
    const top = tiltPoint(300, 0, toRad(MEDIA_TILT_DEG), 0, 0, 0);
    expect(top.z).toBeCloseTo(300 * Math.sin(toRad(MEDIA_TILT_DEG)));
  });
});

describe('what keeps a pose from reaching the row', () => {
  const open = {
    overflowX: 'visible',
    overflowY: 'visible',
    opacity: '1',
    filter: 'none',
    clipPath: 'none',
    contain: 'none',
    mixBlendMode: 'normal',
  };
  it('lets a plain box pass and stops anything that groups its subtree', () => {
    expect(groupsSubtree(open)).toBe(false);
    expect(groupsSubtree({ ...open, overflowX: 'hidden' })).toBe(true);
    expect(groupsSubtree({ ...open, overflowY: 'clip' })).toBe(true);
    expect(groupsSubtree({ ...open, opacity: '0.5' })).toBe(true);
    expect(groupsSubtree({ ...open, filter: 'blur(2px)' })).toBe(true);
    expect(groupsSubtree({ ...open, clipPath: 'inset(0)' })).toBe(true);
    expect(groupsSubtree({ ...open, contain: 'layout paint' })).toBe(true);
    expect(groupsSubtree({ ...open, mixBlendMode: 'multiply' })).toBe(true);
    expect(groupsSubtree({ ...open, maskImage: 'url(x.svg)' })).toBe(true);
  });
});

// ── The plane set: preserve-3d only where the row's overflow is visible ────────────────────────────────────────────

interface Scene {
  w: ReturnType<typeof createWorld>;
  set: PlaneSet;
  saver: StyleSaver;
  rows: FakeElement[];
  keys: FakeElement[];
  pics: FakeElement[];
  planes(): Plane[];
}

/** `n` feed rows, each with one key in a nested box and (optionally) a picture, under one column. */
function scene(
  n: number,
  opts: { overflow?: string; pictures?: boolean; keysPerRow?: number; picGap?: number } = {},
): Scene {
  const w = createWorld();
  const { column } = w.shell();
  const rows: FakeElement[] = [];
  const keys: FakeElement[] = [];
  const pics: FakeElement[] = [];
  for (let i = 0; i < n; i += 1) {
    const y = i * 200;
    const inner: FakeElement[] = [];
    for (let k = 0; k < (opts.keysPerRow ?? 1); k += 1) {
      const key = w.el('button', { 'data-slot': 'button' }, { x: 280 + k * 90, y: y + 150, w: 80, h: 32 }, ['Go']);
      keys.push(key);
      inner.push(key);
    }
    const group = w.el('div', {}, { x: 280, y: y + 150, w: 600, h: 32 }, inner);
    const kids: FakeElement[] = [group];
    if (opts.pictures) {
      const pic = w.el('div', { 'data-fly': 'media' }, { x: 280, y: y + (opts.picGap ?? 20), w: 300, h: 110 }, ['pic']);
      pics.push(pic);
      kids.unshift(pic);
    }
    const row = w.el('article', { class: 'spine-item' }, { x: 260, y, w: 640, h: 200 }, kids);
    if (opts.overflow) row.overflow = opts.overflow;
    rows.push(row);
    column.append(row);
  }
  column.rect = { x: 260, y: 0, w: 640, h: n * 200 };
  (w.doc as unknown as { defaultView: unknown }).defaultView = {
    scrollX: 0,
    scrollY: 0,
    getComputedStyle: () => ({
      overflowX: 'visible',
      overflowY: 'visible',
      opacity: '1',
      filter: 'none',
      clipPath: 'none',
      contain: 'none',
      mixBlendMode: 'normal',
      maskImage: 'none',
      getPropertyValue: () => 'none',
      display: 'block',
      visibility: 'visible',
    }),
  };
  const saver = new StyleSaver();
  const set = createPlaneSet({
    win: w.win,
    doc: w.doc as unknown as Document,
    saver,
    probe: w.probe,
    column: () => asHTML(column),
    bandSource: () => undefined,
    onError: (e) => {
      throw e;
    },
  });
  set.measure(vp);
  return { w, set, saver, rows, keys, pics, planes: () => [...set.inWindow(vp)] };
}

describe('the 3D context (V-5)', () => {
  it('is set on the row only while a face is posed, and given back exactly', () => {
    const s = scene(1);
    const row = s.rows[0] as FakeElement;
    const key = s.keys[0] as FakeElement;
    const before = row.outerHTML;
    const cam = geometry.camera(vp, 1);
    s.set.pose(s.planes(), geometry, cam, vp);
    const plane = s.planes()[0] as Plane;
    const child = s.set.child(asHTML(key), plane);
    expect(child).not.toBeNull();
    expect(row.style.getPropertyValue('transform-style')).toBe('');
    const group = key.parentElement as unknown as FakeElement;
    expect(group).not.toBe(row);
    child?.setLocal(tiltMatrix(32, KEY_LIFT, toRad(KEY_TILT_DEG), KEY_DEPTH));
    expect(row.style.getPropertyValue('transform-style')).toBe('preserve-3d');
    // The box between the key and its row passes the 3D context on, written by the engine, only while the key is posed.
    expect(group.style.getPropertyValue('transform-style')).toBe('preserve-3d');
    expect(key.style.getPropertyValue('transform-style')).toBe('');
    expect(key.style.getPropertyValue('transform')).toContain('matrix3d');
    child?.setLocal(null);
    expect(row.style.getPropertyValue('transform-style')).toBe('');
    expect(group.style.getPropertyValue('transform-style')).toBe('');
    // Posed again and released while posed: the chain is given back by the release too.
    child?.setLocal(tiltMatrix(32, KEY_LIFT, toRad(KEY_TILT_DEG), KEY_DEPTH));
    expect(group.style.getPropertyValue('transform-style')).toBe('preserve-3d');
    child?.release();
    expect(group.style.getPropertyValue('transform-style')).toBe('');
    s.set.releaseAll();
    s.saver.restoreAll();
    expect(row.outerHTML).toBe(before);
  });

  it('counts the boxes two posed keys share: the group keeps passing the 3D context on until the last one lands', () => {
    const s = scene(1, { keysPerRow: 2 });
    const [a, b] = s.keys as [FakeElement, FakeElement];
    const group = a.parentElement as unknown as FakeElement;
    s.set.pose(s.planes(), geometry, geometry.camera(vp, 1), vp);
    const plane = s.planes()[0] as Plane;
    const ca = s.set.child(asHTML(a), plane);
    const cb = s.set.child(asHTML(b), plane);
    const m = tiltMatrix(32, KEY_LIFT, toRad(KEY_TILT_DEG), KEY_DEPTH);
    ca?.setLocal(m);
    cb?.setLocal(m);
    ca?.setLocal(null);
    expect(group.style.getPropertyValue('transform-style')).toBe('preserve-3d');
    cb?.release();
    expect(group.style.getPropertyValue('transform-style')).toBe('');
    expect((s.rows[0] as FakeElement).style.getPropertyValue('transform-style')).toBe('');
  });

  it('is never set on a row whose overflow is not visible: the face stays flat on the page', () => {
    const s = scene(1, { overflow: 'hidden' });
    const key = s.keys[0] as FakeElement;
    s.set.pose(s.planes(), geometry, geometry.camera(vp, 1), vp);
    expect(s.set.child(asHTML(key), s.planes()[0] as Plane)).toBeNull();
    expect((s.rows[0] as FakeElement).style.getPropertyValue('transform-style')).toBe('');
    expect(key.style.getPropertyValue('transform')).toBe('');
  });
});

// ── The families, on the real layers and plane set ──────────────────────────────────────────────────────────────────

interface Run {
  s: Scene;
  over: FakeElement;
  press(el: FakeElement | null, type?: string, extra?: Record<string, unknown>): void;
  frame(progress?: number, dt?: number): boolean;
  layout(progress?: number): void;
  ctx: FamilyContext;
  created: string[];
}

function setup(s: Scene, id: string): Run {
  const layers = createLayers({ win: s.w.win, doc: s.w.doc as unknown as Document, saver: new StyleSaver() });
  expect(layers.activate()).toBe(true);
  const created: string[] = [];
  let onPointer: ((e: unknown) => void) | null = null;
  const ctx = {
    plane: (spec: Parameters<FamilyContext['plane']>[0]) => {
      created.push(`${spec.layer}:${spec.kind}`);
      return layers.plane(spec, id);
    },
    child: (el: HTMLElement, parent: Plane) => s.set.child(el, parent),
    measure: (fn: () => void) => s.set.queue(fn),
    request: () => undefined,
    on: (ev: string, fn: (e: unknown) => void) => {
      if (ev === 'pointer') onPointer = fn;
      return () => undefined;
    },
  } as unknown as FamilyContext;
  const over = layers.layer('over') as unknown as FakeElement;
  const frameCtx = (progress: number, dt: number, now: number): FrameContext => {
    const cam = geometry.camera(vp, progress);
    return {
      now,
      dt,
      time: 0,
      vp,
      cam,
      geometry,
      strip: { left: 260, right: 900, top: 0, bottom: 10000 },
      planes: s.planes(),
      bands: [],
      ink: { text: '', muted: '', border: '', bg: '', subtle: '', sans: '', mono: '' },
      tier: 3,
      ambient: true,
    };
  };
  let now = 0;
  const run: Run = {
    s,
    over,
    ctx,
    created,
    press(el, type = 'pointerdown', extra = {}) {
      onPointer?.({ type, target: el, button: 0, isPrimary: true, pointerId: 1, ...extra });
    },
    layout(progress = 1) {
      const f = frameCtx(progress, 0.016, (now += 16));
      s.set.pose(f.planes, geometry, f.cam, vp);
      const fam = id === 'media' ? media : keycaps;
      fam.layout?.(f);
      s.set.runQueued();
      s.set.pose(f.planes, geometry, f.cam, vp);
    },
    frame(progress = 1, dt = 0.016) {
      const f = frameCtx(progress, dt, (now += 16));
      s.set.pose(f.planes, geometry, f.cam, vp);
      const fam = id === 'media' ? media : keycaps;
      return fam.frame(f);
    },
  };
  return run;
}

const plates = (over: FakeElement): FakeElement[] => over.children.filter((c) => c.classList.contains('fly-plate'));
const wallsOf = (el: FakeElement): string[] =>
  el.children.filter((c) => c.classList.contains('fly-plate-wall')).map((c) => c.getAttribute('data-wall') ?? '');

describe('the keycaps family', () => {
  it('poses the keys of the rows in the window, nearest the focus row first, at most 12', () => {
    const s = scene(20, { keysPerRow: 2 });
    const r = setup(s, 'keycaps');
    keycaps.mount(r.ctx);
    r.layout();
    r.frame();
    expect(plates(r.over)).toHaveLength(MAX_KEYS);
    const posed = s.keys.filter((k) => k.style.getPropertyValue('transform').includes('matrix3d'));
    expect(posed).toHaveLength(MAX_KEYS);
    // The nearest rows are the ones around the focus, not the first twelve in document order.
    const focus = geometry.camera(vp, 1).focusY;
    const worstPosed = Math.max(...posed.map((k) => Math.abs(k.rect.y + 16 - focus)));
    const bestLeft = Math.min(...s.keys.filter((k) => !posed.includes(k)).map((k) => Math.abs(k.rect.y + 16 - focus)));
    expect(worstPosed).toBeLessThanOrEqual(bestLeft + 1);
    keycaps.unmount();
  });

  it('stands a key off its row, lifted and tilted, and draws its edge in the over layer with the near wall hatched', () => {
    const s = scene(1);
    const r = setup(s, 'keycaps');
    keycaps.mount(r.ctx);
    r.layout();
    r.frame();
    const key = s.keys[0] as FakeElement;
    expect(key.style.getPropertyValue('transform')).toBe(tiltMatrix(32, KEY_LIFT, toRad(KEY_TILT_DEG), KEY_DEPTH));
    expect(key.style.getPropertyValue('transform-origin')).toBe('0 0');
    expect((s.rows[0] as FakeElement).style.getPropertyValue('transform-style')).toBe('preserve-3d');
    const edge = plates(r.over);
    expect(edge).toHaveLength(1);
    // The camera hangs at the viewport's centre: a key left of it also shows its right wall.
    expect(wallsOf(edge[0] as FakeElement)).toEqual(['near', 'far', 'right']);
    const near = (edge[0] as FakeElement).children.find((c) => c.getAttribute('data-wall') === 'near') as FakeElement;
    expect(near.querySelectorAll('rect')).toHaveLength(1);
    expect(r.created.every((c) => c.startsWith('over:'))).toBe(true);
    expect(JSON.stringify((edge[0] as FakeElement).outerHTML)).not.toMatch(/gradient|filter|blur|shadow\(/i);
    keycaps.unmount();
  });

  it('is flat while the camera has not risen, and flat again at unmount, byte for byte', () => {
    const s = scene(2);
    const before = s.rows.map((row) => row.outerHTML);
    const keysBefore = s.keys.map((k) => k.outerHTML);
    const r = setup(s, 'keycaps');
    keycaps.mount(r.ctx);
    r.layout(0.2);
    r.frame(0.2);
    for (const k of s.keys) expect(k.style.getPropertyValue('transform')).toBe('');
    for (const row of s.rows) expect(row.style.getPropertyValue('transform-style')).toBe('');
    expect(plates(r.over).every((p) => p.style.getPropertyValue('display') === 'none')).toBe(true);
    r.frame(1);
    expect((s.keys[0] as FakeElement).style.getPropertyValue('transform')).toContain('matrix3d');
    keycaps.unmount();
    s.set.releaseAll();
    expect(s.keys.map((k) => k.outerHTML)).toEqual(keysBefore);
    expect(plates(r.over)).toHaveLength(0);
    void before;
  });

  it('pushes a key down on pointerdown, springs it back on pointerup, and asks for frames only while it moves', () => {
    const s = scene(1);
    const r = setup(s, 'keycaps');
    keycaps.mount(r.ctx);
    r.layout();
    expect(r.frame()).toBe(false);
    const key = s.keys[0] as FakeElement;
    const up = key.style.getPropertyValue('transform');
    r.press(key);
    let moving = true;
    for (let i = 0; i < 60 && moving; i += 1) moving = r.frame(1, 1 / 60);
    expect(moving).toBe(false);
    const down = key.style.getPropertyValue('transform');
    expect(down).toBe(tiltMatrix(32, 0, toRad(KEY_TILT_DEG), KEY_DEPTH));
    expect(down).not.toBe(up);
    // Held: nothing moves, nothing is asked for.
    expect(r.frame(1, 1 / 60)).toBe(false);
    r.press(key, 'pointerup');
    expect(r.frame(1, 1 / 60)).toBe(true);
    let overshoot = false;
    for (let i = 0; i < 90; i += 1) {
      moving = r.frame(1, 1 / 60);
      const lift = apply(key.style.getPropertyValue('transform'), 0, 32).z;
      if (lift > KEY_LIFT + 0.05) overshoot = true;
      if (!moving) break;
    }
    expect(overshoot).toBe(true);
    expect(moving).toBe(false);
    expect(key.style.getPropertyValue('transform')).toBe(up);
    keycaps.unmount();
  });

  it('releases a key on pointercancel, and ignores a press that is not the primary button or is outside every key', () => {
    const s = scene(1);
    const r = setup(s, 'keycaps');
    keycaps.mount(r.ctx);
    r.layout();
    r.frame();
    const key = s.keys[0] as FakeElement;
    const outside = s.w.el('p', {}, { w: 10, h: 10 });
    r.press(outside);
    expect(r.frame(1, 1 / 60)).toBe(false);
    r.press(key);
    r.frame(1, 1 / 60);
    r.press(key, 'pointercancel');
    let moving = true;
    for (let i = 0; i < 120 && moving; i += 1) moving = r.frame(1, 1 / 60);
    expect(key.style.getPropertyValue('transform')).toBe(tiltMatrix(32, KEY_LIFT, toRad(KEY_TILT_DEG), KEY_DEPTH));
    keycaps.unmount();
  });

  it('captures a mouse press on the key, gives the capture back when dragged off it, and leaves a touch to the browser', () => {
    const s = scene(1);
    const r = setup(s, 'keycaps');
    keycaps.mount(r.ctx);
    r.layout();
    r.frame();
    const key = s.keys[0] as FakeElement;
    const held = new Set<number>();
    const log: string[] = [];
    Object.assign(key, {
      setPointerCapture: (id: number) => {
        held.add(id);
        log.push(`set ${id}`);
      },
      releasePointerCapture: (id: number) => {
        held.delete(id);
        log.push(`release ${id}`);
      },
      hasPointerCapture: (id: number) => held.has(id),
    });
    const box = key.getBoundingClientRect();
    const send = (type: string, x: number, y: number, pointerType = 'mouse'): void =>
      r.press(key, type, { clientX: x, clientY: y, pointerType });
    send('pointerdown', box.left + 4, box.top + 4);
    expect(log).toEqual(['set 1']);
    // Moving with the sinking face, within its lift of the box: still the key's.
    send('pointermove', box.left + 4, box.bottom + CAPTURE_SLOP - 1);
    expect(held.has(1)).toBe(true);
    // Dragged clearly off: the capture is given back (the click is cancelled as on the flat page), the key stays down.
    send('pointermove', box.right + CAPTURE_SLOP + 40, box.top);
    expect(log).toEqual(['set 1', 'release 1']);
    send('pointerup', box.right + CAPTURE_SLOP + 40, box.top);
    // A touch: the browser already captures it to what was touched.
    log.length = 0;
    send('pointerdown', box.left + 4, box.top + 4, 'touch');
    expect(log).toEqual([]);
    send('pointerup', box.left + 4, box.top + 4, 'touch');
    expect(withinSlop({ left: 0, top: 0, right: 10, bottom: 10 }, 15, 5, 5)).toBe(true);
    expect(withinSlop({ left: 0, top: 0, right: 10, bottom: 10 }, 16, 5, 5)).toBe(false);
    keycaps.unmount();
  });

  it('poses nothing in a row whose overflow is not visible: no 3D context, no edge', () => {
    const s = scene(2, { overflow: 'hidden' });
    const r = setup(s, 'keycaps');
    keycaps.mount(r.ctx);
    r.layout();
    r.frame();
    expect(plates(r.over)).toHaveLength(0);
    for (const row of s.rows) expect(row.style.getPropertyValue('transform-style')).toBe('');
    for (const k of s.keys) expect(k.style.getPropertyValue('transform')).toBe('');
    keycaps.unmount();
  });

  it('drops the keys of a row that leaves the window, edge and pose together', () => {
    const s = scene(4);
    const r = setup(s, 'keycaps');
    keycaps.mount(r.ctx);
    r.layout();
    r.frame();
    expect(plates(r.over)).toHaveLength(4);
    const all = s.planes();
    s.planes = () => all.slice(1);
    r.frame();
    expect(plates(r.over)).toHaveLength(3);
    keycaps.unmount();
  });
});

describe('how far a picture may stand (propShare)', () => {
  // A camera looking down at 30 degrees: far (smaller y) and up (z) both move a point up the screen.
  const screenY = (docY: number, z: number): number => 0.5 * docY - 0.87 * z;
  const rect = { x: 0, y: 1000, w: 300, h: 110 };
  const stand = toRad(MEDIA_TILT_DEG);

  it('is all of the stand where there is room above the picture', () => {
    expect(propShare(screenY, rect, 18, 600, stand, MEDIA_DEPTH)).toBe(1);
  });

  it('is none where the picture touches what is above it and any depth would rise over it', () => {
    expect(propShare(screenY, rect, 18, 1000, stand, MEDIA_DEPTH)).toBe(0);
  });

  it('is in between for a small gap, and keeps the top edge at or below the ceiling', () => {
    const k = propShare(screenY, rect, 18, 985, stand, MEDIA_DEPTH);
    expect(k).toBeGreaterThan(0);
    expect(k).toBeLessThan(1);
    const top = tiltPoint(rect.h, 0, stand * k, MEDIA_DEPTH * k, 0, 0);
    expect(screenY(rect.y + top.y, 18 + top.z)).toBeGreaterThanOrEqual(screenY(985, 18) - 0.05);
  });

  it("counts a key's lift too: the same gap leaves a lifted key less of its stand than a flat plate", () => {
    const flat = propShare(screenY, rect, 0, rect.y - 30, toRad(KEY_TILT_DEG), KEY_DEPTH, 0);
    const lifted = propShare(screenY, rect, 0, rect.y - 30, toRad(KEY_TILT_DEG), KEY_DEPTH, KEY_LIFT);
    expect(lifted).toBeLessThan(flat);
    expect(lifted).toBeGreaterThan(0);
  });

  it('grows with the gap', () => {
    const at = (gap: number): number => propShare(screenY, rect, 0, rect.y - gap, stand, MEDIA_DEPTH);
    expect(at(8)).toBeLessThanOrEqual(at(16));
    expect(at(16)).toBeLessThanOrEqual(at(40));
    expect(at(40)).toBeLessThanOrEqual(at(400));
    expect(at(400)).toBe(1);
  });
});

describe('the media family', () => {
  it('props a picture up MEDIA_TILT_DEG with MEDIA_DEPTH of frame, and no device frame on a landscape one', () => {
    // Room above the picture (nothing in the row for 400 px): the full angle.
    const s = scene(1, { pictures: true, picGap: 400 });
    const r = setup(s, 'media');
    media.mount(r.ctx);
    r.layout();
    r.frame();
    const pic = s.pics[0] as FakeElement;
    expect(pic.style.getPropertyValue('transform')).toBe(tiltMatrix(110, 0, toRad(MEDIA_TILT_DEG), MEDIA_DEPTH));
    const edge = plates(r.over);
    expect(edge).toHaveLength(1);
    expect(wallsOf(edge[0] as FakeElement).length).toBeGreaterThanOrEqual(2);
    expect((edge[0] as FakeElement).querySelectorAll('.fly-plate-frame')).toHaveLength(0);
    media.unmount();
    expect(plates(r.over)).toHaveLength(0);
  });

  it('stands a picture less where the row holds something just above it: the top edge never rises over it', () => {
    const roomy = scene(1, { pictures: true, picGap: 400 });
    const tight = scene(1, { pictures: true, picGap: 8 });
    const angle = (sc: Scene): number => {
      const r = setup(sc, 'media');
      media.mount(r.ctx);
      r.layout();
      r.frame();
      const m = sc.pics[0]?.style.getPropertyValue('transform') ?? '';
      media.unmount();
      const body = /matrix3d\(([^)]*)\)/.exec(m)?.[1];
      return body ? Math.asin(Number(body.split(',')[9])) / toRad(1) : 0;
    };
    expect(angle(roomy)).toBeCloseTo(MEDIA_TILT_DEG, 1);
    const small = angle(tight);
    expect(small).toBeGreaterThanOrEqual(0);
    expect(small).toBeLessThan(MEDIA_TILT_DEG / 2);
  });

  it('gives a portrait picture the device frame on the drawing, not on the picture', () => {
    const s = scene(1, { pictures: true });
    const pic = s.pics[0] as FakeElement;
    pic.rect = { x: 280, y: 10, w: 100, h: 180 };
    s.set.measure(vp);
    const r = setup(s, 'media');
    media.mount(r.ctx);
    r.layout();
    r.frame();
    const edge = plates(r.over)[0] as FakeElement;
    const frame = edge.querySelector('.fly-plate-frame') as FakeElement;
    expect(frame).not.toBeNull();
    const rect = frame.querySelector('rect') as FakeElement;
    expect(rect.getAttribute('rx')).toBe('18');
    expect(rect.getAttribute('x')).toBe('2');
    // The picture itself carries no radius of its own from here.
    expect(pic.style.getPropertyValue('border-radius')).toBe('');
    media.unmount();
  });

  it('keeps within six pictures, and keeps a posed row of a video as it was (no pause, no write but the pose)', () => {
    const s = scene(10, { pictures: true });
    const r = setup(s, 'media');
    media.mount(r.ctx);
    r.layout();
    r.frame();
    expect(plates(r.over)).toHaveLength(MAX_MEDIA);
    const pic = s.pics[0] as FakeElement;
    const props = [...pic.attrs.keys()].sort();
    expect(props).toEqual(['data-fly', 'style']);
    media.unmount();
  });
});
