/**
 * Plane discovery (FR-5; plan §The plane model): the partition over synthetic trees, coverage, windowing, bands from
 * stations, plane meta, the re-measure throttle, and the faces that are written and taken back.
 */
import { describe, expect, it } from 'vitest';
import { PLANE_MAX_H, REMEASURE_BUSY_MS, REMEASURE_IDLE_MS, WINDOW_ABOVE, WINDOW_BELOW } from '../constants';
import { flatGeometry } from '../geometry';
import { coverageOk, coverageRatio, createPlaneSet, kindOf, partition, remeasureDelay } from '../planes';
import { StyleSaver } from '../styles';
import type { Viewport } from '../types';
import { asHTML, createWorld, type FakeElement } from './fake-dom';

const H = 800;
const vp = (scrollY = 0): Viewport => ({ w: 1280, h: H, dpr: 1, scrollY, coarse: false, rtl: false, phone: false });

describe('the partition', () => {
  it('makes a plane of each spine row and station, in order, with the station kind', () => {
    const w = createWorld();
    const items = [
      w.el('div', { class: 'spine-station' }, { y: 0, w: 640, h: 30 }),
      w.el('article', { class: 'spine-item' }, { y: 30, w: 640, h: 120 }),
      w.el('article', { class: 'spine-item' }, { y: 150, w: 640, h: 500 }),
    ];
    const spine = w.el('div', { class: 'spine' }, { y: 0, w: 640, h: 650 }, items);
    const col = w.el('div', {}, { x: 260, y: 0, w: 640, h: 650 }, [spine]);
    const part = partition(asHTML(col), H, w.probe);
    expect(part.planes.map((p) => p.kind)).toEqual(['station', 'row', 'row']);
    expect(part.planes.map((p) => p.rect.y)).toEqual([0, 30, 150]);
    // The 500 px row is under 0.6 H = 480? No: a spine row is a plane whatever its height.
    expect(500).toBeGreaterThan(PLANE_MAX_H * H);
  });

  it('descends a tall container and makes planes of its short children', () => {
    const w = createWorld();
    const kids = [0, 1, 2].map((i) => w.el('div', {}, { y: i * 300, w: 640, h: 280 }, ['x']));
    const tall = w.el('section', {}, { y: 0, w: 640, h: 900 }, kids);
    const col = w.el('div', {}, { x: 260, y: 0, w: 640, h: 900 }, [tall]);
    const part = partition(asHTML(col), H, w.probe);
    expect(part.planes).toHaveLength(3);
    expect(part.planes.every((p) => p.el !== (tall as unknown as HTMLElement))).toBe(true);
  });

  it('makes a plane of an element no taller than PLANE_MAX_H viewport heights, without looking inside', () => {
    const w = createWorld();
    const inner = w.el('div', {}, { y: 0, w: 640, h: 100 });
    const short = w.el('section', {}, { y: 0, w: 640, h: PLANE_MAX_H * H }, [inner]);
    const col = w.el('div', {}, { w: 640, h: 480 }, [short]);
    const part = partition(asHTML(col), H, w.probe);
    expect(part.planes).toHaveLength(1);
    expect(part.planes[0]?.el).toBe(short as unknown as HTMLElement);
  });

  it('never poses or descends data-fly="none" and records its box as flat', () => {
    const w = createWorld();
    const hidden = w.el('div', { 'data-fly': 'none' }, { y: 0, w: 640, h: 200 }, [
      w.el('div', { class: 'spine-item' }, { y: 0, w: 640, h: 100 }),
    ]);
    const row = w.el('div', { class: 'spine-item' }, { y: 200, w: 640, h: 100 });
    const col = w.el('div', {}, { w: 640, h: 300 }, [hidden, row]);
    const part = partition(asHTML(col), H, w.probe);
    expect(part.planes).toHaveLength(1);
    expect(part.flat).toEqual([{ x: 0, y: 0, w: 640, h: 200 }]);
  });

  it('keeps a tall block with inline text of its own as one plane (it cannot be split)', () => {
    const w = createWorld();
    const prose = w.el('div', {}, { y: 0, w: 640, h: 1500 }, [
      'A long paragraph.',
      w.el('div', {}, { y: 0, w: 640, h: 100 }),
    ]);
    const col = w.el('div', {}, { w: 640, h: 1500 }, [prose]);
    const part = partition(asHTML(col), H, w.probe);
    expect(part.planes).toHaveLength(1);
    expect(part.planes[0]?.rect.h).toBe(1500);
  });

  it('descends a wrapper that carries a transform the engine did not write, even when it is a spine item', () => {
    const w = createWorld();
    const row = w.el('div', { class: 'spine-item' }, { y: 40, w: 640, h: 90 });
    const wrapper = w.el('div', { class: 'spine-item' }, { y: 0, w: 640, h: 90 }, [row]);
    wrapper.foreign = true;
    const col = w.el('div', {}, { w: 640, h: 200 }, [wrapper]);
    const part = partition(asHTML(col), H, w.probe);
    expect(part.planes.map((p) => p.el)).toEqual([row as unknown as HTMLElement]);
  });

  it('skips an element whose painted box is empty or clipped away (sr-only, a spacer, a sentinel)', () => {
    const w = createWorld();
    const sentinel = w.el('div', { class: 'spine-item' }, { y: 0, w: 640, h: 0 });
    const srOnly = w.el('span', {}, { y: 0, w: 0, h: 0 }, ['Skip']);
    const row = w.el('div', { class: 'spine-item' }, { y: 0, w: 640, h: 90 });
    const col = w.el('div', {}, { w: 640, h: 90 }, [sentinel, srOnly, row]);
    const part = partition(asHTML(col), H, w.probe);
    expect(part.planes.map((p) => p.el)).toEqual([row as unknown as HTMLElement]);
  });

  it('looks through display: contents', () => {
    const w = createWorld();
    const row = w.el('div', { class: 'spine-item' }, { y: 0, w: 640, h: 90 });
    const wrap = w.el('div', {}, { w: 0, h: 0 }, [row]);
    wrap.contents = true;
    const col = w.el('div', {}, { w: 640, h: 90 }, [wrap]);
    expect(partition(asHTML(col), H, w.probe).planes).toHaveLength(1);
  });

  it('names kinds: data-fly, station, title, heading, spine item, tablist wrapper', () => {
    const w = createWorld();
    const k = (tag: string, attrs: Record<string, string>, kids: FakeElement[] = []) =>
      kindOf(asHTML(w.el(tag, attrs, {}, kids)));
    expect(k('div', { 'data-fly': 'feature' })).toBe('feature');
    expect(k('div', { 'data-fly': '' })).toBe('row');
    expect(k('div', { class: 'spine-station' })).toBe('station');
    expect(k('header', { 'data-slot': 'page-header' })).toBe('title');
    expect(k('h1', {})).toBe('title');
    expect(k('h2', {})).toBe('heading');
    expect(k('article', { class: 'spine-item' })).toBe('row');
    expect(k('div', {}, [w.el('div', { role: 'tablist' })])).toBe('row');
    expect(k('div', {})).toBeNull();
  });

  it('reports a descended container that paints itself, except the spine line (V-19)', () => {
    const w = createWorld();
    const card = w.el('div', {}, { w: 640, h: 90 });
    const rows = [w.el('div', {}, { y: 0, w: 640, h: 90 }, ['a']), card];
    const boxed = w.el('section', {}, { y: 0, w: 640, h: 2000 }, rows);
    boxed.paintsList = ['border'];
    const spine = w.el('div', { class: 'spine' }, { y: 0, w: 640, h: 2000 }, [
      w.el('div', {}, { w: 640, h: 90 }, ['b']),
    ]);
    spine.paintsList = ['::before'];
    const col = w.el('div', {}, { w: 640, h: 4000 }, [boxed, spine]);
    const part = partition(asHTML(col), H, w.probe);
    expect(part.paints).toHaveLength(1);
    expect(part.paints[0]?.reasons).toEqual(['border']);
  });
});

