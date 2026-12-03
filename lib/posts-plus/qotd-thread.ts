/**
 * The question of the day as a post, the client-safe half: names shared by the server (./qotd.server.ts), the
 * timeline filter and the comment path.
 *
 * Each day's question is one ordinary post by the Question of the Day account, so people answer it with the
 * ordinary reply box and read the answers as replies. Its `kind` keeps it off the Feed and Following timelines
 * (lib/feed/timeline.ts), the same way an RMH News discussion post stays off them: the question reaches people
 * through its home-feed card and /qotd, and a post per day would crowd out people's own.
 */

/** `RMHark.kind` of a day's question post. Its comment rules are `standard` (lib/feed/post-kinds.ts falls back). */
export const QOTD_POST_KIND = 'qotd';

/** The account's fixed id. The handle is `QOTD_USER_HANDLE` unless a person already holds it. */
export const QOTD_USER_ID = 'rmh-qotd';
export const QOTD_USER_HANDLE = 'rmhqotd';

/** The post page of a day's question. */
export function qotdThreadHref(authorHandle: string | null, postId: string): string {
  return `/u/${authorHandle || QOTD_USER_ID}/post/${postId}`;
}
