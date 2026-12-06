/**
 * VirtualPostList under the 3D world (docs/world.md): while the world is open over the page, the list renders every
 * row, so the world reads the whole feed and each "Load more" gives it the new posts, not only the few rows a window
 * would mount. Rendered with `react-dom/server`; no jsdom.
 */
import { describe, expect, it, vi } from 'vitest';
import { renderToString } from 'react-dom/server';

vi.mock('../RMHarkCard', () => ({
  RMHarkCard: ({ item }: { item: { id: string } }) => <div data-feed-post={item.id} />,
}));

import { rowMode, VirtualPostList } from '../VirtualPostList';
import type { FeedItem } from '@/lib/feed-types';

const item = (id: string) => ({ id, createdAt: '2026-12-01T10:00:00.000Z' }) as unknown as FeedItem;

describe('rowMode', () => {
  it('the server and hydration renders: every row, offscreen cards skipped, nothing measured', () =>
    expect(rowMode({ hydrated: false, worldOpen: false, rows: 0 })).toEqual({
      windowed: false,
      measure: false,
      skipOffscreen: true,
    }));
  it('the flat page: windowed and measured', () =>
    expect(rowMode({ hydrated: true, worldOpen: false, rows: 9 })).toEqual({
      windowed: true,
      measure: true,
      skipOffscreen: false,
    }));
  it('the world open: every row, laid out at its height and measured for the windowed list it returns to', () =>
    expect(rowMode({ hydrated: true, worldOpen: true, rows: 9 })).toEqual({
      windowed: false,
      measure: true,
      skipOffscreen: false,
    }));
  it('the world open before hydration changes nothing the server rendered', () =>
    expect(rowMode({ hydrated: false, worldOpen: true, rows: 0 }).windowed).toBe(false));
});

describe('VirtualPostList', () => {
  it('renders every row on the server, with no windowed marker for the world to wait on', () => {
    const html = renderToString(<VirtualPostList items={[item('a'), item('b'), item('c')]} />);
    expect(html.match(/data-feed-post=/g)).toHaveLength(3);
    expect(html).not.toContain('data-windowed');
    expect(html).toContain('feed-card-cv');
  });
});
