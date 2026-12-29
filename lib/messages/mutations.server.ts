import { pageSize } from '@/lib/pagination';
/**
 * Server half of H1 — edit, unsend, and delete-for-me on direct messages.
 *
 * Every rule that matters is enforced here, not in the route handlers, so the
 * DM route and any future group-chat route cannot disagree about what "the edit
 * window" means:
 *
 * - **Edit**: sender only, 15 minutes, prior text snapshotted first.
 * - **Unsend**: sender only, any time, **tombstone** — the row keeps its content
 *   in the database and the read path redacts it, so a `ContentReport` against
 *   the message is still reviewable afterwards.
 * - **Delete for me**: a `DirectMessageHide` row, which is the only shape that
 *   lets the two sides of a conversation disagree about what is in it.
 *
 * Both mutating operations publish on the DM bus (`lib/message-events.ts`) with
 * the already-redacted body plus enough context to patch the conversation-list
 * preview, because a retraction that only lands in the open thread leaves the
 * inbox showing the text that was retracted.
 */

import { db } from '@/lib/db.server';
import { findDmFor } from '@/lib/chat/chat.server';
import { notifyUser, type MessageMutationPayload } from '@/lib/message-events';
import {
  DELETED_BY_SENDER,
  editEligibility,
  refusalMessage,
  refusalStatus,
  unsendEligibility,
  validateEditedBody,
  type EditRefusal,
  type UnsendRefusal,
} from '@/lib/messages/edit-policy';
import {
  applyHides,
  conversationPreview,
  toMessageView,
  type MessageView,
} from '@/lib/messages/message-view';
import { recordPriorRevision } from '@/lib/messages/edit-history.server';
import { liveMessages } from '@/lib/chat-plus/expiry.server';
import { getPairPrivacy, maskReceipts } from '@/lib/chat-plus/receipts.server';
import { requestGate } from '@/lib/messages/requests.server';
import {
  requestOut,
  senderRequestState,
  type RequestFacts,
  type SenderRequestState,
} from '@/lib/messages/requests';
import { loadDmPolls } from '@/lib/chat-plus/polls.server';
import { resolveUserDisplay } from '@/lib/user-display';

/** Columns every read path needs. One list so no route forgets `deletedAt`. */
const messageSelect = {
  id: true,
  senderId: true,
  content: true,
  read: true,
  createdAt: true,
  gifUrl: true,
  gifAlt: true,
  imageUrls: true,
  imageAlts: true,
  editedAt: true,
  deletedAt: true,
  deletedBy: true,
  audioUrl: true,
  audioDurationMs: true,
  audioPeaks: true,
  kind: true,
  meta: true,
  forwardCount: true,
  expiresAt: true,
} as const;

export interface Participants {
  participantOneId: string;
  participantTwoId: string;
  /** M3 — the conversation's disappearing-messages timer, in seconds. */
  disappearAfterSec?: number | null;
  /** The message request on this chat, if it has one (s04-16). */
  request?: RequestFacts | null;
}

export type MutationFailure = {
  ok: false;
  status: number;
  error: string;
  reason: EditRefusal | UnsendRefusal | 'not-found' | 'forbidden';
};

function failure(
  reason: EditRefusal | UnsendRefusal | 'not-found' | 'forbidden',
  status?: number,
  error?: string,
): MutationFailure {
  if (reason === 'not-found') {
    return { ok: false, status: 404, error: error ?? 'Message not found', reason };
  }
  if (reason === 'forbidden') {
    return { ok: false, status: 403, error: error ?? 'Forbidden', reason };
  }
  return {
    ok: false,
    status: status ?? refusalStatus(reason),
    error: error ?? refusalMessage(reason),
    reason,
  };
}

/** The conversation, if `userId` is one of its two participants. */
export async function loadParticipantConversation(
  conversationId: string,
  userId: string,
): Promise<Participants | null> {
  return findDmFor(conversationId, userId);
}

export function otherParticipant(conversation: Participants, userId: string): string {
  return conversation.participantOneId === userId
    ? conversation.participantTwoId
    : conversation.participantOneId;
}

/** Ids of messages this viewer chose to hide, restricted to one page of rows. */
async function hiddenIdsFor(userId: string, messageIds: string[]): Promise<Set<string>> {
  if (messageIds.length === 0) return new Set();
  const rows = await db.directMessageHide.findMany({
    where: { userId, messageId: { in: messageIds } },
    select: { messageId: true },
  });
  return new Set(rows.map((r) => r.messageId));
}

/* -------------------------------------------------------------------------- */
/* Reads                                                                      */
/* -------------------------------------------------------------------------- */

