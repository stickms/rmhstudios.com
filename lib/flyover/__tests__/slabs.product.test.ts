/**
 * Slabs (Sprint 16, feature 07): corner projection, which walls are hatched for the key light in both directions, the
 * footprint's offset, the stair where the sheet has curled into the wall, lift × rise, the wall bases, and the family
 * run against the real layers on the synthetic DOM. Synthetic planes in node; what needs a browser (the backface
 * test, the pixels) is in `testing/e2e/flyover.mjs --case slabs`.
 */
import { describe, expect, it } from 'vitest';
import { BEND_SPAN, HATCH, READ_HALF, READ_TAPER, SLAB_LIFT, SLAB_LIFT_RAISED, TRANSITION_MS } from '../constants';
import { rise } from '../curves';
import { geometry } from '../geometry';
import { createLayers } from '../layers';
import {
  family,
  footprintHull,
  footprintOffset,
  isShaded,
  isSlabPlane,
  KEY_LIGHT,
  lightFor,
  liftNow,
  MAX_SLABS,
  MAX_WALLED,
  slabCorners,
  slabLift,
  SLAB_LIFT_FEATURE,
  slabWalls,
  visibleFace,
  visibleSides,
  WALL_BASIS,
  WALL_TIER,
  WALL_SIDES,
  wallLength,
  wallMatrix,
  wallOrigin,
  type WallSide,
} from '../families/slabs';
import { StyleSaver } from '../styles';
import type { Camera, DocRect, FamilyContext, FrameContext, Plane, PlaneKind, Pose, Viewport } from '../types';
import { createWorld, type FakeElement } from './fake-dom';

const vp = (scrollY: number, rtl = false): Viewport => ({
  w: 1280,
  h: 800,
  dpr: 1,
  scrollY,
  coarse: false,
  rtl,
  phone: false,
});
const REST: Pose = { lift: 0, stand: 0, yaw: 0, raise: 0 };
const settled = (v: Viewport): Camera => geometry.camera(v, 1);

describe('the key light', () => {
  it('comes from the far left at azimuth -41 and 35 degrees up, and falls down-page to the right', () => {
    const l = lightFor(false);
    expect(KEY_LIGHT).toEqual({ azimuthDeg: -41, elevationDeg: 35 });
    expect(l.toward.x).toBeCloseTo(-Math.sin((41 * Math.PI) / 180), 6);
    expect(l.toward.y).toBeCloseTo(-Math.cos((41 * Math.PI) / 180), 6);
    expect(l.shadow.x).toBeGreaterThan(0);
    expect(l.shadow.y).toBeGreaterThan(0);
    expect(l.cot).toBeCloseTo(1 / Math.tan((35 * Math.PI) / 180), 6);
  });

  it('mirrors in right-to-left: the same light from the far right', () => {
    const ltr = lightFor(false);
    const rtl = lightFor(true);
    expect(rtl.toward.x).toBeCloseTo(-ltr.toward.x, 9);
    expect(rtl.toward.y).toBeCloseTo(ltr.toward.y, 9);
  });

  it('hatches the walls that face away from the light: near and right in LTR, near and left in RTL', () => {
    const shaded = (rtl: boolean): WallSide[] => WALL_SIDES.filter((s) => isShaded(s, rtl));
    expect(shaded(false).sort()).toEqual(['near', 'right']);
    expect(shaded(true).sort()).toEqual(['left', 'near']);
    // The far wall faces the light in both directions: plain.
    expect(isShaded('far', false)).toBe(false);
    expect(isShaded('far', true)).toBe(false);
  });
});

