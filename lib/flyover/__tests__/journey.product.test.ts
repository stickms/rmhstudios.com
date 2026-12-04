/**
 * The journey lines (Sprint 16, feature 09; FR-4): the fan's endpoints are at the bands' starts, the line to the band at
 * the reading row is the ink and the others the muted ink, the fan mirrors in a right-to-left page (the sidebar is on
 * the right), and the dot sits level with the sidebar's word wherever the sheet is seen. Pure geometry on synthetic
 * planes, then the family mounted in the engine on a synthetic page.
 */
import { afterEach, describe, expect, it } from 'vitest';
import { setPageOverride } from '../eligibility';
import { startFlyover } from '../engine';
import { flatGeometry } from '../geometry';
import {
  DOT_D,
  FAN_MAX,
  RING_D,
  TILE_H,
  circlePath,
  createJourney,
  docXAtViewportX,
  docYAtViewportY,
  scaleAt,
  fanPaths,
  fanTargets,
  focusBand,
  tileSlots,
} from '../families/journey';
import type { Band, Camera, Geometry, FlyoverHandle, Plane, Projection, Viewport } from '../types';
import { box } from '../globe';
import { FakeElement, createWorld, type World } from './fake-dom';

const vp: Viewport = { w: 1280, h: 800, dpr: 1, scrollY: 1000, coarse: false, rtl: false, phone: false };
const cam = { ...flatGeometry.camera(vp, 1), focusY: 1360 } as Camera;
const bands: Band[] = [
  { id: 'a', start: 900, end: 1200, label: 'A', tone: 0 },
  { id: 'b', start: 1200, end: 1500, label: 'B', tone: 1 },
  { id: 'c', start: 1500, end: 1800, label: 'C', tone: 0 },
  { id: 'far', start: 5000, end: 5200, label: 'Far', tone: 1 },
];

/** Every number in a path's data, in order. */
const nums = (d: string): number[] => (d.match(/-?\d+(?:\.\d+)?/g) ?? []).map(Number);

describe('focusBand', () => {
  it('is the band the reading row is in, and -1 between or outside bands', () => {
    expect(focusBand(bands, 1360)).toBe(1);
    expect(focusBand(bands, 1200)).toBe(1);
    expect(focusBand(bands, 1199)).toBe(0);
    expect(focusBand(bands, 3000)).toBe(-1);
    expect(focusBand([], 10)).toBe(-1);
  });
});

describe('fanTargets', () => {
  it('ends at each band start that is inside the viewport, in document order', () => {
    const t = fanTargets(bands, [], flatGeometry, cam, vp, 260);
    // 900 is above the viewport (scrollY 1000) and 5000 far below it.
    expect(t.map((x) => x.y)).toEqual([1200, 1500]);
    expect(t.map((x) => x.band)).toEqual([1, 2]);
  });

  it('adds station planes that are in no band and merges a station at a band start', () => {
    const station = (y: number, band: number) => ({ kind: 'station', rect: { x: 0, y, w: 600, h: 40 }, band }) as Plane;
    const t = fanTargets(bands, [station(1200, 1), station(1650, -1)], flatGeometry, cam, vp, 260);
    expect(t.map((x) => x.y)).toEqual([1200, 1500, 1650]);
    expect(t[2]?.band).toBe(-1);
  });

  it(`keeps the ${FAN_MAX} nearest the reading row`, () => {
    const many: Band[] = Array.from({ length: 30 }, (_, i) => ({
      id: `b${i}`,
      start: 1000 + i * 25,
      end: 1025 + i * 25,
      label: '',
      tone: 0,
    }));
    const t = fanTargets(many, [], flatGeometry, cam, vp, 260);
    expect(t).toHaveLength(FAN_MAX);
    expect(t.map((x) => x.y)).toEqual([...t.map((x) => x.y)].sort((a, b) => a - b));
    const mid = t.map((x) => x.y);
    expect(Math.min(...mid)).toBeGreaterThan(1000);
  });
});

describe('fanPaths', () => {
  const input = {
    ruleX: 212,
    edgeX: 260,
    dotY: 1100,
    targets: [
      { y: 1200, band: 1 },
      { y: 1500, band: 2 },
    ],
    active: 1,
  };

  it('draws one cubic from the dot to each band start, the line stopping at the ring', () => {
    const p = fanPaths(input);
    const line = nums(p.activeLine);
    // M x0 y0 C c1x c1y c2x c2y x1 y1
    expect(line).toEqual([212, 1100, 236, 1100, 236, 1200, 260 - RING_D / 2, 1200]);
    const other = nums(p.lines);
    expect(other.slice(0, 2)).toEqual([212, 1100]);
    expect(other.slice(-2)).toEqual([260 - RING_D / 2, 1500]);
  });

  it('puts a ring on every target, the active one apart, centred on the strip edge', () => {
    const p = fanPaths(input);
    expect(p.activeRing).toBe(circlePath(260, 1200, RING_D));
    expect(p.rings).toBe(circlePath(260, 1500, RING_D));
    expect(nums(p.rings)[0]).toBe(260 - RING_D / 2);
  });

  it('highlights nothing when no band is at the reading row', () => {
    const p = fanPaths({ ...input, active: -1 });
    expect(p.activeLine).toBe('');
    expect(p.activeRing).toBe('');
    expect(nums(p.lines).length).toBeGreaterThan(0);
  });

  it('mirrors in a right-to-left page: the sidebar is on the right and the fan runs leftward', () => {
    const ltr = fanPaths(input);
    // The page's width is 1280: the lane [212, 260] mirrors to [1020, 1068]; the rule is on its outer (right) side.
    const mirrored = fanPaths({ ...input, ruleX: 1068, edgeX: 1020 });
    const a = nums(ltr.activeLine);
    const b = nums(mirrored.activeLine);
    expect(b[0]).toBe(1068);
    expect(b.at(-2)).toBe(1020 + RING_D / 2);
    // Same vertical shape, mirrored horizontally.
    expect(b.filter((_, i) => i % 2 === 1)).toEqual(a.filter((_, i) => i % 2 === 1));
    expect(b[2]).toBe((1068 + 1020) / 2);
  });
});

