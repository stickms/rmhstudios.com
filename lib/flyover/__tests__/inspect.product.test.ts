/**
 * The inspector (Sprint 16, 13, FR-2): the type spec read from computed-style strings, which rows are inspected, the walls
 * of a raised slab, the tags' thresholds and the drop when one would meet another row, and the family's lifecycle.
 */
import { afterEach, describe, expect, it } from 'vitest';
import { HATCH, RAISE_DEG } from '../constants';
import {
  DOT_R,
  INSPECT_RAISE,
  MAX_INSPECTED,
  PILL_H,
  PILL_LANE_MIN_W,
  PILL_LANE_W,
  PILL_MIN_W,
  family,
  firstFamily,
  inspectLift,
  inspectedPlanes,
  meetsAny,
  parseTypeSpec,
  keepOnTop,
  pillOpacity,
  pillPlan,
  pillWidth,
  typeText,
  wallMatrixAt,
  wallShape,
  wantsType,
} from '../families/inspect';
import { SLAB_LIFT_RAISED } from '../constants';
import { MARK_FADE_MS } from '../families/marks';
import { FakeElement } from './fake-dom';
import { fakeContext, frame, row } from './marks-fake';

afterEach(() => family.unmount());

const plain = (n: number): string => String(n);

describe('the type spec', () => {
  it('reads family, size, line-height ratio and weight from computed-style strings', () => {
    const spec = parseTypeSpec({
      fontFamily: '"DM Sans", sans-serif',
      fontSize: '28px',
      lineHeight: '30.8px',
      fontWeight: '600',
    });
    expect(spec).toEqual({ family: 'DM Sans', size: 28, lineHeight: 1.1, weight: 600 });
    expect(typeText(spec!, '{{family}} {{size}}/{{lh}} · {{weight}}', plain, plain)).toBe('DM Sans 28/1.1 · 600');
  });

  it('takes the first family name however it is quoted', () => {
    expect(firstFamily('"DM Sans", sans-serif')).toBe('DM Sans');
    expect(firstFamily("'DM Mono', monospace")).toBe('DM Mono');
    expect(firstFamily('Geist, system-ui')).toBe('Geist');
    expect(firstFamily('"Font, With Comma", serif')).toBe('Font, With Comma');
  });

  it('reads a unitless or normal line height, fractions and rounding', () => {
    expect(
      parseTypeSpec({ fontFamily: 'Geist', fontSize: '14px', lineHeight: '20.3px', fontWeight: '400' })?.lineHeight,
    ).toBe(1.45);
    expect(
      parseTypeSpec({ fontFamily: 'Geist', fontSize: '16px', lineHeight: '1.6', fontWeight: '400' })?.lineHeight,
    ).toBe(1.6);
    expect(
      parseTypeSpec({ fontFamily: 'Geist', fontSize: '16px', lineHeight: 'normal', fontWeight: '400' })?.lineHeight,
    ).toBe(1.2);
    expect(
      parseTypeSpec({ fontFamily: 'Geist', fontSize: '13.5px', lineHeight: '17.55px', fontWeight: '500' })?.size,
    ).toBe(13.5);
  });

  it('is null for a style it cannot read', () => {
    expect(parseTypeSpec({ fontFamily: '', fontSize: '28px', lineHeight: '30px', fontWeight: '600' })).toBeNull();
    expect(parseTypeSpec({ fontFamily: 'Geist', fontSize: 'large', lineHeight: '30px', fontWeight: '600' })).toBeNull();
    expect(parseTypeSpec({ fontFamily: 'Geist', fontSize: '28px', lineHeight: '30px', fontWeight: 'bold' })).toBeNull();
  });

  it('only titles, headings and stations carry a type tag', () => {
    expect(wantsType('title')).toBe(true);
    expect(wantsType('heading')).toBe(true);
    expect(wantsType('station')).toBe(true);
    expect(wantsType('row')).toBe(false);
  });
});

