/**
 * Moderation queue triage (s03-20): the grouped queue and the one decision function behind every report decision.
 *
 * - `listReportGroups` groups reports by target in SQL (`groupBy` on `entityType, entityId`), then reads the page's
 *   reasons, individual reports and reporter records with one query each.
 * - `decideReports(ids, decision)` is the single path: the admin endpoint for one report and the group endpoint
 *   for many both call it, so takedown, the macro message, the compare-and-set, the reporter notification (16) and the
 *   audit row cannot drift apart.
 */

import { moderatorDeleteComment } from '@/lib/builds/comments.server';
import { moderatorRemoveIssue } from '@/lib/builds/issues.server';
import type { Prisma, ReportStatus } from '@prisma/client';
import { prisma } from '@/lib/prisma.server';
import { clearPinnedForComment } from '@/lib/feed/conversation-controls.server';
import { logAdminAction } from '@/lib/admin-audit.server';
import { takedownStamp } from '@/lib/profile/stamps.server';
import { createNotification } from '@/lib/notifications.server';
import { notice } from '@/lib/notifications/notice-keys';
import { takedownRing } from '@/lib/profile/webrings.server';
import { hideMusicContent } from '@/lib/rmhmusic/learn/moderation.server';
import { notifyReportersOfOutcome } from '@/lib/moderation/my-reports.server';
import { recordContentRemoval } from '@/lib/moderation/removal-reviews.server';
import { REMOVABLE_REPORT_ENTITY_TYPES } from '@/lib/moderation/report-constants';
import { takedownShare } from '@/lib/studio/share.server';
import { noteCountsFor } from '@/lib/moderation/notes.server';
import { snippet, windowStart } from '@/lib/moderation/my-reports';
import { resolveUser, userDisplaySelect } from '@/lib/user-display';
import type { ReportReason } from '@/lib/moderation/report-schema';
import {
  GROUPS_PAGE_SIZE,
  MAX_COUNTED_GROUPS,
  MAX_DECIDE_REPORTS,
  MAX_REPORTS_PER_GROUP_SHOWN,
} from '@/lib/moderation/triage-schema';
import {
  groupKey,
  groupReliability,
  nextOffset,
  reasonsByGroup,
  reporterRecord,
  tallyReporters,
  type TriageFilters,
} from '@/lib/moderation/triage';
import type { ReportGroupRow, ReportGroupsPage } from '@/lib/moderation/triage.contract';

/* ------------------------------ the decision ------------------------------ */

const REMOVABLE_TYPES: ReadonlySet<string> = new Set(REMOVABLE_REPORT_ENTITY_TYPES);

export type ReportAction = 'review' | 'resolve' | 'dismiss';

const STATUS_BY_ACTION = {
  review: 'REVIEWING',
  resolve: 'RESOLVED',
  dismiss: 'DISMISSED',
} as const;

/**
 * The report lifecycle: PENDING → REVIEWING → RESOLVED | DISMISSED (PENDING may
 * skip straight to either terminal state). RESOLVED and DISMISSED are terminal.
 */
const ALLOWED_FROM: Record<(typeof STATUS_BY_ACTION)[ReportAction], readonly ReportStatus[]> = {
  REVIEWING: ['PENDING'],
  RESOLVED: ['PENDING', 'REVIEWING'],
  DISMISSED: ['PENDING', 'REVIEWING'],
};

/**
 * Take reported content down. Throws on a real failure so the caller can leave
 * the report open; content that is already gone is not a failure. A post or
 * comment is stamped `deletedBy: 'moderator'` as well as `deletedByAdmin`, so a
 * row the author had already put in the bin stops being restorable from it.
 */
