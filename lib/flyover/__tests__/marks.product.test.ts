/**
 * The engineering marks (Sprint 16, 13, FR-1): which slabs carry them, where the axes, the angle and the dimension line
 * stand for slabs of several sizes, the angle, the width label, the rise and the fade, the cap, and the family's
 * lifecycle against a synthetic margin.
 */
import { afterEach, describe, expect, it } from 'vitest';
import { RAISE_DEG } from '../constants';
import {
  ANGLE_LANE_W,
  ARC_RADIUS,
  AXIS_LANE_W,
  AXIS_TICK,
  DIM_OFFSET,
  DIM_PAD,
  MARK_FADE_MS,
  MARK_PRIORITY,
  MAX_MARKED,
  angleShape,
  axisShape,
  dimRect,
  dimShape,
  family,
  fillTemplate,
  markOpacity,
  markedSlabs,
  tiltDegrees,
} from '../families/marks';
import type { FakeElement } from './fake-dom';
import { defaultGrant, fakeContext, frame, phoneVp, row } from './marks-fake';

afterEach(() => family.unmount());

const names = { x: 'x(t)', y: 'y(t)', z: 'z(t)' };

describe('which slabs are marked', () => {
  it('takes slab planes within one viewport height of the reading row, nearest first, at most eight', () => {
    const planes = Array.from({ length: 20 }, (_, i) => row(i + 1, 100 + i * 120, undefined, 120));
    const marked = markedSlabs(planes, 1000, 800);
    expect(marked).toHaveLength(MAX_MARKED);
    const dist = marked.map((p) => Math.abs(p.rect.y + p.rect.h / 2 - 1000));
    expect([...dist].sort((a, b) => a - b)).toEqual(dist);
    for (const d of dist) expect(d).toBeLessThanOrEqual(800);
  });

  it('leaves out planes that are not slabs and rows beyond the reach', () => {
    const planes = [
      row(1, 1000, undefined, 120, 'row'),
      row(2, 1130, undefined, 120, 'station'),
      row(3, 1260, undefined, 120, 'key'),
      row(4, 4000, undefined, 120, 'row'),
    ];
    expect(markedSlabs(planes, 1000, 800).map((p) => p.id)).toEqual([1]);
  });
});

describe('the axes at the start edge', () => {
  it('draws x(t) at the near corner, y(t) at the far one and z(t) up from the near one on a tall slab', () => {
    const s = axisShape(64, 140, 'left', names);
    expect(s.texts.map((t) => t.text)).toEqual(['x(t)', 'y(t)', 'z(t)']);
    const [x, y, z] = s.texts;
    expect((x?.y ?? 0) > (z?.y ?? 0)).toBe(true);
    expect((z?.y ?? 0) > (y?.y ?? 0)).toBe(true);
    // Ticks grow outward from the strip: left of a left lane's inner (right) edge, 12 px.
    expect(s.path).toContain(`M64 132h${-AXIS_TICK}`);
    expect(s.path).toContain(`M64 8h${-AXIS_TICK}`);
    expect(x?.anchor).toBe('end');
  });

  it('mirrors for a right lane', () => {
    const s = axisShape(64, 140, 'right', names);
    expect(s.path).toContain(`M0 132h${AXIS_TICK}`);
    expect(s.texts[0]?.anchor).toBe('start');
    expect((s.texts[0]?.x ?? 0) > 0).toBe(true);
  });

  it('keeps to what the slab has height for', () => {
    expect(axisShape(64, 80, 'left', names).texts.map((t) => t.text)).toEqual(['x(t)', 'y(t)', 'z(t)']);
    expect(axisShape(64, 60, 'left', names).texts.map((t) => t.text)).toEqual(['x(t)', 'y(t)']);
    expect(axisShape(64, 30, 'left', names).texts.map((t) => t.text)).toEqual(['x(t)']);
  });
});

describe('the angle at the end edge', () => {
  it('is a 30 degree sector of 14 px at the near corner with the tilt beside it', () => {
    const s = angleShape(72, 140, 'right', 'θ 18°');
    expect(s.path.startsWith('M0 132h14A14 14 0 0 0 ')).toBe(true);
    expect(s.path.endsWith('Z')).toBe(true);
    const end = /A14 14 0 0 0 ([\d.]+) ([\d.]+)Z/.exec(s.path);
    expect(Number(end?.[1])).toBeCloseTo(ARC_RADIUS * Math.cos(Math.PI / 6), 1);
    expect(Number(end?.[2])).toBeCloseTo(132 - ARC_RADIUS * 0.5, 1);
    expect(s.texts[0]?.text).toBe('θ 18°');
  });

  it('opens the other way on a left lane, and drops a name that does not fit', () => {
    const left = angleShape(72, 140, 'left', 'θ 18°');
    expect(left.path).toContain('0 0 1 ');
    expect(left.path.startsWith('M72 132h-14A')).toBe(true);
    expect(angleShape(40, 140, 'left', 'θ 18°').texts).toEqual([]);
  });

  it('reads the tilt as the sheet angle plus the raise turn, in degrees', () => {
    expect(tiltDegrees(0, 0)).toBe(0);
    expect(tiltDegrees((18 * Math.PI) / 180, 0)).toBeCloseTo(18, 6);
    expect(tiltDegrees(0, 1)).toBeCloseTo(RAISE_DEG, 6);
    expect(tiltDegrees(-(10 * Math.PI) / 180, 0.5)).toBeCloseTo(10 + RAISE_DEG / 2, 6);
    expect(tiltDegrees(0, 7)).toBeCloseTo(RAISE_DEG, 6);
  });
});

