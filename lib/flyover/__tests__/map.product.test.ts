/**
 * The map at the top and the exponential plot (Sprint 16, 15, FR-2): hubs are the kinds of item the rows print, a ring's
 * radius grows with the count, nodes 01–11 are tied to the first eleven rows in order, a picture is the row's own and
 * is dropped under the data saver, hubs and items are pulled like the station graphs' dots, and a phone has none.
 */
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  HEAD_STEPS,
  MAP_MAX_HUBS,
  MAP_MAX_ITEMS,
  MAP_PRIORITY,
  PLOT_PRIORITY,
  RING_MAX,
  RING_MIN,
  driftOf,
  family,
  groupKinds,
  layoutMap,
  probeRow,
  ringRadius,
  tiePoints,
  type ProbeEl,
  type RowFacts,
} from '../families/map';
import {
  PLOT_BASES,
  PLOT_NODES,
  PLOT_X_MAX,
  numeral,
  pathOf,
  plotCurve,
  plotNodes,
  thumbnailsAllowed,
  tieRows,
} from '../families/graph-math';
import type { HitRegion, Plane } from '../types';
import { FakeElement } from './fake-dom';
import { desktop, fakeContext, frame, phoneVp, row } from './marks-fake';

afterEach(() => {
  family.unmount();
  vi.unstubAllGlobals();
});

const facts = (id: number, kind: string, thumb: string | null = null, y = id * 100): RowFacts => ({
  id,
  y,
  x: 300,
  w: 600,
  h: 90,
  kind,
  thumb,
});

describe('hubs from kinds', () => {
  it('makes one hub per kind, the most numerous first, ties by first appearance', () => {
    const rows = [
      facts(1, 'Rmhark'),
      facts(2, 'News'),
      facts(3, 'Rmhark'),
      facts(4, 'Blog'),
      facts(5, 'News'),
      facts(6, 'Rmhark'),
    ];
    const hubs = groupKinds(rows);
    expect(hubs.map((h) => [h.label, h.count])).toEqual([
      ['Rmhark', 3],
      ['News', 2],
      ['Blog', 1],
    ]);
    expect(hubs[0]?.items.map((i) => i.id)).toEqual([1, 3, 6]);
  });

  it('keeps the true count while drawing at most the budget of hubs and items', () => {
    const kinds = ['A', 'B', 'C', 'D', 'E', 'F', 'G'];
    const rows = Array.from({ length: 70 }, (_v, i) => facts(i + 1, kinds[i % kinds.length] as string));
    const hubs = groupKinds(rows);
    expect(hubs).toHaveLength(MAP_MAX_HUBS);
    expect(hubs.every((h) => h.count === 10)).toBe(true);
    expect(hubs.reduce((n, h) => n + h.items.length, 0)).toBeLessThanOrEqual(MAP_MAX_ITEMS);
    expect(groupKinds([])).toEqual([]);
  });

  it('reads a kind from the row as the row prints it, and a picture from its own image', () => {
    const probe = (o: {
      author?: boolean;
      heading?: boolean;
      kicker?: string;
      imgs?: Array<{ src: string; avatar?: boolean }>;
    }): ProbeEl => {
      const el = (text: string | null): ProbeEl =>
        ({
          textContent: text,
          querySelector: () => null,
          querySelectorAll: () => [],
          getAttribute: () => null,
        }) as ProbeEl;
      return {
        textContent: null,
        getAttribute: () => null,
        querySelector(sel: string) {
          if (sel.includes('author-name')) return o.author ? el('Ada') : null;
          if (sel === 'h3') return o.heading ? el('A title') : null;
          if (sel === 'span.t-meta') return o.kicker ? el(o.kicker) : null;
          return null;
        },
        querySelectorAll() {
          return (o.imgs ?? []).map(
            (i) =>
              ({
                ...el(null),
                currentSrc: i.src,
                getAttribute: (n: string) => (n === 'src' ? i.src : null),
                closest: () => (i.avatar ? {} : null),
              }) as ProbeEl,
          );
        },
      } as ProbeEl;
    };
    expect(probeRow(probe({ author: true }), 'Rmhark')).toEqual({ kind: 'Rmhark', thumb: null });
    expect(probeRow(probe({ heading: true, kicker: 'Blog' }), 'Rmhark')).toEqual({ kind: 'Blog', thumb: null });
    expect(probeRow(probe({ heading: true }), 'Rmhark')).toBeNull();
    expect(probeRow(probe({}), 'Rmhark')).toBeNull();
    // The first picture that is not a person's avatar, by the address the row loaded; never an inline image.
    expect(
      probeRow(
        probe({
          author: true,
          imgs: [{ src: '/a.jpg', avatar: true }, { src: 'data:image/png;base64,AA' }, { src: '/p-400.webp' }],
        }),
        'Rmhark',
      ),
    ).toEqual({ kind: 'Rmhark', thumb: '/p-400.webp' });
  });
});

