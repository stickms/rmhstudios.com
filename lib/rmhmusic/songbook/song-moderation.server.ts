/**
 * Reports about a public RMH Music song, and the rule that hides one for review. A report is filed as a `music-song`
 * `ContentReport` aimed at the owner; when enough distinct TRUSTED members (an account a week old with a verified
 * address or a linked sign-in, not banned: `countsTowardAutoHide`, shared with RMHBox packs) have an open report, the
 * song is hidden at once and waits for a moderator. Filing and restoring take one lock per song, so two reports racing
 * at the threshold hide it once and a reporter cannot file twice.
 *
 * Dismissing the last open report of a song the reports hid brings it back (`restoreReportedSong`). A song a moderator
 * hid by hand has no `autoHiddenAt` and stays hidden. Only the owner sees a hidden song (`canSee`), so a hidden song's
 * owner can still open, fix and make it private.
 */
import type { ReportReason } from '@/lib/db/schema/tables';
import { prisma } from '@/lib/prisma.server';
import { lockKey } from '@/lib/db/advisory-lock.server';
import { createNotification } from '@/lib/notifications.server';
import { notice } from '@/lib/notifications/notice-keys';
import { OPEN, reporterTrustSelect, tallyReporters } from '@/lib/party/pack-moderation.server';

export const SONG_REPORT_TYPE = 'music-song';
/** Distinct trusted open reporters that hide a song. */
export const SONG_AUTOHIDE_REPORTS = 3;

export type FileSongReportResult =
  { ok: true; duplicate: boolean; hidden: boolean } | { ok: false; reason: 'not-found' | 'own-song' };

/** Tell the owner; a failed notification must never undo or fail the moderation step. */
async function tellOwner(
  ownerId: string,
  songId: string,
  key: 'music-song-hidden' | 'music-song-restored',
  title: string,
) {
  try {
    await createNotification({
      userId: ownerId,
      type: 'SYSTEM',
      entityType: 'music-song',
      entityId: songId,
      link: `/rmhmusic/songs/${songId}`,
      preview: notice(key, { title }),
    });
  } catch (e) {
    console.error('[music-song] owner notice failed:', e);
  }
}

export async function fileSongReport(input: {
  reporterId: string;
  songId: string;
  reason: ReportReason;
  details: string | null;
  now?: Date;
}): Promise<FileSongReportResult> {
  const { reporterId, songId, reason, details } = input;
  const now = input.now ?? new Date();
  let hid: { ownerId: string; title: string } | null = null;
  const result = await prisma.$transaction(async (tx) => {
    await lockKey(tx, `music-song-report:${songId}`);
    const song = await tx.musicSong.findFirst({
      where: { id: songId, visibility: 'public', hidden: false },
      select: { ownerId: true, hidden: true, title: true },
    });
    // A private song, a missing one and one already hidden all read as missing.
    if (!song) return { ok: false as const, reason: 'not-found' as const };
    if (song.ownerId === reporterId) return { ok: false as const, reason: 'own-song' as const };
    const mine = await tx.contentReport.findFirst({
      where: { reporterId, entityType: SONG_REPORT_TYPE, entityId: songId, status: { in: [...OPEN] } },
      select: { id: true },
    });
    if (mine) return { ok: true as const, duplicate: true, hidden: song.hidden };
    await tx.contentReport.create({
      data: { reporterId, entityType: SONG_REPORT_TYPE, entityId: songId, reason, details, targetUserId: song.ownerId },
    });
    // bounded: the open reports of one public song, one per reporter, and the song is hidden at the third trusted one
    const open = await tx.contentReport.findMany({
      where: { entityType: SONG_REPORT_TYPE, entityId: songId, status: { in: [...OPEN] } },
      select: { reporterId: true, reporter: { select: reporterTrustSelect } },
    });
    const { distinct, counted } = tallyReporters(open, now);
    if (counted >= SONG_AUTOHIDE_REPORTS && !song.hidden) {
      // Compare-and-set: only the call that finds the song still shown hides it, and stamps that the reports did.
      const done = await tx.musicSong.updateMany({
        where: { id: songId, hidden: false },
        data: { hidden: true, autoHiddenAt: now, reportCount: distinct },
      });
      if (done.count === 1) hid = { ownerId: song.ownerId, title: song.title };
      return { ok: true as const, duplicate: false, hidden: true };
    }
    await tx.musicSong.update({ where: { id: songId }, data: { reportCount: distinct } });
    return { ok: true as const, duplicate: false, hidden: song.hidden };
  });
  const h = hid as { ownerId: string; title: string } | null;
  if (h) await tellOwner(h.ownerId, songId, 'music-song-hidden', h.title);
  return result;
}

/**
 * After a dismissal, a withdrawal or a resolve that keeps the song: bring back a song the reports hid when no open
 * report of it remains. Never a song a moderator removed or hid by hand. Returns whether it was restored.
 */
export async function restoreReportedSong(songId: string): Promise<boolean> {
  let back: { ownerId: string; title: string } | null = null;
  const restored = await prisma.$transaction(async (tx) => {
    await lockKey(tx, `music-song-report:${songId}`);
    const stillOpen = await tx.contentReport.count({
      where: { entityType: SONG_REPORT_TYPE, entityId: songId, status: { in: [...OPEN] } },
    });
    if (stillOpen > 0) return false;
    const row = await tx.musicSong.findFirst({
      where: { id: songId, autoHiddenAt: { not: null } },
      select: { ownerId: true, title: true },
    });
    const done = await tx.musicSong.updateMany({
      where: { id: songId, autoHiddenAt: { not: null } },
      data: { hidden: false, autoHiddenAt: null, reportCount: 0 },
    });
    if (done.count === 1 && row) back = row;
    return done.count === 1;
  });
  const b = back as { ownerId: string; title: string } | null;
  if (b) await tellOwner(b.ownerId, songId, 'music-song-restored', b.title);
  return restored;
}