describe('the dimension line', () => {
  it('runs 10 px below the near edge with end ticks and the width at its middle', () => {
    const rect = { x: 300, y: 500, w: 600, h: 120 };
    expect(dimRect(rect)).toEqual({ x: 300 - DIM_PAD, y: 620, w: 600 + 2 * DIM_PAD, h: DIM_OFFSET + 12 });
    const s = dimShape(600, '600 px');
    expect(s.texts).toHaveLength(1);
    expect(s.texts[0]?.anchor).toBe('middle');
    expect(s.texts[0]?.x).toBe(DIM_PAD + 300);
    // Two end ticks, and a line that stops short of the label on both sides.
    expect(s.path).toContain(`M${DIM_PAD} ${DIM_OFFSET - 4}v8`);
    expect(s.path).toContain(`M${DIM_PAD + 600} ${DIM_OFFSET - 4}v8`);
    expect((s.path.match(/H/g) ?? []).length).toBe(2);
  });

  it('is one unbroken line when the label would not leave room for it', () => {
    const s = dimShape(70, '70 px');
    expect(s.texts).toEqual([]);
    expect((s.path.match(/H/g) ?? []).length).toBe(1);
  });
});

describe('the label templates', () => {
  it('fills the names the catalog carries and leaves unknown ones whole', () => {
    expect(fillTemplate('{{w}} × {{h}} px', { w: '600', h: '120' })).toBe('600 × 120 px');
    expect(fillTemplate('θ {{deg}}°', { deg: '١٨' })).toBe('θ ١٨°');
    expect(fillTemplate('{{a}} {{b}}', { a: '1' })).toBe('1 {{b}}');
  });
});

describe('rise and fade', () => {
  it('stays clear until the camera has risen and fades in over 120 ms', () => {
    expect(markOpacity(0, 1000, 0)).toBe(0);
    expect(markOpacity(1, 1000, 1000)).toBe(0);
    expect(markOpacity(1, 1000 + MARK_FADE_MS / 2, 1000)).toBeCloseTo(0.5, 3);
    expect(markOpacity(1, 1000 + MARK_FADE_MS, 1000)).toBe(1);
    expect(markOpacity(0.5, 5000, 1000)).toBe(0.5);
    expect(markOpacity(3, 5000, 1000)).toBe(1);
  });
});

