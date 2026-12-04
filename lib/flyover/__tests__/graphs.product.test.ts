/**
 * The station graphs (Sprint 16, 15, FR-1, FR-3, FR-5, FR-6): authors per band (distinct, capped), the seeded packing is
 * stable, a spring settles, a kick is bounded, the trails travel the hairlines, a click is told from a drag, a click
 * takes the reader to the author's first post, and a name is drawn with the direction of its own first strong
 * character (V-14).
 */
import { afterEach, describe, expect, it, vi } from 'vitest';
import { DRAG_SLOP, GRAPH_KICK } from '../constants';
import { GRAPH_BOX, GRAPH_FLOAT, GRAPH_MIN_W, dotHomes, family, graphAsks, hubLabel } from '../families/graphs';
import {
  MAX_AUTHORS,
  authorOf,
  MAX_GRAPHS,
  TRAILS,
  clampPull,
  distinctAuthors,
  hash32,
  isDrag,
  kickReach,
  kickSpring,
  liftedCover,
  localJacobian,
  mayReseat,
  newSpring,
  onBothSides,
  packDots,
  refine,
  pullRegion,
  RESEAT_PX,
  seat,
  seeded,
  solveLocal,
  springSettled,
  springStep,
  stationsInWindow,
  stemOffset,
  trailAt,
  trailPlan,
  type AuthorRow,
} from '../families/graph-math';
import type { Band, FamilyContext, HitRegion, MarginRequest, Plane } from '../types';
import { FakeElement } from './fake-dom';
import { desktop, fakeContext, frame, phoneVp, row } from './marks-fake';

afterEach(() => {
  family.unmount();
  vi.unstubAllGlobals();
});

const ar = (id: number, band: number, label: string | undefined, y = id * 100, authored = true): AuthorRow => ({
  id,
  band,
  label,
  authored,
  y,
});

describe('authors per band', () => {
  it('names each author once, in the order they first appear, with the first row they posted', () => {
    const rows = [ar(1, 0, 'Ada'), ar(2, 0, 'Bo'), ar(3, 0, 'Ada'), ar(4, 1, 'Cy'), ar(5, 0, 'Di')];
    expect(distinctAuthors(rows, 0)).toEqual([
      { name: 'Ada', rowId: 1 },
      { name: 'Bo', rowId: 2 },
      { name: 'Di', rowId: 5 },
    ]);
    expect(distinctAuthors(rows, 1)).toEqual([{ name: 'Cy', rowId: 4 }]);
  });

  it('skips rows that are not a person, or have no name, and caps at twelve', () => {
    const rows = [ar(1, 0, 'Card', 10, false), ar(2, 0, undefined), ar(3, 0, '')];
    expect(distinctAuthors(rows, 0)).toEqual([]);
    const many = Array.from({ length: 30 }, (_v, i) => ar(i + 1, 0, `Author ${i}`));
    expect(distinctAuthors(many, 0)).toHaveLength(MAX_AUTHORS);
    expect(MAX_AUTHORS).toBe(12);
  });

  it('shows at most three stations, the nearest the middle of the viewport, in page order', () => {
    const bands = [0, 400, 800, 1200, 1600].map((start) => ({ start }));
    const picked = stationsInWindow(bands, -100, 2000, 850);
    expect(picked).toHaveLength(MAX_GRAPHS);
    expect(picked.map((b) => b.start)).toEqual([400, 800, 1200]);
    expect(stationsInWindow(bands, 500, 900, 850).map((b) => b.start)).toEqual([800]);
  });
});

describe('who wrote a row', () => {
  const dom = (text: string | null) => ({
    querySelector: (sel: string) => (text === null ? null : sel.includes('author-name') ? { textContent: text } : null),
  });
  it('reads the name the row prints, collapsing white space, and nothing for a card', () => {
    expect(authorOf(dom('  Ada \n Lovelace '))).toBe('Ada Lovelace');
    expect(authorOf(dom(null))).toBeNull();
    expect(authorOf(dom('   '))).toBeNull();
  });
  it('finds the name by the row marker only, never by a class or tag (the feed row carries data-slot="author-name")', () => {
    const asked: string[] = [];
    authorOf({ querySelector: (sel) => (asked.push(sel), null) });
    expect(asked).toEqual(["[data-slot='author-name'], [data-fly-label]"]);
  });
});