export async function takedownReportedContent(entityType: string, entityId: string): Promise<void> {
  const now = new Date();
  if (entityType === 'rmhark') {
    await prisma.$transaction([
      prisma.rMHark.updateMany({
        where: {
          id: entityId,
          deletedAt: null,
        },
        data: {
          deletedAt: now,
          pinnedAt: null,
        },
      }),
      prisma.rMHark.updateMany({
        where: {
          id: entityId,
        },
        data: {
          deletedByAdmin: true,
          deletedBy: 'moderator',
        },
      }),
    ]);
  } else if (entityType === 'comment') {
    await prisma.$transaction([
      prisma.rMHarkComment.updateMany({
        where: {
          id: entityId,
          deletedAt: null,
        },
        data: {
          deletedAt: now,
        },
      }),
      prisma.rMHarkComment.updateMany({
        where: {
          id: entityId,
        },
        data: {
          deletedByAdmin: true,
          deletedBy: 'moderator',
        },
      }),
    ]);
    await clearPinnedForComment(entityId);
  } else if (entityType === 'stamp') {
    await takedownStamp(entityId);
  } else if (entityType === 'webring') {
    await takedownRing(entityId);
  } else if (entityType === 'ladder-interview') {
    await prisma.ladderInterviewReport.updateMany({
      where: {
        id: entityId,
      },
      data: {
        status: 'hidden',
      },
    });
  } else if (entityType === 'music-score' || entityType === 'music-share' || entityType === 'music-song') {
    // RMH Music: a Daily score leaves every board (kept as the learner's result); a shared
    // result link and its card go dark.
    await hideMusicContent(entityType, entityId, now);
  } else if (entityType === 'jam-feedback') {
    // s06-07: the piece disappears from the team's list and the author's own form (soft delete).
    await prisma.gameJamFeedback.updateMany({
      where: {
        id: entityId,
        removedAt: null,
      },
      data: {
        removedAt: now,
      },
    });
  } else if (entityType === 'build-comment') {
    // s06-14: a soft delete by a moderator; the build's comment count drops with it.
    await moderatorDeleteComment(entityId);
  } else if (entityType === 'build-issue') {
    // s10-09: the issue (and its "me too" marks) is removed.
    await moderatorRemoveIssue(entityId);
  }
  // Sprint 11 (docs/autonomous/sprint-11/plan.md §Anchors)
  // s11-05 lights-out-maker
  if (entityType === 'lights-out-board') {
    // The board leaves the boards page, its link and every list; its plays are kept (the author may appeal).
    await (await import('@/lib/lights-out/boards.server')).hideLightsOutBoard(entityId);
  }
  // s11-07 studio-share
  if (entityType === 'studio-share') {
    // s11-07: the share is revoked (its data cleared); the copies already opened live on the openers' devices.
    await takedownShare(entityId);
  }
  // s12-16 member-reports
  // Each takedown makes the item non-public for good (a grid is hidden; a deck, persona or listing is stamped
  // `moderatedAt` so its owner cannot make it public again). Each is idempotent, so a repeated decision is harmless.
  if (entityType === 'connections-grid') {
    await (await import('@/lib/party/connections.server')).hideGridForReport(entityId);
  } else if (entityType === 'study-deck') {
    await (await import('@/lib/study/deck-moderation.server')).moderateDeck(entityId, now);
  } else if (entityType === 'persona') {
    await (await import('@/lib/personas/moderation.server')).moderatePersona(entityId, now);
  } else if (entityType === 'home-listing') {
    await (await import('@/lib/homes/listings.server')).moderateListing(entityId, now);
  }

  // Sprint 13 (docs/autonomous/sprint-13/plan.md §Anchors)
  // s13-06 tube-chat-reports
  if (entityType === 'tube-chat') {
    // s13-06: the row goes and the running room is told through Redis. Without Redis the next restore no longer
    // has it, but the live room keeps it until then; that is logged so the decision's trail says so.
    const { takeDownChatMessage } = await import('@/lib/rmhtube/chat-reports.server');
    const { published, deleted } = await takeDownChatMessage(entityId);
    if (deleted && !published) {
      console.warn(`[tube-chat] removed ${entityId}; the live room was not reached (no Redis)`);
    }
  }

  // s13-15 rideshare-safety
  // A trip is not removable: there is nothing to take down. The decision acts on the account through the account tools.

  // s13-16 pack-reports
  if (entityType === 'rmhbox-pack') {
    // s13-16: the pack is hidden for good (`moderatedAt`): off every shelf and out of the lobby, and its owner cannot
    // unhide or feature it. Idempotent, so a repeated decision is harmless.
    await (await import('@/lib/party/pack-moderation.server')).takeDownPack(entityId, now);
  }

  // s13-17 dm-reports
  if (entityType === 'dm') {
    // s13-17: a direct message becomes the deleted-message row both members see (`deletedBy: 'moderator'`); a group
    // message is deleted outright. Idempotent, so a repeated decision is harmless.
    await (await import('@/lib/messages/dm-reports.server')).takeDownDmMessage(entityId, now);
  }

  // Sprint 14 (docs/autonomous/sprint-14/plan.md §Anchors)
  // s14-07 slice-reports
  if (entityType === 'song') {
    // s14-07: the song leaves every shelf and its audio is deleted; its charts and scores stay. Final, and
    // idempotent (a song that is already down is left alone), so a repeated decision is harmless.
    const { SONG_REPORT_TAKEDOWN_REASON } = await import('@features/slice-it/engine/song-reports.server');
    const { takeDownSong } = await import('@features/slice-it/engine/library.server');
    await takeDownSong(entityId, SONG_REPORT_TAKEDOWN_REASON);
  } else if (entityType === 'song-comment') {
    // s14-07: the comment row is deleted (the same delete its author can do).
    await (await import('@features/slice-it/engine/song-reports.server')).takeDownSongComment(entityId);
  }

  // s14-08 game-reports
  if (
    entityType === 'game-review' ||
    entityType === 'game-guide' ||
    entityType === 'game-thread' ||
    entityType === 'game-thread-post' ||
    entityType === 'achievement-tip'
  ) {
    // s14-08: a review, guide or tip is stamped `moderatedAt` (every reader hides it, its author cannot edit or delete
    // it); a thread or reply is deleted through the hub's own admin delete, which counts the thread's replies down. Idempotent,
    // so a repeated decision is harmless.
    await (await import('@/lib/games/moderation.server')).takeDownGameContent(entityType, entityId, now);
  }

  // s14-09 profile-reports
  // An impersonation report is not removable: there is nothing to take down. The decision acts on the account through
  // the account tools (the moderator's existing ban and rename actions).

  // s14-10 tube-room-reports
  if (entityType === 'tube-room') {
    // s14-10: the room is stamped `moderatedAt` and closed (an earlier close time is kept), the members going are told,
    // and the hub ends the running room. Idempotent: a room already removed sends nothing, so a repeated decision is
    // harmless. Without Redis the running room is not reached until its hub restarts, and that is logged.
    const { takeDownRoom } = await import('@/lib/rmhtube/room-reports.server');
    const { taken, published } = await takeDownRoom(entityId, now);
    if (taken && !published) {
      console.warn(`[tube-room] removed ${entityId}; the live room was not reached (no Redis)`);
    }
  }

  // Sprint 15 (docs/autonomous/sprint-15/plan.md §Anchors)
  // s15-04 workshop-reports
  if (entityType === 'tf2-hud' || entityType === 'tf2-loadout' || entityType === 'versecraft-seed') {
    // s15-04: stamp `moderatedAt` (a HUD or a loadout is made private in the same write). Idempotent. A HUD's
    // content-addressed blobs and a story's world are left alone: other HUDs and other players' saves may use them.
    await (await import('@/lib/moderation/workshop-moderation.server')).takeDownWorkshopItem(entityType, entityId, now);
  }

  // s15-05 prediction-comments
  if (entityType === 'prediction-comment') {
    // s15-05: the comment row is deleted (the same delete its author can do). Idempotent, so a repeated decision is harmless.
    await (await import('@/lib/forecasting/comment-reports.server')).takeDownPredictionComment(entityId);
  }

  // s15-06 member-text-reports
  if (entityType === 'guestbook-entry' || entityType === 'blog-comment') {
    // s15-06: a guestbook entry is deleted (the owner's hide is a different, reversible act); an announcement comment
    // is soft-deleted (`deletedAt`), as the admin delete does. Idempotent.
    await (await import('@/lib/moderation/member-text-reports.server')).takeDownMemberText(entityType, entityId, now);
  }

  // Sprint 17 (docs/autonomous/sprint-17/plan.md §Anchors)
  // s17-02 party-journal
  if (entityType === 'party-journal-entry') {
    // s17-02: stamp `moderatedAt`: the party stops seeing the entry and the game master is shown it was removed. A
    // removal review can clear the stamp. Idempotent: an entry already removed keeps its first stamp.
    await (await import('@features/rmhcharacters/engine/journal.server')).takeDownJournalEntry(entityId, now);
  }

  // s17-16 event-reports
  if (entityType === 'event' || entityType === 'event-update') {
    // s17-16: the event or update is stamped `moderatedAt`: every reader hides it, reminders and update notices skip it,
    // and its RSVPs stay so a restore brings it back whole. Idempotent, so a repeated decision is harmless.
    await (await import('@/lib/moderation/event-reports.server')).takeDownEventItem(entityType, entityId, now);
  }
}