describe('rings and layout', () => {
  it('grows a ring with the count, between its bounds', () => {
    expect(ringRadius(0)).toBe(RING_MIN);
    expect(ringRadius(1)).toBeLessThan(ringRadius(4));
    expect(ringRadius(4)).toBeLessThan(ringRadius(16));
    expect(ringRadius(100000)).toBe(RING_MAX);
    for (let n = 0; n < 60; n += 1) expect(ringRadius(n + 1)).toBeGreaterThanOrEqual(ringRadius(n));
  });

  it('puts one hub in the middle and several around it, rings clear of each other and inside the box', () => {
    const rows = Array.from({ length: 30 }, (_v, i) => facts(i + 1, ['A', 'B', 'C', 'D', 'E'][i % 5] as string));
    const hubs = groupKinds(rows);
    const lone = layoutMap([hubs[0]!], 250, 220);
    expect(lone.hubs[0]?.x).toBeCloseTo(125);
    const layout = layoutMap(hubs, 250, 220);
    expect(layout.hubs).toHaveLength(5);
    for (const a of layout.hubs) {
      expect(a.x - a.ring).toBeGreaterThanOrEqual(0);
      expect(a.x + a.ring).toBeLessThanOrEqual(250);
      expect(a.y - a.ring).toBeGreaterThanOrEqual(0);
      expect(a.y + a.ring).toBeLessThanOrEqual(220);
      for (const it of a.items) expect(Math.hypot(it.dx, it.dy)).toBeLessThanOrEqual(a.ring);
      for (const b of layout.hubs) {
        if (a === b) continue;
        expect(Math.hypot(a.x - b.x, a.y - b.y)).toBeGreaterThan(a.ring + b.ring - 1);
      }
    }
    expect(layoutMap(hubs, 250, 220)).toEqual(layout);
  });

  it('drifts a hub a few pixels on the ambient clock, each on its own phase', () => {
    expect(driftOf(0, 3)).toEqual(driftOf(0, 3));
    expect(driftOf(0, 3)).not.toEqual(driftOf(1, 3));
    for (let t = 0; t < 30; t += 0.7) expect(Math.hypot(driftOf(2, t).x, driftOf(2, t).y)).toBeLessThanOrEqual(5);
  });
});