describe('where a drawn dot is', () => {
  const box = { getBoundingClientRect: () => ({ left: 98, top: 118, width: 6, height: 6 }) as DOMRect };
  it('is the projection until the pointer is near, then the element own box', () => {
    expect(refine({ x: 100, y: 120 }, undefined, box)).toEqual({ x: 100, y: 120 });
    expect(refine({ x: 100, y: 120 }, { x: 400, y: 400 }, box)).toEqual({ x: 100, y: 120 });
    expect(refine({ x: 90, y: 110 }, { x: 95, y: 115 }, box)).toEqual({ x: 101, y: 121 });
    expect(refine({ x: 90, y: 110 }, { x: 95, y: 115 }, null)).toEqual({ x: 90, y: 110 });
  });
});

describe('the seeded packing', () => {
  it('is the same for one seed and differs for another', () => {
    const a = packDots(9, hash32('today#0'), 60);
    expect(packDots(9, hash32('today#0'), 60)).toEqual(a);
    expect(packDots(9, hash32('earlier#0'), 60)).not.toEqual(a);
    const rand = seeded(7);
    const again = seeded(7);
    expect([rand(), rand()]).toEqual([again(), again()]);
  });

  it('keeps every dot inside the disc, apart from each other, and out of the avoided region', () => {
    const pts = packDots(12, 42, 60, (p) => Math.abs(p.x) < 30 && p.y > 0 && p.y < 28);
    for (const p of pts) {
      expect(Math.hypot(p.x, p.y)).toBeLessThanOrEqual(60);
      expect(Math.abs(p.x) < 30 && p.y > 0 && p.y < 28).toBe(false);
    }
    for (let i = 0; i < pts.length; i += 1) {
      for (let k = i + 1; k < pts.length; k += 1) {
        expect(Math.hypot(pts[i]!.x - pts[k]!.x, pts[i]!.y - pts[k]!.y)).toBeGreaterThan(4);
      }
    }
  });

  it('puts the dots of a station where the hub and its label are not', () => {
    const homes = dotHomes(10, 'today#0', 70, 80);
    expect(homes).toHaveLength(10);
    for (const h of homes) expect(Math.hypot(h.x, h.y)).toBeGreaterThan(8);
  });
});

describe('the spring', () => {
  it('settles after a pull, on its own, at rest', () => {
    const s = newSpring();
    s.x = 24;
    s.y = -12;
    let t = 0;
    while (!springSettled(s) && t < 5) {
      springStep(s, 0, 0, 1 / 60);
      t += 1 / 60;
    }
    expect(springSettled(s)).toBe(true);
    expect(t).toBeLessThan(2.5);
  });

  it('is the same at 30, 60 and 144 frames a second', () => {
    const run = (fps: number): number => {
      const s = newSpring();
      s.x = 20;
      for (let i = 0; i < fps * 0.5; i += 1) springStep(s, 0, 0, 1 / fps);
      return s.x;
    };
    expect(Math.abs(run(30) - run(144))).toBeLessThan(0.2);
    expect(Math.abs(run(60) - run(144))).toBeLessThan(0.1);
  });

  it('bounds a hover kick: it carries a node a few pixels and no more', () => {
    const s = newSpring();
    kickSpring(s, 1, 0, GRAPH_KICK);
    let peak = 0;
    for (let i = 0; i < 240; i += 1) {
      springStep(s, 0, 0, 1 / 120);
      peak = Math.max(peak, Math.abs(s.x));
    }
    expect(peak).toBeGreaterThan(2);
    expect(peak).toBeLessThanOrEqual(kickReach(GRAPH_KICK) + 0.05);
    expect(peak).toBeLessThan(8);
    expect(kickReach(GRAPH_KICK)).toBeGreaterThan(kickReach(GRAPH_KICK / 2));
  });

  it('holds a pull inside the graph', () => {
    const to = clampPull(500, 0, 60);
    expect(Math.hypot(to.x, to.y)).toBeLessThanOrEqual(60 * 1.1 + 1e-9);
    expect(clampPull(3, 4, 60)).toEqual({ x: 3, y: 4 });
  });
});

