import { beforeEach, describe, expect, it, vi } from 'vitest';

/** A fake database holds songs and content reports; every reporter is a week-old verified account. */

type Song = {
  id: string;
  ownerId: string;
  visibility: string;
  hidden: boolean;
  autoHiddenAt: Date | null;
  reportCount: number;
  title: string;
};
type Report = {
  id: string;
  reporterId: string;
  entityType: string;
  entityId: string;
  reason: string;
  details: string | null;
  status: string;
  targetUserId: string | null;
};

const h = vi.hoisted(() => ({
  songs: [] as Song[],
  reports: [] as Report[],
  log: [] as string[],
  notes: [] as { userId: string; preview: { key: string } }[],
}));
vi.mock('@/lib/notifications.server', () => ({
  createNotification: async (n: { userId: string; preview: { key: string } }) => {
    h.notes.push(n);
  },
}));

const matches = (row: Record<string, unknown>, where: Record<string, unknown>): boolean =>
  Object.entries(where).every(([k, v]) => {
    if (v === undefined) return true;
    if (v && typeof v === 'object' && !(v instanceof Date)) {
      const o = v as { in?: unknown[]; not?: unknown };
      if (o.in) return o.in.includes(row[k]);
      if ('not' in o) return row[k] !== o.not;
    }
    return row[k] === v;
  });
const rec = (x: unknown) => x as Record<string, unknown>;

function fakeClient() {
  return {
    $executeRaw: vi.fn(async () => {
      h.log.push('lock');
      return 1;
    }),
    musicSong: {
      findFirst: vi.fn(
        async ({ where }: { where: Record<string, unknown> }) => h.songs.find((s) => matches(rec(s), where)) ?? null,
      ),
      update: vi.fn(async ({ where, data }: { where: { id: string }; data: Partial<Song> }) => {
        const s = h.songs.find((x) => x.id === where.id);
        if (!s) throw new Error('missing');
        Object.assign(s, data);
        return s;
      }),
      updateMany: vi.fn(async ({ where, data }: { where: Record<string, unknown>; data: Partial<Song> }) => {
        const hit = h.songs.filter((s) => matches(rec(s), where));
        for (const s of hit) Object.assign(s, data);
        if (hit.length) h.log.push(`song.write:${Object.keys(data).join(',')}`);
        return { count: hit.length };
      }),
    },
    contentReport: {
      findFirst: vi.fn(
        async ({ where }: { where: Record<string, unknown> }) => h.reports.find((r) => matches(rec(r), where)) ?? null,
      ),
      findMany: vi.fn(async ({ where }: { where: Record<string, unknown> }) =>
        h.reports
          .filter((r) => matches(rec(r), where))
          .map((r) => ({
            ...r,
            reporter: {
              createdAt: new Date('2020-01-01T00:00:00Z'),
              emailVerified: true,
              bannedUntil: null,
              accounts: [],
            },
          })),
      ),
      count: vi.fn(
        async ({ where }: { where: Record<string, unknown> }) => h.reports.filter((r) => matches(rec(r), where)).length,
      ),
      create: vi.fn(async ({ data }: { data: Omit<Report, 'id' | 'status'> }) => {
        const row = { id: `r${h.reports.length + 1}`, status: 'PENDING', ...data };
        h.reports.push(row);
        return row;
      }),
    },
  };
}

vi.mock('@/lib/prisma.server', () => {
  const client = fakeClient();
  return { prisma: { ...client, $transaction: async (fn: (tx: unknown) => unknown) => fn(client) } };
});

import { hideMusicContent } from '@/lib/rmhmusic/learn/moderation.server';
import { fileSongReport, restoreReportedSong, SONG_AUTOHIDE_REPORTS } from './song-moderation.server';

const song = (over: Partial<Song> = {}): Song => ({
  id: 's1',
  ownerId: 'owner',
  visibility: 'public',
  hidden: false,
  autoHiddenAt: null,
  reportCount: 0,
  title: 'Blue',
  ...over,
});
const file = (reporterId: string, songId = 's1') =>
  fileSongReport({ reporterId, songId, reason: 'OTHER', details: 'not music' });

beforeEach(() => {
  h.songs = [song()];
  h.reports = [];
  h.log = [];
  h.notes = [];
});

