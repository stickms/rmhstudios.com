/**
 * The rulers (Sprint 16, 08, FR-1): tick and reading positions, a band's name in place of a reading, the phone's spacing
 * and the locale's digits, and the family's lifecycle against a synthetic margin.
 */
import { afterEach, describe, expect, it, vi } from 'vitest';
import { RULER_STEP } from '../constants';
import {
  CHUNK,
  chunkWindow,
  family,
  rulerMarks,
  rulerShape,
  RULER_W,
  RULER_BAND_MAX_W,
  rulerWidth,
  RULER_W_PHONE,
  PHONE_LABEL_W,
} from '../families/rulers';
import type { Band } from '../types';
import { createGuard } from '../families/mark-guard';
import type { FakeDocument } from './fake-dom';
import { defaultGrant, desktop, fakeContext, frame, phoneVp } from './marks-fake';

const plain = (n: number): string => String(n);
const base = { stripTop: 100, bands: [] as Band[], phone: false, number: plain, topLabel: 'Top' };
const band = (start: number, label: string): Band => ({ id: label, start, end: start + 1000, label, tone: 0 });

afterEach(() => family.unmount());

describe('ticks and readings', () => {
  it('draws a tick every 50 px and a reading every RULER_STEP from the surface top', () => {
    expect(CHUNK).toBe(RULER_STEP / 2);
    const m0 = rulerMarks({ ...base, index: 0 });
    expect(m0.ticks.map((t) => t.y)).toEqual([0, 50, 100, 150, 200]);
    expect(m0.texts).toEqual([{ y: 0, text: 'Top', kind: 'num' }]);
    const m1 = rulerMarks({ ...base, index: 1 });
    expect(m1.texts).toEqual([]);
    const m2 = rulerMarks({ ...base, index: 2 });
    expect(m2.texts).toEqual([{ y: 0, text: '500', kind: 'num' }]);
    // The scale is named once, on the first reading.
    expect(rulerMarks({ ...base, index: 2, unit: 'px' }).texts[0]?.text).toBe('500 px');
    expect(rulerMarks({ ...base, index: 4, unit: 'px' }).texts[0]?.text).toBe('1000');
    // The reading's tick is the long one.
    expect(m2.ticks[0]?.len).toBeGreaterThan(m2.ticks[1]?.len ?? 99);
  });

  it('reads the number through the page formatter (locale digits)', () => {
    const arabic = new Intl.NumberFormat('ar-EG').format;
    const m = rulerMarks({ ...base, index: 6, number: arabic });
    expect(m.texts[0]?.text).toBe(arabic(1500));
    expect(m.texts[0]?.text).not.toBe('1500');
  });

  it("puts a band's name at its start, in place of a reading that is nearby", () => {
    const m = rulerMarks({ ...base, index: 2, bands: [band(100 + 2 * CHUNK + 6, 'Today')] });
    expect(m.texts).toEqual([{ y: 6, text: 'Today', kind: 'band' }]);
    expect(m.ticks.filter((t) => t.y === 0)).toHaveLength(0);
    // A band elsewhere in the chunk leaves the reading.
    const far = rulerMarks({ ...base, index: 2, bands: [band(100 + 2 * CHUNK + 120, 'Earlier')] });
    expect(far.texts.map((t) => t.text)).toEqual(['500', 'Earlier']);
    // A band in another chunk is not drawn here.
    expect(rulerMarks({ ...base, index: 3, bands: [band(100 + 2 * CHUNK, 'Today')] }).texts).toEqual([]);
  });

  it('on a phone reads every 1000 px, ticks only otherwise', () => {
    const readings = [0, 1, 2, 3, 4, 5, 6, 7, 8].map(
      (i) => rulerMarks({ ...base, phone: true, index: i }).texts.length,
    );
    expect(readings).toEqual([1, 0, 0, 0, 1, 0, 0, 0, 1]);
    expect(rulerMarks({ ...base, phone: true, index: 2 }).ticks).toHaveLength(5);
  });
});

describe('the window', () => {
  it('covers the planes window, clamped to the column', () => {
    expect(chunkWindow(100, 5000, 0, 800)).toEqual({ first: 0, last: 5 });
    expect(chunkWindow(100, 5000, 3000, 800)).toEqual({ first: 2, last: 17 });
    expect(chunkWindow(100, 100, 0, 800)).toBeNull();
  });
});

