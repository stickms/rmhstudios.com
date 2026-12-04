/**
 * The people and discovery surfaces in the flyover (Sprint 16, 21): what the server renders. The only new markup is the
 * `data-flyover-surface` marker, in every state each surface renders (V-25: a cold load may be checked while a spinner or
 * skeleton shows), `data-fly="row"` on a windowed list's inner box, and `data-fly-end`, which is never in the server
 * HTML. Rendered with `react-dom/server`; no jsdom.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { renderToString } from 'react-dom/server';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (k: string, o?: Record<string, unknown>) => String(o?.defaultValue ?? k),
    i18n: { language: 'en' },
  }),
}));
vi.mock('@tanstack/react-router', () => ({
  Link: ({ children, to }: { children: unknown; to: unknown }) => <a href={String(to)}>{children as never}</a>,
  useNavigate: () => () => undefined,
}));
vi.mock('../RMHarkCard', () => ({
  RMHarkCard: ({ item }: { item: { id: string } }) => <div data-feed-post={item.id} />,
}));
vi.mock('@/components/Providers', () => ({ useSession: () => ({ data: null, isPending: false }) }));
vi.mock('@/components/ui/confirm-dialog', () => ({ useConfirm: () => async () => true }));
vi.mock('@/components/ui/UserAvatar', () => ({ UserAvatar: () => null }));
vi.mock('../ExploreAsk', () => ({ ExploreAsk: () => null }));
vi.mock('../ExploreRecommendations', () => ({ ExploreRecommendations: () => null }));
vi.mock('@/components/discovery/SurpriseButton', () => ({ SurpriseButton: () => null }));

import { VirtualPostList } from '../VirtualPostList';
import { TagColumn } from '../TagColumn';
import { ExploreColumn } from '../ExploreColumn';
import { ProfilePostsPanel } from '../profile-column/ProfilePostsPanel';
import { FollowManager } from '@/components/follows/FollowManager';
import type { FeedItem } from '@/lib/feed-types';
import type { ProfileData } from '@/components/profile/profile-types';

const markers = (html: string) =>
  [...html.matchAll(/ (data-fly(?:-[a-z]+)?|data-flyover-surface)="([^"]*)"/g)].map((m) => m[0].trim());
const item = (id: string) => ({ id, createdAt: '2026-12-01T10:00:00.000Z' }) as unknown as FeedItem;
const read = (path: string) => readFileSync(join(__dirname, '../../..', path), 'utf8');

describe('VirtualPostList', () => {
  it('Off it renders no surface marker; each row box carries data-fly="row", and nothing else is new', () => {
    const html = renderToString(<VirtualPostList items={[item('a'), item('b')]} />);
    expect(markers(html)).toEqual(['data-fly="row"', 'data-fly="row"']);
    expect(html).not.toContain('data-flyover-surface');
    expect(html).not.toContain('data-fly-end');
  });

  it('renders the flyover prop as data-flyover-surface on its root', () => {
    const html = renderToString(<VirtualPostList items={[item('a')]} flyover="discovery" />);
    expect(markers(html)).toEqual(['data-flyover-surface="discovery"', 'data-fly="row"']);
    expect(html.indexOf('data-flyover-surface')).toBeLessThan(html.indexOf('data-fly="row"'));
  });

  it('keeps the row wrapper index attribute the keyboard navigation reads', () => {
    expect(renderToString(<VirtualPostList items={[item('a')]} />)).toContain('data-index="0"');
  });
});

describe('TagColumn', () => {
  it('marks the loading state, the empty state and the list', () => {
    expect(markers(renderToString(<TagColumn tag="rust" />))).toEqual(['data-flyover-surface="discovery"']);
    const empty = { items: [], nextCursor: null, hasMore: false };
    expect(markers(renderToString(<TagColumn tag="rust" initialData={empty} />))).toEqual([
      'data-flyover-surface="discovery"',
    ]);
    const full = { items: [item('a'), item('b')], nextCursor: null, hasMore: false };
    const html = renderToString(<TagColumn tag="rust" initialData={full} />);
    expect(markers(html)).toEqual(['data-flyover-surface="discovery"', 'data-fly="row"', 'data-fly="row"']);
    expect(html).not.toContain('data-fly-end');
  });
});

describe('ProfilePostsPanel', () => {
  const profile = { handle: 'ana', isOwnProfile: false } as unknown as ProfileData;
  const list = (over: Record<string, unknown>) =>
    ({ items: [], loadingItems: false, hasMore: false, sentinelRef: { current: null }, ...over }) as never;

  it('marks the panel as the profile surface while loading, when empty and with posts', () => {
    for (const over of [{ loadingItems: true, hasMore: true }, {}, { items: [item('a'), item('b')] }]) {
      const html = renderToString(<ProfilePostsPanel kind="rmharks" profile={profile} list={list(over)} />);
      expect(markers(html)).toEqual(['data-flyover-surface="profile"']);
      expect(html).not.toContain('data-fly-end');
    }
  });
});

describe('ExploreColumn', () => {
  it('marks the discovery state (no query) as the discovery surface, and nothing else', () => {
    const html = renderToString(<ExploreColumn />);
    expect(markers(html)).toEqual(['data-flyover-surface="discovery"']);
  });

  it('marks the state with a query too (the skeleton, then the results)', () => {
    const html = renderToString(<ExploreColumn initialQuery="rust" />);
    expect(markers(html)).toEqual(['data-flyover-surface="discovery"']);
  });
});

describe('FollowManager', () => {
  it('marks its list root as the profile surface while the list loads', () => {
    const client = new QueryClient();
    const html = renderToString(
      <QueryClientProvider client={client}>
        <FollowManager
          query={{ tab: 'following', filter: 'all', sort: 'name', q: '' } as never}
          onQueryChange={() => undefined}
        />
      </QueryClientProvider>,
    );
    expect(markers(html)).toEqual(['data-flyover-surface="profile"']);
    expect(html).not.toContain('data-fly-end');
  });
});

describe('the community surfaces', () => {
  // These pull the community stores and lazy panels; their markers are checked in the source, and in the browser case.
  it('CommunityPlusBody marks its root, so every tab is the surface', () => {
    expect(read('components/communities/CommunityPlusBody.tsx')).toContain('<div data-flyover-surface="discovery">');
  });
  it('HallOfFamePanel passes the surface to its list', () => {
    expect(read('components/communities/HallOfFamePanel.tsx')).toContain(
      '<VirtualPostList items={items} flyover="discovery" />',
    );
  });
  it('the read-along page marks its root', () => {
    expect(read('components/communities/ReadAlongPage.tsx')).toContain('data-flyover-surface="discovery"');
  });
});
