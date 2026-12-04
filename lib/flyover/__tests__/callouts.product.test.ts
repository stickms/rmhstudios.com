/**
 * The callouts (Sprint 16, 08, FR-2): sides alternate down the column, a collision tries the other side then skips, the
 * same author fans from one label, a slot is released when its row leaves the window, a label is never a post's text,
 * and a name is drawn with the direction of its own first strong character (V-14).
 */
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  BLOCK_H,
  CALLOUT_W,
  LEADER_DEG,
  MAX_FAN,
  assignSides,
  calloutShape,
  family,
  groupRows,
  readingRows,
  requestFor,
  type CalloutRow,
  type Side,
} from '../families/callouts';
import { anchorFor, firstStrongDirection, fitText, relativeTime } from '../families/mark-text';
import { hintOpacity, family as hint } from '../families/scroll-hint';
import type { MarginRequest } from '../types';
import { defaultGrant, desktop, fakeContext, frame, phoneVp, row } from './marks-fake';

afterEach(() => {
  family.unmount();
  hint.unmount();
});

const r = (id: number, y: number, label: string): CalloutRow => ({ id, y, h: 120, x: 300, w: 600, label });

describe('grouping and sides', () => {
  it('fans consecutive posts by one author from one label, up to the cap', () => {
    const rows = [r(1, 0, 'Ada'), r(2, 130, 'Ada'), r(3, 260, 'Bo'), r(4, 390, 'Ada')];
    expect(groupRows(rows).map((g) => g.map((x) => x.id))).toEqual([[1, 2], [3], [4]]);
    const many = Array.from({ length: MAX_FAN + 2 }, (_v, i) => r(i, i * 130, 'Ada'));
    expect(groupRows(many).map((g) => g.length)).toEqual([MAX_FAN, 2]);
  });

  it('alternates sides and never flips one as the window slides', () => {
    const memory = new Map<number, Side>();
    const rows = [r(1, 0, 'A'), r(2, 130, 'B'), r(3, 260, 'C'), r(4, 390, 'D')];
    expect(assignSides(groupRows(rows), memory)).toEqual(['start', 'end', 'start', 'end']);
    // The first row slid out; the same rows keep their sides.
    expect(assignSides(groupRows(rows.slice(1)), memory)).toEqual(['end', 'start', 'end']);
    // A new row above the window lines up against its neighbour.
    expect(assignSides(groupRows([r(0, -130, 'Z'), ...rows.slice(1)]), memory)).toEqual([
      'start',
      'end',
      'start',
      'end',
    ]);
  });

  it('on a phone names the reading row and the next', () => {
    const rows = [r(1, 0, 'A'), r(2, 130, 'B'), r(3, 260, 'C'), r(4, 390, 'D')];
    expect(readingRows(rows, 300).map((x) => x.id)).toEqual([3, 4]);
    expect(readingRows(rows, 9999).map((x) => x.id)).toEqual([4]);
    expect(readingRows([], 0)).toEqual([]);
  });
});

