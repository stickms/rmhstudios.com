/**
 * Explore's sections as the server renders them, which is also all a browser without script gets: a section per hub
 * in the index's order, each a landmark named by its real heading, with the giant title hidden from assistive tech, a
 * still drawing of the cluster, the hub's things as links, and the rail's rows as links to the sections. The zoom's
 * canvas is an empty box until its stage draws it.
 */
import { describe, expect, it, vi } from 'vitest';
import { renderToString } from 'react-dom/server';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (k: string, o: Record<string, unknown> = {}) =>
      String((o.count === 1 && o.defaultValue_one) || o.defaultValue || k).replace(/\{\{(\w+)\}\}/g, (_, v) =>
        String(o[v]),
      ),
    i18n: { language: 'en' },
  }),
}));
vi.mock('@tanstack/react-router', () => ({
  Link: ({ children, to, search, ...rest }: { children: unknown; to: string; search?: Record<string, string> }) => (
    <a href={search ? `${to}?${new URLSearchParams(search).toString()}` : to} {...rest}>
      {children as never}
    </a>
  ),
}));
vi.mock('@/components/feed/RMHarkCard', () => ({
  RMHarkCard: ({ item }: { item: { id: string } }) => <article data-feed-post={item.id} />,
}));
vi.mock('@/components/Providers', () => ({ useSession: () => ({ data: null, isPending: false }) }));
vi.mock('@/components/ui/UserAvatar', () => ({ UserAvatar: () => null }));
// The rail is portalled under "Explore" in the site's sidebar; here the portal is drawn in place, marked, so the test
// can see what goes there.
vi.mock('@/components/shell/sidebar-slot', () => ({
  SidebarLocal: ({ children, section }: { children: unknown; section: string }) => (
    <div data-sidebar-local={section}>{children as never}</div>
  ),
  SidebarLocalRoom: ({ rows }: { rows: number }) => <span data-room={rows} />,
}));
vi.mock('@/components/discovery/WhyTrending', () => ({ WhyTrending: () => null }));
vi.mock('../explore-index.css', () => ({}));
vi.mock('../explore-sections.css', () => ({}));

import { ExploreSections, ExploreSidebarIndex } from '../ExploreSections';
import { layoutExploreIndex } from '@/lib/explore-index';
import type { DiscoveryData } from '@/components/feed/ExploreRecommendations';
import type { FeedItem } from '@/lib/feed-types';

const model = layoutExploreIndex([
  { id: 'games', href: '/games', leaves: [{ key: 'a', title: 'Altair', href: '/altair', image: '/images/a.webp' }] },
  {
    id: 'people',
    href: '/explore?tab=people',
    leaves: [{ key: 'u', title: 'Ana', href: '/u/ana', image: '/a.png', round: true }],
    total: 24,
  },
  { id: 'tags', href: '/explore?tab=posts', leaves: [{ key: 'rust', title: '#rust', href: '/tag/rust' }] },
  { id: 'posts', href: '/', leaves: [{ key: 'p1', title: 'Hello', href: '/u/ana/post/p1' }] },
]);
const discovery: DiscoveryData = {
  trendingTags: [{ tag: 'rust', count: 12 }],
  hotPosts: [{ id: 'p1' } as unknown as FeedItem],
  suggestedUsers: [{ id: 'u', name: 'Ana', image: null, handle: 'ana', followerCount: 3 }],
  communities: [],
  libraryDocs: [],
};

describe('ExploreSections', () => {
  const html = renderToString(<ExploreSections model={model} discovery={discovery} />);

  it('gives each hub a section in the index order, named by its heading', () => {
    const sections = [
      ...html.matchAll(/<section id="([^"]+)" class="xs-section" data-hub="([^"]+)"[^>]*aria-labelledby="([^"]+)"/g),
    ];
    expect(sections.map((m) => m[2])).toEqual(['games', 'people', 'tags', 'posts']);
    for (const [, id, , label] of sections) {
      expect(label).toBe(`${id}-name`);
      expect(html).toContain(`<h2 id="${label}" class="xs-head__name">`);
    }
  });

  // Meniscus (spec chunk 3): the sections are titled lists on the ground. The Editions windows onto the web, their
  // still drawings, the sticky camera canvas and the giant outlined names are gone; the map is the hero's alone.
  it('draws no window, still, camera canvas or giant title, and no section numbers', () => {
    expect(html).not.toContain('xs-window');
    expect(html).not.toContain('xs-still');
    expect(html).not.toContain('data-xw-canvas');
    expect(html).not.toContain('xs-title');
    expect(html).not.toContain('xs-head__num');
  });

  it('runs games and apps as a row of art tiles, each a link with its name in text', () => {
    expect(html).toContain('xs-cards xs-cards--art');
    expect(html).toMatch(/<a href="\/altair" class="xs-art">/);
  });

  it('links the rail to the sections and every card to its thing, with no script', () => {
    // The rail goes to the sidebar, under "Explore", with its room reserved; it is not in the sections.
    expect(html).not.toContain('xs-rail');
    const index = renderToString(<ExploreSidebarIndex model={model} />);
    expect(index).toContain(`<span data-room="${model.hubs.length}"></span>`);
    const at = index.indexOf('<div data-sidebar-local="explore"><div class="xs-rail">');
    expect(at).toBeGreaterThan(-1);
    const rail = index.slice(at, index.indexOf('</ol>', at));
    // The desktop's one index (the hero's own hides from 1024px): in the tab order and read by a screen reader.
    expect(rail).not.toContain('tabindex="-1"');
    expect(rail).not.toContain('aria-hidden');
    // Each row filters the page to its section (owner, 2026-12-18: "the explore page tabs dont ... apply any filters").
    expect([...rail.matchAll(/href="([^"]+)"/g)].map((m) => m[1])).toEqual([
      '/explore?section=games',
      '/explore?section=people',
      '/explore?section=tags',
      '/explore?section=posts',
    ]);
    // The section shown on its own is the current row.
    const current = renderToString(<ExploreSidebarIndex model={model} current="people" />);
    expect(current).toMatch(/<li data-hub="people" data-current=""[^>]*><a href="\/explore\?section=people" class="xi-index__row" aria-current="page">/);
    expect(html).toContain('href="/altair"');
    expect(html).toContain('href="/u/ana"');
    expect(html).toContain('href="/tag/rust"');
    expect(html).toContain('data-feed-post="p1"');
    expect(html).toMatch(
      /<a href="\/explore\?tab=people" class="xs-head__all" aria-describedby="explore-people-name">See all<\/a>/,
    );
  });

  it('falls back to the hub’s own leaves when the discovery payload is missing', () => {
    const bare = renderToString(<ExploreSections model={model} />);
    expect(bare).toContain('<a href="/u/ana" class="xs-card__link"><span dir="auto">Ana</span></a>');
    expect(bare).toContain('<a href="/u/ana/post/p1" class="xs-card__link">');
  });

  it('shows one section on its own, current from the start, as a grid with no row arrows', () => {
    const one = renderToString(<ExploreSections model={model} discovery={discovery} only="games" />);
    expect(one).toMatch(/<div class="xs" data-only="" data-current="games">/);
    expect(one.match(/data-xs-section=""/g)).toHaveLength(1);
    expect(one).toContain('data-hub="games"');
    expect(one).not.toContain('data-hub="people"');
    expect(one).not.toContain('xs-arrows');
  });

  it('renders nothing when there is nothing to map', () => {
    expect(renderToString(<ExploreSections model={{ hubs: [], stats: [], ties: [] }} />)).toBe('');
  });
});