export interface Decision {
  action: ReportAction;
  moderatorId: string;
  note?: string | undefined;
  /** Macro-filled message sent to the reported author as a notification (resolve only). */
  message?: string | undefined;
  /** Take the reported content down while resolving. */
  deleteContent?: boolean | undefined;
}

export interface DecideResult {
  status: ReportStatus;
  /** Reports moved to the new status by this call. */
  decided: string[];
  /** Ids that match no report. */
  missing: string[];
  /** Reports left alone: `status` is what they already were, null when another moderator won the race. */
  skipped: {
    id: string;
    status: ReportStatus | null;
  }[];
  /** Targets whose takedown failed; their reports were left open. */
  takedownFailed: {
    entityType: string;
    entityId: string;
  }[];
}

/**
 * Decide reports. Each report is claimed with a compare-and-set on the status it was read in, all in one batch
 * transaction, so a report another moderator decided meanwhile is skipped rather than overwritten. The takedown runs
 * once per target before the claim; a failed takedown leaves that target's reports open (resolving them with the
 * content still up would drop them from the queue). The reported author is messaged once per target and each
 * reporter is told the outcome once (16). One audit row is written per target.
 */
export async function decideReports(ids: readonly string[], decision: Decision): Promise<DecideResult> {
  const newStatus = STATUS_BY_ACTION[decision.action];
  const terminal = newStatus === 'RESOLVED' || newStatus === 'DISMISSED';
  const from = ALLOWED_FROM[newStatus];
  const result: DecideResult = {
    status: newStatus,
    decided: [],
    missing: [],
    skipped: [],
    takedownFailed: [],
  };

  const rows = await prisma.contentReport.findMany({
    where: {
      id: {
        in: [...ids],
      },
    },
    select: {
      id: true,
      status: true,
      entityType: true,
      entityId: true,
      targetUserId: true,
      moderatorNote: true,
    },
  });
  const found = new Set(rows.map((r) => r.id));
  result.missing = ids.filter((id) => !found.has(id));

  let eligible = rows.filter((r) => from.includes(r.status));
  for (const r of rows)
    if (!from.includes(r.status))
      result.skipped.push({
        id: r.id,
        status: r.status,
      });

  if (decision.deleteContent && decision.action === 'resolve') {
    const failed = new Set<string>();
    for (const target of new Set(eligible.map((r) => groupKey(r.entityType, r.entityId)))) {
      const sample = eligible.find((r) => groupKey(r.entityType, r.entityId) === target);
      if (!sample) continue;
      try {
        await takedownReportedContent(sample.entityType, sample.entityId);
      } catch (e) {
        console.error('Report content takedown failed:', e);
        failed.add(target);
        result.takedownFailed.push({
          entityType: sample.entityType,
          entityId: sample.entityId,
        });
      }
    }
    eligible = eligible.filter((r) => !failed.has(groupKey(r.entityType, r.entityId)));
  }

  if (eligible.length === 0) return result;

  const now = new Date();
  const counts = await prisma.$transaction(
    eligible.map((r) =>
      prisma.contentReport.updateMany({
        where: {
          id: r.id,
          status: {
            in: [...from],
          },
        },
        data: {
          status: newStatus,
          moderatorNote: decision.note?.trim() || decision.message || r.moderatorNote,
          // REVIEWING is not a resolution: never carry a resolver/time on it.
          resolvedById: terminal ? decision.moderatorId : null,
          resolvedAt: terminal ? now : null,
        },
      }),
    ),
  );
  const claimed = eligible.filter((_, i) => counts[i]?.count === 1);
  result.decided = claimed.map((r) => r.id);
  for (const [i, r] of eligible.entries())
    if (counts[i]?.count !== 1)
      result.skipped.push({
        id: r.id,
        status: null,
      });
  if (claimed.length === 0) return result;

  const byTarget = new Map<string, typeof claimed>();
  for (const r of claimed) {
    const key = groupKey(r.entityType, r.entityId);
    byTarget.set(key, [...(byTarget.get(key) ?? []), r]);
  }

  // s13-16 pack-reports: dismissing the last open report of a pack the reports hid brings the pack back, and so does
  // resolving it without a takedown (s14-20: the moderator decided the pack was fine to keep). A resolve with a
  // takedown has already stamped `moderatedAt`, which `restoreReportedPack` never undoes.
  if (decision.action === 'dismiss' || (decision.action === 'resolve' && !decision.deleteContent)) {
    for (const reports of byTarget.values()) {
      const first = reports[0];
      try {
        if (first?.entityType === 'rmhbox-pack') {
          await (await import('@/lib/party/pack-moderation.server')).restoreReportedPack(first.entityId);
        } else if (first?.entityType === 'music-song') {
          await (await import('@/lib/rmhmusic/songbook/song-moderation.server')).restoreReportedSong(first.entityId);
        }
      } catch (e) {
        console.error('Reported content restore failed:', e);
      }
    }
  }

  // s15-16 removal-appeals: each removed target with an author gets one record and one notice (the message variant when
  // the moderator wrote a message), after the takedown succeeded and the reports were claimed. A failure is logged and
  // never undoes the takedown. A target whose record failed falls through to the plain decision notice below, so a typed
  // message is not lost; one that was recorded (or whose report already had its row) is told once and gets no second notice.
  const removalHandled = new Set<string>();
  if (decision.deleteContent && decision.action === 'resolve') {
    for (const [key, reports] of byTarget) {
      const first = reports[0];
      if (!first || !REMOVABLE_TYPES.has(first.entityType)) continue;
      const author = reports.find((r) => r.targetUserId)?.targetUserId;
      if (!author) continue;
      try {
        const outcome = await recordContentRemoval({
          reportId: first.id,
          entityType: first.entityType,
          entityId: first.entityId,
          authorId: author,
          message: decision.message,
          now,
        });
        if (outcome === 'recorded' || outcome === 'duplicate') removalHandled.add(key);
      } catch (e) {
        console.error('Removal record failed:', e);
      }
    }
  }

  if (decision.message && decision.action === 'resolve') {
    for (const [key, reports] of byTarget) {
      if (removalHandled.has(key)) continue;
      const first = reports[0];
      if (!first?.targetUserId) continue;
      await createNotification({
        userId: first.targetUserId,
        type: 'SYSTEM',
        entityType: 'report',
        entityId: first.id,
        preview: notice('report-decision', { message: decision.message }),
      });
    }
  }

  // s03-16: each reporter hears the outcome once. A failure here must not undo the decision.
  if (terminal) {
    try {
      await notifyReportersOfOutcome(result.decided);
    } catch (e) {
      console.error('Reporter outcome notification failed:', e);
    }
  }

  for (const reports of byTarget.values()) {
    const first = reports[0];
    if (!first) continue;
    const details = [
      reports.length > 1 ? `${reports.length} reports` : null,
      decision.deleteContent ? 'content removed' : null,
    ].filter(Boolean);
    await logAdminAction(decision.moderatorId, `report.${decision.action}`, {
      targetType: first.entityType,
      targetId: first.entityId,
      detail: details.length ? details.join(', ') : undefined,
    });
  }
  return result;
}

