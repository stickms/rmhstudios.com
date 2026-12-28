import { beforeEach, describe, expect, it, vi } from 'vitest';

/**
 * Home's "What's new" card (lib/home-updates.ts, lib/home-updates.server.ts): what every visitor sees first under the
 * Stations row, built with no manual step from the patch notes deploy.sh writes, the games and apps those commits
 * added, and the live sitewide announcement. These pin what the card may show (only published notes, only catalog
 * entries a member can open, a live announcement only while it is live), its order and its size, and that a write
 * drops its cache.
 */

const db = vi.hoisted(() => ({
  notes: [] as Record<string, unknown>[],
  releaseNotes: [] as Record<string, unknown>[],
  posts: [] as Record<string, unknown>[],
  live: null as Record<string, unknown> | null,
  invalidated: [] as string[],
  loads: 0,
}));

vi.mock('@/lib/db.server', () => ({
  db: {
    releaseNote: {
      findMany: async (args: { where: { catalogIds?: unknown } }) =>
        args.where.catalogIds ? db.releaseNotes : db.notes,
    },
    blogPost: { findMany: async () => db.posts },
  },
}));
vi.mock('@/lib/sitewide-announcement.server', () => ({ getCurrentAnnouncement: async () => db.live }));
vi.mock('@/lib/cached.server', () => ({
  cached: async (_key: string, _ttl: number, load: () => Promise<unknown>) => {
    db.loads++;
    return load();
  },
  invalidateTag: async (tag: string) => {
    db.invalidated.push(tag);
  },
}));

import { HOME_UPDATES_TAG, mergeUpdates, type HomeUpdate } from '@/lib/home-updates';
import { getHomeUpdates, invalidateHomeUpdates, noteToUpdate, releasesFromNotes } from '@/lib/home-updates.server';

const NOW = Date.parse('2026-12-15T12:00:00Z');
const item = (over: Partial<HomeUpdate> & Pick<HomeUpdate, 'id' | 'kind' | 'date'>): HomeUpdate => ({
  title: over.id,
  line: null,
  bullets: [],
  href: '/x',
  ...over,
});

beforeEach(() => {
  db.notes = [];
  db.releaseNotes = [];
  db.posts = [];
  db.live = null;
  db.invalidated = [];
  db.loads = 0;
});

describe('mergeUpdates', () => {
  it('pins the live announcement first, then the rest newest first, four at most', () => {
    const out = mergeUpdates(
      [
        item({ id: 'note:1', kind: 'patch', date: '2026-12-15T10:00:00Z', bullets: ['a', 'b', 'c', 'd'] }),
        item({ id: 'release:x', kind: 'game', date: '2026-12-14T10:00:00Z' }),
        item({
          id: 'post:1',
          kind: 'announcement',
          date: '2026-12-01T10:00:00Z',
          live: true,
          until: '2026-12-30T00:00:00Z',
        }),
        item({ id: 'release:y', kind: 'app', date: '2026-12-13T10:00:00Z' }),
        item({ id: 'release:z', kind: 'app', date: '2026-12-12T10:00:00Z' }),
      ],
      { now: NOW },
    );
    expect(out.map((i) => i.id)).toEqual(['post:1', 'note:1', 'release:x', 'release:y']);
    expect(out[1].bullets).toEqual(['a', 'b', 'c']);
  });

  it('keeps two patch notes at most, with bullets on the newest only', () => {
    const out = mergeUpdates(
      [1, 2, 3].map((n) =>
        item({ id: `note:${n}`, kind: 'patch', date: `2026-12-1${n}T00:00:00Z`, bullets: [`bullet ${n}`, 'more'] }),
      ),
      { now: NOW },
    );
    expect(out.map((i) => i.id)).toEqual(['note:3', 'note:2']);
    expect(out[0].bullets).toEqual(['bullet 3', 'more']);
    expect(out[1]).toMatchObject({ bullets: [], line: 'bullet 2' });
  });

  it('drops an announcement past its end, and lets the live copy of a post win over its plain one', () => {
    expect(
      mergeUpdates(
        [
          item({
            id: 'post:1',
            kind: 'announcement',
            date: '2026-11-01T00:00:00Z',
            live: true,
            until: '2026-12-01T00:00:00Z',
          }),
        ],
        { now: NOW },
      ),
    ).toEqual([]);
    const out = mergeUpdates(
      [
        item({ id: 'post:2', kind: 'announcement', date: '2026-12-10T00:00:00Z' }),
        item({
          id: 'post:2',
          kind: 'announcement',
          date: '2026-12-10T00:00:00Z',
          live: true,
          until: '2026-12-30T00:00:00Z',
        }),
      ],
      { now: NOW },
    );
    expect(out).toHaveLength(1);
    expect(out[0].live).toBe(true);
  });

  it('is stable when applied twice (the cached value is merged again on the way out)', () => {
    const once = mergeUpdates(
      [1, 2].map((n) => item({ id: `note:${n}`, kind: 'patch', date: `2026-12-1${n}T00:00:00Z`, bullets: ['x', 'y'] })),
      { now: NOW },
    );
    expect(mergeUpdates(once, { now: NOW })).toEqual(once);
  });
});

