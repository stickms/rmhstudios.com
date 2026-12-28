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
import type { Db } from '@/lib/db';
import { db } from '@/lib/db.server';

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
    db.musicLearnProfile.findUnique({
      where: {
        userId,
      },
    }),
    db.musicLearnLessonProgress.findMany({
      where: {
        userId,
      },
      take: CAP,
    }),
    db.musicLearnCard.findMany({
      where: {
        userId,
      },
      take: CAP,
    }),
    db.musicSprintBest.findMany({
      where: {
        userId,
      },
      take: CAP,
    }),
    db.musicSprintDaily.findMany({
      where: {
        userId,
      },
      take: CAP,
      orderBy: {
        date: 'desc',
      },
    }),
    db.musicSongBest.findMany({
      where: {
        userId,
      },
      take: CAP,
    }),
    db.musicSocial.findUnique({
      where: {
        userId,
      },
    }),
    db.musicShare.findMany({
      where: {
        userId,
      },
      take: CAP,
      orderBy: {
        createdAt: 'desc',
      },
    }),
    // The practice log, newest first (oldest entries go first when a log outgrows the cap).
    db.musicPracticeEntry.findMany({
      where: {
        userId,
      },
      take: CAP,
      orderBy: {
        id: 'desc',
      },
    }),
    // The member's own songs (their scores are the data), folders and which songs sit in which.
    db.musicSong.findMany({
      where: {
        ownerId: userId,
      },
      take: CAP,
      orderBy: {
        createdAt: 'desc',
      },
    }),
    db.musicFolder.findMany({
      where: {
        ownerId: userId,
      },
      take: CAP,
    }),
    db.musicFolderSong.findMany({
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
export function musicErasureOps(userId: string): Db.DbPromise<unknown>[] {
  return [
    db.musicLearnProfile.deleteMany({
      where: {
        userId,
      },
    }),
    db.musicLearnLessonProgress.deleteMany({
      where: {
        userId,
      },
    }),
    db.musicLearnCard.deleteMany({
      where: {
        userId,
      },
    }),
    db.musicSprintBest.deleteMany({
      where: {
        userId,
      },
    }),
    db.musicSprintDaily.deleteMany({
      where: {
        userId,
      },
    }),
    db.musicSongBest.deleteMany({
      where: {
        userId,
      },
    }),
    db.musicSocial.deleteMany({
      where: {
        userId,
      },
    }),
    // Shared links go dark with the account: their pages and cards read as gone.
    db.musicShare.deleteMany({
      where: {
        userId,
      },
    }),
    // The member's songs and folders go with the account. Their folder links first (a song and a folder
    // are both erased, and the links need neither to be found). Other members' bests on a deleted
    // public song stay as orphans: only a song the viewer can see is ever read back.
    db.musicFolderSong.deleteMany({
      where: {
        folder: {
          ownerId: userId,
        },
      },
    }),
    db.musicFolder.deleteMany({
      where: {
        ownerId: userId,
      },
    }),
    db.musicSong.deleteMany({
      where: {
        ownerId: userId,
      },
    }),
    // The practice log is personal history: gone with the account.
    db.musicPracticeEntry.deleteMany({
      where: {
        userId,
      },
    }),
  ];
}