export type DecideTarget = {
  entityType: string;
  entityId: string;
};

/**
 * The open reports of the listed targets. Returns null when there are more than the per-request cap, so the caller
 * refuses instead of deciding a part of a group.
 */
export async function openReportIds(targets: readonly DecideTarget[]): Promise<string[] | null> {
  const rows = await prisma.contentReport.findMany({
    where: {
      status: {
        in: ['PENDING', 'REVIEWING'],
      },
      OR: targets.map((t) => ({
        entityType: t.entityType,
        entityId: t.entityId,
      })),
    },
    select: {
      id: true,
    },
    take: MAX_DECIDE_REPORTS + 1,
  });
  return rows.length > MAX_DECIDE_REPORTS ? null : rows.map((r) => r.id);
}

/* -------------------------------- the queue -------------------------------- */

/** Only aggregates and the `by` fields: Prisma's groupBy typing rejects any other orderBy key. */
type GroupOrder = Pick<
  Prisma.ContentReportOrderByWithAggregationInput,
  '_count' | '_min' | '_max' | 'entityType' | 'entityId'
>;

const orderFor = (sort: TriageFilters['sort']): GroupOrder[] => {
  const tail: GroupOrder[] = [
    {
      entityType: 'asc',
    },
    {
      entityId: 'asc',
    },
  ];
  if (sort === 'oldest')
    return [
      {
        _min: {
          createdAt: 'asc',
        },
      },
      ...tail,
    ];
  if (sort === 'newest')
    return [
      {
        _max: {
          createdAt: 'desc',
        },
      },
      ...tail,
    ];
  return [
    {
      _count: {
        id: 'desc',
      },
    },
    {
      _max: {
        createdAt: 'desc',
      },
    },
    ...tail,
  ];
};

