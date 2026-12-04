/**
 * The ribbon and the holes (Sprint 16, 05; E4, E29; V-12, V-19, V-22): the strip's tiles and ruled edges, the spine's
 * piece on each tile (mirrored in RTL), the edges following `cam.fade`; a hole's plane is in `under`, after the tiles,
 * and its API is shared on mount and withdrawn on unmount.
 */
import { describe, expect, it } from 'vitest';
import { SEGMENTS } from '../constants';
import { createHoles, funnelLines, funnelRings, type HolesApi } from '../families/holes';
import { createRibbon, measureSpines } from '../families/ribbon';
import { frame, makeCtx, stripDesktop, type FakeNode } from './floor-fakes';

describe('the ribbon', () => {
  const mounted = () => {
    const ctx = makeCtx();
    const fam = createRibbon();
    fam.mount(ctx);
    return { ctx, fam };
  };

  it('is a tier 0 family with SEGMENTS tiles in the under layer, made up front', () => {
    const { ctx, fam } = mounted();
    expect(fam.minTier).toBe(0);
    expect(ctx.planes.filter((p) => p.layer === 'under')).toHaveLength(SEGMENTS);
    expect(ctx.planes).toHaveLength(SEGMENTS);
  });

  it("grounds each tile in the page ground and rules the strip's two edges 1px in the border ink", () => {
    const { ctx, fam } = mounted();
    fam.frame(frame());
    const live = ctx.planes.filter((p) => p.node.style.display !== 'none');
    expect(live.length).toBeGreaterThan(40);
    expect(live.length).toBeLessThanOrEqual(SEGMENTS);
    for (const p of live) {
      expect(p.rect.x).toBe(stripDesktop.left);
      expect(p.rect.w).toBe(stripDesktop.right - stripDesktop.left);
      const rects = p.node.find('rect');
      expect(rects[0]!.getAttribute('fill')).toBe('ink-bg');
      const edges = p.node.find('line').filter((l) => l.getAttribute('class') === 'fly-tile-edge');
      expect(edges).toHaveLength(2);
      expect(edges.every((e) => e.getAttribute('stroke') === 'ink-border')).toBe(true);
      expect(edges[0]!.getAttribute('x1')).toBe('0.5');
      expect(edges[1]!.getAttribute('x1')).toBe(String(stripDesktop.right - stripDesktop.left - 0.5));
    }
  });

  it('brings the edge rules in with cam.fade', () => {
    const { ctx, fam } = mounted();
    const f = frame({ progress: 0.2 });
    fam.frame({ ...f, cam: { ...f.cam, fade: 0.25 } });
    const g = ctx.planes.find((p) => p.node.style.display !== 'none')!.node.find('g')[0]!;
    expect(g.getAttribute('opacity')).toBe('0.25');
    fam.frame({ ...f, cam: { ...f.cam, fade: 1 } });
    expect(
      ctx.planes
        .find((p) => p.node.style.display !== 'none')!
        .node.find('g')[0]!
        .getAttribute('opacity'),
    ).toBe('1');
  });

  it("draws the spine's piece on each tile it crosses, from the measured line (V-19)", () => {
    const { ctx, fam } = mounted();
    const f = frame();
    fam.layout?.(f);
    expect(ctx.measured).toHaveLength(1);
    // The engine runs the callback in its read phase; the family reads the page then.
    const g = globalThis as unknown as { document?: unknown; window?: unknown };
    const saved = { d: g.document, w: g.window };
    g.document = {
      querySelectorAll: () => [
        { getBoundingClientRect: () => ({ left: 260, right: 900, top: 2000, bottom: 4000, height: 2000 }) },
      ],
    };
    g.window = { scrollX: 0, scrollY: 0 };
    try {
      ctx.measured[0]!();
    } finally {
      g.document = saved.d;
      g.window = saved.w;
    }
    fam.frame(f);
    const spineLines = ctx.planes.flatMap((p) =>
      p.node.find('line').filter((l) => l.getAttribute('class') === 'fly-tile-spine'),
    );
    expect(spineLines.length).toBeGreaterThan(3);
    // 4 px in from the column's start edge: tile-local x 4 (+ 0.5 for the pixel centre).
    expect(spineLines.every((l: FakeNode) => l.getAttribute('x1') === '4.5')).toBe(true);
    expect(spineLines.every((l: FakeNode) => l.getAttribute('stroke') === 'ink-border')).toBe(true);
  });
});