describe('coverage', () => {
  it('is the share of the column the planes and the deliberately flat boxes account for', () => {
    const w = createWorld();
    const rows = Array.from({ length: 9 }, (_, i) =>
      w.el('div', { class: 'spine-item' }, { y: i * 100, w: 640, h: 100 }),
    );
    const col = w.el('div', {}, { w: 640, h: 1000 }, rows);
    const part = partition(asHTML(col), H, w.probe);
    const strip = { left: 260, right: 900, top: 0, bottom: 1000 };
    expect(coverageRatio(part, strip)).toBeCloseTo(0.9);
    expect(coverageOk(part, strip, H)).toBe(true);
  });

  it('fails a tall column that yields no plane and no flat box, but not an empty short one, nor a windowed list that renders a few rows', () => {
    const w = createWorld();
    const strip = { left: 0, right: 640, top: 0, bottom: 4000 };
    const unseen = w.el('div', {}, { w: 640, h: 0 });
    const empty = partition(asHTML(w.el('div', {}, { w: 640, h: 4000 }, [unseen])), H, w.probe);
    expect(empty.planes).toHaveLength(0);
    expect(coverageOk(empty, strip, H)).toBe(false);
    expect(coverageOk({ planes: [], flat: [], paints: [] }, { left: 0, right: 640, top: 0, bottom: 300 }, H)).toBe(
      true,
    );

    const one = w.el('div', { class: 'spine-item' }, { y: 0, w: 640, h: 100 });
    const windowed = partition(asHTML(w.el('div', {}, { w: 640, h: 4000 }, [one])), H, w.probe);
    expect(coverageOk(windowed, strip, H)).toBe(true);
    expect(coverageRatio(windowed, strip)).toBeCloseTo(0.025);
  });
});