describe('reporting a song', () => {
  it('files a music-song report aimed at the owner and counts the reporter', async () => {
    expect(await file('a')).toEqual({ ok: true, duplicate: false, hidden: false });
    expect(h.reports[0]).toMatchObject({ entityType: 'music-song', entityId: 's1', targetUserId: 'owner' });
    expect(h.songs[0]).toMatchObject({ hidden: false, reportCount: 1, autoHiddenAt: null });
  });

  it('refuses the owner, a private song, a hidden song and a missing one; a repeat reporter files once', async () => {
    expect(await file('owner')).toEqual({ ok: false, reason: 'own-song' });
    expect(await file('a', 'nope')).toEqual({ ok: false, reason: 'not-found' });
    h.songs.push(song({ id: 'priv', visibility: 'private' }), song({ id: 'gone', hidden: true }));
    expect(await file('a', 'priv')).toEqual({ ok: false, reason: 'not-found' });
    expect(await file('a', 'gone')).toEqual({ ok: false, reason: 'not-found' });
    await file('a');
    expect(await file('a')).toMatchObject({ ok: true, duplicate: true });
    expect(h.reports).toHaveLength(1);
  });

  it('hides the song, and stamps why, once enough distinct reporters have an open report', async () => {
    expect(SONG_AUTOHIDE_REPORTS).toBe(3);
    await file('a');
    await file('b');
    expect(h.songs[0]).toMatchObject({ hidden: false });
    expect(await file('c')).toMatchObject({ ok: true, hidden: true });
    expect(h.songs[0]).toMatchObject({ hidden: true, reportCount: 3 });
    expect(h.songs[0]?.autoHiddenAt).toBeInstanceOf(Date);
  });

  it('takes the lock first and hides once when two reports race at the threshold', async () => {
    await file('a');
    await file('b');
    h.log = [];
    await Promise.all([file('c'), file('d')]);
    expect(h.log[0]).toBe('lock');
    expect(h.log.filter((l) => l === 'song.write:hidden,autoHiddenAt,reportCount')).toHaveLength(1);
  });
});

describe('after the reports are decided', () => {
  const hideByReports = async () => {
    await file('a');
    await file('b');
    await file('c');
  };

  it('restores a song the reports hid once no open report remains', async () => {
    await hideByReports();
    expect(await restoreReportedSong('s1')).toBe(false);
    for (const r of h.reports) r.status = 'DISMISSED';
    expect(await restoreReportedSong('s1')).toBe(true);
    expect(h.songs[0]).toMatchObject({ hidden: false, autoHiddenAt: null, reportCount: 0 });
  });

  it('keeps it hidden while any report is still open', async () => {
    await hideByReports();
    h.reports[0]!.status = 'DISMISSED';
    expect(await restoreReportedSong('s1')).toBe(false);
    expect(h.songs[0]?.hidden).toBe(true);
  });

  it('never restores a song a moderator hid by hand or removed', async () => {
    h.songs = [song({ hidden: true })];
    expect(await restoreReportedSong('s1')).toBe(false);
    h.songs = [song()];
    await hideByReports();
    await hideMusicContent('music-song', 's1');
    expect(h.songs[0]).toMatchObject({ hidden: true, autoHiddenAt: null });
    for (const r of h.reports) r.status = 'DISMISSED';
    expect(await restoreReportedSong('s1')).toBe(false);
    expect(h.songs[0]?.hidden).toBe(true);
  });
});

describe('telling the owner', () => {
  it('sends one notice when the reports hide the song, none before', async () => {
    await file('a');
    await file('b');
    expect(h.notes).toHaveLength(0);
    await file('c');
    expect(h.notes).toHaveLength(1);
    expect(h.notes[0]!.userId).toBe('owner');
    expect(h.notes[0]!.preview.key).toBe('music-song-hidden');
  });

  it('sends a restore notice only when a restore actually happens', async () => {
    h.songs = [song({ hidden: true, autoHiddenAt: new Date() })];
    expect(await restoreReportedSong('s1')).toBe(true);
    expect(h.notes).toHaveLength(1);
    expect(h.notes[0]!.preview.key).toBe('music-song-restored');
    expect(await restoreReportedSong('s1')).toBe(false);
    expect(h.notes).toHaveLength(1);
  });
});
