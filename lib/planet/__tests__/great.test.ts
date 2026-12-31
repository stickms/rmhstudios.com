/** The globe as large as a desktop's window: where its names stand (../great/layout.ts), the keys on it (../great/walk.ts), and what lies under a place (../great/tree.server.ts). */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { SIDEBAR_NAV, isNavGroup } from '@/lib/sidebar-nav';
import { MOST, wide } from '../globe/tree';
import { ROOT, bough, great, near, type Mark } from '../great/layout';
import { greatTree } from '../great/tree.server';
import { find, walk, type Spot } from '../great/walk';

vi.mock('@/lib/playtime/playtime.server', () => ({ listRecentGameIds: async () => ['altair', 'nothing'] }));
vi.mock('@/lib/economy/play-limits.server', () => ({ isSelfExcluded: async (id: string) => id === 'out' }));

const words = ['Feed', 'Inbox', 'Explore', 'Create', 'Games & Apps', 'News', 'Library', 'Communities', 'Store'];
const all = [...words, 'Predictions', 'Developer', 'Services', 'Ventures', 'Toolbox'];
const long = ['Startseite', 'Posteingang', 'Entdecken', 'Erstellen', 'Spiele & Anwendungen', 'Entwicklerbereich'];
const under = ['Notifications', 'Adaptive Intelligence', 'Books', 'Dates and time', 'My reading'];
const roots = ['Search', 'Sign in', 'Settings', 'Help'];

describe('the great tree', () => {
  const windows = [
    [1280, 800],
    [1440, 900],
    [1920, 1080],
    [2560, 1080],
    [1024, 768],
    [1024, 1366],
    [1280, 560],
  ] as const;
  it.each(windows)('has every name in a window of %i by %i, inside the glass, and none over another', (w, h) => {
    for (const list of [words, all, long, [...all, 'Admin', 'Inbox']])
      for (const coarse of [false, true]) {
        const tree = great(
          { w, h, coarse },
          list.map(wide),
          list.map(() => under.map(wide)),
          roots.map(wide),
          2,
        );
        const marks: Mark[] = [...tree.places, ...tree.twigs, ...tree.roots];
        const boxes = marks.map(({ at: [x, y], size, wide: long }) => ({
          x: x * tree.r,
          y: y * tree.r,
          w: (long * tree.r) / 2,
          h: size * tree.r * 0.4,
        }));
        expect(tree.places).toHaveLength(list.length);
        for (const { x, y, w: half, h: high } of boxes) {
          expect(Math.abs(x) + half).toBeLessThanOrEqual(w / 2);
          expect(Math.abs(y) + high).toBeLessThanOrEqual(h / 2);
          expect(Math.hypot(Math.abs(x) + half, y)).toBeLessThan(tree.r);
        }
        boxes.forEach((a, i) => {
          for (const b of boxes.slice(i + 1))
            expect(Math.abs(a.x - b.x) >= a.w + b.w || Math.abs(a.y - b.y) >= a.h + b.h).toBe(true);
        });
        // The great ones are great, and the small ones can be read.
        if (h > 700)
          for (const { size, wide: long } of tree.places) expect(size * tree.r > 30 || long > 0.4).toBe(true);
        for (const { size } of tree.twigs) expect(size * tree.r).toBeGreaterThanOrEqual(15 - 1e-9);
        if (coarse && h > 700 && list === all) expect(tree.band * tree.r).toBeGreaterThan(40);
      }
  });

  it('gives each place its limb, the roots theirs, and each small name a bough that ends at it', () => {
    const tree = great(
      { w: 1440, h: 900 },
      all.map(wide),
      all.map(() => under.map(wide)),
      roots.map(wide),
      null,
    );
    expect(tree.limbs.filter(Boolean)).toHaveLength(all.length + roots.length + 3);
    expect(tree.limbs[ROOT]).toBeDefined();
    expect(tree.boughs).toHaveLength(tree.twigs.length * 4);
    tree.twigs.forEach((twig, i) => {
      const [of, from, x, y] = tree.boughs.slice(i * 4) as unknown as [number, number, number, number];
      expect(of).toBe(twig.of);
      const [ex, ey] = bough(tree.limbs[of]!, from, [x, y]).at(-1)!;
      expect([ex, ey]).toEqual([expect.closeTo(twig.knot[0], 5), expect.closeTo(twig.knot[1], 5)]);
    });
    tree.places.forEach(({ knot }, i) => {
      expect(near(knot, tree.limbs[i]!)).toBeLessThan(0.02);
      expect(near([knot[0], knot[1] + 0.2], tree.limbs[i]!)).toBeGreaterThan(0.03);
    });
  });
});

