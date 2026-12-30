import { describe, it, expect } from 'vitest';
import {
  orderNavItems,
  SIDEBAR_NAV,
  SIDEBAR_PINNABLE,
  isNavGroup,
  sidebarPlaces,
  sidebarSegments,
} from '@/lib/sidebar-nav';
import feed from '@/locales/en/feed.json';
import { SIDEBAR_NAV_IDS, SIDEBAR_PINNABLE_IDS, parseSidebarPref } from '@/lib/home-widgets';

const ids = (
  items: {
    id: string;
  }[],
) => items.map((i) => i.id);

describe('orderNavItems', () => {
  const items = [
    {
      id: 'a',
    },
    {
      id: 'b',
    },
    {
      id: 'c',
    },
    {
      id: 'd',
    },
  ];

  it('returns the default order (a copy) when order is empty', () => {
    const out = orderNavItems(items, []);
    expect(ids(out)).toEqual(['a', 'b', 'c', 'd']);
    expect(out).not.toBe(items);
  });

  it('applies a full permutation', () => {
    expect(ids(orderNavItems(items, ['c', 'a', 'd', 'b']))).toEqual(['c', 'a', 'd', 'b']);
  });

  it('is forward-safe: ids absent from order keep their default position afterwards', () => {
    // Saved order predates the arrival of 'c' and 'd' — they must still appear.
    expect(ids(orderNavItems(items, ['b', 'a']))).toEqual(['b', 'a', 'c', 'd']);
  });

  it('ignores unknown ids in the saved order', () => {
    expect(ids(orderNavItems(items, ['ghost', 'b', 'a']))).toEqual(['b', 'a', 'c', 'd']);
  });

  it('drops duplicate ids in the saved order', () => {
    expect(ids(orderNavItems(items, ['a', 'a', 'b']))).toEqual(['a', 'b', 'c', 'd']);
  });
});

describe('SIDEBAR_NAV', () => {
  it('has unique, stable ids on every item', () => {
    const all = ids(SIDEBAR_NAV);
    expect(new Set(all).size).toBe(all.length);
  });

  it('gives group ids a `group:` prefix', () => {
    for (const item of SIDEBAR_NAV) {
      if (isNavGroup(item)) expect(item.id).toBe(`group:${item.group}`);
    }
  });

  /**
   * This used to assert `item.id === item.href` for leaves, which is how ids
   * are *minted* but not what they mean. An id is the key a user's saved rail
   * order and hidden set are validated against (`SIDEBAR_NAV_IDS` in
   * `lib/home-widgets.ts`), so it has to outlive the destination: when Explore
   * moved from `/search` to `/explore` — `/search` being `noindex` while
   * `/explore` was the page actually listed in the sitemap — keeping the id
   * would have been a silent data migration that dropped the entry from every
   * saved order.
   *
   * So the invariant is membership in the stable set, not equality with href.
   * That is also the check that would have caught the migration: adding a nav
   * item without registering its id makes it unorderable and unhideable, and
   * nothing else notices.
   */
  it('draws every orderable id from the stable registered set', () => {
    for (const item of SIDEBAR_NAV) {
      // Admin is pinned and deliberately absent from the registry.
      if (item.id === '/admin') continue;
      expect(
        SIDEBAR_NAV_IDS as readonly string[],
        `${item.label} (${item.id}) is not in SIDEBAR_NAV_IDS, so a user cannot ` +
          'reorder or hide it and an existing saved order silently drops it.',
      ).toContain(item.id);
    }
  });

  it('registers no id that the nav no longer has', () => {
    const live = new Set(SIDEBAR_NAV.map((i) => i.id));
    const orphans = (SIDEBAR_NAV_IDS as readonly string[]).filter((id) => !live.has(id));
    expect(orphans, 'SIDEBAR_NAV_IDS entries with no matching nav item.').toEqual([]);
  });
});

describe('a place added after a viewer saved their arrangement', () => {
  // A saved Layout from before /news was in the sidebar (2026-11-23): a full custom order and a hidden place.
  const saved = parseSidebarPref({
    order: ['/store', '/games', '/library', '/communities', '/predictions', '/developer', '/services', '/ventures'],
    hidden: ['/communities'],
  });

  it('still shows the new place, after the saved ones, without disturbing their order', () => {
    const placed = sidebarPlaces(saved.order, saved.hidden).map((i) => i.id);
    expect(placed).toEqual([
      '/store',
      '/games',
      '/library',
      '/predictions',
      '/developer',
      '/services',
      '/ventures',
      '/news',
      // Admin is never in a saved order and stays last; the rail drops it for non-admins.
      '/admin',
    ]);
  });

  it('sits in its default place for a viewer with no arrangement, and a viewer can move or hide it', () => {
    const fresh = sidebarPlaces([], []).map((i) => i.id);
    expect(fresh[fresh.indexOf('/games') + 1]).toBe('/news');
    const pref = parseSidebarPref({ order: ['/news', '/games'], hidden: ['/news'] });
    expect(pref.order).toEqual(['/news', '/games']);
    expect(pref.hidden).toEqual(['/news']);
    expect(sidebarPlaces(pref.order, pref.hidden).map((i) => i.id)).not.toContain('/news');
  });
});