describe('the trails', () => {
  it('run from the node to the hub and start over', () => {
    const from = { x: 100, y: 0 };
    const hub = { x: 0, y: 0 };
    expect(trailAt(from, hub, 0, 0)).toEqual(from);
    const mid = trailAt(from, hub, 0, 0.5);
    expect(mid.x).toBeCloseTo(50);
    const later = trailAt(from, hub, 1, 0.9);
    expect(later.x).toBeGreaterThanOrEqual(0);
    expect(later.x).toBeLessThanOrEqual(100);
    expect(trailAt(from, hub, 1 / 0.22, 0)).toEqual(from);
  });

  it('are four to a graph, each on its own node and phase, the same every visit', () => {
    const plan = trailPlan(9, hash32('today#0'));
    expect(plan).toHaveLength(TRAILS);
    expect(new Set(plan.map((p) => p.node)).size).toBe(TRAILS);
    expect(trailPlan(9, hash32('today#0'))).toEqual(plan);
    expect(trailPlan(2, 1)).toHaveLength(2);
    expect(trailPlan(0, 1)).toEqual([]);
  });
});

describe('click versus drag', () => {
  const press = (x: number, y: number): PointerEvent => ({ clientX: x, clientY: y }) as PointerEvent;
  const make = (): { region: HitRegion; spring: ReturnType<typeof newSpring>; clicks: number[]; drag: boolean[] } => {
    const spring = newSpring();
    const clicks: number[] = [];
    const drag: boolean[] = [];
    const region = pullRegion({
      id: 'g',
      spring,
      screen: () => ({ x: 100, y: 100 }),
      jacobian: () => ({ a: 1, b: 0, c: 0, d: 1 }),
      radius: () => 9,
      reach: () => 60,
      onHover: () => undefined,
      onClick: () => clicks.push(1),
      wake: () => undefined,
      setDragging: (d) => drag.push(d),
    });
    return { region, spring, clicks, drag };
  };

  it('tells a click from a drag by the same slop the hit module swallows a click at', () => {
    expect(isDrag(DRAG_SLOP, 0)).toBe(false);
    expect(isDrag(DRAG_SLOP + 0.1, 0)).toBe(true);
    expect(isDrag(6, 6)).toBe(true);
  });

  it('a press and release in place is a click and pulls nothing', () => {
    const { region, spring, clicks } = make();
    expect(region.contains(103, 100)).toBe(true);
    expect(region.contains(130, 100)).toBe(false);
    expect(region.onDown?.(press(100, 100))).toBe(true);
    region.onMove?.(press(103, 101));
    region.onUp?.(press(103, 101));
    expect(clicks).toHaveLength(1);
    expect(spring.x).toBe(0);
  });

  it('a drag pulls the node, is not a click, and lets go to spring back', () => {
    const { region, spring, clicks, drag } = make();
    region.onDown?.(press(100, 100));
    region.onMove?.(press(130, 100));
    expect(spring.x).toBeCloseTo(30);
    region.onMove?.(press(900, 100));
    expect(Math.hypot(spring.x, spring.y)).toBeLessThanOrEqual(60 * 1.1 + 1e-9);
    region.onUp?.(press(900, 100));
    expect(clicks).toHaveLength(0);
    expect(drag).toEqual([true, false]);
    let t = 0;
    while (!springSettled(spring) && t < 5) {
      springStep(spring, 0, 0, 1 / 60);
      t += 1 / 60;
    }
    expect(Math.abs(spring.x)).toBeLessThan(0.05);
  });

  it('turns a screen pull into a plane pull through the local jacobian', () => {
    const flat = localJacobian((x, y) => ({ x, y: y * 0.5 }), 0, 0, 0);
    expect(solveLocal(flat, 10, 10)).toEqual({ x: 10, y: 20 });
    expect(solveLocal({ a: 0, b: 0, c: 0, d: 0 }, 5, 5)).toEqual({ x: 0, y: 0 });
    // A stem ends where the ground point under it is seen: here a lift moves a point up the screen by half of it.
    const lifted = stemOffset((x, y, lift) => ({ x, y: y - lift * 0.5 }), 10, 10, 40);
    expect(lifted.x).toBeCloseTo(0);
    expect(lifted.y).toBeCloseTo(20);
  });
});

// ── Room ────────────────────────────────────────────────────────────────────────────────────────────────────────────