describe('the keys on it', () => {
  const tree = { places: 5, under: [2, 0, 3, 0, 1], roots: 4 };
  const go = (at: Spot, ...keys: ('up' | 'down' | 'left' | 'right')[]) =>
    keys.reduce((spot, key) => walk(tree, spot, key), at);
  it('go down a side to the roots and up again, out along a limb and in, and over the trunk', () => {
    expect(go({ of: 0 }, 'down')).toEqual({ of: 2 });
    expect(go({ of: 1 }, 'down', 'down')).toEqual({ root: 3 });
    expect(go({ of: 4 }, 'down')).toEqual({ root: 0 });
    expect(go({ root: 0 }, 'up')).toEqual({ of: 4 });
    expect(go({ root: 3 }, 'up')).toEqual({ of: 3 });
    expect(go({ root: 1 }, 'right', 'right', 'right')).toEqual({ root: 3 });
    // The even ones are left of the trunk.
    expect(go({ of: 2 }, 'left', 'left')).toEqual({ of: 2, nth: 1 });
    expect(go({ of: 2, nth: 1 }, 'right', 'right', 'right')).toEqual({ of: 3 });
    expect(go({ of: 0 }, 'left', 'left', 'left', 'left')).toEqual({ of: 0, nth: 1 });
    expect(go({ of: 4 }, 'right')).toEqual({ of: 4 });
    expect(go({ of: 0 }, 'up')).toEqual({ of: 0 });
  });
  it('find a place by its first letters, then by a word in it, whatever its accents', () => {
    const list = ['Games & Apps', 'Library', 'Überblick', 'Slice It!', 'Bibliothek'];
    expect([find(list, 'lib'), find(list, 'app'), find(list, 'uber'), find(list, 'lioth'), find(list, 'zz')]).toEqual([
      1, 0, 2, 4, -1,
    ]);
    expect(find(list, ' ')).toBe(-1);
  });
});

describe('what lies under the places', () => {
  it('is there for each of them, for a visitor, a member and an admin', async () => {
    const ids = SIDEBAR_NAV.flatMap((item) => (isNavGroup(item) ? item.children : [item])).map(({ id }) => id);
    expect(ids.length).toBeLessThan(MOST);
    const visitor = await greatTree('en', null);
    for (const id of ids) if (id !== '/admin') expect(visitor.places[id]?.length, id).toBeGreaterThan(1);
    expect(visitor.places['/admin']).toBeUndefined();
    expect(visitor.roots.map(({ href }) => href)).toEqual(['/explore', '/login', '/settings', '/help']);
    const admin = await greatTree('en', { id: 'u1', handle: 'ada', isAdmin: true });
    expect(admin.places['/admin']).toBeDefined();
    expect(admin.roots[1]!.href).toBe('/u/ada');
    // What they played last leads, and an id that is no title of ours is left out.
    expect(admin.places['/games']!.map(({ href }) => href).slice(0, 2)).toEqual(['/altair', '/games?kind=app']);
    for (const leaves of Object.values(admin.places))
      expect(new Set(leaves.map(({ href }) => href)).size).toBe(leaves.length);
  });
  it('has no coin games for one who has excluded themselves', async () => {
    const { places } = await greatTree('en', { id: 'out', isAdmin: false });
    expect(places['/predictions']!.some(({ href }) => href.startsWith('/predictions'))).toBe(false);
  });
  it('calls the services and the ventures by their names', async () => {
    const { places } = await greatTree('en', null);
    const table = readFileSync(join(process.cwd(), 'components/hubs/identities.ts'), 'utf8');
    const names = new Map(
      [...table.matchAll(/href: '([^']+)', name: '([^']+)'/g)].map(([, href, name]) => [href, name]),
    );
    expect(names.size).toBeGreaterThan(10);
    for (const { href, word } of [...places['/services']!, ...places['/ventures']!]) expect(names.get(href)).toBe(word);
  });
});
