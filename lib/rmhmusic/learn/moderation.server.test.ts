import { beforeEach, describe, expect, it, vi } from 'vitest';

type Hideable = {
  id: string;
  userId: string;
  date?: string;
  hiddenAt: Date | null;
};

/** One in-memory `music_sprint_daily` and `music_share`, enough for the owner lookup and the hide. */
const h = vi.hoisted(() => {
  const rows = new Map<string, Hideable>();
  const shares = new Map<string, Hideable>();
  const table = (m: Map<string, Hideable>) => ({
    findUnique: vi.fn(
      async ({
        where,
      }: {
        where: {
          id: string;
        };
      }) => m.get(where.id) ?? null,
    ),
    updateMany: vi.fn(
      async ({
        where,
        data,
      }: {
        where: {
          id: string;
          hiddenAt: null;
        };
        data: {
          hiddenAt: Date;
        };
      }) => {
        const row = m.get(where.id);
        if (!row || row.hiddenAt !== null)
          return {
            count: 0,
          };
        row.hiddenAt = data.hiddenAt;
        return {
          count: 1,
        };
      },
    ),
  });
  const songs = new Map<string, { id: string; ownerId: string; visibility: string; hidden: boolean }>();
  return {
    rows,
    shares,
    songs,
    invalidate: vi.fn(async () => {}),
    prisma: {
      musicSprintDaily: table(rows),
      musicShare: table(shares),
      musicSong: {
        findFirst: vi.fn(async ({ where }: { where: { id: string; visibility: string; hidden: boolean } }) => {
          const r = songs.get(where.id);
          return r && r.visibility === where.visibility && r.hidden === where.hidden ? r : null;
        }),
        updateMany: vi.fn(
          async ({ where, data }: { where: { id: string; hidden: boolean }; data: { hidden: boolean } }) => {
            const r = songs.get(where.id);
            if (!r || r.hidden !== where.hidden) return { count: 0 };
            r.hidden = data.hidden;
            return { count: 1 };
          },
        ),
      },
    },
  };
});
vi.mock('@/lib/prisma.server', () => ({
  prisma: h.prisma,
}));
vi.mock('@/lib/cached.server', () => ({
  invalidateCached: h.invalidate,
}));

import { hideMusicContent, musicReportOwner } from './moderation.server';

beforeEach(() => {
  h.rows.clear();
  h.shares.clear();
  h.songs.clear();
  h.songs.set('pub', { id: 'pub', ownerId: 'u3', visibility: 'public', hidden: false });
  h.songs.set('priv', { id: 'priv', ownerId: 'u3', visibility: 'private', hidden: false });
  h.rows.set('d1', {
    id: 'd1',
    userId: 'u1',
    date: '2026-11-16',
    hiddenAt: null,
  });
  h.shares.set('s1', {
    id: 's1',
    userId: 'u2',
    hiddenAt: null,
  });
});

describe('music-score reports', () => {
  it('resolve to the learner who played the run', async () => {
    await expect(musicReportOwner('music-score', 'd1')).resolves.toBe('u1');
    await expect(musicReportOwner('music-score', 'nope')).resolves.toBeNull();
  });

  it('other types are not ours', async () => {
    await expect(musicReportOwner('rmhark', 'd1')).resolves.toBeNull();
  });

  it('"Resolve & remove content" hides the score once (idempotent); the result stays the learner\'s', async () => {
    const first = new Date('2026-11-16T10:00:00Z');
    await hideMusicContent('music-score', 'd1', first);
    expect(h.rows.get('d1')?.hiddenAt).toEqual(first);
    await hideMusicContent('music-score', 'd1', new Date('2026-11-16T11:00:00Z'));
    expect(h.rows.get('d1')?.hiddenAt).toEqual(first);
    expect(h.rows.get('d1')?.userId).toBe('u1');
    // The date's cached board is dropped, so the row leaves every board at once.
    expect(h.invalidate).toHaveBeenCalledWith('rmhmusic:board:2026-11-16');
  });

  it('hiding a row that is gone is not a failure', async () => {
    await expect(hideMusicContent('music-score', 'gone')).resolves.toBeUndefined();
  });
});

describe('music-share reports', () => {
  it('resolve to the learner who shared the link', async () => {
    await expect(musicReportOwner('music-share', 's1')).resolves.toBe('u2');
    await expect(musicReportOwner('music-share', 'd1')).resolves.toBeNull();
  });

  it('"Resolve & remove content" hides the link once (idempotent): its page and card go dark', async () => {
    const first = new Date('2026-11-16T10:00:00Z');
    await hideMusicContent('music-share', 's1', first);
    expect(h.shares.get('s1')?.hiddenAt).toEqual(first);
    await hideMusicContent('music-share', 's1', new Date('2026-11-16T11:00:00Z'));
    expect(h.shares.get('s1')?.hiddenAt).toEqual(first);
    // A share is not a score: no board is touched.
    expect(h.rows.get('d1')?.hiddenAt).toBeNull();
    await expect(hideMusicContent('music-share', 'gone')).resolves.toBeUndefined();
  });
});

describe('music-song reports', () => {
  it('a public song resolves to its owner; a private, hidden or missing one reads as missing', async () => {
    await expect(musicReportOwner('music-song', 'pub')).resolves.toBe('u3');
    await expect(musicReportOwner('music-song', 'priv')).resolves.toBeNull();
    await expect(musicReportOwner('music-song', 'nope')).resolves.toBeNull();
    h.songs.get('pub')!.hidden = true;
    await expect(musicReportOwner('music-song', 'pub')).resolves.toBeNull();
  });

  it('"Resolve & remove content" hides the song (idempotent) and it stays the owner\'s', async () => {
    await hideMusicContent('music-song', 'pub');
    await hideMusicContent('music-song', 'pub');
    expect(h.songs.get('pub')).toMatchObject({ hidden: true, ownerId: 'u3', visibility: 'public' });
    await expect(hideMusicContent('music-song', 'gone')).resolves.toBeUndefined();
  });
});