describe('finding room (P-7; visible at 1280)', () => {
  const ask = (y: number, side: MarginRequest['side'] = 'either'): MarginRequest => ({
    family: 'graphs',
    side,
    y,
    h: 100,
    w: 100,
    priority: 60,
  });

  it('asks on the margin column side first, then the sidebar side, in the order given', () => {
    const sides = onBothSides([ask(10), ask(20)]).map((a) => `${a.side}@${a.y}`);
    expect(sides).toEqual(['end@10', 'end@20', 'start@10', 'start@20']);
  });

  it('takes the first room that keeps clear of chrome and gives every refused one back', () => {
    const made = fakeContext();
    const got = seat(made.ctx as FamilyContext, [ask(10, 'end'), ask(200, 'end'), ask(400, 'end')], (r) => r.y >= 200);
    expect(got?.ask.y).toBe(200);
    expect(made.made.slots.map((s) => s.released)).toEqual([true, false]);
    expect(made.made.requests).toHaveLength(2);
    expect(seat(made.ctx as FamilyContext, [ask(10, 'end')], () => false)).toBeNull();
  });

  it('looks again only once the page scrolled RESEAT_PX or chrome was sampled anew', () => {
    expect(mayReseat(null, 0, 0)).toBe(true);
    expect(mayReseat({ scrollY: 100, chrome: 3 }, 100 + RESEAT_PX - 1, 3)).toBe(false);
    expect(mayReseat({ scrollY: 100, chrome: 3 }, 100 + RESEAT_PX, 3)).toBe(true);
    expect(mayReseat({ scrollY: 100, chrome: 3 }, 100, 4)).toBe(true);
  });

  it('covers the rows a lifted drawing is seen over, and nothing more when it is not lifted', () => {
    // A lift moves a point up the screen by half of it: a 40 px lift is seen 20 rows up.
    const project = (x: number, y: number, lift: number) => ({ x, y: y - lift * 0.5 });
    const rect = { x: 900, y: 500, w: 150, h: 150 };
    const cover = liftedCover(project, rect, 40);
    expect(cover.y).toBeGreaterThanOrEqual(479);
    expect(cover.y).toBeLessThanOrEqual(480);
    expect(cover.y + cover.h).toBe(650);
    expect(liftedCover(project, rect, 0)).toEqual(rect);
    expect(liftedCover((x, y) => ({ x, y }), rect, 40)).toEqual(rect);
  });

  it('asks for a graph at the band start, then further down the band, each room tall enough for its lift', () => {
    const asks = graphAsks(1000, () => 30);
    expect(asks[0]).toMatchObject({ side: 'end', y: 970, h: GRAPH_BOX + 30, w: GRAPH_BOX });
    expect(asks.filter((a) => a.side === 'end').map((a) => a.y + a.h - a.w)).toEqual([
      1000,
      1000,
      1000 + GRAPH_BOX,
      1000 + GRAPH_BOX,
      1000 - GRAPH_BOX,
      1000 - GRAPH_BOX,
      1000 + 2 * GRAPH_BOX,
      1000 + 2 * GRAPH_BOX,
    ]);
    expect(asks.slice(8).every((a) => a.side === 'start')).toBe(true);
  });
});

// ── The family ──────────────────────────────────────────────────────────────────────────────────────────────────────

function authoredRow(id: number, y: number, name: string): Plane {
  const p = row(id, y, name);
  const el = { querySelector: (sel: string) => (sel.includes('author-name') ? { textContent: name } : null) };
  return { ...p, el: el as unknown as HTMLElement, band: 0 };
}

const band = (label: string): Band => ({ id: 'today', start: 100, end: 900, label, tone: 0 });

function mountGraphs(names: string[], vp = desktop, label = 'Today') {
  const made = fakeContext();
  const regions: HitRegion[] = [];
  const shared = new Map<string, unknown>();
  (made.ctx.hit as { add: (r: HitRegion) => () => void }).add = (r) => {
    regions.push(r);
    return () => regions.splice(regions.indexOf(r), 1);
  };
  (made.ctx as { share: (k: string, v: unknown) => void }).share = (k, v) => shared.set(k, v);
  family.mount(made.ctx);
  const planes = names.map((n, i) => authoredRow(i + 1, 140 + i * 130, n));
  const f = frame({ vp, tier: 2, planes, bands: [band(label)], cam: { ...frame().cam, rise: 1 } });
  family.layout?.(f);
  return { ...made, regions, shared, planes, f };
}