describe('which planes are inspected', () => {
  const raised = (id: number, y: number, raise: number, kind: 'row' | 'title' | 'key' = 'row') => {
    const p = row(id, y, undefined, 120, kind);
    p.pose.raise = raise;
    return p;
  };

  it('takes planes raised to 0.8, most raised first, at most two', () => {
    expect(MAX_INSPECTED).toBe(2);
    const planes = [raised(1, 100, 0.5), raised(2, 300, 0.85), raised(3, 500, 1), raised(4, 700, 0.9)];
    expect(inspectedPlanes(planes).map((p) => p.id)).toEqual([3, 4]);
    expect(inspectedPlanes([raised(1, 100, INSPECT_RAISE - 0.01)])).toEqual([]);
  });

  it('leaves out what is neither a slab nor a title', () => {
    expect(inspectedPlanes([raised(1, 100, 1, 'key')])).toEqual([]);
    expect(inspectedPlanes([raised(1, 100, 1, 'title')]).map((p) => p.id)).toEqual([1]);
  });

  it('stands a slab to its lift for the camera, and a title to its own', () => {
    const slab = raised(1, 100, 1);
    expect(inspectLift(slab, 1)).toBe(SLAB_LIFT_RAISED);
    expect(inspectLift(slab, 0)).toBe(0);
    const title = raised(2, 100, 1, 'title');
    title.pose.lift = 34;
    expect(inspectLift(title, 1)).toBe(34);
  });
});

describe('the walls', () => {
  it('are rectangles of the lift when nothing is raised', () => {
    const near = wallShape('near', 600, 120, 18, 0);
    expect(near.points).toEqual([
      [0, 0],
      [600, 0],
      [600, 18],
      [0, 18],
    ]);
    const left = wallShape('left', 600, 120, 18, 0);
    expect(left.points).toEqual([
      [0, 18],
      [120, 18],
      [120, 0],
      [0, 0],
    ]);
    expect(wallShape('far', 600, 120, 18, 0).origin).toEqual({ x: 600, y: 0 });
  });

  it('follow the face as it turns up about its near edge', () => {
    const h = 120;
    const rho = (RAISE_DEG * Math.PI) / 180;
    const far = wallShape('far', 600, h, 34, 1);
    expect(far.origin.y).toBeCloseTo(h * (1 - Math.cos(rho)), 6);
    // The far wall is as tall as the far edge stands: its top is h sin(rho) above the near edge's.
    expect(far.points[2]?.[1]).toBeCloseTo(-h * Math.sin(rho), 6);
    expect(far.points[0]?.[1]).toBe(34);
    const left = wallShape('left', 600, h, 34, 1);
    expect(left.points[0]?.[0]).toBeCloseTo(h * (1 - Math.cos(rho)), 6);
    expect(left.points[3]?.[1]).toBeCloseTo(-h * Math.sin(rho), 6);
    // The near wall does not move.
    expect(wallShape('near', 600, h, 34, 1).origin).toEqual({ x: 0, y: h });
  });

  it('stand on the sheet by the slabs basis at their own origin', () => {
    expect(wallMatrixAt(wallShape('near', 600, 120, 34, 0), 34)).toBe('matrix3d(1,0,0,0,0,0,-1,0,0,1,0,0,0,120,34,1)');
    const right = wallMatrixAt(wallShape('right', 600, 120, 18, 0), 18);
    expect(right).toBe('matrix3d(0,-1,0,0,0,0,-1,0,1,0,0,0,600,120,18,1)');
  });

  it('use a hatch of the shared pitch and a 3 px dot', () => {
    expect(HATCH).toBe(6);
    expect(DOT_R * 2).toBe(3);
  });
});

