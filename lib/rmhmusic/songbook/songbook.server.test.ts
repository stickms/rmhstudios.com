import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { ScoreDoc } from '@/lib/rmhmusic/score/schema';

interface SongRow {
  id: string;
  ownerId: string;
  title: string;
  composer: string;
  instrument: string;
  tags: string[];
  visibility: string;
  hidden: boolean;
  updatedAt: Date;
}
interface FolderRow {
  id: string;
  ownerId: string;
  name: string;
  parentId: string | null;
  _count: { songs: number };
}
interface Where {
  ownerId?: string;
  visibility?: string;
  hidden?: boolean;
  instrument?: string;
  folders?: { some: { folderId: string } };
  OR?: ({ title: { contains: string } } | { composer: { contains: string } } | { tags: { has: string } })[];
}
interface Link {
  folderId: string;
  songId: string;
}

const h = vi.hoisted(() => ({
  songs: new Map<string, SongRow>(),
  folders: new Map<string, FolderRow>(),
  links: new Set<string>(),
  bests: [] as { songId: string }[],
  tier: 'free' as string,
  seq: 0,
}));

vi.mock('@/lib/entitlements', () => ({ getUserTier: async () => h.tier }));
vi.mock('@/lib/prisma.server', () => {
  const has = (hay: string, needle: string) => hay.toLowerCase().includes(needle.toLowerCase());
  const matches = (s: SongRow, w: Where): boolean => {
    if (w.ownerId && s.ownerId !== w.ownerId) return false;
    if (w.visibility && s.visibility !== w.visibility) return false;
    if (w.hidden !== undefined && s.hidden !== w.hidden) return false;
    if (w.instrument && s.instrument !== w.instrument) return false;
    if (w.folders && !h.links.has(`${w.folders.some.folderId}|${s.id}`)) return false;
    if (w.OR) {
      const ok = w.OR.some((c) =>
        'title' in c
          ? has(s.title, c.title.contains)
          : 'composer' in c
            ? has(s.composer, c.composer.contains)
            : s.tags.includes(c.tags.has),
      );
      if (!ok) return false;
    }
    return true;
  };
  return {
    prisma: {
      musicSong: {
        count: async ({ where }: { where: Where }) => [...h.songs.values()].filter((s) => matches(s, where)).length,
        create: async ({ data }: { data: Partial<SongRow> }) => {
          const row = {
            id: `s${++h.seq}`,
            hidden: false,
            visibility: 'private',
            updatedAt: new Date(),
            ...data,
          } as SongRow;
          h.songs.set(row.id, row);
          return row;
        },
        findUnique: async ({ where }: { where: { id: string } }) => h.songs.get(where.id) ?? null,
        findMany: async ({ where, take }: { where: Where; take: number }) =>
          [...h.songs.values()].filter((s) => matches(s, where)).slice(0, take),
        update: async ({ where, data }: { where: { id: string }; data: Partial<SongRow> }) => {
          const row = { ...h.songs.get(where.id)!, ...data };
          h.songs.set(where.id, row);
          return row;
        },
        delete: async ({ where }: { where: { id: string } }) => void h.songs.delete(where.id),
      },
      musicSongBest: {
        deleteMany: async ({ where }: { where: { songId: string } }) =>
          void (h.bests = h.bests.filter((b) => b.songId !== where.songId)),
      },
      musicFolder: {
        count: async () => h.folders.size,
        findUnique: async ({ where }: { where: { id: string } }) => h.folders.get(where.id) ?? null,
        create: async ({ data }: { data: Partial<FolderRow> }) => {
          const row = { id: `f${++h.seq}`, _count: { songs: 0 }, ...data } as FolderRow;
          h.folders.set(row.id, row);
          return row;
        },
        delete: async ({ where }: { where: { id: string } }) => void h.folders.delete(where.id),
      },
      musicFolderSong: {
        upsert: async ({ create }: { create: Link }) => void h.links.add(`${create.folderId}|${create.songId}`),
        deleteMany: async ({ where }: { where: Link }) => void h.links.delete(`${where.folderId}|${where.songId}`),
      },
      $transaction: async (ops: Promise<unknown>[]) => Promise.all(ops),
    },
  };
});

import {
  createFolder,
  createSong,
  deleteFolder,
  deleteSong,
  addToFolder,
  getSong,
  listMine,
  searchPublic,
  updateSong,
  SONG_CAP,
} from './songbook.server';

