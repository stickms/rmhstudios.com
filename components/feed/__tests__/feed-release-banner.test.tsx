import { renderToStaticMarkup } from 'react-dom/server';
import { expect, test, vi } from 'vitest';
import type { FeedItem } from '@/lib/feed-types';
import { FeedRelease } from '@/components/feed/FeedRelease';

vi.mock('@tanstack/react-router', () => ({
  Link: ({ to, children, ...rest }: React.ComponentProps<'a'> & { to: string }) => (
    <a href={to} {...rest}>
      {children}
    </a>
  ),
}));

const item = {
  id: 'r1',
  type: 'game_announcement',
  title: 'A game',
  href: '/games/a',
  bannerPath: '/images/a.webp',
  iconPath: '/images/b.webp',
  tags: [],
} as unknown as FeedItem;

// The banner of a lead at the top of the feed is the largest thing on a phone's first screen.
test.each([true, false])('only a lead release that is the first row loads its banner at once (%s)', (first) => {
  const html = renderToStaticMarkup(<FeedRelease item={item} density="lead" first={first} />);
  const [banner, rest] = html.split('lq-release__head');
  expect(banner).toContain(first ? 'loading="eager"' : 'loading="lazy"');
  expect(/fetchpriority="high"/i.test(banner)).toBe(first);
  expect(rest).toContain('loading="lazy"');
});
