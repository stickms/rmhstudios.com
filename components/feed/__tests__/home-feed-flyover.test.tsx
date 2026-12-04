/**
 * The home feed in the flyover (Sprint 16, 06): what the server renders. The only new markup on `/` is Wave 0's
 * `data-flyover-surface="feed"` on both spines (the skeleton's too: on a cold load the installer may check while the
 * skeleton shows, V-25) and `data-fly="composer"` on the composer's row. `data-fly-end` is set after hydration only, and
 * the hidden `h1` stays a plain heading the engine skips by its painted box. Rendered with `react-dom/server`; no jsdom.
 */
import { describe, expect, it, vi } from 'vitest';
import { renderToString } from 'react-dom/server';

const session = vi.hoisted(() => ({ current: null as null | { user: { id: string; name: string; image: null } } }));

vi.mock('@/components/Providers', () => ({
  useSession: () => ({ data: session.current, isPending: false }),
  useResolvedUser: () => ({ resolved: null }),
}));
vi.mock('react-i18next', () => ({
  useTranslation: () => ({ t: (k: string, o?: Record<string, unknown>) => String(o?.defaultValue ?? k) }),
}));
vi.mock('@tanstack/react-router', () => ({
  Link: ({ children, to }: { children: unknown; to: unknown }) => <a href={String(to)}>{children as never}</a>,
  // The streamed page already resolved: hand the data straight to the render prop.
  Await: ({ promise, children }: { promise: unknown; children: (data: never) => unknown }) =>
    children(promise as never),
}));
vi.mock('@/hooks/useFeedSSE', () => ({ useFeedSSE: () => {} }));
vi.mock('@/hooks/useCaughtUpMarker', () => ({ useCaughtUpMarker: () => null }));
vi.mock('@/hooks/useSitewideAnnouncement', () => ({ usePreloadedSitewideAnnouncement: () => {} }));
vi.mock('@/components/ui/defer-on-navigate', () => ({ useDeferOnNavigate: () => true }));
vi.mock('@/components/posts-plus/QotdCardLazy', () => ({ QotdCardLazy: () => null }));
vi.mock('@/components/delight/FortuneCardLazy', () => ({ FortuneCardLazy: () => null }));
vi.mock('../FeedRow', () => ({
  FeedRow: ({ item }: { item: { id: string } }) => <article className="spine-item" data-feed-post={item.id} />,
}));
vi.mock('../ResumeRail', () => ({ ResumeRail: () => null }));
vi.mock('../SitewideAnnouncementRow', () => ({ SitewideAnnouncementRow: () => null }));
vi.mock('../HomeComposerSignedIn', () => ({ default: () => null }));

import { CaughtUpDivider } from '../CaughtUpDivider';
import { HomeComposer } from '../HomeComposer';
import { HomeFeed } from '../HomeFeed';

const markers = (html: string) =>
  [...html.matchAll(/ (data-fly(?:-[a-z]+)?|data-flyover-surface)="([^"]*)"/g)].map((m) => m[0].trim());

describe('the home feed markup', () => {
  it('marks the skeleton state as the feed surface and the composer as a plane, and nothing else', () => {
    session.current = null;
    const html = renderToString(<HomeFeed initialFeed={null} />);
    expect(markers(html)).toEqual(['data-flyover-surface="feed"', 'data-fly="composer"']);
    expect(html).not.toContain('data-fly-end');
  });

  it('marks the loaded feed too (the streamed page, as the server renders it) and leaves data-fly-end to the client', () => {
    session.current = null;
    const streamed = { items: [{ id: 'p1' }, { id: 'p2' }], nextCursor: null, hasMore: false };
    const html = renderToString(<HomeFeed initialFeed={streamed as never} />);
    expect(html).toContain('data-feed-post="p1"');
    expect(markers(html)).toEqual(['data-flyover-surface="feed"', 'data-fly="composer"']);
    expect(html).not.toContain('data-fly-end');
  });

  it('keeps the hidden h1 an ordinary heading: lg:sr-only, which the engine skips by its empty painted box', () => {
    session.current = null;
    const html = renderToString(<HomeFeed initialFeed={null} />);
    expect(/<h1 [^>]*class="[^"]*lg:sr-only[^"]*"[^>]*>/.exec(html)?.[0]).toBeDefined();
    expect(/<h1[^>]*data-fly/.test(html)).toBe(false);
  });

  it('puts data-fly="composer" on the composer row signed out and signed in', () => {
    session.current = null;
    expect(markers(renderToString(<HomeComposer />))).toEqual(['data-fly="composer"']);
    session.current = { user: { id: 'u1', name: 'Ana', image: null } };
    expect(markers(renderToString(<HomeComposer />)).every((m) => m === 'data-fly="composer"')).toBe(true);
    expect(markers(renderToString(<HomeComposer />)).length).toBeGreaterThan(0);
  });

  it('makes the caught-up divider a station', () => {
    expect(markers(renderToString(<CaughtUpDivider />))).toEqual(['data-fly="station"']);
  });
});