const score: ScoreDoc = {
  v: 1,
  meta: {
    fifths: 0,
    beats: 4,
    beatType: 4,
    bpm: 90,
    pickup: 0,
    tuning: [40, 45, 50, 55, 59, 64],
    capo: 0,
    clef: 'treble',
    display: 'staff',
  },
  measures: [{ events: [{ kind: 'rest', dur: 'w', dots: 0 }] }],
};
const input = (over: Partial<Parameters<typeof createSong>[1]> = {}) =>
  ({ title: 'Song', composer: '', instrument: 'guitar', tags: [], score, source: 'editor', ...over }) as Parameters<
    typeof createSong
  >[1];
const publish = (owner: string, id: string) => updateSong(owner, id, { visibility: 'public', attested: true });

beforeEach(() => {
  h.songs.clear();
  h.folders.clear();
  h.links.clear();
  h.bests = [];
  h.tier = 'free';
  h.seq = 0;
});

describe('visibility', () => {
  it('keeps a private song from every other member, in get and in search', async () => {
    const s = await createSong('a', input({ title: 'Secret' }));
    expect(await getSong('b', s.id)).toBeNull();
    expect((await searchPublic('b', { q: 'secret' })).songs).toHaveLength(0);
    expect((await getSong('a', s.id))?.mine).toBe(true);
  });

  it('needs the attestation to publish, then shows the song to others', async () => {
    const s = await createSong('a', input({ title: 'Tune' }));
    await expect(updateSong('a', s.id, { visibility: 'public' })).rejects.toMatchObject({ code: 'INVALID_INPUT' });
    await publish('a', s.id);
    expect((await searchPublic('b', { q: 'tun' })).songs.map((x) => x.id)).toEqual([s.id]);
    expect(await getSong('b', s.id)).not.toBeNull();
  });

  it('hides a moderated song from others but not from its owner', async () => {
    const s = await createSong('a', input());
    await publish('a', s.id);
    h.songs.get(s.id)!.hidden = true;
    expect(await getSong('b', s.id)).toBeNull();
    expect((await searchPublic('b', {})).songs).toHaveLength(0);
    expect(await getSong('a', s.id)).not.toBeNull();
  });

  it('only the owner edits or deletes', async () => {
    const s = await createSong('a', input());
    await publish('a', s.id);
    await expect(updateSong('b', s.id, { title: 'x' })).rejects.toMatchObject({ code: 'NOT_FOUND' });
    await expect(deleteSong('b', s.id)).rejects.toMatchObject({ code: 'NOT_FOUND' });
  });
});

describe('limits', () => {
  it('refuses the song past the tier cap, with the cap in the detail', async () => {
    for (let i = 0; i < SONG_CAP.free; i++) await createSong('a', input());
    await expect(createSong('a', input())).rejects.toMatchObject({ code: 'QUOTA_EXCEEDED' });
    h.tier = 'pro';
    await expect(createSong('a', input())).resolves.toBeTruthy();
  });

  it('refuses a score over 256 KB', async () => {
    const events = Array.from({ length: 64 }, () => ({ kind: 'rest' as const, dur: 'q' as const, dots: 0 as const }));
    const big = { ...score, measures: Array.from({ length: 400 }, () => ({ events })) };
    await expect(createSong('a', input({ score: big }))).rejects.toMatchObject({ code: 'INVALID_INPUT' });
  });
});

describe('delete and folders', () => {
  it("deleting a song removes everyone's bests on it", async () => {
    const s = await createSong('a', input());
    h.bests = [{ songId: s.id }, { songId: 'other' }];
    await deleteSong('a', s.id);
    expect(h.bests).toEqual([{ songId: 'other' }]);
    expect(h.songs.has(s.id)).toBe(false);
  });

  it('deleting a folder keeps its songs', async () => {
    const s = await createSong('a', input());
    const f = await createFolder('a', 'Parts');
    await addToFolder('a', f.id, s.id);
    await deleteFolder('a', f.id);
    expect(h.songs.has(s.id)).toBe(true);
  });

  it('puts only your own songs in your own folders', async () => {
    const s = await createSong('a', input());
    await publish('a', s.id);
    const mine = await createFolder('b', 'Mine');
    await expect(addToFolder('b', mine.id, s.id)).rejects.toMatchObject({ code: 'NOT_FOUND' });
    const theirs = await createFolder('a', 'Theirs');
    await expect(addToFolder('b', theirs.id, s.id)).rejects.toMatchObject({ code: 'NOT_FOUND' });
  });

  it('lists only the songs in the chosen folder', async () => {
    const a = await createSong('a', input({ title: 'A' }));
    await createSong('a', input({ title: 'B' }));
    const f = await createFolder('a', 'F');
    await addToFolder('a', f.id, a.id);
    expect((await listMine('a', { folderId: f.id })).songs.map((x) => x.title)).toEqual(['A']);
    expect((await listMine('a', {})).songs).toHaveLength(2);
  });
});