describe('the footprint', () => {
  it('is offset down-light by the height times the cotangent of the elevation', () => {
    const o = footprintOffset(SLAB_LIFT, false);
    const cot = 1 / Math.tan((35 * Math.PI) / 180);
    expect(Math.hypot(o.x, o.y)).toBeCloseTo(SLAB_LIFT * cot, 6);
    expect(o.x).toBeCloseTo(SLAB_LIFT * cot * Math.sin((41 * Math.PI) / 180), 6);
    expect(o.y).toBeCloseTo(SLAB_LIFT * cot * Math.cos((41 * Math.PI) / 180), 6);
    expect(footprintOffset(2 * SLAB_LIFT, false).x).toBeCloseTo(2 * o.x, 9);
    expect(footprintOffset(0, false)).toEqual({ x: 0, y: 0 });
  });

  it('falls to the other side in RTL', () => {
    const a = footprintOffset(20, false);
    const b = footprintOffset(20, true);
    expect(b.x).toBeCloseTo(-a.x, 9);
    expect(b.y).toBeCloseTo(a.y, 9);
  });

  it('is the hull of the slab and itself shifted: a hexagon for a diagonal shift, the slab for none', () => {
    const hull = footprintHull(100, 40, 10, 12);
    expect(hull).toHaveLength(6);
    for (const corner of [
      [0, 0],
      [100, 0],
      [110, 12],
      [110, 52],
      [10, 52],
      [0, 40],
    ]) {
      expect(hull.some(([x, y]) => x === corner[0] && y === corner[1])).toBe(true);
    }
    expect(footprintHull(100, 40, 0, 0)).toHaveLength(4);
    // Mirrored: the shift to the left.
    const left = footprintHull(100, 40, -10, 12);
    expect(left.some(([x, y]) => x === -10 && y === 52)).toBe(true);
    expect(left.some(([x, y]) => x === 100 && y === 40)).toBe(true);
    expect(left.some(([x, y]) => x === 90 && y === 12)).toBe(false);
  });
});

describe('lift and rise', () => {
  it('lifts rows 18, features 28 and the raised row to 34', () => {
    expect(slabLift('row', 0)).toBe(SLAB_LIFT);
    expect(slabLift('feature', 0)).toBe(SLAB_LIFT_FEATURE);
    expect(slabLift('row', 1)).toBe(SLAB_LIFT_RAISED);
    expect(slabLift('feature', 1)).toBe(SLAB_LIFT_RAISED);
    expect(slabLift('row', 0.5)).toBeCloseTo((SLAB_LIFT + SLAB_LIFT_RAISED) / 2, 9);
  });

  it('scales by the camera rise: nothing in the first 280 ms of the lift, everything at 800 ms', () => {
    const at = (ms: number): number => liftNow('row', 0, rise(ms / TRANSITION_MS));
    expect(at(0)).toBe(0);
    expect(at(280)).toBe(0);
    expect(at(540)).toBeGreaterThan(0);
    expect(at(540)).toBeLessThan(SLAB_LIFT);
    expect(at(TRANSITION_MS)).toBe(SLAB_LIFT);
    expect(liftNow('row', 0, 2)).toBe(SLAB_LIFT);
    expect(liftNow('row', 0, -1)).toBe(0);
  });

  it('is a slab for rows, features and prose over 24 px; never a station, title, key, media or composer', () => {
    const r = (kind: PlaneKind, h = 100, w = 600): Pick<Plane, 'kind' | 'rect'> => ({
      kind,
      rect: { x: 0, y: 0, w, h },
    });
    expect(isSlabPlane(r('row'))).toBe(true);
    expect(isSlabPlane(r('feature'))).toBe(true);
    expect(isSlabPlane(r('prose', 25))).toBe(true);
    expect(isSlabPlane(r('prose', 24))).toBe(false);
    for (const kind of ['station', 'title', 'heading', 'key', 'media', 'composer'] as const) {
      expect(isSlabPlane(r(kind))).toBe(false);
    }
    expect(isSlabPlane(r('row', 0))).toBe(false);
  });
});

describe('the wall bases', () => {
  const cross = (a: readonly number[], b: readonly number[]): number[] => [
    (a[1] as number) * (b[2] as number) - (a[2] as number) * (b[1] as number),
    (a[2] as number) * (b[0] as number) - (a[0] as number) * (b[2] as number),
    (a[0] as number) * (b[1] as number) - (a[1] as number) * (b[0] as number),
  ];
  const outward: Record<WallSide, number[]> = { near: [0, 1, 0], far: [0, -1, 0], left: [-1, 0, 0], right: [1, 0, 0] };

  it('stands each wall on the sheet with its front facing outward (a proper rotation)', () => {
    for (const side of WALL_SIDES) {
      const b = WALL_BASIS[side];
      const n = cross(b.c1, b.c2);
      expect(n.map((v) => v + 0)).toEqual(outward[side]);
      expect(b.c3.map((v) => v + 0)).toEqual(outward[side]);
      // The wall's down axis goes down to the sheet: its top is the lift.
      expect(b.c2).toEqual([0, 0, -1]);
    }
  });

  it('puts the wall on its own edge, along the edge, and its top at the lift', () => {
    expect(wallOrigin('near', 600, 120)).toEqual({ x: 0, y: 120 });
    expect(wallOrigin('far', 600, 120)).toEqual({ x: 600, y: 0 });
    expect(wallOrigin('right', 600, 120)).toEqual({ x: 600, y: 120 });
    expect(wallOrigin('left', 600, 120)).toEqual({ x: 0, y: 0 });
    expect(wallLength('near', 600, 120)).toBe(600);
    expect(wallLength('right', 600, 120)).toBe(120);
    expect(wallMatrix('near', 600, 120, 18)).toBe('matrix3d(1,0,0,0,0,0,-1,0,0,1,0,0,0,120,18,1)');
    expect(wallMatrix('left', 600, 120, 18)).toBe('matrix3d(0,1,0,0,0,0,-1,0,-1,0,0,0,0,0,18,1)');
  });

  it('shows the side walls only when the camera is beyond the slab on that side', () => {
    const rect: DocRect = { x: 300, y: 0, w: 640, h: 100 };
    expect(visibleSides(rect, 640)).toEqual(['near', 'far']);
    expect(visibleSides(rect, 100)).toEqual(['near', 'far', 'left']);
    expect(visibleSides(rect, 1200)).toEqual(['near', 'far', 'right']);
  });
});