/** A snippet of each reported post or reply, keyed `type:id`. Other kinds have nothing safe to show here. */
async function previewsFor(targets: readonly DecideTarget[]): Promise<Map<string, string>> {
  const out = new Map<string, string>();
  const idsOf = (type: string) => targets.filter((t) => t.entityType === type).map((t) => t.entityId);
  const feedbackIds = idsOf('jam-feedback');
  const postIds = idsOf('rmhark');
  const commentIds = idsOf('comment');
  const buildCommentIds = idsOf('build-comment');
  const buildIssueIds = idsOf('build-issue');
  const [posts, comments, feedback, buildComments, buildIssues] = await Promise.all([
    postIds.length
      ? prisma.rMHark.findMany({
          where: {
            id: {
              in: postIds,
            },
          },
          select: {
            id: true,
            content: true,
          },
        })
      : [],
    commentIds.length
      ? prisma.rMHarkComment.findMany({
          where: {
            id: {
              in: commentIds,
            },
          },
          select: {
            id: true,
            content: true,
          },
        })
      : [],
    // s06-07: an admin reading a jam-feedback report sees the reported text (moderation read path).
    feedbackIds.length
      ? prisma.gameJamFeedback.findMany({
          where: {
            id: {
              in: feedbackIds,
            },
          },
          select: {
            id: true,
            body: true,
          },
        })
      : [],
    // s06-14: an admin reading a build-comment report sees the reported text and its build (whatever its state).
    buildCommentIds.length
      ? prisma.buildComment.findMany({
          where: {
            id: {
              in: buildCommentIds,
            },
          },
          select: {
            id: true,
            content: true,
            build: {
              select: {
                title: true,
              },
            },
          },
        })
      : [],
    // s10-09: an admin reading a build-issue report sees the reported title and text and its build (whatever its state).
    buildIssueIds.length
      ? prisma.buildIssue.findMany({
          where: {
            id: {
              in: buildIssueIds,
            },
          },
          select: {
            id: true,
            title: true,
            body: true,
            build: {
              select: {
                title: true,
              },
            },
          },
        })
      : [],
    // Sprint 11 (docs/autonomous/sprint-11/plan.md §Anchors)
    // s11-05 lights-out-maker
    // An admin reading a lights-out-board report sees the reported title (whatever the board's state).
    idsOf('lights-out-board').length
      ? (await import('@/lib/lights-out/boards.server'))
          .lightsOutBoardTitles(idsOf('lights-out-board'))
          .then((titles) => {
            for (const [id, title] of titles) out.set(groupKey('lights-out-board', id), snippet(title, 160));
          })
      : undefined,
    // s11-07: an admin reading a studio-share report sees the shared project's name (member text, whatever its state).
    // The entity id is the share's token; the name is added to `out` here, so no new slot joins the destructuring.
    idsOf('studio-share').length
      ? prisma.studioProjectShare
          .findMany({ where: { token: { in: idsOf('studio-share') } }, select: { token: true, name: true } })
          .then((rows) => {
            for (const r of rows) out.set(groupKey('studio-share', r.token), snippet(r.name, 160));
          })
      : Promise.resolve(),
    // s12-16 member-reports: an admin reading a report of a grid, deck or listing sees its title, and of a persona its
    // name and the system prompt the chat answers from (member text, whatever the item's state; admin-only).
    idsOf('connections-grid').length
      ? (await import('@/lib/party/connections.server')).gridReportTitles(idsOf('connections-grid')).then((titles) => {
          for (const [id, title] of titles) out.set(groupKey('connections-grid', id), snippet(title, 160));
        })
      : Promise.resolve(),
    idsOf('study-deck').length
      ? (await import('@/lib/study/deck-moderation.server')).deckReportTitles(idsOf('study-deck')).then((titles) => {
          for (const [id, title] of titles) out.set(groupKey('study-deck', id), snippet(title, 160));
        })
      : Promise.resolve(),
    idsOf('persona').length
      ? (await import('@/lib/personas/moderation.server')).personaReportTexts(idsOf('persona')).then((texts) => {
          for (const [id, p] of texts) out.set(groupKey('persona', id), snippet(`${p.name}: ${p.systemPrompt}`, 600));
        })
      : Promise.resolve(),
    idsOf('home-listing').length
      ? (await import('@/lib/homes/listings.server')).listingReportTitles(idsOf('home-listing')).then((titles) => {
          for (const [id, title] of titles) out.set(groupKey('home-listing', id), snippet(title, 160));
        })
      : Promise.resolve(),

    // Sprint 13 (docs/autonomous/sprint-13/plan.md §Anchors)
    // s13-06 tube-chat-reports
    idsOf('tube-chat').length
      ? (await import('@/lib/rmhtube/chat-reports.server')).chatPreviews(idsOf('tube-chat')).then((texts) => {
          for (const [id, text] of texts) out.set(groupKey('tube-chat', id), snippet(text, 300));
        })
      : Promise.resolve(),

    // s13-15 rideshare-safety
    idsOf('ride').length
      ? (await import('@/lib/rideshare/safety.server')).ridePreview(idsOf('ride')).then((texts) => {
          for (const [id, text] of texts) out.set(groupKey('ride', id), snippet(text, 3000));
        })
      : Promise.resolve(),

    // s13-16 pack-reports
    idsOf('rmhbox-pack').length
      ? (await import('@/lib/party/pack-moderation.server')).packPreviews(idsOf('rmhbox-pack')).then((texts) => {
          for (const [id, text] of texts) out.set(groupKey('rmhbox-pack', id), snippet(text, 3000));
        })
      : Promise.resolve(),

    // s13-17 dm-reports
    idsOf('dm').length
      ? (await import('@/lib/messages/dm-reports.server')).dmReportViews(idsOf('dm')).then(async (views) => {
          const { dmPreviewLine } = await import('@/lib/messages/dm-report');
          for (const [id, view] of views) out.set(groupKey('dm', id), snippet(dmPreviewLine(view), 3000));
        })
      : Promise.resolve(),

    // Sprint 14 (docs/autonomous/sprint-14/plan.md §Anchors)
    // s14-07 slice-reports
    idsOf('song').length
      ? (await import('@features/slice-it/engine/song-reports.server'))
          .songReportPreviews(idsOf('song'))
          .then((texts) => {
            for (const [id, text] of texts) out.set(groupKey('song', id), snippet(text, 300));
          })
      : Promise.resolve(),
    idsOf('song-comment').length
      ? (await import('@features/slice-it/engine/song-reports.server'))
          .songCommentPreviews(idsOf('song-comment'))
          .then((texts) => {
            for (const [id, text] of texts) out.set(groupKey('song-comment', id), snippet(text, 320));
          })
      : Promise.resolve(),

    // s14-08 game-reports
    ...(['game-review', 'game-guide', 'game-thread', 'game-thread-post', 'achievement-tip'] as const).map((type) =>
      idsOf(type).length
        ? import('@/lib/games/moderation.server')
            .then((m) => m.gameContentPreviews(type, idsOf(type)))
            .then((texts) => {
              for (const [id, text] of texts) out.set(groupKey(type, id), snippet(text, 340));
            })
        : Promise.resolve(),
    ),

    // s14-09 profile-reports
    // An admin reading an impersonation group sees who the account is said to be pretending to be (from the report's
    // structured header; the note is already shown with the report itself).
    idsOf('impersonation').length
      ? (await import('@/lib/handles/impersonation.server'))
          .impersonationPreviews(idsOf('impersonation'))
          .then((lines) => {
            for (const [id, line] of lines) out.set(groupKey('impersonation', id), snippet(line, 200));
          })
      : Promise.resolve(),

    // s14-10 tube-room-reports
    idsOf('tube-room').length
      ? (await import('@/lib/rmhtube/room-reports.server')).roomPreviews(idsOf('tube-room')).then((texts) => {
          for (const [id, text] of texts) out.set(groupKey('tube-room', id), snippet(text, 420));
        })
      : Promise.resolve(),

    // Sprint 15 (docs/autonomous/sprint-15/plan.md §Anchors)
    // s15-04 workshop-reports
    // The kind, title, author and text of each reported HUD, loadout or story, whatever its state.
    idsOf('tf2-hud').length || idsOf('tf2-loadout').length || idsOf('versecraft-seed').length
      ? (await import('@/lib/moderation/workshop-moderation.server'))
          .workshopPreviews({
            'tf2-hud': idsOf('tf2-hud'),
            'tf2-loadout': idsOf('tf2-loadout'),
            'versecraft-seed': idsOf('versecraft-seed'),
          })
          .then((texts) => {
            for (const [key, text] of texts) {
              const [type, ...rest] = key.split(':');
              out.set(groupKey(type!, rest.join(':')), snippet(text, 420));
            }
          })
      : Promise.resolve(),

    // s15-05 prediction-comments
    idsOf('prediction-comment').length
      ? (await import('@/lib/forecasting/comment-reports.server'))
          .predictionCommentPreviews(idsOf('prediction-comment'))
          .then((lines) => {
            for (const [id, line] of lines) out.set(groupKey('prediction-comment', id), snippet(line, 420));
          })
      : Promise.resolve(),

    // s15-06 member-text-reports
    // The kind, author, place and words of each reported guestbook entry or announcement comment, whatever its state.
    ...(['guestbook-entry', 'blog-comment'] as const).map((type) =>
      idsOf(type).length
        ? import('@/lib/moderation/member-text-reports.server')
            .then((m) => m.memberTextPreviews(type, idsOf(type)))
            .then((texts) => {
              for (const [id, text] of texts) out.set(groupKey(type, id), snippet(text, 420));
            })
        : Promise.resolve(),
    ),

    // Sprint 17 (docs/autonomous/sprint-17/plan.md §Anchors)
    // s17-02 party-journal
    // The title, author, party and words of each reported journal entry, whatever its state.
    idsOf('party-journal-entry').length
      ? (await import('@features/rmhcharacters/engine/journal.server'))
          .journalPreviews(idsOf('party-journal-entry'))
          .then((texts) => {
            for (const [id, text] of texts) out.set(groupKey('party-journal-entry', id), snippet(text, 420));
          })
      : Promise.resolve(),

    // s17-16 event-reports
    // The title, host, place and words of each reported event, or the words of each reported update, whatever its state.
    ...(['event', 'event-update'] as const).map((type) =>
      idsOf(type).length
        ? import('@/lib/moderation/event-reports.server')
            .then((m) => m.eventPreviews(type, idsOf(type)))
            .then((texts) => {
              for (const [id, text] of texts) out.set(groupKey(type, id), snippet(text, 420));
            })
        : Promise.resolve(),
    ),
  ]);
  for (const bi of buildIssues)
    out.set(groupKey('build-issue', bi.id), snippet(`${bi.build.title}: ${bi.title}. ${bi.body}`, 160));
  for (const bc of buildComments)
    out.set(groupKey('build-comment', bc.id), snippet(`${bc.build.title}: ${bc.content}`, 160));
  for (const f of feedback) out.set(groupKey('jam-feedback', f.id), snippet(f.body, 160));
  for (const p of posts) out.set(groupKey('rmhark', p.id), snippet(p.content, 160));
  for (const c of comments) out.set(groupKey('comment', c.id), snippet(c.content, 160));
  return out;
}