describe('a place taken out of the sidebar after a viewer saved their arrangement (RMexcHange, 2026-12-15)', () => {
  // RMexcHange had a pin from 2026-12-04 to 2026-12-15 and moved to the /services hub. A Layout saved meanwhile still
  // names it in its order and its hidden set.
  const raw = {
    order: ['/predictions', '/rmexchange', '/store', '/games'],
    hidden: ['/rmexchange', '/library'],
    pinned: ['/rmexchange'],
  };

  it('drops the gone place when the saved Layout is read, and keeps the rest of it', () => {
    const pref = parseSidebarPref(raw);
    expect(pref.order).toEqual(['/predictions', '/store', '/games']);
    expect(pref.hidden).toEqual(['/library']);
    expect(pref.pinned).toEqual([]);
  });

  it('draws no pin for it, even when the unparsed arrangement reaches the sidebar', () => {
    const placed = sidebarPlaces(raw.order, raw.hidden).map((i) => i.id);
    expect(placed).not.toContain('/rmexchange');
    expect(placed.slice(0, 3)).toEqual(['/predictions', '/store', '/games']);
    expect(placed).not.toContain('/library');
    expect(SIDEBAR_NAV.some((i) => i.id === '/rmexchange')).toBe(false);
  });
});

describe('places a viewer pins into the sidebar (the Toolbox, 2026-12-18)', () => {
  it('leaves an optional place out until it is pinned, then puts it after Developer and before Admin', () => {
    expect(sidebarPlaces([], []).map((i) => i.id)).not.toContain('/tools');
    const placed = sidebarPlaces([], [], ['/tools']).map((i) => i.id);
    expect(placed[placed.indexOf('/developer') + 1]).toBe('/tools');
    expect(placed.at(-1)).toBe('/admin');
  });

  it('keeps it off the globe and validates every pinnable id', () => {
    expect(SIDEBAR_NAV.some((i) => i.id === '/tools')).toBe(false);
    expect(SIDEBAR_PINNABLE.map((p) => p.id)).toEqual([...SIDEBAR_PINNABLE_IDS]);
  });

  it('reads a saved pin and a saved place in the order, and never hides it', () => {
    const pref = parseSidebarPref({ pinned: ['/tools', '/tools'], order: ['/tools', '/store'], hidden: ['/tools'] });
    expect(pref.pinned).toEqual(['/tools']);
    expect(pref.order).toEqual(['/tools', '/store']);
    expect(pref.hidden).toEqual([]);
    const placed = sidebarPlaces(pref.order, pref.hidden, pref.pinned).map((i) => i.id);
    // Games still leads a saved order that does not place it (sidebarPlaces); the viewer's order follows.
    expect(placed.slice(0, 3)).toEqual(['/games', '/tools', '/store']);
  });

  it('drops a saved place in the order once it is unpinned', () => {
    expect(sidebarPlaces(['/tools', '/store'], [], []).map((i) => i.id)).not.toContain('/tools');
  });
});

describe('sidebarSegments: the sidebar is entirely customizable (owner, 2026-12-18)', () => {
  const shape = (segments: ReturnType<typeof sidebarSegments>) =>
    segments.map((s) => ({ id: s.id, name: s.name, items: s.items.map((l) => l.id) }));

  it('by default: the four words, then the places in their three clusters, Admin never arranged', () => {
    expect(shape(sidebarSegments({ order: [], hidden: [] }))).toEqual([
      { id: 'sections', name: '', items: ['/', '/messages', '/search', '/create'] },
      { id: 'play', name: '', items: ['/games', '/news', '/library', '/communities'] },
      { id: 'trade', name: '', items: ['/store', '/predictions'] },
      { id: 'studio', name: '', items: ['/developer', '/services', '/ventures'] },
    ]);
  });

  it('draws the viewer’s own groups, names and all, and any place left out joins the last group', () => {
    const out = shape(
      sidebarSegments({
        order: [],
        hidden: ['/news'],
        pinned: ['/tools'],
        segments: [
          { id: 'a', name: '', items: ['/search', '/tools', '/'] },
          { id: 'b', name: 'Play', items: ['/games', '/news'] },
        ],
      }),
    );
    expect(out[0]).toEqual({ id: 'a', name: '', items: ['/search', '/tools', '/'] });
    // Hidden places drop out; the rest of the places (and the words not placed) follow in the last group.
    expect(out[1]!.name).toBe('Play');
    expect(out[1]!.items.slice(0, 1)).toEqual(['/games']);
    expect(out[1]!.items).not.toContain('/news');
    expect(out[1]!.items).toEqual(expect.arrayContaining(['/messages', '/create', '/store', '/ventures']));
    expect(out.flatMap((s) => s.items)).not.toContain('/admin');
  });

  it('keeps hidden places in their groups for the editor, and leaves an unpinned place out', () => {
    const out = shape(
      sidebarSegments(
        { order: [], hidden: ['/news'], segments: [{ id: 'a', name: '', items: ['/news', '/tools'] }] },
        { includeHidden: true },
      ),
    );
    expect(out[0]!.items[0]).toBe('/news');
    expect(out[0]!.items).not.toContain('/tools');
  });
});

describe('the words of the navigation', () => {
  // `t(place.tKey, …)` is invisible to `pnpm i18n:extract`, so a word that is only in these tables is never sent to be
  // translated: until 2026-12-30 the globe said "Explore" and "Library" in every language. Write a new one in the catalog.
  it('are all in the English catalog, from which they are translated', () => {
    const said = [...SIDEBAR_NAV, ...SIDEBAR_PINNABLE].map((place) => [place.tKey, place.label]);
    expect(said.length).toBeGreaterThan(12);
    expect(feed).toMatchObject(Object.fromEntries(said));
  });
});
