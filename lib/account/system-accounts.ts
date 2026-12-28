import { DELETED_ACCOUNT_BAN_REASON } from '@/lib/account-lifecycle';
import { DELETED_USER_ID } from '@/lib/account/deleted-user';
import { NEWS_USER_ID } from '@/lib/news-wire/discussion';
import { QOTD_USER_ID } from '@/lib/posts-plus/qotd-thread';

/**
 * The site's own accounts: the deleted-user owner, Question of the Day and RMH News. They post, but nobody follows them
 * as people, so a "who to follow" list never suggests them.
 */
export const SYSTEM_ACCOUNT_IDS: readonly string[] = [DELETED_USER_ID, QOTD_USER_ID, NEWS_USER_ID];

/**
 * A database `user` where-fragment for suggesting people: not one of the site's own accounts and not a deleted account's
 * tombstone. A NULL ban reason is kept explicitly (a bare `not` drops NULLs in SQL). Spread it into a query's `where`;
 * it uses `AND`, so it sits beside a query's own `OR`.
 */
export function peopleOnlyUserWhere() {
  return {
    id: { notIn: [...SYSTEM_ACCOUNT_IDS] },
    AND: [{ OR: [{ banReason: null }, { banReason: { not: DELETED_ACCOUNT_BAN_REASON } }] }],
  };
}
