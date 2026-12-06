import { describe, expect, it } from 'vitest';
import {
  DUST,
  MAX_LEAVES,
  dustPath,
  dustPoints,
  TALL_H,
  WIDE_H,
  layoutExploreIndex,
  exploreStats,
  spokePath,
  tiePath,
  type IndexHubInput,
} from '@/lib/explore-index';

const leaves = (n: number, prefix = 'x') =>
  Array.from({ length: n }, (_, i) => ({ key: `${prefix}${i}`, title: `${prefix} ${i}`, href: `/${prefix}/${i}` }));

const input: IndexHubInput[] = [
  { id: 'games', href: '/games', leaves: leaves(20, 'g') },
  { id: 'people', href: '/explore?tab=people', leaves: leaves(5, 'p') },
  { id: 'tags', href: '/explore?tab=posts', leaves: [] },
];

describe('the explore index layout', () => {
  it('drops empty hubs, caps leaves and counts what each hub holds', () => {
    const model = layoutExploreIndex(input);
    expect(model.hubs.map((h) => h.id)).toEqual(['games', 'people']);
    expect(model.hubs[0]!.leaves).toHaveLength(MAX_LEAVES);
    expect(model.hubs[0]!.count).toBe(20);
  });

  it('is deterministic, so the server and every browser draw the same graph', () => {
    expect(layoutExploreIndex(input)).toEqual(layoutExploreIndex(input));
  });

  it('keeps every point inside both spaces', () => {
    for (const hub of layoutExploreIndex(input).hubs) {
      for (const p of [hub.wide, ...hub.leaves.map((l) => l.wide)]) {
        expect(p.x).toBeGreaterThanOrEqual(0);
        expect(p.x).toBeLessThanOrEqual(1000);
        expect(p.y).toBeGreaterThanOrEqual(0);
        expect(p.y).toBeLessThanOrEqual(WIDE_H);
      }
      for (const p of [hub.tall, ...hub.leaves.map((l) => l.tall)]) {
        expect(p.y).toBeLessThanOrEqual(TALL_H);
      }
    }
  });

  it('draws one spoke per leaf and ties only hubs that are present', () => {
    const model = layoutExploreIndex(input);
    expect(spokePath(model.hubs[1]!, 'wide').match(/M/g)).toHaveLength(5);
    expect(model.ties).toEqual([[0, 1]]);
    expect(tiePath(model, 'tall').startsWith('M')).toBe(true);
  });

  it("draws each hub's dust inside its map, the same on every run", () => {
    for (const hub of layoutExploreIndex(input).hubs) {
      for (const layout of ['wide', 'tall'] as const) {
        const dust = dustPath(hub, layout);
        expect(dust).toEqual(dustPath(hub, layout));
        const dots = [...dust.dots.matchAll(/M([\d.]+) ([\d.]+)h0/g)];
        expect(dots).toHaveLength(DUST.count);
        expect(dust.lines.match(/M/g)).toHaveLength(DUST.count);
        for (const [, x, y] of dots) {
          expect(Number(x)).toBeGreaterThanOrEqual(0);
          expect(Number(x)).toBeLessThanOrEqual(1000);
          expect(Number(y)).toBeLessThanOrEqual(layout === 'wide' ? WIDE_H : TALL_H);
        }
        // The SVG's dust and the canvas's are the same points.
        expect(dots.map(([, x, y]) => ({ x: Number(x), y: Number(y) }))).toEqual(dustPoints(hub, layout));
      }
    }
  });
});

describe('the explore index totals and stats', () => {
  it('a hub with no leaves is left out of hubs', () => {
    expect(layoutExploreIndex(input).hubs.some((h) => h.id === 'tags')).toBe(false);
  });

  it('total falls back to count, and honours a larger real total', () => {
    const model = layoutExploreIndex([
      { id: 'games', href: '/games', leaves: leaves(20, 'g') },
      { id: 'people', href: '/explore?tab=people', leaves: leaves(5, 'p'), total: 1200 },
    ]);
    expect(model.hubs[0]!.total).toBe(20);
    expect(model.hubs[1]!.total).toBe(1200);
    expect(model.hubs[1]!.count).toBe(5);
  });

  it('stats drops a null or zero value', () => {
    expect(exploreStats({ people: null, posts: 0, games: 3 })).toEqual([{ id: 'games', value: 3 }]);
  });

  it('stats keeps the order people, posts, games', () => {
    expect(exploreStats({ games: 9, posts: 5, people: 7 }).map((s) => s.id)).toEqual(['people', 'posts', 'games']);
  });
});