describe('the tags', () => {
  const base = {
    screenW: 400,
    laneW: PILL_LANE_W,
    laneH: 140,
    side: 'left' as const,
    size: '600 × 120 px',
    type: 'DM Sans 28/1.1 · 600',
  };

  it('are the size, and the type above it for a title, against the strip', () => {
    const plan = pillPlan(base);
    expect(plan.map((p) => p.kind)).toEqual(['size', 'type']);
    const [size, type] = plan;
    // Size nearest the corner (the lane's bottom edge), type stacked over it; both against the strip (a left lane's right).
    expect((size?.y ?? 0) + PILL_H).toBeLessThanOrEqual(140);
    expect((type?.y ?? 0) + PILL_H).toBeLessThanOrEqual(size?.y ?? 0);
    expect((size?.x ?? 0) + (size?.w ?? 0)).toBe(PILL_LANE_W);
    expect(pillPlan({ ...base, side: 'right' }).every((p) => p.x === 0)).toBe(true);
    expect(size?.w).toBe(pillWidth('600 × 120 px'));
  });

  it('appear only when the slab is wider than 240 px on the screen', () => {
    expect(pillPlan({ ...base, screenW: PILL_MIN_W })).toEqual([]);
    expect(pillPlan({ ...base, screenW: PILL_MIN_W + 1 }).length).toBeGreaterThan(0);
  });

  it('are dropped one by one when the lane or the slab has no room for them', () => {
    expect(pillPlan({ ...base, laneW: PILL_LANE_MIN_W }).map((p) => p.kind)).toEqual(['size']);
    expect(pillPlan({ ...base, laneW: 40 })).toEqual([]);
    expect(pillPlan({ ...base, laneH: 30 }).map((p) => p.kind)).toEqual(['size']);
    expect(pillPlan({ ...base, type: null }).map((p) => p.kind)).toEqual(['size']);
  });

  it('are dropped when they would meet another row, and kept when they only touch it', () => {
    const tag = { x: 100, y: 100, w: 80, h: 18 };
    expect(meetsAny(tag, [{ x: 150, y: 110, w: 300, h: 80 }])).toBe(true);
    expect(meetsAny(tag, [{ x: 180, y: 100, w: 300, h: 80 }])).toBe(false);
    expect(meetsAny(tag, [{ x: 100, y: 118, w: 300, h: 80 }])).toBe(false);
    expect(meetsAny(tag, [])).toBe(false);
  });

  it('fade in over 120 ms when they appear and are then whole, never a share of the raise', () => {
    expect(pillOpacity(1000, 1000)).toBe(0);
    expect(pillOpacity(1060, 1000)).toBeCloseTo(0.5, 3);
    expect(pillOpacity(1000 + MARK_FADE_MS, 1000)).toBe(1);
    expect(pillOpacity(9000, 1000)).toBe(1);
  });
});

