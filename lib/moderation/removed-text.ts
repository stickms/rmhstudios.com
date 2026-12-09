/**
 * The text a post or reply carries in place of its content once site
 * moderation removed it. Client-safe: the feed mappers (`lib/feed/timeline.ts`,
 * `lib/feed/quoted-original.ts`) and the API routes share these, so a removed
 * post reads the same in the feed, in a quote card and on its own page.
 */
export const REMOVED_POST_TEXT = '[This post was removed by site moderation]';
export const REMOVED_REPLY_TEXT = '[This reply was removed by site moderation]';
/** The text a reply carries once its own author deleted it. */
export const DELETED_REPLY_TEXT = '[This reply was deleted by the user]';

/**
 * What a deleted reply reads as anywhere its text would otherwise go: the thread view and the
 * AI reply drafts, which must never see what the reply said once it is gone.
 */
export function deletedReplyText(deletedByAdmin: boolean): string {
  return deletedByAdmin ? REMOVED_REPLY_TEXT : DELETED_REPLY_TEXT;
}
