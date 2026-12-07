/** The web's node table: hubs, then leaves, then dust, each at the model's own coordinates. */
import { describe, expect, it } from 'vitest';
import { DUST, HUB_IDS, dustPoints, layoutExploreIndex } from '@/lib/explore-index';
import { homeNodes } from '../web/nodes';

const model = layoutExploreIndex(
  HUB_IDS.map((id, h) => ({
    id,
    href: `/${id}`,
    leaves: Array.from({ length: 3 + (h % 4) }, (_, i) => ({ key: `${id}${i}`, title: `${id} ${i}`, href: `/${id}/${i}` })),
  })),
);

describe('homeNodes', () => {
  for (const layout of ['wide', 'tall'] as const) {
    it(`indexes hubs, leaves and dust to the model's ${layout} coordinates`, () => {
      const n = homeNodes(model, layout);
      expect(n.hubs).toBe(model.hubs.length);
      model.hubs.forEach((hub, i) => {
        expect([n.x[i], n.y[i]]).toEqual([hub[layout].x, hub[layout].y]);
        expect(n.parent[i]).toBe(-1);
        expect(n.leafCount[i]).toBe(hub.leaves.length);
        hub.leaves.forEach((leaf, j) => {
          const at = n.leafStart[i]! + j;
          expect([n.x[at], n.y[at]]).toEqual([leaf[layout].x, leaf[layout].y]);
          expect(n.parent[at]).toBe(i);
        });
        expect(n.dustCount[i]).toBe(DUST.count);
        dustPoints(hub, layout).forEach((p, j) => {
          const at = n.dustStart[i]! + j;
          expect([n.x[at], n.y[at]]).toEqual([p.x, p.y]);
          expect(n.parent[at]).toBe(i);
        });
      });
      const total = model.hubs.reduce((s, h) => s + 1 + h.leaves.length + DUST.count, 0);
      expect(n.count).toBe(total);
      expect(n.x.length).toBe(total);
    });
  }

  it('is cached per model and layout, and its cross lines run from a leaf to another hub', () => {
    const n = homeNodes(model, 'wide');
    expect(homeNodes(model, 'wide')).toBe(n);
    expect(homeNodes(model, 'tall')).not.toBe(n);
    expect(n.cross.length).toBeGreaterThan(0);
    for (const [leaf, hub] of n.cross) {
      expect(leaf).toBeGreaterThanOrEqual(n.hubs);
      expect(hub).toBeLessThan(n.hubs);
      expect(n.parent[leaf]).not.toBe(hub);
    }
  });
});
