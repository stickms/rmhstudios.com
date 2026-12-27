/**
 * Explore's index as the server renders it: a numbered index of the hubs and a map whose every node is a link, in
 * reading order (a hub, then its leaves), with a name in the accessibility tree. No script is attached to any of it.
 */
import { describe, expect, it, vi } from 'vitest';
import { renderToString } from 'react-dom/server';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (k: string, o: Record<string, unknown> = {}) =>
      String((o.count === 1 && o.defaultValue_one) || o.defaultValue || k).replace(/\{\{(\w+)\}\}/g, (_, v) =>
        String(o[v]),
      ),
  }),
}));
vi.mock('@tanstack/react-router', () => ({
  Link: ({
    children,
    to,
    search,
    activeOptions: _a,
    ...rest
  }: {
    children: unknown;
    to: string;
    search?: Record<string, string>;
    activeOptions?: unknown;
  }) => (
    <a href={search ? `${to}?${new URLSearchParams(search).toString()}` : to} {...rest}>
      {children as never}
    </a>
  ),
}));
vi.mock('../explore-index.css', () => ({}));

import { ExploreIndex, sectionFromHash } from '../ExploreIndex';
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
  { id: 'tags', href: '/explore?tab=tags', leaves: [] },
]);

describe('ExploreIndex', () => {
  const html = renderToString(<ExploreIndex model={model} />);
  const hrefs = [...html.matchAll(/<a [^>]*href="([^"]+)"/g)].map((m) => m[1]);

  it('lists the hubs that hold something, and skips the empty ones (no ordinal: the list is ordered already)', () => {
    expect(html).toContain('<a href="/explore?tab=games" class="xi-index__row"><span>Games</span></a>');
    expect(html).toContain('<a href="/explore?tab=people" class="xi-index__row"><span>People</span></a>');
    expect(html).not.toContain('xi-index__num');
    expect(html).not.toContain('Trending');
  });

  // The index's rows and the map's hubs show the hub's section on its own (owner, 2026-12-18); a leaf is a thing.
  it('links every node in reading order: the index (to each section on its own), then each hub followed by its leaves', () => {
    expect(hrefs).toEqual([
      '/explore?tab=games',
      '/explore?tab=people',
      '/explore?tab=games',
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
    expect(renderToString(<ExploreIndex model={{ hubs: [], stats: [], ties: [] }} />)).toBe('');
  });

  it('labels each hub with its real size, on the baseline', () => {
    const withTotal = layoutExploreIndex([
      { id: 'people', href: '/explore?tab=people', leaves: [{ key: 'u', title: 'Ana', href: '/u/ana' }], total: 24 },
    ]);
    expect(renderToString(<ExploreIndex model={withTotal} />)).toMatch(
      /People(<!-- -->)? <span class="xi-hub__count">24<\/span>/,
    );
  });

  it('draws a stat card for each known number, and no stats block without one', () => {
    expect(html).not.toContain('xi-stats');
    const withStats = renderToString(
      <ExploreIndex
        model={{
          ...model,
          stats: [
            { id: 'people', value: 1284 },
            { id: 'games', value: 1 },
          ],
        }}
      />,
    );
    expect(withStats.match(/class="xi-stat"/g)).toHaveLength(2);
    // The caption groups the number as the language writes it and picks the plural; there is no second, large copy.
    expect(withStats).toContain('<p class="xi-stat__caption">1,284 people on RMH</p>');
    expect(withStats).toContain('<p class="xi-stat__caption">1 game or app</p>');
    expect(withStats).not.toContain('xi-stat__value');
    expect(withStats).toContain('data-stat="games"');
  });

  it('leaves the web canvas for its stage, with the SVG web as the fallback', () => {
    expect(html).toContain('<canvas class="xi-canvas" data-xw-canvas="hero" aria-hidden="true"></canvas>');
    expect(html).toContain('class="xi-lines xi-lines--wide"');
  });
});

describe('sectionFromHash', () => {
  it('names a hub section from a location hash, with or without its #', () => {
    expect(sectionFromHash('#explore-games')).toBe('explore-games');
    expect(sectionFromHash('explore-posts')).toBe('explore-posts');
  });
  it('names nothing for any other hash', () => {
    expect(sectionFromHash('')).toBe('');
    expect(sectionFromHash('#explore-nope')).toBe('');
    expect(sectionFromHash('#main-content')).toBe('');
  });
});
