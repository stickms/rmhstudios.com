/**
 * The bands (Sprint 16, 05; REF-F19): boundaries at the midpoint between neighbours, tones that alternate, a single
 * band, none; the family's published layout and its floor rules; and the ribbon's ground following the tones.
 */
import { describe, expect, it } from 'vitest';
import { createBands } from '../families/bands';
import { bandLayout, toneAt, toneSegments } from '../families/floor-math';
import { createRibbon } from '../families/ribbon';
import type { Band } from '../types';
import { frame, makeCtx, type FakeNode } from './floor-fakes';

const band = (id: string, start: number, end: number, tone: 0 | 1): Band => ({ id, start, end, label: id, tone });

const bands = [band('a', 2500, 3200, 0), band('b', 3200, 3800, 1)];

describe('band layout', () => {
  it('starts the first band at its own start and each later one at the midpoint between neighbours', () => {
    const l = bandLayout([band('a', 100, 400, 0), band('b', 420, 900, 1), band('c', 900, 1500, 0)]);
    expect(l.boundaries).toEqual([100, 410, 900]);
    expect(l.tones).toEqual([0, 1, 0]);
    expect(l.end).toBe(1500);
  });

  it('alternates the tone from the bands themselves', () => {
    const l = bandLayout([band('a', 0, 300, 0), band('b', 300, 600, 1), band('c', 600, 900, 0)]);
    expect(toneAt(l, 100)).toBe(0);
    expect(toneAt(l, 299)).toBe(0);
    expect(toneAt(l, 300)).toBe(1);
    expect(toneAt(l, 599)).toBe(1);
    expect(toneAt(l, 600)).toBe(0);
  });

  it('a single band: one rule at its start, tone 0 throughout, ground outside it', () => {
    const l = bandLayout([band('only', 50, 800, 0)]);
    expect(l.boundaries).toEqual([50]);
    expect(toneAt(l, 400)).toBe(0);
    expect(toneAt(l, 10)).toBe(0);
    expect(toneAt(l, 900)).toBe(0);
  });

  it('no bands: no boundaries, tone 0', () => {
    const l = bandLayout([]);
    expect(l.boundaries).toEqual([]);
    expect(toneAt(l, 123)).toBe(0);
    expect(toneSegments(l, 0, 100)).toEqual([{ y0: 0, y1: 100, tone: 0 }]);
  });

  it('splits a tile that holds a boundary in two, and never runs a boundary backwards', () => {
    const l = bandLayout([band('a', 0, 300, 0), band('b', 300, 600, 1)]);
    expect(toneSegments(l, 280, 340)).toEqual([
      { y0: 280, y1: 300, tone: 0 },
      { y0: 300, y1: 340, tone: 1 },
    ]);
    const overlap = bandLayout([band('a', 0, 500, 0), band('b', 100, 700, 1)]);
    expect(overlap.boundaries[1]!).toBeGreaterThanOrEqual(overlap.boundaries[0]!);
  });
});

describe('the family', () => {
  it('publishes its layout on mount, republishes on a change, withdraws it on unmount', () => {
    const ctx = makeCtx();
    const fam = createBands();
    fam.mount(ctx);
    expect(ctx.shared.get('bands')).toBeDefined();
    fam.frame(frame({ bands }));
    const share = ctx.shared.get('bands') as { version: number; layout: { boundaries: number[] } };
    expect(share.layout.boundaries).toEqual([2500, 3200]);
    const v = share.version;
    fam.frame(frame({ bands }));
    expect((ctx.shared.get('bands') as { version: number }).version).toBe(v);
    fam.unmount();
    expect(ctx.shared.has('bands')).toBe(false);
  });

  it('draws a 1px muted rule across the floor at each boundary in the window, none for none', () => {
    const ctx = makeCtx();
    const fam = createBands();
    fam.mount(ctx);
    fam.frame(frame({ bands }));
    const rules = ctx.planes.filter((p) => !p.removed);
    expect(rules).toHaveLength(2);
    expect(rules.every((p) => p.layer === 'floor')).toBe(true);
    const line = rules[0]!.node.find('line')[0]!;
    expect(line.getAttribute('stroke')).toBe('ink-muted');
    expect(rules[0]!.rect.y).toBe(2499);
    fam.frame(frame({ bands: [] }));
    expect(ctx.planes.filter((p) => !p.removed)).toHaveLength(0);
  });

  it('is a tier 0 family', () => {
    expect(createBands().minTier).toBe(0);
  });
});

describe('the ribbon follows the bands', () => {
  it('grounds the strip in the band tones and carries each rule across the strip', () => {
    const ctx = makeCtx();
    const bandsFam = createBands();
    const ribbon = createRibbon();
    ribbon.mount(ctx);
    bandsFam.mount(ctx);
    const f = frame({ bands });
    ribbon.frame(f);
    bandsFam.frame(f);
    ribbon.frame(f);
    const fills = new Set<string>();
    let rules = 0;
    for (const p of ctx.planes) {
      if (p.layer !== 'under') continue;
      for (const r of p.node.find('rect') as FakeNode[]) fills.add(r.getAttribute('fill') ?? '');
      rules += p.node.find('line').filter((l) => l.getAttribute('class') === 'fly-tile-band').length;
    }
    expect(fills.has('ink-bg')).toBe(true);
    expect(fills.has('ink-subtle')).toBe(true);
    expect(rules).toBe(2);
  });
});