export interface ThreadPage {
  messages: MessageView[];
  nextCursor: string | null;
  hasMore: boolean;
  /**
   * The sender's composer state on the first page, present only while it applies:
   * `compose` (their first message becomes a request) or `sent` (it is out; they
   * can write again if accepted). Never says whether a request was declined.
   */
  request?: SenderRequestState;
}

/**
 * One page of a conversation, projected for `userId`.
 *
 * This is the viewer-scoped read the client uses instead of the older
 * `GET /api/messages/$conversationId`: that one predates edit/unsend/hide and
 * returns raw columns, so it would hand a participant the text of a message
 * that had been unsent.
 *
 * Returns `null` when the caller is not a participant — indistinguishable from
 * "no such conversation", which is the correct answer to give a stranger.
 */
export async function loadThreadPage(args: {
  conversationId: string;
  userId: string;
  cursor?: string | null;
  limit?: number;
}): Promise<ThreadPage | null> {
  const conversation = await loadParticipantConversation(args.conversationId, args.userId);
  if (!conversation) return null;

  const limit = pageSize(args.limit, 50, 100);
  const rows = await db.chatMessage.findMany({
    // Expired disappearing messages do not exist (M3) — enforced here at read
    // time, so they vanish on the dot whether or not the sweep has run.
    where: { chatId: args.conversationId, AND: [liveMessages()] },
    orderBy: { createdAt: 'desc' },
    take: limit + 1,
    ...(args.cursor ? { cursor: { id: args.cursor }, skip: 1 } : {}),
    select: { ...messageSelect, reactions: { select: { emoji: true, userId: true } } },
  });

  const hasMore = rows.length > limit;
  const page = hasMore ? rows.slice(0, limit) : rows;

  // Hides are applied AFTER the page is cut, not as a `NOT IN` in the query: the
  // cursor has to stay stable, and a page that shrinks by two hidden rows is
  // correct, whereas a cursor that skipped them is not resumable.
  const [hidden, privacy, polls] = await Promise.all([
    hiddenIdsFor(
      args.userId,
      page.map((m) => m.id),
    ),
    getPairPrivacy(args.conversationId, [
      conversation.participantOneId,
      conversation.participantTwoId,
    ]),
    loadDmPolls(page, args.userId),
  ]);
  const visible = applyHides(page, hidden);

  // M8: when either side has receipts off, nobody learns whether their own
  // messages were read — the flag is blanked on the way out, not just hidden in
  // the UI.
  const views = maskReceipts(
    // A copy: with nothing hidden `visible` is `page` itself, and the cursor below is read from `page`.
    [...visible].reverse().map((row) => ({ ...toMessageView(row), poll: polls.get(row.id) ?? null })),
    args.userId,
    (privacy.receiptsHidden && conversation.participantOneId !== conversation.participantTwoId) ||
      requestOut(conversation.request, args.userId),
  );

  // Only the first page carries the composer state, and Saved Messages has no recipient to ask.
  let request: SenderRequestState | null = null;
  const otherId = otherParticipant(conversation, args.userId);
  if (!args.cursor && otherId !== args.userId) {
    const decision = await requestGate(args.userId, otherId, {
      request: conversation.request ?? null,
    });
    request = senderRequestState(decision, conversation.request, args.userId);
  }

  return {
    messages: views,
    nextCursor: hasMore ? page[page.length - 1].id : null,
    hasMore,
    ...(request ? { request } : {}),
  };
}

/**
 * Who the other side of a direct conversation is, as a header names them. Asked for only after `loadThreadPage` has
 * answered, which is what checks that the viewer may see the conversation at all.
 */
export async function threadPeer(conversationId: string, userId: string) {
  const conversation = await loadParticipantConversation(conversationId, userId);
  if (!conversation) return null;
  const user = await db.user.findUnique({
    where: { id: otherParticipant(conversation, userId) },
    select: {
      id: true, name: true, image: true, username: true, isBot: true,
      profile: { select: { displayName: true, customImage: true } },
    },
  });
  if (!user) return null;
  const shown = resolveUserDisplay(user);
  return { id: user.id, name: shown.name, image: shown.image, username: user.username, isBot: user.isBot };
}

/**
 * Messages in this conversation whose edit/tombstone state changed after
 * `since`.
 *
 * The catch-up path: a client that was offline, backgrounded, or simply not
 * subscribed when the mutation was published asks for everything it missed
 * instead of refetching the whole thread. Bounded to 100 rows — beyond that a
 * full reload is cheaper than a diff.
 */