describe('sources', () => {
  const catalog = {
    games: [
      { id: 'nightrail', title: 'Nightrail', description: 'A trick racer.', href: '/nightrail' },
      { id: 'secret', title: 'Secret', description: 'x', href: '/secret', unlisted: true },
      { id: 'steam', title: 'Steam', description: 'x', href: 'https://store.steampowered.com/app/1' },
    ],
    apps: [{ id: 'mjify', title: 'MJify', description: 'An app.', href: '/mjify' }],
  };

  it('reads a note body as bullets, or its first paragraph as the line, and skips drafts', () => {
    const date = new Date('2026-12-15T00:00:00Z');
    expect(
      noteToUpdate({ id: 'n', title: 'T', body: '- one\n- two', publishedAt: date, catalogIds: [] }),
    ).toMatchObject({
      id: 'note:n',
      kind: 'patch',
      bullets: ['one', 'two'],
      line: null,
      href: '/site-history#changes',
    });
    expect(noteToUpdate({ id: 'n', title: 'T', body: 'A paragraph.', publishedAt: date, catalogIds: [] })?.line).toBe(
      'A paragraph.',
    );
    expect(noteToUpdate({ id: 'n', title: 'T', body: '', publishedAt: null, catalogIds: [] })).toBeNull();
  });

  it('turns added catalog ids into game and app releases a member can open', () => {
    const out = releasesFromNotes(
      [
        {
          id: 'n',
          title: 'T',
          body: '',
          publishedAt: new Date('2026-12-13T00:00:00Z'),
          catalogIds: ['nightrail', 'mjify', 'secret', 'steam', 'gone'],
        },
      ],
      catalog,
      (e) => `/icons/${e.id}.webp`,
    );
    expect(out.map((i) => [i.id, i.kind, i.href, i.iconPath])).toEqual([
      ['release:nightrail', 'game', '/nightrail', '/icons/nightrail.webp'],
      ['release:mjify', 'app', '/mjify', '/icons/mjify.webp'],
    ]);
  });
});

describe('getHomeUpdates', () => {
  it('reads every source through one cached load and merges them', async () => {
    db.live = {
      id: 'p1',
      slug: 'big-news',
      title: 'Big news',
      description: 'It happened.',
      announcedAt: '2026-12-10T00:00:00.000Z',
      expiresAt: new Date(Date.now() + 86_400_000).toISOString(),
    };
    db.notes = [{ id: 'n1', title: 'Pinned posts', body: '- Pin a post.', publishedAt: new Date(), catalogIds: [] }];
    db.releaseNotes = [
      { id: 'n2', title: 'x', body: '', publishedAt: new Date('2026-12-01T00:00:00Z'), catalogIds: ['nightrail'] },
    ];
    const { items } = await getHomeUpdates();
    expect(db.loads).toBe(1);
    expect(items.map((i) => i.id)).toEqual(['post:p1', 'note:n1', 'release:nightrail']);
    expect(items[0]).toMatchObject({ kind: 'announcement', href: '/blog/big-news', live: true });
    expect(items[2]).toMatchObject({ kind: 'game', title: 'Nightrail' });
  });

  it('drops its cache by tag', async () => {
    await invalidateHomeUpdates();
    expect(db.invalidated).toEqual([HOME_UPDATES_TAG]);
  });
});