describe('corners and the stair', () => {
  const v = vp(5000);
  const cam = settled(v);
  const frame = { geometry, cam, vp: v };
  const row = (y: number, h = 150): Pick<Plane, 'rect' | 'pose'> => ({
    rect: { x: 320, y, w: 640, h },
    pose: { ...REST, lift: SLAB_LIFT },
  });

  // Where the read part lies back flat as a floor (above the reading window, which stands square to the camera, so a
  // lift there only grows a row toward the reader and shows no wall).
  const floorY = cam.focusY - (READ_HALF + READ_TAPER) * v.h;

  it('projects the four corners of the top and of the base, the top above the base', () => {
    const p = row(floorY - 75);
    const { top, base } = slabCorners(p, frame);
    expect(top).toHaveLength(4);
    expect(base).toHaveLength(4);
    for (let i = 0; i < 4; i += 1) {
      const t = top[i];
      const b = base[i];
      if (!t || !b) throw new Error('corner');
      expect(t.visible && b.visible).toBe(true);
      // The base is the sheet's own projection; the lifted top is the same corner raised toward the camera.
      expect(b).toEqual(
        geometry.project(p.rect.x + (i === 1 || i === 2 ? p.rect.w : 0), p.rect.y + (i >= 2 ? p.rect.h : 0), 0, cam, v),
      );
      expect(t.y).toBeLessThan(b.y);
    }
    // Clockwise from the top-left: the left corners share x, and the top edge is above the bottom edge.
    expect(top[0]?.y).toBeLessThan(top[3]?.y as number);
    expect(top[0]?.x).toBeLessThan(top[1]?.x as number);
  });

  it('a lift of zero puts the top on the base', () => {
    const p = { ...row(cam.focusY), pose: { ...REST } };
    const { top, base } = slabCorners(p, frame);
    expect(top).toEqual(base);
  });

  it('shows the near wall on the floor, and the far wall where the camera looks down on a wall below its eye', () => {
    expect(visibleFace(row(floorY + 60).rect, frame)).toBe('near');
    expect(visibleFace(row(floorY - 60).rect, frame)).toBe('near');
    // The sign follows the projected orientation of the x and lift axes: lift toward the screen's bottom is the far wall.
    const stub = (liftDy: number): typeof frame => ({
      ...frame,
      geometry: {
        ...geometry,
        project: (x, y, lift) => ({ x: 100 + x, y: 100 + lift * liftDy, depth: 1, scale: 1, visible: true }),
      },
    });
    expect(visibleFace(row(0).rect, stub(-1))).toBe('near');
    expect(visibleFace(row(0).rect, stub(1))).toBe('far');
    expect(visibleFace(row(0).rect, stub(0))).toBeNull();
  });

  it("joins consecutive slabs in the wall region: one slab's bottom edge is the next one's top edge", () => {
    const wallY = cam.focusY - BEND_SPAN * v.h * 0.93 - 90;
    const upper = row(wallY, 80);
    const lower = row(wallY + 80, 80);
    // The sheet there stands past 45 degrees (the curl is steepest at the far end of the span).
    expect(geometry.ribbonAt(wallY, cam, v).angle).toBeGreaterThan(Math.PI / 4);
    const a = slabCorners(upper, frame);
    const b = slabCorners(lower, frame);
    // The top corners at the shared edge coincide, lifted or on the base: the stair has no gap and no overlap there.
    expect(a.top[3]).toEqual(b.top[0]);
    expect(a.top[2]).toEqual(b.top[1]);
    expect(a.base[3]).toEqual(b.base[0]);
    expect(a.base[2]).toEqual(b.base[1]);
    // The lift is foreshortened toward the line of sight on the wall: it shifts a corner by less than on the floor.
    const floorRow = row(cam.focusY + 200, 80);
    const shift = (p: ReturnType<typeof row>): number => {
      const c = slabCorners(p, frame);
      return Math.hypot((c.top[0]?.x ?? 0) - (c.base[0]?.x ?? 0), (c.top[0]?.y ?? 0) - (c.base[0]?.y ?? 0));
    };
    expect(shift(lower)).toBeGreaterThan(0);
    expect(shift(lower)).toBeLessThan(shift(floorRow));
  });
});