describe('the exponential plot', () => {
  it('draws 2ˣ, eˣ and 3ˣ from the same corner, the steepest ending at the top', () => {
    expect(PLOT_BASES.map((b) => b.id)).toEqual(['2', 'e', '3']);
    const [two, e, three] = PLOT_BASES.map((b) => plotCurve(b.base, 200, 160));
    expect(two![0]).toEqual({ x: 0, y: 160 - 160 / 27 });
    expect(three!.at(-1)!.y).toBeCloseTo(0);
    expect(e!.at(-1)!.y).toBeGreaterThan(three!.at(-1)!.y);
    expect(two!.at(-1)!.y).toBeGreaterThan(e!.at(-1)!.y);
    expect(PLOT_X_MAX).toBe(3);
    expect(pathOf(e!).startsWith('M0 ')).toBe(true);
  });

  it('puts the eleven nodes on eˣ, left to right, each higher than the last', () => {
    const nodes = plotNodes(200, 160);
    expect(nodes).toHaveLength(PLOT_NODES);
    for (let i = 1; i < nodes.length; i += 1) {
      expect(nodes[i]!.x).toBeGreaterThan(nodes[i - 1]!.x);
      expect(nodes[i]!.y).toBeLessThan(nodes[i - 1]!.y);
    }
    const curve = plotCurve(Math.E, 200, 160, 3000);
    for (const n of nodes) {
      const near = curve.reduce((best, p) => Math.min(best, Math.hypot(p.x - n.x, p.y - n.y)), Infinity);
      expect(near).toBeLessThan(0.5);
    }
  });

  it('numbers them 01–11 in the page numerals', () => {
    expect(numeral(1, String)).toBe('01');
    expect(numeral(9, String)).toBe('09');
    expect(numeral(11, String)).toBe('11');
    const arabic = new Intl.NumberFormat('ar-EG').format;
    expect(numeral(3, arabic)).toBe(`${arabic(0)}${arabic(3)}`);
  });

  it('ties the nodes to the first eleven rows in page order, whatever order the planes come in', () => {
    const rows = Array.from({ length: 15 }, (_v, i) => ({ id: i, y: 1500 - i * 100, x: 300, w: 600, h: 90 }));
    const tied = tieRows(rows);
    expect(tied).toHaveLength(11);
    expect(tied.map((t) => t.row.id)).toEqual([14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4]);
    expect(tied.map((t) => t.node)).toEqual([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
    expect(tieRows(rows.slice(0, 4))).toHaveLength(4);
  });

  it('ends each tie at the row edge on the plot side, never over its text', () => {
    const rows = [{ id: 1, y: 100, x: 300, w: 600, h: 90 }];
    expect(tiePoints(rows, 'left')[0]).toEqual({ node: 0, x: 298, y: 114 });
    expect(tiePoints(rows, 'right')[0]).toEqual({ node: 0, x: 902, y: 114 });
  });
});

describe('pictures', () => {
  it('are never drawn under the data saver', () => {
    expect(thumbnailsAllowed(undefined)).toBe(true);
    expect(thumbnailsAllowed({})).toBe(true);
    expect(thumbnailsAllowed({ connection: { saveData: false } })).toBe(true);
    expect(thumbnailsAllowed({ connection: { saveData: true } })).toBe(false);
  });
});

// ── The family ──────────────────────────────────────────────────────────────────────────────────────────────────────

function cardRow(id: number, y: number, o: { kind?: string; author?: string; img?: string }): Plane {
  const el = (text: string | null) => ({
    textContent: text,
    querySelector: () => null,
    querySelectorAll: () => [],
    getAttribute: () => null,
  });
  const dom = {
    querySelector(sel: string) {
      if (sel.includes('author-name')) return o.author ? el(o.author) : null;
      if (sel === 'h3') return o.kind ? el('Title') : null;
      if (sel === 'span.t-meta') return o.kind ? el(o.kind) : null;
      return null;
    },
    querySelectorAll() {
      return o.img
        ? [
            {
              ...el(null),
              currentSrc: o.img,
              getAttribute: (n: string) => (n === 'src' ? o.img! : null),
              closest: () => null,
            },
          ]
        : [];
    },
  };
  return { ...row(id, y, o.author ?? 'Title'), el: dom as unknown as HTMLElement };
}

function mountMap(rows: Plane[], vp = desktop) {
  const made = fakeContext({ labels: { 'graphs-map-title': 'On this page', 'graphs-kind-rmhark': 'Rmhark' } });
  const regions: HitRegion[] = [];
  const shared = new Map<string, unknown>();
  (made.ctx.hit as { add: (r: HitRegion) => () => void }).add = (r) => {
    regions.push(r);
    return () => regions.splice(regions.indexOf(r), 1);
  };
  (made.ctx as { share: (k: string, v: unknown) => void }).share = (k, v) => shared.set(k, v);
  family.mount(made.ctx);
  const f = frame({ vp, tier: 2, planes: rows, cam: { ...frame().cam, rise: 1 } });
  family.layout?.(f);
  return { ...made, regions, shared, f };
}

const page = (): Plane[] => [
  cardRow(1, 200, { author: 'Ada', img: '/p/one-400.webp' }),
  cardRow(2, 330, { author: 'Bo' }),
  cardRow(3, 460, { kind: 'News' }),
  cardRow(4, 590, { author: 'Cy' }),
  cardRow(5, 720, { kind: 'News', img: '/n/two.webp' }),
  cardRow(6, 850, { kind: 'Blog' }),
];

describe('the family', () => {
  it('draws a map and a plot beside it, each in a margin slot of its own', () => {
    const { made, shared, regions } = mountMap(page());
    expect(made.requests.map((r) => r.family)).toEqual(['map', 'map']);
    expect(made.requests[0]?.priority).toBeGreaterThan(made.requests[1]!.priority);
    // The map's ground and its lifted plane, the plot, and the ties under the sheet.
    expect(made.planes.map((p) => p.spec.layer).sort()).toEqual(['margin', 'margin', 'under', 'under']);
    const nodes = (shared.get('nodes') as { nodes: Array<{ kind: string }> }).nodes;
    expect(nodes.filter((n) => n.kind === 'hub')).toHaveLength(3);
    expect(nodes.filter((n) => n.kind === 'item')).toHaveLength(6);
    expect(regions).toHaveLength(9);
  });

  it('draws the map hubs as squares on stems over rings, and the title in the page language', () => {
    const { made } = mountMap(page());
    const top = made.planes.find((p) => p.spec.kind === 'div')!.svg as unknown as FakeElement;
    const overlay = top.querySelector('svg') as unknown as FakeElement;
    expect(overlay.querySelectorAll('.fly-mp-hub')).toHaveLength(3);
    expect(overlay.querySelectorAll('.fly-mp-stem')).toHaveLength(3);
    const title = overlay.querySelector('.fly-mp-title') as unknown as FakeElement & { textContent: string };
    expect(title.textContent).toBe('On this page');
    const ground = made.planes.find((p) => p.spec.layer === 'under' && p.spec.kind === 'svg')!
      .svg as unknown as FakeElement;
    expect(ground.querySelectorAll('.fly-gf-ring').length).toBeGreaterThanOrEqual(3);
  });

  it('shows the row own picture as a 20 x 14 card, lazily and with no alt text, and no other', () => {
    const { made } = mountMap(page());
    const top = made.planes.find((p) => p.spec.kind === 'div')!.svg as unknown as FakeElement;
    const imgs = top.querySelectorAll('img');
    expect(imgs.map((i) => i.getAttribute('src')).sort()).toEqual(['/n/two.webp', '/p/one-400.webp']);
    for (const img of imgs) {
      expect(img.getAttribute('loading')).toBe('lazy');
      expect(img.getAttribute('alt')).toBe('');
      expect(img.getAttribute('width')).toBe('20');
      expect(img.getAttribute('height')).toBe('14');
    }
  });

  it('draws no picture under the data saver, and no request is made for one', () => {
    vi.stubGlobal('navigator', { connection: { saveData: true } });
    const { made } = mountMap(page());
    const top = made.planes.find((p) => p.spec.kind === 'div')!.svg as unknown as FakeElement;
    expect(top.querySelectorAll('img')).toHaveLength(0);
  });

  it('ties the plot to the page first rows: eleven at most, none for a short page beyond its rows', () => {
    const { made } = mountMap(page());
    const ties = made.planes.find((p) => p.spec.layer === 'under' && p.svg.querySelector('.fly-pt-line'))!;
    const d = (ties.svg.querySelector('.fly-pt-line') as unknown as FakeElement).getAttribute('d') ?? '';
    expect(d.split('M').filter(Boolean)).toHaveLength(6);
    const plot = made.planes.find((p) => p.svg.querySelector('.fly-pl-node'))!.svg as unknown as FakeElement;
    expect(plot.querySelectorAll('.fly-pl-node')).toHaveLength(11);
    const nums = plot.querySelectorAll('.fly-pl-num').map((n) => (n as unknown as { textContent: string }).textContent);
    expect(nums).toEqual(['01', '02', '03', '04', '05', '06', '07', '08', '09', '10', '11']);
    const curves = plot
      .querySelectorAll('.fly-pl-name')
      .map((n) => (n as unknown as { textContent: string }).textContent);
    expect(curves).toEqual(['2ˣ', 'eˣ', '3ˣ']);
  });

  it('draws nothing on a phone, nor without room, nor for a page with no kinds', () => {
    expect(mountMap(page(), phoneVp).made.planes).toHaveLength(0);
    family.unmount();
    expect(mountMap([]).made.planes).toHaveLength(0);
    family.unmount();
    const made = fakeContext({ grant: () => null });
    family.mount(made.ctx);
    family.layout?.(frame({ vp: desktop, tier: 2, planes: page() }));
    expect(made.made.planes).toHaveLength(0);
  });

  it('pulls a hub and springs it back, and takes a click on an item to its row', () => {
    const scrollTo = vi.fn();
    vi.stubGlobal('window', { scrollTo });
    const { regions, f } = mountMap(page());
    family.frame(f);
    const press = (x: number, y: number): PointerEvent => ({ clientX: x, clientY: y }) as PointerEvent;
    const item = regions[regions.length - 1]!;
    item.onDown?.(press(0, 0));
    item.onUp?.(press(0, 0));
    expect(scrollTo).toHaveBeenCalledTimes(1);
    const hub = regions[0]!;
    hub.onDown?.(press(0, 0));
    hub.onMove?.(press(30, 10));
    expect(family.frame({ ...f, dt: 1 / 60 })).toBe(true);
    hub.onUp?.(press(30, 10));
    expect(scrollTo).toHaveBeenCalledTimes(1);
    let frames = 0;
    while (family.frame({ ...f, dt: 1 / 60, ambient: false }) && frames < 900) frames += 1;
    expect(frames).toBeLessThan(600);
  });

  it('drifts on the ambient ticks alone: the drift asks for no frame, and the clock is wanted only while it is drawn', () => {
    expect(family.ambient).toBe(false);
    const { made, f } = mountMap(page());
    expect(family.frame({ ...f, ambient: false })).toBe(false);
    expect(family.ambient).toBe(true);
    const top = made.planes.find((p) => p.spec.kind === 'div')!.svg as unknown as FakeElement;
    const hubs = () => top.querySelectorAll('.fly-mp-hub').map((h) => `${h.getAttribute('x')},${h.getAttribute('y')}`);
    const before = hubs();
    expect(family.frame({ ...f, ambient: true, time: 2 })).toBe(false);
    expect(hubs()).not.toEqual(before);
    family.unmount();
    expect(family.ambient).toBe(false);
  });

  it('seats the head in the margin column: the map first and the plot beside or under it, both on the end side', () => {
    const { made } = mountMap(page());
    const granted = made.slots.filter((s) => !s.released);
    expect(granted).toHaveLength(2);
    expect(granted.every((s) => s.side === 'end')).toBe(true);
    const [mapAsk, plotAsk] = made.requests.slice(-2);
    expect(mapAsk?.priority).toBe(MAP_PRIORITY);
    expect(plotAsk?.priority).toBe(PLOT_PRIORITY);
    expect(plotAsk!.y).toBeGreaterThanOrEqual(mapAsk!.y);
    expect(HEAD_STEPS[0]).toBe(0);
  });

  it('walks down the head past a refused row, and keeps no slot it tried and refused', () => {
    // The margin refuses the head's first two rows (the margin column's lists, say).
    const made = fakeContext({
      grant: (req) => (req.y < 100 + 160 ? null : { side: 'end', rect: { x: 900, y: req.y, w: req.w, h: req.h } }),
    });
    family.mount(made.ctx);
    family.layout?.(frame({ vp: desktop, tier: 2, planes: page(), cam: { ...frame().cam, rise: 1 } }));
    const kept = made.made.slots.filter((s) => !s.released);
    expect(kept).toHaveLength(2);
    for (const s of kept) expect(s.rect.y).toBeGreaterThanOrEqual(260);
  });

  it('removes everything it made on unmount', () => {
    const { made, regions, shared } = mountMap(page());
    family.unmount();
    expect(made.planes.every((p) => p.removed)).toBe(true);
    expect(made.slots.every((s) => s.released)).toBe(true);
    expect(regions).toHaveLength(0);
    expect(shared.get('nodes')).toBeUndefined();
  });
});