describe('the family', () => {
  const strip = { left: 300, right: 900, top: 0, bottom: 5000 };
  const raisedRow = (id: number, y: number, kind: 'row' | 'heading' = 'row') => {
    const p = row(id, y, undefined, 120, kind);
    p.pose.raise = 1;
    return p;
  };

  it('is a tier 2 family', () => {
    expect(family.id).toBe('inspect');
    expect(family.minTier).toBe(2);
  });

  it('draws nothing while no row is raised', () => {
    const { ctx, made } = fakeContext();
    family.mount(ctx);
    family.layout?.(frame({ planes: [row(1, 400, undefined)], strip, tier: 2 }));
    expect(made.planes).toHaveLength(0);
    expect(made.requests).toHaveLength(0);
  });

  it('builds the walls, the outline with four dots and a tag lane for a raised row', () => {
    const { ctx, made } = fakeContext();
    family.mount(ctx);
    const planes = [raisedRow(1, 400)];
    family.layout?.(frame({ planes, strip, tier: 2 }));
    const under = made.planes.find((p) => p.spec.layer === 'under');
    expect(under).toBeTruthy();
    const el = under?.svg as FakeElement;
    expect(el.querySelectorAll('.fly-insp-wall').length).toBeGreaterThanOrEqual(2);
    expect(el.querySelectorAll('.fly-insp-dot')).toHaveLength(4);
    expect(el.querySelectorAll('.fly-insp-outline')).toHaveLength(1);
    // Every wall carries a hatch fill (not only the shaded ones).
    const polys = el.querySelectorAll('.fly-insp-wall-edge');
    expect(polys.length).toBe(el.querySelectorAll('.fly-insp-wall').length);
    for (const poly of polys) expect(poly.getAttribute('fill')).toMatch(/^url\(#fly-insp-hatch-\d+\)$/);
    expect(made.requests[0]).toMatchObject({
      family: 'inspect',
      side: 'either',
      y: 400,
      h: 120,
      w: PILL_LANE_W,
      minW: PILL_LANE_MIN_W,
    });
  });

  it('shows the size tag only on a slab wider than 240 px on the screen', () => {
    const { ctx, made } = fakeContext();
    family.mount(ctx);
    family.layout?.(frame({ planes: [raisedRow(1, 400)], strip, tier: 2 }));
    const tagPlane = made.planes.find((p) => p.spec.layer === 'margin');
    expect(tagPlane).toBeTruthy();
    const texts = (tagPlane?.svg as FakeElement).querySelectorAll('text').map((t) => t.textContent);
    expect(texts).toEqual(['600 × 120 px']);
    const narrow = raisedRow(2, 800);
    narrow.rect = { x: 300, y: 800, w: 200, h: 120 };
    const second = fakeContext();
    family.unmount();
    family.mount(second.ctx);
    family.layout?.(frame({ planes: [narrow], strip, tier: 2 }));
    expect(second.made.planes.filter((p) => p.spec.layer === 'margin')).toHaveLength(0);
  });

  it('drops a tag that would meet another row, and keeps the walls', () => {
    const { ctx, made } = fakeContext({ grant: (r) => ({ side: 'start', rect: { x: 400, y: r.y, w: r.w, h: r.h } }) });
    family.mount(ctx);
    // The granted lane lies over the strip (a synthetic fault), so the neighbour row is under the tag.
    family.layout?.(frame({ planes: [raisedRow(1, 400), row(2, 480, undefined)], strip, tier: 2 }));
    expect(made.planes.filter((p) => p.spec.layer === 'margin')).toHaveLength(0);
    expect(made.planes.filter((p) => p.spec.layer === 'under')).toHaveLength(1);
  });

  it('reads a heading plane type through the next read phase and draws it', () => {
    const { ctx, made } = fakeContext();
    family.mount(ctx);
    const heading = raisedRow(1, 400, 'heading');
    const view = {
      getComputedStyle: () => ({
        fontFamily: '"DM Sans", sans-serif',
        fontSize: '28px',
        lineHeight: '30.8px',
        fontWeight: '600',
      }),
    };
    (heading.el as unknown as { ownerDocument: unknown }).ownerDocument = { defaultView: view };
    family.layout?.(frame({ planes: [heading], strip, tier: 2 }));
    const tagPlane = made.planes.find((p) => p.spec.layer === 'margin');
    const texts = (tagPlane?.svg as FakeElement).querySelectorAll('text').map((t) => t.textContent);
    expect(texts).toEqual(['600 × 120 px', 'DM Sans 28/1.1 · 600']);
  });

  it('is written once and then still: a settled frame touches nothing', () => {
    const { ctx, made } = fakeContext();
    family.mount(ctx);
    const planes = [raisedRow(1, 400)];
    family.layout?.(frame({ planes, strip, tier: 2 }));
    // The tags fade in over MARK_FADE_MS and ask for frames only while they do.
    expect(family.frame(frame({ planes, strip, tier: 2, now: MARK_FADE_MS / 2 }))).toBe(true);
    const f = frame({ planes, strip, tier: 2, now: MARK_FADE_MS });
    expect(family.frame(f)).toBe(false);
    const html = made.planes.map((p) => p.svg.outerHTML).join('');
    expect(family.frame(f)).toBe(false);
    expect(family.frame(frame({ planes, strip, tier: 2, now: 60_000 }))).toBe(false);
    expect(made.planes.map((p) => p.svg.outerHTML).join('')).toBe(html);
  });

  it('keeps its planes last in the layer without re-appending them every frame', () => {
    const layer = new FakeElement('div');
    const slab = new FakeElement('div');
    const a = new FakeElement('div');
    const b = new FakeElement('div');
    layer.appendChild(a);
    layer.appendChild(slab);
    layer.appendChild(b);
    const els = [a, b] as unknown as Element[];
    expect(keepOnTop(els)).toBe(2);
    expect(layer.children).toEqual([slab, a, b]);
    // Settled: two inspected slabs no longer trade the last place.
    expect(keepOnTop(els)).toBe(0);
    expect(keepOnTop(els)).toBe(0);
    // Another family appended a plane after ours (07's slabs on a layer change): taken back once.
    const late = new FakeElement('div');
    layer.appendChild(late);
    expect(keepOnTop(els)).toBe(2);
    expect(layer.children).toEqual([slab, late, a, b]);
    expect(keepOnTop([])).toBe(0);
  });

  it('removes everything when the row is no longer raised, and on unmount', () => {
    const { ctx, made } = fakeContext();
    family.mount(ctx);
    const p = raisedRow(1, 400);
    family.layout?.(frame({ planes: [p], strip, tier: 2 }));
    expect(made.planes.length).toBeGreaterThan(0);
    p.pose.raise = 0;
    family.frame(frame({ planes: [p], strip, tier: 2 }));
    expect(made.planes.every((x) => x.removed)).toBe(true);
    expect(made.slots.every((s) => s.released)).toBe(true);
    p.pose.raise = 1;
    family.frame(frame({ planes: [p], strip, tier: 2 }));
    expect(made.planes.some((x) => !x.removed)).toBe(true);
    family.unmount();
    expect(made.planes.every((x) => x.removed)).toBe(true);
  });
});
