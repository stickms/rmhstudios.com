/**
 * The inbox and collections in the flyover (Sprint 16, 24): what the server renders. Each list root carries
 * `data-flyover-surface` (inbox or collection) in every state the route renders, the loading state included (V-25);
 * `data-fly-end` is left to the client; a row's instant is a `data-fly-time` attribute on the row and nothing else is
 * added, so the flat page keeps its markup (no wrapper or extra element, no class). Rendered with `react-dom/server`; no jsdom.
 */
import { describe, expect, it, vi } from 'vitest';
import { renderToString } from 'react-dom/server';

vi.mock('@/components/Providers', () => ({
  useSession: () => ({ data: { user: { id: 'u1', name: 'Ana', image: null } }, isPending: false }),
  useResolvedUser: () => ({ resolved: null }),
}));
vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (k: string, o?: Record<string, unknown>) => String(o?.defaultValue ?? k),
    i18n: { language: 'en' },
  }),
}));
vi.mock('@tanstack/react-router', () => ({
  Link: ({ children, to }: { children: unknown; to: unknown }) => <a href={String(to)}>{children as never}</a>,
  useNavigate: () => () => {},
  // The QOTD loading frame draws the post page's pending reply field, which reads the route's params and path.
  useParams: (opts?: { select?: (p: object) => unknown }) => (opts?.select ? opts.select({}) : {}),
  useLocation: (opts?: { select?: (l: { pathname: string }) => unknown }) =>
    opts?.select ? opts.select({ pathname: '/qotd' }) : { pathname: '/qotd' },
}));
// The queries never resolve on the server: every list renders its pending state, as on a cold request.
vi.mock('@tanstack/react-query', async (importOriginal) => ({
  ...(await importOriginal<typeof import('@tanstack/react-query')>()),
  useQuery: () => ({ data: undefined, isPending: true, isError: false }),
  useMutation: () => ({ mutate: () => {}, isPending: false }),
  useQueryClient: () => ({ invalidateQueries: () => {}, setQueryData: () => {} }),
}));

import { ConfirmProvider } from '@/components/ui/confirm-dialog';
import { flyoverTime } from '@/components/flyover/useFlyoverEnd';

const markers = (html: string) =>
  [...html.matchAll(/ (data-fly(?:-[a-z]+)?|data-flyover-surface)="([^"]*)"/g)].map((m) => m[0].trim());

describe('flyoverTime', () => {
  it('is the ISO instant, and undefined (no attribute) for a missing or invalid one', () => {
    expect(flyoverTime('2026-11-28T10:00:00Z')).toBe('2026-11-28T10:00:00.000Z');
    expect(flyoverTime('2026-11-28')).toBe('2026-11-28T00:00:00.000Z');
    expect(flyoverTime(new Date(0))).toBe('1970-01-01T00:00:00.000Z');
    expect(flyoverTime(undefined)).toBeUndefined();
    expect(flyoverTime(null)).toBeUndefined();
    expect(flyoverTime('not a date')).toBeUndefined();
    expect(renderToString(<li data-fly-time={flyoverTime('nope')} />)).toBe('<li></li>');
  });
});

describe('the drafts column', () => {
  it('marks its loading state and its loaded state, and leaves data-fly-end to the client', async () => {
    const { DraftsColumn } = await import('../DraftsColumn');
    const loading = renderToString(<DraftsColumn />);
    expect(markers(loading)).toEqual(['data-flyover-surface="collection"']);
    const empty = renderToString(<DraftsColumn initialData={{ drafts: [], scheduled: [] }} />);
    expect(markers(empty)).toEqual(['data-flyover-surface="collection"']);
    expect(empty).not.toContain('data-fly-end');
  });

  it('puts the instant on each draft row and adds no element: the root is the same single div', async () => {
    const { DraftsColumn } = await import('../DraftsColumn');
    const row = {
      id: 'd1',
      content: 'hello',
      gifUrl: null,
      imageUrls: [],
      imageAlts: [],
      audience: 'PUBLIC',
      unlockPrice: null,
      poll: null,
      scheduledAt: null,
      createdAt: '2026-11-28T10:00:00.000Z',
    };
    const html = renderToString(<DraftsColumn initialData={{ drafts: [row as never], scheduled: [] }} />);
    expect(html).toContain('data-fly-time="2026-11-28T10:00:00.000Z"');
    // The marked element is the column's own root (the arrival class is empty on first paint): no wrapper was added.
    expect(html.startsWith('<div data-flyover-surface="collection"><header')).toBe(true);
    expect(html).not.toContain('<time');
  });
});

const save = (id: string, extra: Record<string, unknown> = {}) => ({
  id,
  entityType: 'rmhark',
  entityId: `e-${id}`,
  folderId: null,
  createdAt: '2026-11-28T10:00:00.000Z',
  title: 'A saved post',
  subtitle: null,
  href: '/thread/x',
  thumbnail: null,
  tombstone: false,
  note: null,
  ...extra,
});