describe('docYAtViewportY', () => {
  it('is the flat answer on the flat sheet', () => {
    expect(docYAtViewportY(flatGeometry, cam, vp, 212, 130)).toBeCloseTo(1130, 1);
  });

  it('finds the row the foreshortened sheet shows at the viewport row of the sidebar word', () => {
    const receding: Geometry = {
      ...flatGeometry,
      project(x: number, y: number, _lift: number, _c: Camera, v: Viewport): Projection {
        const d = (y - v.scrollY) / v.h;
        const vy = d * v.h * (1 - 0.15 * d);
        return { x, y: vy, depth: d, scale: 1, visible: true };
      },
    };
    const y = docYAtViewportY(receding, cam, vp, 212, 130);
    const back = receding.project(212, y, 0, cam, vp);
    expect(back.y).toBeCloseTo(130, 1);
    expect(y).not.toBeCloseTo(1130, 0);
  });

  it('falls back to the flat answer when the sheet does not bracket the row', () => {
    const none: Geometry = {
      ...flatGeometry,
      project: () => ({ x: 0, y: Number.NaN, depth: 0, scale: 1, visible: false }),
    };
    expect(docYAtViewportY(none, cam, vp, 212, 130)).toBe(1130);
  });
});

describe('docXAtViewportX and scaleAt', () => {
  /** A synthetic perspective seen from the middle: at the top of the viewport the sheet is narrower. */
  const receding: Geometry = {
    ...flatGeometry,
    project(x: number, y: number, _lift: number, _c: Camera, v: Viewport): Projection {
      const vy = y - v.scrollY;
      const s = 0.4 + 0.6 * (vy / v.h);
      return { x: v.w / 2 + (x - v.w / 2) * s, y: vy, depth: 0, scale: s, visible: true };
    },
  };

  it('finds the sheet under the sidebar rule: further out where the sheet is far, the rule itself where it is flat', () => {
    // Flat: the document x is the viewport x.
    expect(docXAtViewportX(flatGeometry, cam, vp, 1130, 222, -1340, 260, 212)).toBeCloseTo(222, 1);
    // Far row (viewport y 80, scale 0.46): the rule at x 222 is 1.9 times further from the middle in the document.
    const x = docXAtViewportX(receding, cam, vp, 1080, 222, -1340, 260, 212);
    expect(receding.project(x, 1080, 0, cam, vp).x).toBeCloseTo(222, 1);
    expect(x).toBeLessThan(222);
    expect(docXAtViewportX(receding, cam, vp, 1080, 222, 100, 260, 212)).toBe(212);
  });

  it('magnification is the projected px per document px across and down, and never below the floor', () => {
    expect(scaleAt(flatGeometry, cam, vp, 260, 1200)).toEqual({ sx: 1, sy: 1 });
    const s = scaleAt(receding, cam, vp, 260, 1080);
    expect(s.sx).toBeCloseTo(0.4 + 0.6 * (80 / 800), 2);
    expect(s.sy).toBeCloseTo(1, 5);
    const flatOut: Geometry = { ...flatGeometry, project: () => ({ x: 0, y: 0, depth: 0, scale: 0, visible: false }) };
    expect(scaleAt(flatOut, cam, vp, 1, 1)).toEqual({ sx: 0.2, sy: 0.2 });
  });

  it('draws marks that are round in the viewport: the radius is divided by the magnification', () => {
    expect(circlePath(100, 100, 4, 0.5, 1)).toBe('M96 100a4 2 0 1 0 8 0a4 2 0 1 0 -8 0');
  });
});

describe('tileSlots', () => {
  it('covers the span with tiles of TILE_H and never a negative row', () => {
    expect(tileSlots(1100, 1500)).toEqual([4, 5]);
    expect(tileSlots(1100, 1100)).toEqual([4]);
    expect(tileSlots(-50, 100)[0]).toBe(0);
    expect(TILE_H).toBe(256);
  });
});

