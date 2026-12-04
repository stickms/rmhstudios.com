/**
 * Explore's index as the server renders it: a numbered index of the hubs and a map whose every node is a link, in
 * reading order (a hub, then its leaves), with a name in the accessibility tree. No script is attached to any of it.
 */
import { describe, expect, it, vi } from 'vitest';
import { renderToString } from 'react-dom/server';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({ t: (k: string, o?: Record<string, unknown>) => String(o?.defaultValue ?? k) }),
}));
vi.mock('@tanstack/react-router', () => ({
  Link: ({ children, to, search, ...rest }: { children: unknown; to: string; search?: Record<string, string> }) => (
    <a href={search ? `${to}?${new URLSearchParams(search).toString()}` : to} {...rest}>
      {children as never}
    </a>
  ),
}));
vi.mock('../explore-index.css', () => ({}));

import { ExploreIndex } from '../ExploreIndex';
import { layoutExploreIndex } from '@/lib/explore-index';

const model = layoutExploreIndex([
  {
    id: 'games',
    href: '/games',
    leaves: [
      { key: 'a', title: 'Altair', href: '/altair', image: '/images/a.webp' },
      { key: 'b', title: 'Off site', href: 'https://example.com/b' },
    ],
  },
  {
    id: 'people',
    href: '/explore?tab=people',
    leaves: [{ key: 'u', title: 'Ana', href: '/u/ana', image: '/a.png', round: true }],
  },
  { id: 'tags', href: '/explore?tab=posts', leaves: [] },
]);

describe('ExploreIndex', () => {
  const html = renderToString(<ExploreIndex model={model} />);
  const hrefs = [...html.matchAll(/<a [^>]*href="([^"]+)"/g)].map((m) => m[1]);

  it('numbers the hubs that hold something, and skips the empty ones', () => {
    expect(html).toContain('Games</span><span class="xi-index__num">01</span>');
    expect(html).toContain('People</span><span class="xi-index__num">02</span>');
    expect(html).not.toContain('Trending');
  });

  it('links every node in reading order: the index, then each hub followed by its leaves', () => {
    expect(hrefs).toEqual([
      '/games',
      '/explore?tab=people',
      '/games',
      '/altair',
      'https://example.com/b',
      '/explore?tab=people',
      '/u/ana',
    ]);
  });

  it('names every leaf with text, and keeps pictures decorative', () => {
    expect(html).toContain('<span class="xi-leaf__label">Altair</span>');
    expect(html).toContain('alt=""');
    expect(html).toContain('xi-leaf__pic--round');
    expect(html).toMatch(/rel="noopener"/);
  });

  it('places nodes with numbers only (both layouts), which the stylesheet turns into positions', () => {
    expect(html).toMatch(/style="--x:[\d.]+;--y:[\d.]+;--tx:[\d.]+;--ty:[\d.]+"/);
  });

  it('renders nothing when there is nothing to map', () => {
    expect(renderToString(<ExploreIndex model={{ hubs: [], ties: [] }} />)).toBe('');
  });
});