export async function listMutationsSince(args: {
  conversationId: string;
  userId: string;
  since: Date;
}): Promise<{ messages: MessageView[]; hiddenIds: string[] } | null> {
  const conversation = await loadParticipantConversation(args.conversationId, args.userId);
  if (!conversation) return null;

  // The edited rows and the viewer's hides are independent reads: one round trip, not two.
  const [rows, hides] = await Promise.all([
    db.chatMessage.findMany({
    where: {
      chatId: args.conversationId,
      AND: [liveMessages()],
      OR: [
        { editedAt: { gt: args.since } },
        { deletedAt: { gt: args.since } },
        // Description edits leave editedAt alone; they need their own mark to be caught up.
        { altsEditedAt: { gt: args.since } },
      ],
    },
    orderBy: { createdAt: 'asc' },
    take: 100,
    select: messageSelect,
  }),
    db.directMessageHide.findMany({
      where: { userId: args.userId, createdAt: { gt: args.since } },
      select: { messageId: true },
    }),
  ]);

  const hidden = new Set(hides.map((h) => h.messageId));
  return {
    messages: applyHides(rows, hidden).map((row) => toMessageView(row)),
    hiddenIds: [...hidden],
  };
}

/* -------------------------------------------------------------------------- */
/* Realtime                                                                   */
/* -------------------------------------------------------------------------- */

/** Is this the newest message in the conversation? Decides preview patching. */
async function isLatestMessage(conversationId: string, messageId: string): Promise<boolean> {
  const latest = await db.chatMessage.findFirst({
    where: { chatId: conversationId },
    orderBy: { createdAt: 'desc' },
    select: { id: true },
  });
  return latest?.id === messageId;
}

export async function publishMutation(
  type: 'message-edited' | 'message-deleted',
  args: {
    conversation: Participants;
    actorId: string;
    row: {
      id: string;
      conversationId: string;
      content: string;
      editedAt: Date | null;
      deletedAt: Date | null;
      deletedBy: string | null;
      gifUrl: string | null;
      gifAlt?: string | null;
      imageUrls: string[];
      imageAlts?: string[];
      audioUrl: string | null;
    };
    /** Set when the change is to image descriptions: carried so open clients patch them in place. */
    imageAlts?: string[];
  },
): Promise<MessageMutationPayload> {
  const view = toMessageView({ ...args.row, senderId: args.actorId, createdAt: new Date() });
  const mutation: MessageMutationPayload = {
    conversationId: args.row.conversationId,
    messageId: args.row.id,
    content: view.content,
    ...(args.imageAlts ? { imageAlts: args.imageAlts } : {}),
    editedAt: view.editedAt,
    deletedAt: view.deletedAt,
    deletedBy: view.deletedBy,
    isLatest: await isLatestMessage(args.row.conversationId, args.row.id),
    preview: conversationPreview(args.row),
  };

  // Both participants, not just the other one: the actor may have the thread
  // open in a second tab, and an edit that lands in one tab only is the same
  // bug from the other direction.
  // s04-16: a chat that is still (or was declined as) a message request does not exist for its recipient, so an
  // edit or unsend must not reach them; only the actor's own tabs hear it.
  const req = args.conversation.request;
  const withheld = !!req && req.status !== 'accepted';
  for (const id of new Set([args.conversation.participantOneId, args.conversation.participantTwoId])) {
    if (withheld && id !== args.actorId) continue;
    notifyUser(id, { type, mutation });
  }
  return mutation;
}

/* -------------------------------------------------------------------------- */
/* Writes                                                                     */
/* -------------------------------------------------------------------------- */

export type EditResult =
  { ok: true; message: MessageView; mutation: MessageMutationPayload } | MutationFailure;

/**
 * Edit a message's text within the window.
 *
 * Only the text changes. Media (images, GIF, audio) is immutable — replacing the
 * attachment of a message someone has already seen is not an edit, it is a
 * different message, and the "edited" marker would understate it.
 */
