/**
 * The posts family in the flyover (Sprint 16, 20): what the server renders. The only new markup is the surface marker on
 * every state of a post's page, a thread, a custom feed and a series (the skeleton's included, V-25) and `data-fly="composer"`
 * on the reply field, signed in and out. `data-fly-end` is set after hydration only, never in the server markup. Rendered with
 * `react-dom/server`; no jsdom.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { renderToString } from 'react-dom/server';

const ctl = vi.hoisted(() => ({
  session: null as null | { user: { id: string; name: string; image: null } },
  loading: false,
}));

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (k: string, o?: Record<string, unknown>) =>
      String(o?.defaultValue ?? k).replace(/\{\{(\w+)\}\}/g, (_, v) => String(o?.[v] ?? '')),
  }),
}));
vi.mock('@tanstack/react-router', () => ({
  Link: ({ children, to }: { children: unknown; to: unknown }) => <a href={String(to)}>{children as never}</a>,
  useNavigate: () => () => undefined,
  useLocation: ({ select }: { select: (l: { pathname: string }) => unknown }) => select({ pathname: '/thread/t1' }),
}));
vi.mock('@/components/Providers', () => ({
  useSession: () => ({ data: ctl.session, isPending: false }),
  useResolvedUser: () => ({ resolved: null }),
}));
vi.mock('@/components/ui/arrive', () => ({
  useArrival: () => undefined,
  useArrivingKeys: () => () => false,
}));
vi.mock('@/components/ui/confirm-dialog', () => ({ useConfirm: () => async () => true }));
vi.mock('@/components/errors/useRefusalText', () => ({ useRefusalText: () => ({ maybe: () => null }) }));
vi.mock('@tanstack/react-query', () => ({
  useQuery: () => ({ data: undefined, error: null, isError: false }),
  useQueryClient: () => ({ invalidateQueries: async () => undefined }),
}));
vi.mock('@/lib/posts-plus/series-detail.queries', () => ({ seriesDetailQuery: () => ({ queryKey: ['s'] }) }));
vi.mock('@/lib/toast', () => ({ toast: { success: () => undefined, error: () => undefined } }));
vi.mock('../RMHarkCard', () => ({
  RMHarkCard: ({ item }: { item: { id: string } }) => <article className="spine-item" data-feed-post={item.id} />,
}));
vi.mock('../PageLayout', () => ({
  PageLayout: ({ children }: { children: unknown }) => <main>{children as never}</main>,
}));
vi.mock('@/components/feed/PageLayout', () => ({
  PageLayout: ({ children }: { children: unknown }) => <main>{children as never}</main>,
}));
vi.mock('@/components/feed/RMHarkCard', () => ({
  RMHarkCard: ({ item }: { item: { id: string } }) => <article className="spine-item" data-feed-post={item.id} />,
}));
vi.mock('../post-detail/usePostData', () => ({
  usePostData: () => ({
    post: ctl.loading ? null : { id: 'p1', user: { id: 'u1', name: 'Ana' }, replyControl: 'EVERYONE' },
    setPost: () => undefined,
    comments: [],
    setComments: () => undefined,
    loading: ctl.loading,
    loadingComments: false,
    notFound: false,
  }),
}));
vi.mock('../post-detail/useFeedSync', () => ({
  useFeedSync: () => ({ syncToFeed: () => undefined, bumpFeedComment: () => undefined }),
}));
vi.mock('../post-detail/useReplyComposer', () => ({
  useReplyComposer: () => ({
    commentContent: '',
    setCommentContent: () => undefined,
    submitting: false,
    handleSubmit: () => undefined,
  }),
}));
vi.mock('../post-detail/usePostTranslation', () => ({ usePostTranslation: () => ({}) }));
vi.mock('../post-detail/useReplyThread', () => ({ useReplyThread: () => ({}) }));
vi.mock('../post-detail/PostArticle', () => ({
  PostArticle: () => <article className="spine-item" data-stub="post" />,
}));
vi.mock('../post-detail/ReplyList', () => ({ ReplyList: () => null }));
vi.mock('../RelatedPosts', () => ({ RelatedPosts: () => null }));
vi.mock('@/stores/userDisplayStore', () => ({ useFreshUser: (u: unknown) => u }));
vi.mock('@/components/moderation/moderation-ui', () => ({ AdminModerateButton: () => null }));
vi.mock('../AIGenerateButton', () => ({ AIGenerateButton: () => null }));
vi.mock('../MentionTextarea', () => ({ MentionTextarea: () => <textarea /> }));
vi.mock('../UserAvatar', () => ({ UserAvatar: () => null }));

import { PostDetail } from '../PostDetail';
import { ReplyComposer } from '../post-detail/ReplyComposer';
import { ThreadView } from '../ThreadView';
import { FeedPage } from '@/components/discovery/FeedPage';
import { SeriesPage } from '@/components/posts-plus/SeriesPage';

const markers = (html: string) =>
  [...html.matchAll(/ (data-fly(?:-[a-z]+)?|data-flyover-surface)="([^"]*)"/g)].map((m) => `${m[1]}="${m[2]}"`);

const composerProps = {
  post: { id: 'p1', replyControl: 'EVERYONE' } as never,
  postId: 'p1',
  resolvedUser: null,
  composer: {
    commentContent: '',
    setCommentContent: () => undefined,
    submitting: false,
    handleSubmit: () => undefined,
  } as never,
  pathname: '/u/a/post/p1',
};

describe("a post's page", () => {
  it('marks the spine as a thread surface, and the post row is the first thing on it', () => {
    ctl.loading = false;
    ctl.session = null;
    const html = renderToString(<PostDetail postId="p1" />);
    // The page's root div and its spine: the root is the one element React keeps across the loading swap.
    expect(markers(html)).toEqual([
      'data-flyover-surface="thread"',
      'data-flyover-surface="thread"',
      'data-fly="composer"',
    ]);
    expect(html).toContain('<div class="post-page" data-slot="site-main-column" data-flyover-surface="thread">');
    expect(html).not.toContain('data-fly-end');
    // FR-4: the opened post stands at the top of the spine, ahead of the reply field, so it is the first plane.
    expect(html.indexOf('data-stub="post"')).toBeGreaterThan(0);
    expect(html.indexOf('data-stub="post"')).toBeLessThan(html.indexOf('data-fly="composer"'));
    expect(html).toContain('class="post-page"');
  });

  it('marks the loading state as the surface too: the same frame, spine and reply field, with the post reserved', () => {
    ctl.loading = true;
    const html = renderToString(<PostDetail postId="p1" />);
    expect(markers(html)).toEqual([
      'data-flyover-surface="thread"',
      'data-flyover-surface="thread"',
      'data-fly="composer"',
    ]);
    expect(html).toContain('<div class="post-page" data-slot="site-main-column" data-flyover-surface="thread">');
    expect(html).toContain('data-slot="post-article-skeleton"');
    ctl.loading = false;
  });
});

describe('the reply field', () => {
  it('is a composer plane signed in and signed out, and nothing else changed on the row', () => {
    const signedOut = renderToString(<ReplyComposer {...composerProps} sessionUser={null} />);
    expect(markers(signedOut)).toEqual(['data-fly="composer"']);
    const signedIn = renderToString(
      <ReplyComposer {...composerProps} sessionUser={{ id: 'u2', name: 'Ben', image: null }} />,
    );
    expect(markers(signedIn)).toEqual(['data-fly="composer"']);
    expect(signedIn).toContain('<section');
  });
});

describe('a thread', () => {
  it('marks the spine as a thread surface and leaves data-fly-end to the client', () => {
    const html = renderToString(<ThreadView items={[{ id: 'a' }, { id: 'b' }] as never} />);
    expect(html).toContain('data-feed-post="a"');
    expect(markers(html)).toEqual(['data-flyover-surface="thread"']);
  });
});

describe('a custom feed', () => {
  it('marks the loading skeleton as a feed surface (V-25)', () => {
    const html = renderToString(<FeedPage id="f1" />);
    expect(markers(html)).toEqual(['data-flyover-surface="feed"']);
  });
});

describe('a series', () => {
  it('marks the loading skeleton as a thread surface (V-25)', () => {
    const html = renderToString(<SeriesPage id="s1" />);
    expect(markers(html)).toEqual(['data-flyover-surface="thread"']);
  });
});

describe('the loaded custom feed and series (held by their source: both load after mount)', () => {
  const src = (p: string) => readFileSync(join(__dirname, '../../..', p), 'utf8');

  it('mark their spines with no wrapper element, and end after hydration only', () => {
    const feed = src('components/discovery/FeedPage.tsx');
    expect(feed).not.toContain('FlyoverSurface');
    expect(feed).toContain('<Spine flyover="feed" data-fly-end={flyEnd}');
    expect(feed).toContain('useFlyoverEnd(!!view && !view.nextCursor)');
    const series = src('components/posts-plus/SeriesPage.tsx');
    expect(series).not.toContain('FlyoverSurface');
    expect(series).toContain('<Spine flyover="thread" data-fly-end={flyEnd}');
    expect(series).toContain('useFlyoverEnd(!!view)');
  });
});