describe('measureSpines', () => {
  const root = (rect: Partial<DOMRect>) =>
    ({
      querySelectorAll: () => [{ getBoundingClientRect: () => ({ height: 100, ...rect }) }],
    }) as unknown as ParentNode;

  it('puts the line 4px in from the start edge and 6px down, in document coordinates', () => {
    const [s] = measureSpines(root({ left: 260, right: 900, top: 100, bottom: 700 }), 0, 1000, false);
    expect(s).toEqual({ x: 264, top: 1106, bottom: 1700 });
  });

  it('mirrors in RTL, as spine.css does', () => {
    const [s] = measureSpines(root({ left: 260, right: 900, top: 100, bottom: 700 }), 0, 0, true);
    expect(s!.x).toBe(895);
  });

  it('skips a spine with no box', () => {
    expect(measureSpines(root({ height: 0 }), 0, 0, false)).toEqual([]);
  });
});

describe('the holes', () => {
  it('shares its API on mount and withdraws it on unmount (V-22)', () => {
    const ctx = makeCtx();
    const fam = createHoles();
    expect(fam.minTier).toBe(1);
    fam.mount(ctx);
    const api = ctx.read<HolesApi>('holes');
    expect(typeof api?.open).toBe('function');
    expect(typeof api?.close).toBe('function');
    expect(typeof api?.closeAll).toBe('function');
    fam.unmount();
    expect(ctx.read<HolesApi>('holes')).toBeUndefined();
  });

  it("opens a funnel in `under`, after the strip's tiles, and closes it", () => {
    const ctx = makeCtx();
    const ribbon = createRibbon();
    const holes = createHoles();
    ribbon.mount(ctx);
    holes.mount(ctx);
    const f = frame();
    holes.frame(f);
    ctx.read<HolesApi>('holes')!.open(3400, 60);
    const under = ctx.layers.under.children;
    expect(under).toHaveLength(SEGMENTS + 1);
    const hole = under[under.length - 1]!;
    expect(hole.getAttribute('class')).toContain('fly-hole');
    expect(ctx.planes[ctx.planes.length - 1]!.layer).toBe('under');
    // Centred on the strip, around its row.
    const rect = ctx.planes[ctx.planes.length - 1]!.rect;
    expect(rect.x + rect.w / 2).toBe((stripDesktop.left + stripDesktop.right) / 2);
    expect(rect.y + rect.h / 2).toBe(3400);
    // Filled with the subtle ground, ringed, with the grid going down into it.
    expect(hole.find('circle')[0]!.getAttribute('fill')).toBe('ink-subtle');
    expect(hole.find('circle').length).toBe(funnelRings(60).length);
    expect(hole.find('path')[0]!.getAttribute('d')).toContain('Q');
    ctx.read<HolesApi>('holes')!.close(3400);
    expect(ctx.layers.under.children).toHaveLength(SEGMENTS);
  });

  it('closeAll and unmount remove every hole', () => {
    const ctx = makeCtx();
    const holes = createHoles();
    holes.mount(ctx);
    holes.frame(frame());
    const api = ctx.read<HolesApi>('holes')!;
    api.open(100, 30);
    api.open(900, 40);
    expect(ctx.layers.under.children).toHaveLength(2);
    api.closeAll();
    expect(ctx.layers.under.children).toHaveLength(0);
    api.open(100, 30);
    holes.unmount();
    expect(ctx.layers.under.children).toHaveLength(0);
  });

  it('rings shrink and the grid continuation lies inside the rim', () => {
    const rings = funnelRings(100);
    expect(rings[0]).toBe(100);
    rings.slice(1).forEach((r, i) => expect(r).toBeLessThan(rings[i]!));
    const { cols, rows } = funnelLines({ left: 0, right: 600, top: 0, bottom: 9999 }, 300, 500, 100);
    expect(cols.length).toBeGreaterThan(0);
    expect(rows.length).toBeGreaterThan(0);
    for (const c of [...cols, ...rows]) expect(c.half).toBeLessThanOrEqual(100);
  });
});