describe('the drawing', () => {
  const ctxPlanes = [row(1, 200, 'Ada'), row(2, 340, 'Bo'), row(3, 480, 'Cy')];

  it('reserves a slot near each post, alternating sides, and draws one plane per post', () => {
    const { ctx, made } = fakeContext();
    family.mount(ctx);
    family.frame(frame({ planes: ctxPlanes }));
    expect(made.planes).toHaveLength(3);
    expect(made.requests.map((q) => q.side)).toEqual(['start', 'end', 'start']);
    expect(made.requests.every((q) => q.family === 'callouts' && q.w === CALLOUT_W && q.h === BLOCK_H)).toBe(true);
    const text = made.planes.map((p) => p.svg.textContent);
    expect(text[0]).toContain('Ada');
    // Settled: nothing more is asked or made.
    family.frame(frame({ planes: ctxPlanes }));
    expect(made.requests).toHaveLength(3);
    expect(made.planes).toHaveLength(3);
  });

  it('tries the other side on a collision, then leaves the post unnamed', () => {
    const noStart = fakeContext({ grant: (q) => (q.side === 'start' ? null : defaultGrant(q)) });
    family.mount(noStart.ctx);
    family.frame(frame({ planes: [row(1, 200, 'Ada')] }));
    expect(noStart.made.requests.map((q) => q.side)).toEqual(['start', 'end']);
    expect(noStart.made.planes).toHaveLength(1);
    family.unmount();
    const none = fakeContext({ grant: () => null });
    family.mount(none.ctx);
    family.frame(frame({ planes: [row(1, 200, 'Ada')] }));
    expect(none.made.planes).toHaveLength(0);
    expect(none.made.requests).toHaveLength(2);
    // Asked again when the picture is re-measured, not every frame.
    family.frame(frame({ planes: [row(1, 200, 'Ada')] }));
    expect(none.made.requests).toHaveLength(2);
    family.layout?.(frame({ planes: [row(1, 200, 'Ada')] }));
    expect(none.made.requests).toHaveLength(4);
  });

  it('fans one label for a run of posts by the same author', () => {
    const { ctx, made } = fakeContext();
    family.mount(ctx);
    family.frame(frame({ planes: [row(1, 200, 'Ada'), row(2, 340, 'Ada'), row(3, 480, 'Bo')] }));
    expect(made.planes).toHaveLength(2);
    expect(made.planes[0]?.svg.querySelector('.fly-co-name')).not.toBeNull();
    const rings = made.planes[0]?.svg.children.filter((c) => c.className === 'fly-co-ring') ?? [];
    expect(rings).toHaveLength(2);
    const names = made.planes[0]?.svg.children.flatMap((c) => c.children).filter((c) => c.className === 'fly-co-name');
    expect(names).toHaveLength(1);
  });

  it('releases the slot and the plane when the row leaves the window', () => {
    const { ctx, made } = fakeContext();
    family.mount(ctx);
    family.frame(frame({ planes: ctxPlanes }));
    family.frame(frame({ planes: [ctxPlanes[2] as (typeof ctxPlanes)[number]] }));
    expect(made.planes.filter((p) => p.removed)).toHaveLength(2);
    expect(made.slots.filter((s) => s.released)).toHaveLength(2);
    family.unmount();
    expect(made.planes.every((p) => p.removed)).toBe(true);
  });

  it("never draws a post's text: only the plane's label and time are read", () => {
    // The row's element throws on any read of its text (marks-fake), so reading it would fail this frame.
    const covered = row(1, 200, 'Ada');
    const { ctx, made } = fakeContext();
    family.mount(ctx);
    expect(() => family.frame(frame({ planes: [covered] }))).not.toThrow();
    expect(made.planes[0]?.svg.textContent).toContain('Ada');
  });

  it('skips planes that are not rows or have no label, and rows far from the viewport', () => {
    const { ctx, made } = fakeContext();
    family.mount(ctx);
    family.frame(
      frame({
        planes: [
          row(1, 200, undefined),
          row(2, 340, 'Station', 40, 'station'),
          row(3, 9000, 'Far'),
          row(4, 480, 'Near'),
        ],
      }),
    );
    expect(made.planes).toHaveLength(1);
  });

  it('rises with the lift: invisible until it starts, in place when settled', () => {
    const { ctx, made } = fakeContext();
    family.mount(ctx);
    const start = frame({ planes: ctxPlanes });
    family.frame({ ...start, cam: { ...start.cam, rise: 0 } });
    const group = (): ReturnType<NonNullable<(typeof made.planes)[number]>['svg']['querySelector']> =>
      made.planes[0]?.svg.querySelector('[data-fly-co-text]') ?? null;
    expect(group()?.style.getPropertyValue('opacity')).toBe('0');
    family.frame({ ...start, cam: { ...start.cam, rise: 1 } });
    expect(group()?.style.getPropertyValue('opacity')).toBe('1');
  });

  it('asks a phone for an edge-band slot for the reading row and the next only, and not where it would be off screen', () => {
    const inside = (q: MarginRequest) => ({
      side: q.side === 'end' ? ('end' as const) : ('start' as const),
      rect: { x: q.side === 'end' ? 366 : 0, y: q.y, w: q.w, h: q.h },
    });
    const { ctx, made } = fakeContext({ grant: inside });
    family.mount(ctx);
    const phoneRow = (id: number, y: number, label: string) => {
      const p = row(id, y, label);
      return { ...p, rect: { ...p.rect, x: 18, w: 354 } };
    };
    const planes = [phoneRow(1, 100, 'A'), phoneRow(2, 240, 'B'), phoneRow(3, 380, 'C'), phoneRow(4, 520, 'D')];
    const f = frame({ planes, vp: phoneVp, strip: { left: 18, right: 372, top: 0, bottom: 3000 } });
    family.frame({ ...f, cam: { ...f.cam, focusY: 250 } });
    expect(made.planes).toHaveLength(2);
    expect(made.requests[0]?.w).toBe(24);
    expect(made.planes[0]?.svg.textContent).toContain('B');
    family.unmount();
    // A lane that reaches past the screen's edge cannot be read: nothing is drawn.
    const off = fakeContext({ grant: (q) => ({ side: 'start', rect: { x: -40, y: q.y, w: q.w, h: q.h } }) });
    family.mount(off.ctx);
    family.frame({ ...f, cam: { ...f.cam, focusY: 250 } });
    expect(off.made.planes).toHaveLength(0);
  });
});