describe('the family', () => {
  const tallStrip = { left: 300, right: 900, top: 0, bottom: 5000 };
  const planes = (n: number): ReturnType<typeof row>[] =>
    Array.from({ length: n }, (_, i) => row(i + 1, 400 + i * 140, undefined, 140));

  it('is a tier 2 family', () => {
    expect(family.id).toBe('marks');
    expect(family.minTier).toBe(2);
  });

  it('asks for a lane slot beside each slab, at its own priority, and draws axes, angle and dimension', () => {
    const { ctx, made } = fakeContext();
    family.mount(ctx);
    const f = frame({ planes: planes(1), strip: tallStrip, tier: 2 });
    family.layout?.(f);
    const req = made.requests;
    expect(req.map((r) => r.side).sort()).toEqual(['end', 'start']);
    expect(req.find((r) => r.side === 'start')).toMatchObject({
      w: AXIS_LANE_W,
      minW: AXIS_LANE_W,
      priority: MARK_PRIORITY,
    });
    expect(req.find((r) => r.side === 'end')).toMatchObject({ w: ANGLE_LANE_W, priority: MARK_PRIORITY });
    expect(req[0]).toMatchObject({ y: 400, h: 140 });
    const layers = made.planes.map((p) => p.spec.layer).sort();
    expect(layers).toEqual(['margin', 'margin', 'under']);
    const texts = made.planes.flatMap((p) => (p.svg as FakeElement).querySelectorAll('text').map((t) => t.textContent));
    expect(texts).toEqual(expect.arrayContaining(['x(t)', 'y(t)', 'z(t)', 'θ 0°', '600 px']));
  });

  it('draws only what the lane grants: a slab with no room beside it has just its dimension line', () => {
    const { ctx, made } = fakeContext({ grant: () => null });
    family.mount(ctx);
    family.layout?.(frame({ planes: planes(2), strip: tallStrip, tier: 2 }));
    expect(made.planes.map((p) => p.spec.layer)).toEqual(['under', 'under']);
  });

  it('stands the axes at the end edge, beyond the angle, when the start lane is closed', () => {
    let endX = 900;
    const { ctx, made } = fakeContext({
      grant: (r) => {
        if (r.side === 'start') return null;
        const x = endX;
        endX += r.w;
        return { side: 'end', rect: { x, y: r.y, w: r.w, h: r.h } };
      },
    });
    family.mount(ctx);
    family.layout?.(frame({ planes: planes(1), strip: tallStrip, tier: 2 }));
    expect(made.requests.map((r) => r.side)).toEqual(['start', 'end', 'end']);
    const lanes = made.planes.filter((p) => p.spec.layer === 'margin');
    expect(lanes.map((p) => p.rect.x)).toEqual([900 + ANGLE_LANE_W, 900]);
    const texts = lanes.flatMap((p) => (p.svg as FakeElement).querySelectorAll('text').map((t) => t.textContent));
    expect(texts).toEqual(expect.arrayContaining(['x(t)', 'y(t)', 'z(t)', 'θ 0°']));
  });

  it('draws nothing in a phone gutter that cannot hold the labels', () => {
    const { ctx, made } = fakeContext({ grant: (r) => (r.minW !== undefined && r.minW > 18 ? null : defaultGrant(r)) });
    family.mount(ctx);
    family.layout?.(
      frame({ vp: phoneVp, planes: planes(1), strip: { left: 18, right: 372, top: 0, bottom: 5000 }, tier: 2 }),
    );
    expect(made.planes.filter((p) => p.spec.layer === 'margin')).toHaveLength(0);
  });

  it('caps the marked slabs at eight and takes a plane away when its slab leaves the set', () => {
    const { ctx, made } = fakeContext();
    family.mount(ctx);
    const many = planes(20);
    family.layout?.(frame({ planes: many, strip: tallStrip, tier: 2, cam: { ...frame().cam, focusY: 800 } }));
    expect(made.planes.filter((p) => p.spec.layer === 'under')).toHaveLength(MAX_MARKED);
    expect(made.planes.length).toBeLessThanOrEqual(MAX_MARKED * 3);
    const before = made.planes.filter((p) => !p.removed).length;
    family.frame(frame({ planes: many.slice(10), strip: tallStrip, tier: 2, cam: { ...frame().cam, focusY: 2400 } }));
    expect(made.planes.filter((p) => p.removed).length).toBeGreaterThan(0);
    expect(made.planes.filter((p) => !p.removed).length).toBeLessThanOrEqual(before);
  });

  it('fades a new slab in over 120 ms with the camera and asks for frames only while it does', () => {
    const { ctx, made } = fakeContext();
    family.mount(ctx);
    const base = { planes: planes(1), strip: tallStrip, tier: 2 as const };
    family.layout?.(frame({ ...base, now: 1000 }));
    const opacities = (): string[] => made.planes.map((p) => (p.el as unknown as HTMLElement).style.opacity);
    expect(opacities().every((o) => o === '0')).toBe(true);
    expect(family.frame(frame({ ...base, now: 1060 }))).toBe(true);
    expect(opacities().every((o) => Number(o) > 0 && Number(o) < 1)).toBe(true);
    expect(family.frame(frame({ ...base, now: 1200 }))).toBe(false);
    expect(opacities().every((o) => o === '1')).toBe(true);
    // Settled: nothing more is written.
    const html = made.planes.map((p) => p.svg.outerHTML).join('');
    expect(family.frame(frame({ ...base, now: 1300 }))).toBe(false);
    expect(made.planes.map((p) => p.svg.outerHTML).join('')).toBe(html);
  });

  it('writes numbers through the page formatter', () => {
    const { ctx, made } = fakeContext({ format: (n) => `<${n}>` });
    family.mount(ctx);
    family.layout?.(frame({ planes: planes(1), strip: tallStrip, tier: 2 }));
    const texts = made.planes.flatMap((p) => (p.svg as FakeElement).querySelectorAll('text').map((t) => t.textContent));
    expect(texts).toContain('<600> px');
    expect(texts).toContain('θ <0>°');
  });

  it('removes everything it made when unmounted and releases its slots', () => {
    const { ctx, made } = fakeContext();
    family.mount(ctx);
    family.layout?.(frame({ planes: planes(3), strip: tallStrip, tier: 2 }));
    expect(made.planes.length).toBeGreaterThan(0);
    family.unmount();
    expect(made.planes.every((p) => p.removed)).toBe(true);
    expect(made.slots.every((s) => s.released)).toBe(true);
  });
});