describe('the family on a page', () => {
  let open: FlyoverHandle | null = null;
  afterEach(() => {
    open?.stop();
    open = null;
    setPageOverride(null);
  });

  async function settle(w: World, frames = 5): Promise<void> {
    for (let i = 0; i < frames; i += 1) {
      await Promise.resolve();
      await Promise.resolve();
      w.advance(16);
      w.frame(0);
    }
  }

  function start(opts: { width?: number; link?: boolean; rtl?: boolean } = {}) {
    const w = createWorld();
    const width = opts.width ?? 1280;
    w.fakeWin.innerWidth = width;
    w.doc.documentElement.rect = { x: 0, y: 0, w: width, h: 800 };
    if (opts.rtl) w.doc.documentElement.setAttribute('dir', 'rtl');
    const { column } = w.shell();
    column.rect = { x: 260, y: 0, w: 640, h: 1500 };
    const stations = [300, 700, 1100].map((y) =>
      w.el('h2', { class: 'spine-station' }, { x: 260, y, w: 640, h: 30 }, [`station ${y}`]),
    );
    const rows = [0, 1, 2, 3].map((i) =>
      w.el('article', { class: 'spine-item' }, { x: 260, y: i * 360, w: 640, h: 340 }, [`row ${i}`]),
    );
    column.append(
      w.el('div', { 'data-flyover-surface': 'feed' }, { x: 260, y: 0, w: 640, h: 1500 }, [...rows, ...stations]),
    );
    const family = createJourney({
      dock: () => box(30, 700, 94, 764),
      viewport: () => ({ w: width, h: 800 }),
      sidebar: () => ({ link: opts.link === false ? null : box(24, 112, 120, 134), rule: opts.rtl ? 1058 : 222 }),
    });
    const handle = startFlyover({
      labels: {},
      deps: {
        transitions: false,
        win: w.win,
        doc: w.doc as unknown as Document,
        probe: w.probe,
        geometry: flatGeometry,
        families: { journey: () => Promise.resolve({ family }) },
        resolve: () => ({ on: true, reason: null }),
      },
    });
    if (!handle) throw new Error('no handle');
    open = handle;
    return { w, handle };
  }

  const tilesOf = (w: World): FakeElement[] =>
    (w.doc.querySelector('[data-fly-layer="margin"]')?.children ?? []).filter((c) =>
      c.className.includes('fly-journey'),
    );

  it('draws the fan in the margin layer on a desktop: the dot, the lines and a ring at each station', async () => {
    const { w } = start();
    await settle(w);
    const tiles = tilesOf(w).filter((t) => t.style.getPropertyValue('display') !== 'none');
    expect(tiles.length).toBeGreaterThan(0);
    const tile = tiles[0] as FakeElement;
    const dot = tile.querySelector('.fly-journey-dot');
    expect(Number(dot?.getAttribute('rx'))).toBe(DOT_D / 2);
    // The dot is level with the sidebar word's middle (123) and on the sidebar's rule (222), on the flat sheet.
    expect(Number(dot?.getAttribute('cx'))).toBe(222);
    expect(Number(dot?.getAttribute('cy'))).toBeCloseTo(123, 0);
    const d = tile
      .querySelectorAll('path')
      .map((p) => p.getAttribute('d') ?? '')
      .join('');
    // Rings at the strip's edge (260) for every station in the window.
    for (const y of [300, 700]) expect(d).toContain(circlePath(260, y, RING_D));
    // Hairlines in the engine's ink tokens, never a literal.
    expect(tile.querySelector('.fly-journey-line')?.getAttribute('stroke')).toBeTruthy();
    expect(w.doc.querySelector('[data-fly-layer="margin"]')?.getAttribute('aria-hidden')).toBe('true');
  });

  it("mirrors in a right-to-left page: the dot on the lane's outer edge at the right of the strip, rings at the strip", async () => {
    const { w } = start({ rtl: true });
    await settle(w);
    const tile = tilesOf(w).find((t) => t.style.getPropertyValue('display') !== 'none') as FakeElement;
    const dot = tile.querySelector('.fly-journey-dot');
    // The strip is [260, 900]; the sidebar is on the right, its rule at 1058 (flat), the rings on the strip's right edge.
    expect(Number(dot?.getAttribute('cx'))).toBe(1058);
    const d = tile
      .querySelectorAll('path')
      .map((p) => p.getAttribute('d') ?? '')
      .join('');
    expect(d).toContain(circlePath(900, 700, RING_D));
  });

  it('draws nothing on a phone or when no section is current, and removes its tiles on stop', async () => {
    const phone = start({ width: 390 });
    await settle(phone.w);
    expect(tilesOf(phone.w).filter((t) => t.style.getPropertyValue('display') !== 'none')).toHaveLength(0);
    phone.handle.stop();
    open = null;

    const none = start({ link: false });
    await settle(none.w);
    expect(tilesOf(none.w).filter((t) => t.style.getPropertyValue('display') !== 'none')).toHaveLength(0);
    none.handle.stop();
    open = null;
    expect(none.w.doc.querySelector('[data-fly-layer]')).toBeNull();
  });
});