// ── The family, on the real layers over the synthetic DOM ──────────────────────────────────────────────────────────

function setup() {
  const w = createWorld();
  const { host } = w.shell();
  const layers = createLayers({ win: w.win, doc: w.doc as unknown as Document, saver: new StyleSaver() });
  expect(layers.activate()).toBe(true);
  void host;
  const created: string[] = [];
  const ctx = {
    plane: (spec: Parameters<FamilyContext['plane']>[0]) => {
      created.push(`${spec.layer}:${spec.kind}`);
      return layers.plane(spec, 'slabs');
    },
  } as unknown as FamilyContext;
  const under = layers.layer('under') as unknown as FakeElement;
  return { w, layers, ctx, created, under };
}

function mkPlane(id: number, y: number, h = 120, kind: PlaneKind = 'row'): Plane {
  return {
    id,
    el: {} as HTMLElement,
    kind,
    rect: { x: 320, y, w: 640, h },
    pose: { ...REST },
    band: -1,
    meta: { interactive: false },
  };
}

function frameOf(
  planes: Plane[],
  opts: { scrollY?: number; progress?: number; tier?: 0 | 1 | 2 | 3; rtl?: boolean } = {},
): FrameContext {
  const v = vp(opts.scrollY ?? 0, opts.rtl ?? false);
  const cam = geometry.camera(v, opts.progress ?? 1);
  return {
    now: 0,
    dt: 16,
    time: 0,
    vp: v,
    cam,
    geometry,
    strip: { left: 320, right: 960, top: 0, bottom: 10000 },
    planes,
    bands: [],
    ink: { text: '', muted: '', border: '', bg: '', subtle: '', sans: '', mono: '' },
    tier: opts.tier ?? 3,
    ambient: true,
  };
}

const rows = (n: number, from = 0): Plane[] => Array.from({ length: n }, (_, i) => mkPlane(i + 1, from + i * 120));
const slabEls = (under: FakeElement): FakeElement[] => under.children.filter((c) => c.classList.contains('fly-slab'));
const wallsOf = (el: FakeElement): string[] =>
  el.children.filter((c) => c.classList.contains('fly-slab-wall')).map((c) => c.getAttribute('data-wall') ?? '');