describe('shapes', () => {
  it('mirrors by lane: ticks grow from the edge against the strip, numerals stay left to right', () => {
    const marks = rulerMarks({ ...base, index: 2 });
    const left = rulerShape(marks, 'left', RULER_W, false);
    const right = rulerShape(marks, 'right', RULER_W, false);
    expect(left.path.startsWith(`M${RULER_W} 0h-`)).toBe(true);
    expect(right.path.startsWith('M0 0h')).toBe(true);
    expect(left.texts[0]).toMatchObject({ anchor: 'end', dir: 'ltr', rotate: false });
    expect(right.texts[0]).toMatchObject({ anchor: 'start', dir: 'ltr' });
  });

  it("gives a band's name its own direction", () => {
    const marks = rulerMarks({ ...base, index: 2, bands: [band(100 + 2 * CHUNK + 100, 'اليوم')] });
    const shape = rulerShape(marks, 'right', RULER_W, false);
    const name = shape.texts.find((t) => t.kind === 'band');
    expect(name?.dir).toBe('rtl');
    expect(name?.anchor).toBe('end');
  });

  it("grows a phone's ticks inward from the slot's outer edge, away from the text the edge band reaches", () => {
    const marks = rulerMarks({ ...base, phone: true, index: 1 });
    // Ticks only: the plane is the slot; a left lane's ticks start at x 0 and grow right, a right lane's at w and grow left.
    expect(rulerShape(marks, 'left', RULER_W_PHONE, true, false).path.startsWith('M0 0h4')).toBe(true);
    expect(rulerShape(marks, 'right', RULER_W_PHONE, true, false).path.startsWith(`M${RULER_W_PHONE} 0h-4`)).toBe(true);
    // With the label strip outside it, the ticks start at the slot's outer edge inside the plane, not the plane's.
    const left = rulerShape(marks, 'left', RULER_W_PHONE + PHONE_LABEL_W, true, true, CHUNK, PHONE_LABEL_W);
    expect(left.path.startsWith(`M${PHONE_LABEL_W} 0h4`)).toBe(true);
    // Every tick ends at least 6 px short of the slot's inner edge (the 24 px edge band minus the 18 px slot).
    const ends = [...left.path.matchAll(/M([\d.]+) [\d.]+h(-?[\d.]+)/g)].map((m) => Number(m[1]) + Number(m[2]));
    expect(Math.max(...ends)).toBeLessThanOrEqual(PHONE_LABEL_W + RULER_W_PHONE - 6);
  });

  it('sets a phone reading along the gutter and drops what does not fit', () => {
    const marks = rulerMarks({ ...base, phone: true, index: 0 });
    const shape = rulerShape(marks, 'left', RULER_W_PHONE + PHONE_LABEL_W, true);
    expect(shape.texts[0]).toMatchObject({ rotate: true, x: 3 });
    // The labels' strip is outside the ticks: without it a phone's ruler is ticks only.
    expect(rulerShape(marks, 'left', RULER_W_PHONE, true, false).texts).toEqual([]);
    const right = rulerShape(marks, 'right', RULER_W_PHONE + PHONE_LABEL_W, true);
    expect(right.texts[0]?.x).toBeGreaterThan(RULER_W_PHONE);
    // Desktop: a numeral wider than the lane is not drawn rather than cut.
    const wide = rulerShape({ ticks: [], texts: [{ y: 0, text: '1,234,567', kind: 'num' }] }, 'left', 40, false);
    expect(wide.texts).toEqual([]);
  });
});

