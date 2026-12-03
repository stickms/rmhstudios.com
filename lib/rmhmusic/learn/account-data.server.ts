/**
 * RMH Music in the account's data export and in account deletion (owner decision Q4, Phase 6):
 * every RMH Music table, the learning profile, lesson progress, remembered cards, sight reading
 * bests and Daily runs, song bests, the social consent and shared result links, goes both ways.
 *
 * Deletion anonymises the user row in place (`lib/account/deletion.server.ts`), so the
 * `onDelete: Cascade` relations from `User` never fire: each table gets its own `deleteMany`
 * here, and `anonymizeAccount` runs them in its transaction. A learner's Daily runs leave every
 * board the moment the account is erased (the board also filters tombstones).
 *
 * `account-data.server.test.ts` reads the model list from the schema and fails for a music table
 * that is missing from either function, so a new table cannot be forgotten.
 */
import type { Prisma } from '@prisma/client';
import { prisma } from '@/lib/prisma.server';

/** Bound per collection, as the export route bounds every other one. */
const CAP = 10_000;

/** The account's RMH Music data, for `GET /api/account/export`. */
export async function exportMusicData(userId: string) {
  const [
    profile,
    lessons,
    cards,
    sprintBests,
    sprintDaily,
    songBests,
    social,
    shares,
    practice,
    songs,
    folders,
    folderSongs,
  ] = await Promise.all([
    prisma.musicLearnProfile.findUnique({
      where: {
        userId,
      },
    }),
    prisma.musicLearnLessonProgress.findMany({
      where: {
        userId,
      },
      take: CAP,
    }),
    prisma.musicLearnCard.findMany({
      where: {
        userId,
      },
      take: CAP,
    }),
    prisma.musicSprintBest.findMany({
      where: {
        userId,
      },
      take: CAP,
    }),
    prisma.musicSprintDaily.findMany({
      where: {
        userId,
      },
      take: CAP,
      orderBy: {
        date: 'desc',
      },
    }),
    prisma.musicSongBest.findMany({
      where: {
        userId,
      },
      take: CAP,
    }),
    prisma.musicSocial.findUnique({
      where: {
        userId,
      },
    }),
    prisma.musicShare.findMany({
      where: {
        userId,
      },
      take: CAP,
      orderBy: {
        createdAt: 'desc',
      },
    }),
    // The practice log, newest first (oldest entries go first when a log outgrows the cap).
    prisma.musicPracticeEntry.findMany({
      where: {
        userId,
      },
      take: CAP,
      orderBy: {
        id: 'desc',
      },
    }),
    // The member's own songs (their scores are the data), folders and which songs sit in which.
    prisma.musicSong.findMany({
      where: {
        ownerId: userId,
      },
      take: CAP,
      orderBy: {
        createdAt: 'desc',
      },
    }),
    prisma.musicFolder.findMany({
      where: {
        ownerId: userId,
      },
      take: CAP,
    }),
    prisma.musicFolderSong.findMany({
      where: {
        folder: {
          ownerId: userId,
        },
      },
      take: CAP,
    }),
  ]);
  return {
    profile,
    lessons,
    cards,
    sprintBests,
    sprintDaily,
    songBests,
    social,
    shares,
    songs,
    folders,
    folderSongs,
    // BigInt ids become strings: the export is JSON.
    practice: practice.map((e) => ({
      ...e,
      id: e.id.toString(),
    })),
  };
}

/** One `deleteMany` per RMH Music table, for `anonymizeAccount`'s transaction. */
export function musicErasureOps(userId: string): Prisma.PrismaPromise<unknown>[] {
  return [
    prisma.musicLearnProfile.deleteMany({
      where: {
        userId,
      },
    }),
    prisma.musicLearnLessonProgress.deleteMany({
      where: {
        userId,
      },
    }),
    prisma.musicLearnCard.deleteMany({
      where: {
        userId,
      },
    }),
    prisma.musicSprintBest.deleteMany({
      where: {
        userId,
      },
    }),
    prisma.musicSprintDaily.deleteMany({
      where: {
        userId,
      },
    }),
    prisma.musicSongBest.deleteMany({
      where: {
        userId,
      },
    }),
    prisma.musicSocial.deleteMany({
      where: {
        userId,
      },
    }),
    // Shared links go dark with the account: their pages and cards read as gone.
    prisma.musicShare.deleteMany({
      where: {
        userId,
      },
    }),
    // The member's songs and folders go with the account. Their folder links first (a song and a folder
    // are both erased, and the links need neither to be found). Other members' bests on a deleted
    // public song stay as orphans: only a song the viewer can see is ever read back.
    prisma.musicFolderSong.deleteMany({
      where: {
        folder: {
          ownerId: userId,
        },
      },
    }),
    prisma.musicFolder.deleteMany({
      where: {
        ownerId: userId,
      },
    }),
    prisma.musicSong.deleteMany({
      where: {
        ownerId: userId,
      },
    }),
    // The practice log is personal history: gone with the account.
    prisma.musicPracticeEntry.deleteMany({
      where: {
        userId,
      },
    }),
  ];
}