describe('saves', () => {
  it('marks the list root as a collection and puts the save instant in each row, tombstones included', async () => {
    const { SavesHub } = await import('@/components/saves/SavesHub');
    const html = renderToString(
      <SavesHub
        initial={
          {
            folders: [],
            items: [save('s1'), save('s2', { tombstone: true, createdAt: '2026-11-01T00:00:00.000Z' })],
            nextCursor: null,
          } as never
        }
      />,
    );
    expect(markers(html)).toEqual([
      'data-flyover-surface="collection"',
      'data-fly-time="2026-11-28T10:00:00.000Z"',
      'data-fly-time="2026-11-01T00:00:00.000Z"',
    ]);
    expect(html.startsWith('<div class="px-4 pt-4 pb-12" data-flyover-surface="collection">')).toBe(true);
    expect(html).not.toContain('<time');
  });

  it('marks the empty state too', async () => {
    const { SavesHub } = await import('@/components/saves/SavesHub');
    const html = renderToString(<SavesHub initial={{ folders: [], items: [], nextCursor: null } as never} />);
    expect(markers(html)).toEqual(['data-flyover-surface="collection"']);
    expect(html).not.toContain('<time');
  });
});

describe('history', () => {
  it('marks the list root as a collection; each row already carries its own <time>', async () => {
    const { HistoryList } = await import('@/components/history/HistoryList');
    const item = {
      id: 'h1',
      entityType: 'rmhtube',
      entityId: 'v1',
      position: null,
      duration: null,
      updatedAt: '2026-11-28T10:00:00.000Z',
      title: 'A video',
      subtitle: null,
      href: '/tube/v1',
      thumbnail: null,
    };
    const html = renderToString(
      <ConfirmProvider>
        <HistoryList initial={{ items: [item as never], nextCursor: null, paused: false }} />
      </ConfirmProvider>,
    );
    expect(markers(html)).toEqual(['data-flyover-surface="collection"']);
    expect(html.startsWith('<div class="px-4 pt-4 pb-12" data-flyover-surface="collection">')).toBe(true);
    expect(html.match(/<time /g)).toHaveLength(1);
    const empty = renderToString(
      <ConfirmProvider>
        <HistoryList initial={{ items: [], nextCursor: null, paused: false }} />
      </ConfirmProvider>,
    );
    expect(markers(empty)).toEqual(['data-flyover-surface="collection"']);
  });
});

describe('a list', () => {
  it('marks the detail root as a collection in its loading state', async () => {
    const { ListDetailView } = await import('@/components/lists/ListDetailView');
    const list = {
      id: 'l1',
      name: 'L',
      bio: null,
      visibility: 'PUBLIC',
      pinned: false,
      memberCount: 0,
      isOwner: false,
    };
    const html = renderToString(
      <ConfirmProvider>
        <ListDetailView list={list} members={[]} />
      </ConfirmProvider>,
    );
    expect(markers(html)).toEqual(['data-flyover-surface="collection"']);
    expect(html.startsWith('<div class="px-4 pt-4 pb-12" data-flyover-surface="collection">')).toBe(true);
  });
});

describe('the question of the day', () => {
  // Since main's #1963 the day's question is a real post (PostDetail, 20's thread surface); its loading box carries the
  // same markers (the post page's frame and its spine, with the post reserved), so the flyover's one check of the page
  // finds it while the post loads.
  it('marks the loading frame as a thread', async () => {
    const { QotdPage } = await import('@/components/posts-plus/QotdPage');
    const html = renderToString(
      <ConfirmProvider>
        <QotdPage />
      </ConfirmProvider>,
    );
    // The reply field is the page's own (inert while it loads), so it carries the loaded page's composer marker too.
    expect(markers(html)).toEqual(['data-flyover-surface="thread"', 'data-flyover-surface="thread"', 'data-fly="composer"']);
    expect(html).toContain('data-slot="post-article-skeleton"');
  });
});

describe('the inbox lists', () => {
  it('marks the notifications root as an inbox, loading and loaded, and leaves data-fly-end to the client', async () => {
    const { NotificationsColumn } = await import('../NotificationsColumn');
    const loading = renderToString(<NotificationsColumn embedded />);
    expect(markers(loading)).toEqual(['data-flyover-surface="inbox"']);
    const loaded = renderToString(<NotificationsColumn embedded initialData={{ items: [], nextCursor: null }} />);
    expect(markers(loaded)).toEqual(['data-flyover-surface="inbox"']);
    expect(loaded).not.toContain('data-fly-end');
  });

  it('marks the conversations root as an inbox and keeps its own classes', async () => {
    const { MessagesColumn } = await import('../MessagesColumn');
    const html = renderToString(
      <MessagesColumn embedded initialData={{ conversations: [], nextCursor: null, hasMore: false }} />,
    );
    expect(markers(html)).toEqual(['data-flyover-surface="inbox"']);
    expect(html.startsWith('<div class="flex flex-col" data-flyover-surface="inbox">')).toBe(true);
  });
});
