/**
 * The songbook: members' songs and folders (`music_song`, `music_folder`, `music_folder_song`).
 *
 * Who sees what is decided in ONE place, `canSee`: the owner always; anyone else only a public song
 * that moderation has not hidden. Every read goes through it (or the equivalent `where` in `searchPublic`),
 * so a private song cannot leak through get, search, a folder or a best score.
 *
 * Failures are `AppError`s, which `defineHandler`/`implement` turn into the site envelope: `NOT_FOUND`
 * (a song that is not yours or not visible reads the same as one that does not exist), `QUOTA_EXCEEDED`
 * (the per-tier song cap) and `INVALID_INPUT`.
 */
import { prisma } from '@/lib/prisma.server';
import { getUserTier } from '@/lib/entitlements';
import type { Tier } from '@/lib/entitlements/tiers';
import { AppError } from '@/lib/errors/codes';
import type { Prisma } from '@prisma/client';
import type { FolderRow, SongFull, SongPage, SongSummary } from './songbook-schema';
import type { createSongBody, updateSongBody } from './songbook-schema';
import type { z } from 'zod';

/** Songs a member may keep, by plan. */
export const SONG_CAP: Record<Tier, number> = { free: 25, starter: 100, pro: 300, enterprise: 1000 };
/** The largest stored score, bytes of its JSON. */
export const MAX_SCORE_BYTES = 256 * 1024;
export const PAGE_SIZE = 24;
const MAX_FOLDERS = 200;

type Row = {
  id: string;
  ownerId: string;
  title: string;
  composer: string;
  instrument: string;
  tags: string[];
  visibility: string;
  hidden: boolean;
  source: string;
  bytes: number;
  updatedAt: Date;
  score?: unknown;
};

const summaryOf = (r: Row, viewerId: string): SongSummary => ({
  id: r.id,
  title: r.title,
  composer: r.composer,
  instrument: r.instrument as SongSummary['instrument'],
  tags: r.tags,
  visibility: r.visibility as SongSummary['visibility'],
  hidden: r.hidden,
  source: r.source as SongSummary['source'],
  bytes: r.bytes,
  mine: r.ownerId === viewerId,
  updatedAt: r.updatedAt.toISOString(),
});

const fullOf = (r: Row, viewerId: string): SongFull => ({
  ...summaryOf(r, viewerId),
  score: r.score as SongFull['score'],
});

/** The one visibility rule. */
export function canSee(viewerId: string, song: Pick<Row, 'ownerId' | 'visibility' | 'hidden'>): boolean {
  return song.ownerId === viewerId || (song.visibility === 'public' && !song.hidden);
}

const scoreBytes = (score: unknown) => Buffer.byteLength(JSON.stringify(score));

function assertSize(bytes: number) {
  if (bytes > MAX_SCORE_BYTES)
    throw new AppError('INVALID_INPUT', { reason: 'score-too-large', limit: MAX_SCORE_BYTES });
}

export async function createSong(userId: string, input: z.infer<typeof createSongBody>): Promise<SongFull> {
  const bytes = scoreBytes(input.score);
  assertSize(bytes);
  const [tier, count] = await Promise.all([
    getUserTier(userId),
    prisma.musicSong.count({ where: { ownerId: userId } }),
  ]);
  if (count >= SONG_CAP[tier]) throw new AppError('QUOTA_EXCEEDED', { scope: 'music-songs', limit: SONG_CAP[tier] });
  const row = await prisma.musicSong.create({
    data: {
      ownerId: userId,
      title: input.title,
      composer: input.composer,
      instrument: input.instrument,
      tags: input.tags,
      score: input.score as Prisma.InputJsonValue,
      bytes,
      source: input.source,
    },
  });
  return fullOf(row, userId);
}

/** The song, or null when it does not exist or the viewer may not see it. */
export async function getSong(viewerId: string, id: string): Promise<SongFull | null> {
  const row = await prisma.musicSong.findUnique({ where: { id } });
  return row && canSee(viewerId, row) ? fullOf(row, viewerId) : null;
}

export async function updateSong(userId: string, id: string, patch: z.infer<typeof updateSongBody>): Promise<SongFull> {
  const row = await prisma.musicSong.findUnique({ where: { id } });
  if (!row || row.ownerId !== userId) throw new AppError('NOT_FOUND');
  if (patch.visibility === 'public' && row.visibility !== 'public' && patch.attested !== true) {
    throw new AppError('INVALID_INPUT', { reason: 'attestation-required' });
  }
  const data: Prisma.MusicSongUpdateInput = {};
  if (patch.title !== undefined) data.title = patch.title;
  if (patch.composer !== undefined) data.composer = patch.composer;
  if (patch.instrument !== undefined) data.instrument = patch.instrument;
  if (patch.tags !== undefined) data.tags = patch.tags;
  if (patch.visibility !== undefined) data.visibility = patch.visibility;
  if (patch.score !== undefined) {
    const bytes = scoreBytes(patch.score);
    assertSize(bytes);
    data.score = patch.score as Prisma.InputJsonValue;
    data.bytes = bytes;
  }
  const next = await prisma.musicSong.update({ where: { id }, data });
  return fullOf(next, userId);
}

/** Delete a song and, with it, every score anyone kept on it. Folder links go by cascade. */
export async function deleteSong(userId: string, id: string): Promise<void> {
  const row = await prisma.musicSong.findUnique({ where: { id }, select: { ownerId: true } });
  if (!row || row.ownerId !== userId) throw new AppError('NOT_FOUND');
  await prisma.$transaction([
    prisma.musicSongBest.deleteMany({ where: { songId: id } }),
    prisma.musicSong.delete({ where: { id } }),
  ]);
}