describe('the family', () => {
  it('is a tier 0 family; one drawing plane per slab in `under`, with the hatch defined once', () => {
    const { ctx, created, under } = setup();
    family.mount(ctx);
    const planes = rows(6);
    const f = frameOf(planes, { scrollY: 0 });
    family.layout?.(f);
    expect(family.minTier).toBe(0);
    expect(created.every((c) => c === 'under:svg' || c === 'under:div')).toBe(true);
    expect(created.filter((c) => c === 'under:svg')).toHaveLength(1);
    expect(slabEls(under)).toHaveLength(6);
    expect(under.querySelectorAll('pattern')).toHaveLength(1);
    const pattern = under.querySelector('pattern') as FakeElement;
    expect(pattern.getAttribute('width')).toBe(String(HATCH));
    expect(pattern.getAttribute('patternTransform')).toBe('rotate(45)');
    // No gradient anywhere in what it draws.
    expect(JSON.stringify(under.outerHTML)).not.toMatch(/gradient|filter|blur|shadow\(/i);
    family.unmount();
  });

  it('lifts the rows by the camera rise and takes the lift back at unmount', () => {
    const { ctx } = setup();
    family.mount(ctx);
    const planes = rows(4);
    family.layout?.(frameOf(planes, { progress: 1 }));
    for (const p of planes) expect(p.pose.lift).toBe(SLAB_LIFT);
    // Mid-lift: the rise is partial, so is the lift; the walls follow in the same frame.
    const mid = frameOf(planes, { progress: 0.7 });
    family.frame(mid);
    for (const p of planes) {
      expect(p.pose.lift).toBeCloseTo(SLAB_LIFT * mid.cam.rise, 9);
      expect(p.pose.lift).toBeGreaterThan(0);
      expect(p.pose.lift).toBeLessThan(SLAB_LIFT);
    }
    // The first 35 percent: flat.
    family.frame(frameOf(planes, { progress: 0.2 }));
    for (const p of planes) expect(p.pose.lift).toBe(0);
    family.frame(frameOf(planes, { progress: 1 }));
    family.unmount();
    for (const p of planes) expect(p.pose.lift).toBe(0);
  });

  it('draws walls only at tier 2 and above (plan: tier 1 has the outlines only), outlines at every tier', () => {
    const { ctx, under } = setup();
    family.mount(ctx);
    const planes = rows(5);
    expect(WALL_TIER).toBe(2);
    family.layout?.(frameOf(planes, { tier: 0 }));
    expect(slabEls(under)).toHaveLength(5);
    for (const el of slabEls(under)) {
      expect(wallsOf(el)).toEqual([]);
      expect(el.children.some((c) => c.classList.contains('fly-slab-ring'))).toBe(true);
    }
    family.frame(frameOf(planes, { tier: 1 }));
    for (const el of slabEls(under)) {
      expect(wallsOf(el)).toEqual([]);
      expect(el.querySelectorAll('svg')).toHaveLength(0);
      expect(el.children.some((c) => c.classList.contains('fly-slab-ring'))).toBe(true);
    }
    family.frame(frameOf(planes, { tier: 2 }));
    for (const el of slabEls(under)) expect(wallsOf(el)).toEqual(['near', 'far']);
    family.frame(frameOf(planes, { tier: 0 }));
    for (const el of slabEls(under)) expect(wallsOf(el)).toEqual([]);
    family.unmount();
  });

  it('hatches the near wall and leaves the far wall plain', () => {
    const { ctx, under } = setup();
    family.mount(ctx);
    family.layout?.(frameOf(rows(1)));
    const el = slabEls(under)[0] as FakeElement;
    const near = el.children.find((c) => c.getAttribute('data-wall') === 'near') as FakeElement;
    const far = el.children.find((c) => c.getAttribute('data-wall') === 'far') as FakeElement;
    expect(near.querySelectorAll('rect')).toHaveLength(1);
    expect(far.querySelectorAll('rect')).toHaveLength(0);
    const id = under.querySelector('pattern')?.getAttribute('id');
    expect(near.querySelector('rect')?.getAttribute('fill')).toBe(`url(#${id})`);
    family.unmount();
  });

  it('mirrors in RTL: the hatch turns and a side wall follows the other side', () => {
    const { ctx, under } = setup();
    family.mount(ctx);
    const planes = rows(2);
    family.layout?.(frameOf(planes, { rtl: true }));
    expect(under.querySelector('pattern')?.getAttribute('patternTransform')).toBe('rotate(-45)');
    // The footprint falls to the left: its box starts left of the slab.
    const shadow = (slabEls(under)[0] as FakeElement).querySelector('svg') as FakeElement;
    expect(parseFloat(shadow.style.getPropertyValue('left'))).toBeLessThan(0);
    family.unmount();
    const again = setup();
    family.mount(again.ctx);
    family.layout?.(frameOf(rows(2)));
    const shadowLtr = (slabEls(again.under)[0] as FakeElement).querySelector('svg') as FakeElement;
    expect(parseFloat(shadowLtr.style.getPropertyValue('left'))).toBe(0);
    family.unmount();
  });

  it('keeps within its budget: at most 12 walled slabs near the reading row, 60 planes in all', () => {
    const { ctx, under } = setup();
    family.mount(ctx);
    const planes = rows(90, 0).map((p) => ({ ...p, rect: { ...p.rect, h: 60, y: p.id * 60 } }));
    const f = frameOf(planes, { scrollY: 2000 });
    family.layout?.(f);
    expect(slabEls(under).length).toBeLessThanOrEqual(MAX_SLABS);
    const walled = slabEls(under).filter((el) => wallsOf(el).length > 0);
    expect(walled.length).toBeLessThanOrEqual(MAX_WALLED);
    expect(walled.length).toBeGreaterThan(0);
    family.unmount();
  });

  it('adds and removes slabs as the window moves, and keeps them last in the layer in order', () => {
    const { ctx, under, layers } = setup();
    family.mount(ctx);
    const all = rows(8);
    family.layout?.(frameOf(all.slice(2, 6)));
    expect(slabEls(under)).toHaveLength(4);
    family.frame(frameOf(all.slice(0, 5)));
    expect(slabEls(under)).toHaveLength(5);
    // A foreign plane created later lands after ours; the next frame puts the slabs back last.
    layers.plane({ layer: 'under', kind: 'div', rect: { x: 0, y: 0, w: 10, h: 10 } }, 'ribbon');
    family.frame(frameOf(all.slice(0, 5)));
    const kids = under.children;
    const mine = slabEls(under);
    expect(kids.slice(kids.length - mine.length)).toEqual(mine);
    // In order of y, far to near.
    const tops = mine.map((el) => parseFloat(el.style.getPropertyValue('top')));
    expect(tops).toEqual([...tops].sort((a, b) => a - b));
    family.unmount();
    expect(slabEls(under)).toHaveLength(0);
  });

  it('never trades places every frame with a family that re-appends its own plane to the end', () => {
    const { ctx, under, layers } = setup();
    family.mount(ctx);
    const planes = rows(4);
    family.layout?.(frameOf(planes));
    // A funnel opened later (05's holes) moves itself to the end once: the slabs go back above it once.
    const hole = layers.plane({ layer: 'under', kind: 'svg', rect: { x: 0, y: 0, w: 10, h: 10 } }, 'holes');
    family.frame(frameOf(planes));
    const settledOrder = [...under.children];
    expect(settledOrder[settledOrder.length - 1]).not.toBe(hole.el);
    // Something re-appending the same plane every frame adds no node: the slabs do not chase it.
    let moves = 0;
    for (let i = 0; i < 5; i += 1) {
      under.appendChild(hole.el as unknown as FakeElement);
      const before = [...under.children];
      family.frame(frameOf(planes));
      if (before.some((c, k) => under.children[k] !== c)) moves += 1;
    }
    expect(moves).toBe(0);
    expect(under.children[under.children.length - 1]).toBe(hole.el);
    family.unmount();
  });

  it('removes everything it made at unmount', () => {
    const { ctx, under, layers } = setup();
    family.mount(ctx);
    family.layout?.(frameOf(rows(5)));
    expect(layers.planeCount()).toBeGreaterThan(0);
    family.unmount();
    // The engine removes a family's planes by owner; the slabs themselves are gone already, the defs holder remains until then.
    expect(slabEls(under)).toHaveLength(0);
    layers.removeOwner('slabs');
    expect(layers.planeCount()).toBe(0);
  });

  it('settled, a frame with the same window writes nothing', () => {
    const { ctx, under } = setup();
    family.mount(ctx);
    const planes = rows(5);
    family.layout?.(frameOf(planes));
    const before = under.outerHTML;
    for (let i = 0; i < 5; i += 1) family.frame(frameOf(planes));
    expect(under.outerHTML).toBe(before);
    expect(family.frame(frameOf(planes))).toBe(false);
    family.unmount();
  });
});

describe('slabWalls (the helper 11 and 13 reuse)', () => {
  it('makes one plane with walls and a footprint, follows the height, and removes itself', () => {
    const { ctx, under, layers } = setup();
    const before = layers.planeCount();
    const rect: DocRect = { x: 100, y: 200, w: 300, h: 80 };
    const walls = slabWalls(ctx, { rect }, { lift: 22, rtl: false, camX: 250 });
    const el = slabEls(under)[0] as FakeElement;
    expect(wallsOf(el)).toEqual(['near', 'far']);
    expect(el.children.some((c) => c.classList.contains('fly-slab-ring'))).toBe(false);
    const near = el.children.find((c) => c.getAttribute('data-wall') === 'near') as FakeElement;
    expect(near.style.getPropertyValue('height')).toBe('22px');
    expect(near.style.getPropertyValue('transform')).toBe(wallMatrix('near', 300, 80, 22));
    walls.update(10);
    expect(near.style.getPropertyValue('height')).toBe('10px');
    expect(near.style.getPropertyValue('transform')).toBe(wallMatrix('near', 300, 80, 10));
    walls.update(0);
    expect(near.style.getPropertyValue('display')).toBe('none');
    walls.remove();
    expect(slabEls(under)).toHaveLength(0);
    // The defs holder and the slab's plane: only the holder is left.
    expect(layers.planeCount()).toBe(before + 1);
  });
});
