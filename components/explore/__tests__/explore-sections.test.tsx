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

  it('hides the giant outlined title and the drawings from assistive tech', () => {
    expect(html.match(/<p class="xs-title" aria-hidden="true">/g)).toHaveLength(4);
    expect(html.match(/<div class="xs-window" aria-hidden="true"><svg class="xi-lines xs-still"/g)).toHaveLength(4);
    expect(html).toContain(
      '<div class="xs-stage" aria-hidden="true"><canvas class="xs-canvas" data-xw-canvas="sections"></canvas></div>',
    );
  });

  it('frames each still on its hub at the sections’ zoom, the span across the window’s width', () => {
    const games = model.hubs[0]!;
    const span = 1000 / 3;
    // Twice as tall as wide, sliced: on any window up to 1:2 the span fits the width, as the canvas's camera fits it.
    expect(html).toContain(`viewBox="${games.wide.x - span / 2} ${games.wide.y - span} ${span} ${2 * span}"`);
    expect(html).toContain('preserveAspectRatio="xMidYMid slice"');
  });

  it('links the rail to the sections and every card to its thing, with no script', () => {
    // The rail goes to the sidebar, under "Explore", with its room reserved; it is not in the sections.
    expect(html).not.toContain('xs-rail');
    const index = renderToString(<ExploreSidebarIndex model={model} />);
    expect(index).toContain(`<span data-room="${model.hubs.length}"></span>`);
    const at = index.indexOf('<div data-sidebar-local="explore"><div class="xs-rail" aria-hidden="true">');
    expect(at).toBeGreaterThan(-1);
    const rail = index.slice(at, index.indexOf('</ol>', at));
    // The pointer's copy of the index: out of the tab order (the hero's index is the keyboard's).
    expect(rail.match(/tabindex="-1"/g)).toHaveLength(4);
    expect([...rail.matchAll(/href="([^"]+)"/g)].map((m) => m[1])).toEqual([
      '#explore-games',
      '#explore-people',
      '#explore-tags',
      '#explore-posts',
    ]);
    // Off the landing view (a search, another tab) its rows lead back to the sections.
    expect(renderToString(<ExploreSidebarIndex model={model} sectionsHref="/explore" />)).toContain(
      'href="/explore#explore-games"',
    );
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

  it('renders nothing when there is nothing to map', () => {
    expect(renderToString(<ExploreSections model={{ hubs: [], stats: [], ties: [] }} />)).toBe('');
  });
});