describe('geometry', () => {
  const slot = { x: 120, y: 90, w: CALLOUT_W, h: BLOCK_H };
  it('runs the leader at 30 degrees out to the label, with the ring inside the row', () => {
    const shape = calloutShape({ rows: [r(1, 100, 'Ada')], slot, side: 'left', phone: false, name: 'Ada', time: '2h' });
    // Slot's inner edge is x = 296; the ring is at the row's left corner (300): the ring→label vector is near 30°.
    const lead = /^M([\d.]+) ([\d.]+)L([\d.]+) ([\d.]+)/.exec(shape.path);
    expect(lead).not.toBeNull();
    const [, x0, y0, x1, y1] = (lead as RegExpExecArray).map(Number) as number[];
    expect(shape.rings).toHaveLength(1);
    expect(Math.abs(((x0 as number) - (x1 as number)) * Math.tan((LEADER_DEG * Math.PI) / 180))).toBeCloseTo(
      Math.abs((y0 as number) - (y1 as number)),
      0,
    );
  });

  it('puts the ring just outside the row, not on its text', () => {
    const left = calloutShape({ rows: [r(1, 100, 'Ada')], slot, side: 'left', phone: false, name: 'Ada', time: '' });
    // Plane px: the ring's centre is left of the row's edge (x 300) by more than its radius.
    expect(left.rect.x + (left.rings[0]?.x ?? 0)).toBeLessThan(300 - 3);
    const right = calloutShape({
      rows: [r(1, 100, 'Ada')],
      slot: { ...slot, x: 900 },
      side: 'right',
      phone: false,
      name: 'Ada',
      time: '',
    });
    expect(right.rect.x + (right.rings[0]?.x ?? 0)).toBeGreaterThan(900 + 3);
  });

  it('mirrors for the other lane and anchors the name against the leader', () => {
    const left = calloutShape({ rows: [r(1, 100, 'Ada')], slot, side: 'left', phone: false, name: 'Ada', time: '2h' });
    const right = calloutShape({
      rows: [r(1, 100, 'Ada')],
      slot: { ...slot, x: 900 },
      side: 'right',
      phone: false,
      name: 'Ada',
      time: '2h',
    });
    expect(left.name.anchor).toBe('end');
    expect(right.name.anchor).toBe('start');
    expect(left.time?.anchor).toBe('end');
  });

  it('fans a leader from each ring of a group to the one label', () => {
    const rows = [r(1, 100, 'Ada'), r(2, 240, 'Ada')];
    const shape = calloutShape({ rows, slot, side: 'left', phone: false, name: 'Ada', time: '' });
    expect(shape.rings).toHaveLength(2);
    expect((shape.path.match(/L/g) ?? []).length).toBe(2);
    expect(shape.time).toBeNull();
  });

  it('requests a block that puts the leader at the row corner', () => {
    const q = requestFor(r(1, 400, 'Ada'), 'start', false);
    expect(q.y).toBeLessThan(400);
    expect(q.y + BLOCK_H).toBeGreaterThan(400 - 40);
  });
});

describe('direction (V-14)', () => {
  it('reads the first strong character: Arabic in an English page, English in ar', () => {
    expect(firstStrongDirection('محمد Ali')).toBe('rtl');
    expect(firstStrongDirection('Ali محمد')).toBe('ltr');
    expect(firstStrongDirection('123 שלום')).toBe('rtl');
    expect(firstStrongDirection('١٢٣ Ada')).toBe('ltr');
    expect(firstStrongDirection('1234', 'rtl')).toBe('rtl');
  });

  it('anchors a name by its own direction', () => {
    expect(anchorFor('left', 'ltr')).toBe('start');
    expect(anchorFor('left', 'rtl')).toBe('end');
    expect(anchorFor('right', 'rtl')).toBe('start');
  });

  it('draws an Arabic name rtl in a left lane and an English name ltr, whatever the page', () => {
    const { ctx, made } = fakeContext();
    family.mount(ctx);
    family.frame(frame({ planes: [row(1, 200, 'محمد'), row(2, 340, 'Ada')] }));
    const dirOf = (i: number): string | undefined =>
      made.planes[i]?.svg.querySelector('.fly-co-name')?.attrs.get('direction');
    expect(dirOf(0)).toBe('rtl');
    expect(dirOf(1)).toBe('ltr');
    const anchor0 = made.planes[0]?.svg.querySelector('.fly-co-name')?.attrs.get('text-anchor');
    // First post is in the start lane (left): right-aligned against the leader; an rtl string's start is its right.
    expect(anchor0).toBe('start');
  });

  it('cuts a long name to the lane and formats time in the page language', () => {
    expect(fitText('A very long display name indeed', 60, 13).endsWith('…')).toBe(true);
    expect(fitText('Ada', 60, 13)).toBe('Ada');
    const now = Date.UTC(2026, 11, 2, 12);
    expect(relativeTime(now - 2 * 3600 * 1000, now, 'en')).toMatch(/2/);
    expect(relativeTime(now - 2 * 3600 * 1000, now, 'ar')).not.toBe(relativeTime(now - 2 * 3600 * 1000, now, 'en'));
    expect(relativeTime(now, now, 'en')).not.toBe('');
  });
});