export async function editDirectMessage(args: {
  conversationId: string;
  messageId: string;
  userId: string;
  content: string;
  now?: Date;
}): Promise<EditResult> {
  const now = args.now ?? new Date();
  const conversation = await loadParticipantConversation(args.conversationId, args.userId);
  if (!conversation) return failure('not-found', 404, 'Conversation not found');

  const existing = await db.chatMessage.findFirst({
    where: { id: args.messageId, chatId: args.conversationId },
    select: messageSelect,
  });
  if (!existing) return failure('not-found');

  // Dice, coin flips, checklists, polls and system lines are not prose.
  if (existing.kind !== 'text') {
    return failure('forbidden', 400, 'This kind of message cannot be edited');
  }

  const eligible = editEligibility(existing, args.userId, now.getTime());
  if (!eligible.ok) return failure(eligible.reason);

  const content = args.content.trim();
  const bodyOk = validateEditedBody(
    {
      content,
      gifUrl: existing.gifUrl,
      imageUrls: existing.imageUrls,
      audioUrl: existing.audioUrl,
    },
    { content: existing.content },
  );
  if (!bodyOk.ok) return failure(bodyOk.reason);

  // Snapshot BEFORE the overwrite, exactly as `RMHarkEdit` does for posts, and in the same transaction: the edit
  // cannot land without its prior text, and a failed edit leaves no stray version. The message row is locked first
  // (s15-18, S13-17): under READ COMMITTED two concurrent edits could otherwise both read the same prior text and both
  // snapshot it, losing one earlier version. The second edit waits for the first to commit, then re-reads the text the
  // first one wrote, so each snapshot is exactly the text its edit replaced, and both edits succeed. `NO KEY UPDATE` is
  // the lock the UPDATE below takes anyway, so it serialises edits without holding up a reaction or thread reply, whose
  // foreign key only needs `KEY SHARE` on this row (checked on Postgres 16: no wait, no deadlock either way round).
  const updated = await db.$transaction(async (tx) => {
    await tx.$queryRaw`SELECT "id" FROM "chat_message" WHERE "id" = ${existing.id} FOR NO KEY UPDATE`;
    const current = await tx.chatMessage.findUnique({ where: { id: existing.id }, select: { content: true } });
    await recordPriorRevision(tx, existing.id, current?.content ?? existing.content, now);
    return tx.chatMessage.update({
      where: { id: existing.id },
      data: { content, editedAt: now },
      select: messageSelect,
    });
  });

  const mutation = await publishMutation('message-edited', {
    conversation,
    actorId: args.userId,
    row: { ...updated, conversationId: args.conversationId },
  });

  return { ok: true, message: toMessageView(updated), mutation };
}

export type UnsendResult =
  { ok: true; message: MessageView; mutation: MessageMutationPayload } | MutationFailure;

/**
 * Unsend (delete for everyone).
 *
 * Writes `deletedAt`/`deletedBy` and **leaves every content column intact**.
 * That is not laziness — it is the requirement: a reported message must stay
 * readable to moderators after its author retracts it, or unsend becomes the
 * fastest way to destroy the evidence in a report. Redaction happens on the read
 * path (`toMessageView`), which is also what guarantees a participant can never
 * receive the text by taking a different route to the row.
 */
export async function unsendDirectMessage(args: {
  conversationId: string;
  messageId: string;
  userId: string;
  now?: Date;
}): Promise<UnsendResult> {
  const now = args.now ?? new Date();
  const conversation = await loadParticipantConversation(args.conversationId, args.userId);
  if (!conversation) return failure('not-found', 404, 'Conversation not found');

  const existing = await db.chatMessage.findFirst({
    where: { id: args.messageId, chatId: args.conversationId },
    select: messageSelect,
  });
  if (!existing) return failure('not-found');

  const eligible = unsendEligibility(existing, args.userId);
  if (!eligible.ok) return failure(eligible.reason);

  const updated = await db.chatMessage.update({
    where: { id: existing.id },
    data: { deletedAt: now, deletedBy: DELETED_BY_SENDER },
    select: messageSelect,
  });

  // Reactions point at content that is gone; they would render as a response to
  // a tombstone. Removed here rather than filtered on read so the rows do not
  // accumulate against a message nobody can see.
  await db.chatMessageReaction
    .deleteMany({ where: { messageId: existing.id } })
    .catch(() => ({ count: 0 }));

  const mutation = await publishMutation('message-deleted', {
    conversation,
    actorId: args.userId,
    row: { ...updated, conversationId: args.conversationId },
  });

  return { ok: true, message: toMessageView(updated), mutation };
}

export type HideResult = { ok: true; hidden: boolean } | MutationFailure;

/**
 * "Delete for me" — a per-viewer hide, invisible to the other participant.
 *
 * No realtime publish: by definition nothing changed for anyone else. The row is
 * keyed `(messageId, userId)` so re-hiding is idempotent.
 */
export async function setMessageHidden(args: {
  conversationId: string;
  messageId: string;
  userId: string;
  hidden: boolean;
}): Promise<HideResult> {
  const conversation = await loadParticipantConversation(args.conversationId, args.userId);
  if (!conversation) return failure('not-found', 404, 'Conversation not found');

  const exists = await db.chatMessage.findFirst({
    where: { id: args.messageId, chatId: args.conversationId },
    select: { id: true },
  });
  if (!exists) return failure('not-found');

  if (args.hidden) {
    await db.directMessageHide.upsert({
      where: { messageId_userId: { messageId: args.messageId, userId: args.userId } },
      create: { messageId: args.messageId, userId: args.userId },
      update: {},
    });
  } else {
    await db.directMessageHide
      .delete({
        where: { messageId_userId: { messageId: args.messageId, userId: args.userId } },
      })
      .catch(() => null);
  }

  return { ok: true, hidden: args.hidden };
}