describe('the family', () => {
  it('makes a plane per chunk and side from the margin, released and removed on unmount', () => {
    const { ctx, made } = fakeContext();
    family.mount(ctx);
    family.frame(frame());
    const win = chunkWindow(100, 5000, 0, 800);
    const n = ((win?.last ?? 0) - (win?.first ?? 0) + 1) * 2;
    expect(made.planes).toHaveLength(n);
    expect(made.requests.every((r) => r.family === 'rulers' && r.w === RULER_W && r.priority === 90)).toBe(true);
    expect(new Set(made.requests.map((r) => r.side))).toEqual(new Set(['start', 'end']));
    expect(made.planes[0]?.spec.layer).toBe('margin');
    // Settled: another frame asks for nothing and makes nothing.
    family.frame(frame());
    expect(made.requests).toHaveLength(n);
    expect(made.planes).toHaveLength(n);
    family.unmount();
    expect(made.planes.every((p) => p.removed)).toBe(true);
    expect(made.slots.every((s) => s.released)).toBe(true);
  });

  it('draws nothing where the margin has no room', () => {
    const { ctx, made } = fakeContext({ grant: () => null });
    family.mount(ctx);
    family.frame(frame());
    expect(made.planes).toHaveLength(0);
  });

  it('releases the chunks that leave the window and keeps the rest', () => {
    const { ctx, made } = fakeContext();
    family.mount(ctx);
    family.frame(frame());
    const before = made.planes.length;
    family.frame(frame({ vp: { ...desktop, scrollY: 4000 } }));
    const gone = made.planes.filter((p) => p.removed).length;
    expect(gone).toBeGreaterThan(0);
    expect(made.planes.length).toBeGreaterThan(before);
    expect(made.slots.filter((s) => s.released)).toHaveLength(gone);
  });

  it("writes the page's digits and the band's name into the plane", () => {
    const { ctx, made } = fakeContext({ format: (n) => new Intl.NumberFormat('ar-EG').format(n) });
    family.mount(ctx);
    family.frame(frame({ vp: { ...desktop, scrollY: 1000 }, bands: [band(1500, 'Today')] }));
    const text = made.planes.map((p) => p.svg.textContent).join('|');
    expect(text).toContain(new Intl.NumberFormat('ar-EG').format(1000));
    expect(text).toContain('Today');
  });

  it("asks for room for a band's whole name on desktop, and again when a band arrives", () => {
    const { ctx, made } = fakeContext();
    family.mount(ctx);
    family.frame(frame());
    expect(made.requests.every((r) => r.w === RULER_W)).toBe(true);
    const bands = [band(100 + 2 * CHUNK, 'Earlier this week')];
    family.layout?.(frame({ bands }));
    family.frame(frame({ bands }));
    const wide = made.requests.filter((r) => r.w > RULER_W);
    // Both sides of the chunk that carries the band, and only those.
    expect(wide).toHaveLength(2);
    expect(wide.every((r) => r.y === 100 + 2 * CHUNK && r.w <= RULER_BAND_MAX_W)).toBe(true);
    const named = made.planes.map((p) => p.svg.textContent).filter((t) => t.includes('Earlier this week'));
    expect(named).toHaveLength(2);
    expect(rulerWidth(0, 100, bands, true)).toBe(RULER_W_PHONE);
  });

  it('gives a phone its labels a strip of their own beside the ticks, only where there is a label', () => {
    const { ctx, made } = fakeContext();
    family.mount(ctx);
    family.frame(
      frame({ vp: phoneVp, strip: { left: 18, right: 372, top: 0, bottom: 4000 }, bands: [band(130, 'Today')] }),
    );
    // The label strips are the asks one priority under the rulers' (the strip is as wide as the ruler's own lane).
    const labelAsks = made.requests.filter((q) => q.priority === 89);
    // The first chunk (0, a reading and a band) carries labels, per side; chunk 1 (250) does not; chunk 4 (1000) does.
    expect(labelAsks.length).toBeGreaterThan(0);
    expect(labelAsks.every((q) => q.w === PHONE_LABEL_W && q.minW === PHONE_LABEL_W)).toBe(true);
    const tops = new Set(labelAsks.map((q) => q.y));
    expect(tops.has(0)).toBe(true);
    expect(tops.has(250)).toBe(false);
  });

  it('asks a phone for a gutter-wide ruler', () => {
    const { ctx, made } = fakeContext({
      grant: (req) => ({ ...(defaultGrant(req) as { side: 'start'; rect: never }) }),
    });
    family.mount(ctx);
    family.frame(frame({ vp: phoneVp, strip: { left: 18, right: 372, top: 0, bottom: 4000 } }));
    expect(made.requests[0]?.w).toBe(RULER_W_PHONE);
  });
});