function page(rows: Row[], viewerId: string): SongPage {
  const more = rows.length > PAGE_SIZE;
  const shown = more ? rows.slice(0, PAGE_SIZE) : rows;
  return {
    songs: shown.map((r) => summaryOf(r, viewerId)),
    nextCursor: more ? (shown[shown.length - 1]?.id ?? null) : null,
  };
}

export async function listMine(
  userId: string,
  opts: { folderId?: string | undefined; cursor?: string | undefined },
): Promise<SongPage> {
  const rows = await prisma.musicSong.findMany({
    where: { ownerId: userId, ...(opts.folderId ? { folders: { some: { folderId: opts.folderId } } } : {}) },
    orderBy: [{ updatedAt: 'desc' }, { id: 'desc' }],
    take: PAGE_SIZE + 1,
    ...(opts.cursor ? { cursor: { id: opts.cursor }, skip: 1 } : {}),
  });
  return page(rows, userId);
}

/** Public, visible songs only. Matches title or composer, or a tag exactly. */
export async function searchPublic(
  viewerId: string,
  opts: { q?: string | undefined; instrument?: string | undefined; cursor?: string | undefined },
): Promise<SongPage> {
  const q = opts.q?.trim();
  const rows = await prisma.musicSong.findMany({
    where: {
      visibility: 'public',
      hidden: false,
      ...(opts.instrument ? { instrument: opts.instrument } : {}),
      ...(q
        ? {
            OR: [
              { title: { contains: q, mode: 'insensitive' } },
              { composer: { contains: q, mode: 'insensitive' } },
              { tags: { has: q.toLowerCase() } },
            ],
          }
        : {}),
    },
    orderBy: [{ updatedAt: 'desc' }, { id: 'desc' }],
    take: PAGE_SIZE + 1,
    ...(opts.cursor ? { cursor: { id: opts.cursor }, skip: 1 } : {}),
  });
  return page(rows, viewerId);
}

/**
 * The title and composer of each of these songs the viewer may see, by id. A song the viewer cannot see
 * (private to someone else, hidden, deleted) is simply absent, so a caller that shows another member's
 * results (a friend's bests, a shared link) never names a song its viewer has no right to.
 */
export async function songTitles(
  viewerId: string,
  ids: readonly string[],
): Promise<Map<string, { title: string; composer: string }>> {
  const unique = [...new Set(ids)].slice(0, 200);
  if (unique.length === 0) return new Map();
  const rows = await prisma.musicSong.findMany({
    where: { id: { in: unique }, OR: [{ ownerId: viewerId }, { visibility: 'public', hidden: false }] },
    select: { id: true, title: true, composer: true },
    take: 200,
  });
  return new Map(rows.map((r) => [r.id, { title: r.title, composer: r.composer }]));
}

/* ------------------------------ folders ---------------------------------- */

const folderRow = (f: { id: string; name: string; parentId: string | null; _count: { songs: number } }): FolderRow => ({
  id: f.id,
  name: f.name,
  parentId: f.parentId,
  songCount: f._count.songs,
});

export async function listFolders(userId: string): Promise<FolderRow[]> {
  const rows = await prisma.musicFolder.findMany({
    where: { ownerId: userId },
    orderBy: { name: 'asc' },
    take: MAX_FOLDERS,
    select: { id: true, name: true, parentId: true, _count: { select: { songs: true } } },
  });
  return rows.map(folderRow);
}

export async function createFolder(userId: string, name: string, parentId?: string | null): Promise<FolderRow> {
  if (parentId) {
    const parent = await prisma.musicFolder.findUnique({ where: { id: parentId }, select: { ownerId: true } });
    if (!parent || parent.ownerId !== userId) throw new AppError('NOT_FOUND');
  }
  if ((await prisma.musicFolder.count({ where: { ownerId: userId } })) >= MAX_FOLDERS) {
    throw new AppError('QUOTA_EXCEEDED', { scope: 'music-folders', limit: MAX_FOLDERS });
  }
  const f = await prisma.musicFolder.create({
    data: { ownerId: userId, name, parentId: parentId ?? null },
    select: { id: true, name: true, parentId: true, _count: { select: { songs: true } } },
  });
  return folderRow(f);
}

async function ownFolder(userId: string, id: string) {
  const f = await prisma.musicFolder.findUnique({ where: { id }, select: { ownerId: true } });
  if (!f || f.ownerId !== userId) throw new AppError('NOT_FOUND');
}

export async function renameFolder(userId: string, id: string, name: string): Promise<FolderRow> {
  await ownFolder(userId, id);
  const f = await prisma.musicFolder.update({
    where: { id },
    data: { name },
    select: { id: true, name: true, parentId: true, _count: { select: { songs: true } } },
  });
  return folderRow(f);
}

/** Delete a folder and its sub-folders; the songs in them stay. */
export async function deleteFolder(userId: string, id: string): Promise<void> {
  await ownFolder(userId, id);
  await prisma.musicFolder.delete({ where: { id } });
}

/** Only the member's own songs go in the member's own folders. */
export async function addToFolder(userId: string, folderId: string, songId: string): Promise<void> {
  await ownFolder(userId, folderId);
  const song = await prisma.musicSong.findUnique({ where: { id: songId }, select: { ownerId: true } });
  if (!song || song.ownerId !== userId) throw new AppError('NOT_FOUND');
  await prisma.musicFolderSong.upsert({
    where: { folderId_songId: { folderId, songId } },
    create: { folderId, songId },
    update: {},
  });
}

export async function removeFromFolder(userId: string, folderId: string, songId: string): Promise<void> {
  await ownFolder(userId, folderId);
  await prisma.musicFolderSong.deleteMany({ where: { folderId, songId } });
}