describe('the family', () => {
  it('hangs a graph over the band start: a hub, a dot per author, a footprint below, a margin slot asked for', () => {
    const { made, regions } = mountGraphs(['Ada', 'Bo', 'Ada', 'Cy']);
    expect(made.requests).toHaveLength(1);
    expect(made.requests[0]).toMatchObject({ family: 'graphs', side: 'end', y: 100, w: GRAPH_BOX, minW: GRAPH_MIN_W });
    expect(made.planes).toHaveLength(2);
    expect(made.planes.map((p) => p.spec.layer)).toEqual(['margin', 'under']);
    expect(made.planes[0]?.spec.billboard).toBe(true);
    expect(regions).toHaveLength(3);
    const svg = made.planes[0]?.svg as unknown as FakeElement;
    expect(svg.querySelectorAll('.fly-gr-dot')).toHaveLength(3);
    expect(svg.querySelectorAll('.fly-gr-line')).toHaveLength(3);
    expect(svg.querySelectorAll('.fly-gr-hub')).toHaveLength(1);
    expect(svg.querySelectorAll('.fly-gr-trail')).toHaveLength(3);
  });

  it('follows the window: a band start that scrolls into it gets its graph between two measures', () => {
    const made = fakeContext();
    family.mount(made.ctx);
    const planes = [authoredRow(1, 9100, 'Ada')];
    const far = { id: 'earlier', start: 9000, end: 9900, label: 'Earlier', tone: 0 as const };
    family.layout?.(frame({ vp: desktop, tier: 2, planes, bands: [far] }));
    expect(made.made.planes).toHaveLength(0);
    const near = frame({ vp: { ...desktop, scrollY: 8800 }, tier: 2, planes, bands: [far] });
    family.frame(near);
    expect(made.made.planes).toHaveLength(2);
    family.frame({ ...near, vp: { ...desktop, scrollY: 0 } });
    expect(made.made.planes.every((p) => p.removed)).toBe(true);
  });

  it('floats 0.08 of the viewport above the sheet, with the camera', () => {
    const { made, f } = mountGraphs(['Ada', 'Bo']);
    const lifts: number[] = [];
    const plane = made.planes[0]!;
    plane.setPose = (p) => lifts.push(p.lift ?? 0);
    family.frame(f);
    expect(lifts.at(-1)).toBeCloseTo(GRAPH_FLOAT * f.vp.h);
  });

  it('publishes its nodes, hub and authors, in document px on every layout', () => {
    const { shared } = mountGraphs(['Ada', 'Bo']);
    const nodes = (shared.get('nodes') as { nodes: Array<{ kind: string; x: number; y: number }> }).nodes;
    expect(nodes.filter((n) => n.kind === 'hub')).toHaveLength(1);
    expect(nodes.filter((n) => n.kind === 'author')).toHaveLength(2);
    for (const n of nodes) expect(n.y).toBeGreaterThanOrEqual(100);
    family.unmount();
    expect(shared.get('nodes')).toBeUndefined();
  });

  it('draws no graph where nobody posted, none without room, and none for a person-less band', () => {
    const none = mountGraphs([]);
    expect(none.made.planes).toHaveLength(0);
    family.unmount();
    const made = fakeContext({ grant: () => null });
    family.mount(made.ctx);
    family.layout?.(frame({ vp: desktop, tier: 2, planes: [authoredRow(1, 140, 'Ada')], bands: [band('Today')] }));
    expect(made.made.planes).toHaveLength(0);
  });

  it('a click without a drag scrolls to the author first post and focuses nothing; a drag does not', () => {
    const scrollTo = vi.fn();
    vi.stubGlobal('window', { scrollTo });
    const { regions, f } = mountGraphs(['Ada', 'Bo']);
    family.frame(f);
    const press = (x: number, y: number): PointerEvent => ({ clientX: x, clientY: y }) as PointerEvent;
    const second = regions[1]!;
    second.onDown?.(press(0, 0));
    second.onUp?.(press(0, 0));
    expect(scrollTo).toHaveBeenCalledTimes(1);
    const call = scrollTo.mock.calls[0]?.[0] as { top: number; behavior: string };
    // Row 2 sits at y 270, 120 high: its middle at the middle of the viewport.
    expect(call.top).toBeCloseTo(270 + 60 - f.vp.h / 2 < 0 ? 0 : 270 + 60 - f.vp.h / 2);
    expect(call.behavior).toBe('auto');
    second.onDown?.(press(0, 0));
    second.onMove?.(press(40, 0));
    second.onUp?.(press(40, 0));
    expect(scrollTo).toHaveBeenCalledTimes(1);
  });

  it('springs a dragged dot back on the physics channel and stops asking for frames once it rests', () => {
    const { regions, f } = mountGraphs(['Ada']);
    family.frame(f);
    const press = (x: number, y: number): PointerEvent => ({ clientX: x, clientY: y }) as PointerEvent;
    const dot = regions[0]!;
    dot.onDown?.(press(0, 0));
    dot.onMove?.(press(30, 0));
    expect(family.frame({ ...f, dt: 1 / 60 })).toBe(true);
    dot.onUp?.(press(30, 0));
    let asking = true;
    let frames = 0;
    while (asking && frames < 600) {
      asking = family.frame({ ...f, dt: 1 / 60 });
      frames += 1;
    }
    expect(asking).toBe(false);
    expect(frames).toBeLessThan(300);
  });

  it('moves the trails on the ambient ticks alone: no frame is asked for them, and none is wanted without a graph', () => {
    expect(family.ambient).toBe(false);
    const { made, f } = mountGraphs(['Ada', 'Bo']);
    expect(family.frame({ ...f, ambient: false })).toBe(false);
    expect(family.ambient).toBe(true);
    const svg = made.planes[0]!.svg as unknown as FakeElement;
    const trail = () =>
      svg.querySelectorAll('.fly-gr-trail').map((t) => `${t.getAttribute('cx')},${t.getAttribute('cy')}`);
    const before = trail();
    // An ambient tick moves the trails and asks for nothing more: the scheduler brings the next tick.
    expect(family.frame({ ...f, ambient: true, time: 1.3 })).toBe(false);
    expect(trail()).not.toEqual(before);
    const moved = trail();
    // Frozen clock (ambient off): nothing moves.
    expect(family.frame({ ...f, ambient: false, time: 1.3 })).toBe(false);
    expect(trail()).toEqual(moved);
    family.unmount();
    expect(family.ambient).toBe(false);
  });

  it('draws no graph on a phone, whose lanes are a gutter', () => {
    const { made } = mountGraphs(['Ada', 'Bo'], phoneVp);
    expect(made.planes).toHaveLength(0);
    expect(made.requests).toHaveLength(0);
  });

  it('draws a name with the direction of its own first strong character, on the right page and on the wrong one', () => {
    const rtlPage = { ...desktop, rtl: true };
    for (const [vp, name, want] of [
      [desktop, 'محمد', 'rtl'],
      [rtlPage, 'Ada Lovelace', 'ltr'],
      [rtlPage, '123 דוד', 'rtl'],
    ] as const) {
      const { made, regions, f } = mountGraphs([name], vp);
      regions[0]!.onHover?.(true);
      family.frame(f);
      const svg = made.planes[0]!.svg as unknown as FakeElement;
      const text = svg.querySelector('.fly-gr-tip')!.querySelectorAll('text')[0] as unknown as FakeElement & {
        textContent: string;
      };
      expect(text.getAttribute('direction')).toBe(want);
      expect(text.textContent).toBe(name);
      family.unmount();
    }
  });

  it('names the hub in the band label, cut to the graph and in its own direction', () => {
    const { made } = mountGraphs(['Ada'], desktop, 'اليوم');
    const svg = made.planes[0]!.svg as unknown as FakeElement;
    const name = svg.querySelector('.fly-gr-name') as unknown as FakeElement & { textContent: string };
    expect(name.getAttribute('direction')).toBe('rtl');
    expect(hubLabel('A very long section name indeed, longer than the graph is wide', 150).endsWith('…')).toBe(true);
  });

  it('removes everything it made on unmount', () => {
    const { made, regions } = mountGraphs(['Ada', 'Bo']);
    family.unmount();
    expect(made.planes.every((p) => p.removed)).toBe(true);
    expect(made.slots.every((s) => s.released)).toBe(true);
    expect(regions).toHaveLength(0);
  });
});