describe('chrome on the screen (P-7)', () => {
  const sidebar = (doc: FakeDocument, rect: { x: number; y: number; w: number; h: number }): void => {
    const el = doc.createElement('aside');
    el.className = 'site-sidebar';
    el.rect = rect;
    doc.body.appendChild(el);
  };

  it('a tall box closes its x-range at every height; a short one only its own rows; sampled in the read phase', () => {
    const { ctx, doc } = fakeContext();
    sidebar(doc, { x: 15, y: 0, w: 220, h: 700 });
    const guard = createGuard(ctx, doc);
    expect(guard.blocked('a', frame(), { x: 100, y: 500, w: 50, h: 250 })).toBe(false); // nothing sampled yet
    guard.sample(800);
    expect(guard.count()).toBe(1);
    expect(guard.blocked('a', frame(), { x: 100, y: 500, w: 50, h: 250 })).toBe(true);
    expect(guard.blocked('b', frame(), { x: 244, y: 500, w: 50, h: 250 })).toBe(false);
    // The same rect, once the page has scrolled, is asked again.
    expect(guard.blocked('b', frame({ vp: { ...desktop, scrollY: 1000 } }), { x: 100, y: 1500, w: 50, h: 250 })).toBe(
      true,
    );
    guard.forget('a');
  });

  it('on request a rect that leaves the viewport is blocked too', () => {
    const { ctx, doc } = fakeContext();
    const guard = createGuard(ctx, doc);
    expect(guard.blocked('a', frame(), { x: -20, y: 100, w: 30, h: 100 })).toBe(false);
    expect(guard.blocked('b', frame(), { x: -20, y: 100, w: 30, h: 100 }, true)).toBe(true);
    expect(guard.blocked('c', frame(), { x: 10, y: 100, w: 30, h: 100 }, true)).toBe(false);
    expect(guard.blocked('d', frame(), { x: 1270, y: 100, w: 30, h: 100 }, true)).toBe(true);
  });

  it('a short box (the globe, the pill) only closes the rows it covers', () => {
    const { ctx, doc } = fakeContext();
    const el = doc.createElement('div');
    el.className = 'globe-nav__dock';
    el.rect = { x: 1100, y: 700, w: 100, h: 80 };
    doc.body.appendChild(el);
    const guard = createGuard(ctx, doc);
    guard.sample(800);
    expect(guard.blocked('a', frame(), { x: 1090, y: 650, w: 100, h: 100 })).toBe(true);
    expect(guard.blocked('b', frame(), { x: 1090, y: 100, w: 100, h: 100 })).toBe(false);
  });

  it("the margin column's lists are chrome too, every one of them", () => {
    const { ctx, doc } = fakeContext();
    for (const y of [80, 300]) {
      const el = doc.createElement('section');
      el.className = 'site-margin__group';
      el.rect = { x: 960, y, w: 270, h: 180 };
      doc.body.appendChild(el);
    }
    const guard = createGuard(ctx, doc);
    guard.sample(800);
    expect(guard.count()).toBe(2);
    expect(guard.blocked('a', frame(), { x: 1080, y: 100, w: 20, h: 20 })).toBe(true);
    expect(guard.blocked('b', frame(), { x: 1080, y: 400, w: 20, h: 20 })).toBe(true);
    expect(guard.blocked('c', frame(), { x: 1080, y: 600, w: 20, h: 20 })).toBe(false);
  });

  it('a box that scrolls with the page is kept in document px; a pinned one stays on the screen', () => {
    const { ctx, doc } = fakeContext();
    const list = doc.createElement('section');
    list.className = 'site-margin__group';
    list.rect = { x: 960, y: 100, w: 270, h: 100 };
    doc.body.appendChild(list);
    const dock = doc.createElement('div');
    dock.className = 'site-margin__dock';
    dock.rect = { x: 960, y: 600, w: 270, h: 150 };
    doc.body.appendChild(dock);
    const position = new Map<unknown, string>([[dock, 'sticky']]);
    const view = { scrollY: 0, getComputedStyle: (el: unknown) => ({ position: position.get(el) ?? 'static' }) };
    const guard = createGuard(ctx, Object.assign(doc, { defaultView: view }));
    guard.sample(800);
    const at = (scrollY: number): ReturnType<typeof frame> => frame({ vp: { ...desktop, scrollY } });
    // Scrolled 300 px: the list has gone up with the page, the dock has not moved.
    expect(guard.blocked('a', at(300), { x: 1080, y: 300 + 120, w: 20, h: 20 })).toBe(false);
    expect(guard.blocked('b', at(300), { x: 1080, y: 120, w: 20, h: 20 })).toBe(true);
    expect(guard.blocked('c', at(300), { x: 1080, y: 300 + 650, w: 20, h: 20 })).toBe(true);
  });

  it('a ruler chunk that would reach under the sidebar is not drawn, and is when the sidebar is not there', () => {
    const open = fakeContext({ grant: (q) => ({ side: 'start', rect: { x: 100, y: q.y, w: q.w, h: q.h } }) });
    family.mount(open.ctx);
    family.frame(frame());
    expect(open.made.planes.length).toBeGreaterThan(0);
    family.unmount();
    const { ctx, made, doc } = fakeContext({
      grant: (q) => ({ side: 'start', rect: { x: 100, y: q.y, w: q.w, h: q.h } }),
    });
    sidebar(doc, { x: 15, y: 0, w: 220, h: 3700 });
    vi.stubGlobal('document', doc);
    try {
      family.mount(ctx);
      family.layout?.(frame());
      family.frame(frame());
      // Asked for room (the lane had it in document x), drew nothing: every chunk lies under the sidebar on screen.
      expect(made.requests.length).toBeGreaterThan(0);
      expect(made.planes).toHaveLength(0);
    } finally {
      vi.unstubAllGlobals();
    }
  });
});