describe('the throttle (REF-N03)', () => {
  it('re-measures at once when the last pass is long past, and no sooner than REMEASURE_BUSY_MS after it while changes keep coming', () => {
    expect(remeasureDelay(10_000, 0)).toBe(0);
    expect(remeasureDelay(10_000, 10_000 - REMEASURE_IDLE_MS)).toBe(0);
    expect(remeasureDelay(10_000, 10_000 - 30)).toBe(REMEASURE_BUSY_MS - 30);
    expect(remeasureDelay(10_000, 10_000 - REMEASURE_BUSY_MS)).toBe(0);
    expect(remeasureDelay(10_000, 10_000)).toBe(REMEASURE_BUSY_MS);
  });
});

describe('the plane set', () => {
  function build(
    rows: Array<{ y: number; h: number; attrs?: Record<string, string>; kids?: Array<FakeElement | string> }>,
  ) {
    const w = createWorld();
    const els = rows.map((r) =>
      w.el('article', { class: 'spine-item', ...r.attrs }, { x: 260, y: r.y, w: 640, h: r.h }, r.kids),
    );
    const col = w.el('div', { 'data-slot': 'site-main-column' }, { x: 260, y: 0, w: 640, h: 8000 }, els);
    const saver = new StyleSaver();
    const set = createPlaneSet({
      win: w.win,
      doc: w.doc as unknown as Document,
      saver,
      probe: w.probe,
      column: () => asHTML(col),
      bandSource: () => undefined,
      onError: (e) => {
        throw e;
      },
    });
    return { w, els, col, set, saver };
  }

  it('windows the planes to WINDOW_ABOVE and WINDOW_BELOW viewport heights around the scroll position', () => {
    const rows = Array.from({ length: 40 }, (_, i) => ({ y: i * 300, h: 280 }));
    const { set } = build(rows);
    set.measure(vp(4000));
    const inside = set.inWindow(vp(4000));
    const lo = 4000 - WINDOW_ABOVE * H;
    const hi = 4000 + WINDOW_BELOW * H;
    expect(inside.length).toBeGreaterThan(10);
    for (const p of inside) {
      expect(p.rect.y + p.rect.h).toBeGreaterThanOrEqual(lo);
      expect(p.rect.y).toBeLessThanOrEqual(hi);
    }
    expect(set.planes.length - inside.length).toBeGreaterThan(5);
  });

  it('poses what is in the window with a face, content-visibility and a matrix, and takes it all back when a plane leaves', () => {
    const rows = [
      { y: 0, h: 200 },
      { y: 6000, h: 200 },
    ];
    const { w, els, set, saver } = build(rows);
    const first = els[0] as FakeElement;
    first.style.setProperty('opacity', '0.5'); // the page's own inline style must survive
    const before = first.outerHTML;
    set.measure(vp(0));
    set.pose(set.inWindow(vp(0)), flatGeometry, flatGeometry.camera(vp(0), 1), vp(0));
    expect(first.style.getPropertyValue('transform')).toContain('matrix3d');
    expect(first.style.getPropertyValue('content-visibility')).toBe('visible');
    expect(first.style.getPropertyValue('transform-origin')).toBe('0 0');
    expect(first.getAttribute('data-fly-face')).toBe('0');
    expect((els[1] as FakeElement).hasAttribute('data-fly-face')).toBe(false);

    set.pose([], flatGeometry, flatGeometry.camera(vp(5000), 1), vp(5000));
    expect(first.outerHTML).toBe(before);
    set.releaseAll();
    saver.restoreAll();
    expect(first.outerHTML).toBe(before);
    expect(first.getAttribute('style')).toBe('opacity: 0.5;');
    void w;
  });

  it('derives bands from stations, alternating the tone, and puts each plane in its band', () => {
    const w = createWorld();
    const mk = (cls: string, y: number, h: number, text: string) =>
      w.el('div', { class: cls }, { x: 260, y, w: 640, h }, [text]);
    const kids = [
      mk('spine-station', 0, 30, 'Today'),
      mk('spine-item', 30, 200, 'a'),
      mk('spine-item', 230, 200, 'b'),
      mk('spine-station', 430, 30, 'Yesterday'),
      mk('spine-item', 460, 200, 'c'),
    ];
    const col = w.el('div', { 'data-slot': 'site-main-column' }, { x: 260, y: 0, w: 640, h: 700 }, kids);
    const set = createPlaneSet({
      win: w.win,
      doc: w.doc as unknown as Document,
      saver: new StyleSaver(),
      probe: w.probe,
      column: () => asHTML(col),
      bandSource: () => undefined,
      onError: (e) => {
        throw e;
      },
    });
    set.measure(vp(0));
    expect(set.bands.map((b) => [b.label, b.tone, b.start, b.end])).toEqual([
      ['Today', 0, 0, 430],
      ['Yesterday', 1, 430, 700],
    ]);
    expect(set.planes.map((p) => p.band)).toEqual([0, 0, 0, 1, 1]);
    set.pose(set.inWindow(vp(0)), flatGeometry, flatGeometry.camera(vp(0), 1), vp(0));
    expect(kids.map((k) => k.getAttribute('data-fly-face'))).toEqual(['0', '0', '0', '1', '1']);
  });

  it('adds derived bands from a surface kind source and [data-fly-band] markers', () => {
    const w = createWorld();
    const marker = w.el('div', { class: 'spine-item', 'data-fly-band': 'Earlier' }, { x: 260, y: 300, w: 640, h: 100 });
    const col = w.el('div', { 'data-slot': 'site-main-column' }, { x: 260, y: 0, w: 640, h: 500 }, [
      w.el('div', { class: 'spine-item' }, { x: 260, y: 0, w: 640, h: 100 }),
      marker,
    ]);
    const set = createPlaneSet({
      win: w.win,
      doc: w.doc as unknown as Document,
      saver: new StyleSaver(),
      probe: w.probe,
      column: () => asHTML(col),
      bandSource: () => (planes) => [{ id: 'derived', start: 0, end: planes.length * 100, label: 'Recent', tone: 1 }],
      onError: (e) => {
        throw e;
      },
    });
    set.measure(vp(0));
    expect(set.bands.map((b) => b.label)).toEqual(['Recent', 'Earlier']);
  });

  it('reads meta: the label from the author or heading, the first <time>, and whether the row is a link', () => {
    const w = createWorld();
    const row = w.el('article', { class: 'spine-item' }, { x: 260, y: 0, w: 640, h: 120 }, [
      w.el('span', { 'data-slot': 'author-name' }, {}, ['Wren   Calloway']),
      w.el('time', { datetime: '2026-12-01T10:00:00Z' }, {}, ['1h']),
      w.el('time', { datetime: '2020-01-01T00:00:00Z' }),
      w.el('a', { href: '/u/wren' }, {}, ['link']),
    ]);
    const plain = w.el('article', { class: 'spine-item' }, { x: 260, y: 130, w: 640, h: 120 }, ['no author']);
    const col = w.el('div', { 'data-slot': 'site-main-column' }, { x: 260, y: 0, w: 640, h: 300 }, [row, plain]);
    const set = createPlaneSet({
      win: w.win,
      doc: w.doc as unknown as Document,
      saver: new StyleSaver(),
      probe: w.probe,
      column: () => asHTML(col),
      bandSource: () => undefined,
      onError: (e) => {
        throw e;
      },
    });
    set.measure(vp(0));
    expect(set.planes[0]?.meta).toEqual({
      label: 'Wren Calloway',
      time: Date.parse('2026-12-01T10:00:00Z'),
      interactive: true,
    });
    expect(set.planes[1]?.meta).toEqual({ interactive: false });
  });

  it("reads a row's data-fly-time when it shows no <time> (24), and prefers a <time> of its own", () => {
    const w = createWorld();
    const hinted = w.el('li', { 'data-fly-time': '2026-11-28T10:00:00.000Z' }, { x: 260, y: 0, w: 640, h: 80 }, [
      'a save',
    ]);
    const both = w.el('li', { 'data-fly-time': '2020-01-01T00:00:00.000Z' }, { x: 260, y: 90, w: 640, h: 80 }, [
      w.el('time', { datetime: '2026-12-01T10:00:00Z' }, {}, ['1h']),
    ]);
    const junk = w.el('li', { 'data-fly-time': 'not a date' }, { x: 260, y: 180, w: 640, h: 80 }, ['junk']);
    const col = w.el('ul', { 'data-slot': 'site-main-column' }, { x: 260, y: 0, w: 640, h: 300 }, [hinted, both, junk]);
    const set = createPlaneSet({
      win: w.win,
      doc: w.doc as unknown as Document,
      saver: new StyleSaver(),
      probe: w.probe,
      column: () => asHTML(col),
      bandSource: () => undefined,
      onError: (e) => {
        throw e;
      },
    });
    set.measure(vp(0));
    expect(set.planes.map((p) => p.meta.time)).toEqual([
      Date.parse('2026-11-28T10:00:00.000Z'),
      Date.parse('2026-12-01T10:00:00Z'),
      undefined,
    ]);
  });

  it("keeps a plane's identity and pose across a re-measure and drops one that left the page", () => {
    const { set, els } = build([
      { y: 0, h: 200 },
      { y: 300, h: 200 },
    ]);
    set.measure(vp(0));
    const [a, b] = set.planes;
    if (!a || !b) throw new Error('two planes');
    a.pose.lift = 9;
    (els[1] as FakeElement).remove();
    set.measure(vp(0));
    expect(set.planes).toHaveLength(1);
    expect(set.planes[0]).toBe(a);
    expect(a.pose.lift).toBe(9);
  });

  it('runs queued measure callbacks inside the read phase with every pose cleared (V-5)', () => {
    const { w, els, set } = build([{ y: 0, h: 200 }]);
    set.measure(vp(0));
    set.pose(set.inWindow(vp(0)), flatGeometry, flatGeometry.camera(vp(0), 1), vp(0));
    const el = els[0] as FakeElement;
    expect(el.style.getPropertyValue('transform')).toContain('matrix3d');
    const seen: string[] = [];
    set.queue(() => seen.push(el.style.getPropertyValue('transform')));
    expect(set.hasQueued()).toBe(true);
    set.runQueued();
    expect(seen).toEqual(['']);
    expect(set.hasQueued()).toBe(false);
    void w;
  });
});