describe('the scroll hint', () => {
  it('fades out over the first quarter viewport and is gone past it', () => {
    expect(hintOpacity(0, 800)).toBe(1);
    expect(hintOpacity(100, 800)).toBeCloseTo(0.5);
    expect(hintOpacity(200, 800)).toBe(0);
    expect(hintOpacity(0, 800, 0)).toBe(0);
  });

  it('draws one chevron plane at the top, releases it once scrolled, and asks the lane for room', () => {
    const { ctx, made } = fakeContext();
    hint.mount(ctx);
    hint.frame(frame({ planes: [row(1, 160, 'Ada')] }));
    expect(made.planes).toHaveLength(1);
    expect(made.requests[0]).toMatchObject({ family: 'scroll-hint', side: 'either', y: 166 });
    hint.frame(frame({ vp: { ...desktop, scrollY: 500 } }));
    expect(made.planes[0]?.removed).toBe(true);
    expect(made.slots[0]?.released).toBe(true);
  });

  it('draws nothing without room', () => {
    const { ctx, made } = fakeContext({ grant: () => null });
    hint.mount(ctx);
    hint.frame(frame());
    expect(made.planes).toHaveLength(0);
  });
});

describe('chrome on the screen (P-7)', () => {
  it('hides a drawn callout once scrolling carries it under a pinned box, with no new layout', () => {
    // Only the end lane has room, so the callout cannot flip out of the way.
    const { ctx, made, doc } = fakeContext({
      grant: (q) => (q.side === 'end' ? { side: 'end', rect: { x: 910, y: q.y, w: q.w, h: q.h } } : null),
    });
    const dock = doc.createElement('div');
    dock.className = 'site-margin__dock';
    dock.rect = { x: 900, y: 600, w: 300, h: 150 };
    doc.body.appendChild(dock);
    vi.stubGlobal('document', doc);
    try {
      family.mount(ctx);
      const planes = [row(1, 900, 'Ada')];
      family.layout?.(frame({ planes }));
      family.frame(frame({ planes }));
      const plane = made.planes[0];
      expect(plane?.svg.style.getPropertyValue('display')).toBe('');
      // Scrolled 250 px: the row's callout now sits at the dock's rows on the screen. The same slot, the same key.
      family.frame(frame({ planes, vp: { ...desktop, scrollY: 250 } }));
      expect(plane?.svg.style.getPropertyValue('display')).toBe('none');
      // Back up: drawn again.
      family.frame(frame({ planes }));
      expect(plane?.svg.style.getPropertyValue('display')).toBe('');
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it('a callout that would reach under the sidebar tries the other lane, and is drawn there', () => {
    const { ctx, made, doc } = fakeContext({
      grant: (q) => ({
        side: q.side === 'end' ? 'end' : 'start',
        rect: { x: q.side === 'end' ? 910 : 100, y: q.y, w: q.w, h: q.h },
      }),
    });
    const el = doc.createElement('aside');
    el.className = 'site-sidebar';
    el.rect = { x: 15, y: 0, w: 220, h: 3700 };
    doc.body.appendChild(el);
    vi.stubGlobal('document', doc);
    try {
      family.mount(ctx);
      const planes = [row(1, 200, 'Ada')];
      family.layout?.(frame({ planes }));
      family.frame(frame({ planes }));
      family.frame(frame({ planes }));
      expect(made.requests.map((q) => q.side)).toEqual(['start', 'end']);
      expect(made.planes).toHaveLength(1);
      expect(made.slots[0]?.released).toBe(true);
    } finally {
      vi.unstubAllGlobals();
    }
  });
});