export async function listReportGroups(filters: TriageFilters): Promise<ReportGroupsPage> {
  const where: Prisma.ContentReportWhereInput = {
    status: filters.status,
    ...(filters.entityType
      ? {
          entityType: filters.entityType,
        }
      : {}),
    ...(filters.reasons.length
      ? {
          reason: {
            in: filters.reasons,
          },
        }
      : {}),
  };
  const by = ['entityType', 'entityId'] as const;
  const having: Prisma.ContentReportScalarWhereWithAggregatesInput | undefined =
    filters.min > 1
      ? {
          id: {
            _count: {
              gte: filters.min,
            },
          },
        }
      : undefined;

  const [allGroups, rawGroups, statusCounts] = await Promise.all([
    // The total is capped: counting every group of a huge queue must not read it all.
    prisma.contentReport.groupBy({
      by: [...by],
      where,
      ...(having
        ? {
            having,
          }
        : {}),
      orderBy: [
        {
          entityType: 'asc',
        },
        {
          entityId: 'asc',
        },
      ],
      take: MAX_COUNTED_GROUPS,
    }),
    prisma.contentReport.groupBy({
      by: [...by],
      where,
      ...(having
        ? {
            having,
          }
        : {}),
      _count: {
        id: true,
      },
      _min: {
        createdAt: true,
      },
      _max: {
        createdAt: true,
      },
      orderBy: orderFor(filters.sort),
      skip: filters.offset,
      take: GROUPS_PAGE_SIZE + 1,
    }),
    prisma.contentReport.groupBy({
      by: ['status'],
      _count: {
        _all: true,
      },
    }),
  ]);
  const counts: Record<string, number> = {};
  for (const c of statusCounts) counts[c.status] = c._count._all;

  const more = rawGroups.length > GROUPS_PAGE_SIZE;
  const page = more ? rawGroups.slice(0, GROUPS_PAGE_SIZE) : rawGroups;
  const base = {
    totalGroups: allGroups.length,
    nextCursor: nextOffset(filters.offset, more),
    counts,
  };
  if (page.length === 0)
    return {
      ...base,
      groups: [],
    };

  const targets = page.map((g) => ({
    entityType: g.entityType,
    entityId: g.entityId,
  }));
  const [reasonRows, reportLists, previews] = await Promise.all([
    prisma.contentReport.groupBy({
      by: ['entityType', 'entityId', 'reason'],
      where: {
        ...where,
        OR: targets,
      },
      _count: {
        id: true,
      },
    }),
    Promise.all(
      targets.map((t) =>
        prisma.contentReport.findMany({
          where: {
            ...where,
            entityType: t.entityType,
            entityId: t.entityId,
          },
          orderBy: {
            createdAt: 'desc',
          },
          take: MAX_REPORTS_PER_GROUP_SHOWN,
          include: {
            reporter: {
              select: userDisplaySelect,
            },
          },
        }),
      ),
    ),
    previewsFor(targets),
  ]);

  // s13-17: a reported message's earlier versions (a moderation read path; admin only).
  const dmIds = targets.filter((t) => t.entityType === 'dm').map((t) => t.entityId);
  const dmViews = dmIds.length ? await (await import('@/lib/messages/dm-reports.server')).dmReportViews(dmIds) : null;

  const reporterIds = [...new Set(reportLists.flat().map((r) => r.reporterId))];
  const targetUserIds = [
    ...new Set(
      reportLists
        .flat()
        .map((r) => r.targetUserId)
        .filter((id): id is string => !!id),
    ),
  ];
  const [reporterCounts, targetUsers] = await Promise.all([
    reporterIds.length
      ? prisma.contentReport.groupBy({
          by: ['reporterId', 'status'],
          where: {
            reporterId: {
              in: reporterIds,
            },
            status: {
              in: ['RESOLVED', 'DISMISSED'],
            },
            // A withdrawn report is not a moderator's decision about the reporter.
            withdrawnAt: null,
            createdAt: {
              gte: windowStart(new Date()),
            },
          },
          _count: {
            _all: true,
          },
        })
      : [],
    targetUserIds.length
      ? prisma.user.findMany({
          where: {
            id: {
              in: targetUserIds,
            },
          },
          select: userDisplaySelect,
        })
      : [],
  ]);
  // s03-04: one groupBy for the visible members' moderator-note counts.
  const noteCounts = await noteCountsFor(targetUserIds);
  const tallies = tallyReporters(
    reporterCounts.map((r) => ({
      reporterId: r.reporterId,
      status: r.status,
      count: r._count._all,
    })),
  );
  const targetUserMap = new Map(targetUsers.map((u) => [u.id, resolveUser(u)]));
  const reasons = reasonsByGroup(
    reasonRows.map((r) => ({
      entityType: r.entityType,
      entityId: r.entityId,
      reason: r.reason as ReportReason,
      count: r._count.id,
    })),
  );

  const groups: ReportGroupRow[] = page.map((g, i) => {
    const key = groupKey(g.entityType, g.entityId);
    const reports = reportLists[i] ?? [];
    const owner = reports.find((r) => r.targetUserId)?.targetUserId;
    return {
      entityType: g.entityType,
      entityId: g.entityId,
      count: g._count.id,
      reasons: reasons.get(key) ?? [],
      firstAt: (g._min.createdAt ?? new Date(0)).toISOString(),
      lastAt: (g._max.createdAt ?? new Date(0)).toISOString(),
      preview: previews.get(key) ?? null,
      ...(dmViews ? { dm: g.entityType === 'dm' ? (dmViews.get(g.entityId) ?? null) : null } : {}),
      targetUser: owner ? (targetUserMap.get(owner) ?? null) : null,
      targetNoteCount: (owner && noteCounts.get(owner)) || 0,
      reliability: groupReliability(
        reports.map((r) => r.reporterId),
        tallies,
      ),
      reports: reports.map((r) => ({
        id: r.id,
        reason: r.reason,
        details: r.details,
        status: r.status,
        withdrawn: r.withdrawnAt !== null,
        createdAt: r.createdAt.toISOString(),
        reporter: resolveUser(r.reporter),
        reporterRecord: reporterRecord(tallies.get(r.reporterId)),
      })),
    };
  });
  return {
    ...base,
    groups,
  };
}
