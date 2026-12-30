/**
 * A page of a group's main stream: the newest messages, handed out oldest first, and the ones before a message the
 * reader already holds. Side-thread replies (M7) and expired disappearing messages (M3) are not part of it.
 *
 * It was read oldest first with a `take`, so a group past 200 messages showed its first 200 and never the latest.
 */
import { db } from '@/lib/db.server';
import { liveMessages } from '@/lib/chat-plus/expiry.server';
import { groupMessageSelect } from './serialize.server';

export const GROUP_PAGE_SIZE = 200;

export async function loadGroupPage(chatId: string, opts: { before?: string | null; limit?: number } = {}) {
  const limit = Math.min(Math.max(Math.trunc(opts.limit || GROUP_PAGE_SIZE), 1), GROUP_PAGE_SIZE);
  // A cursor names a message of this chat; anything else is no page at all, never another chat's place in time.
  const from = opts.before
    ? await db.chatMessage.findFirst({ where: { id: opts.before, chatId }, select: { createdAt: true } })
    : null;
  if (opts.before && !from) return { rows: [], hasMore: false };
  const rows = await db.chatMessage.findMany({
    where: {
      chatId,
      threadParentId: null,
      AND: [liveMessages()],
      ...(from ? { createdAt: { lt: from.createdAt } } : {}),
    },
    orderBy: { createdAt: 'desc' },
    take: limit + 1,
    select: groupMessageSelect,
  });
  return { rows: rows.slice(0, limit).reverse(), hasMore: rows.length > limit };
}
