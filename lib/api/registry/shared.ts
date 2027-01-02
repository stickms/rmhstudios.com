/** Parameters, notes and examples that several endpoints repeat. */
import type { ApiParam } from './types';

export const PAGE_PARAMS: ApiParam[] = [
  {
    name: 'limit',
    in: 'query',
    type: 'integer',
    description: 'Page size, 1–50 (default 20).',
  },
  {
    name: 'cursor',
    in: 'query',
    type: 'string',
    description: 'Opaque cursor from a previous `nextCursor` to fetch the next page.',
  },
];

/** Appended to every endpoint description that returns another member's posts (sprint 04 #14). */
export const QUIET_COUNTS_NOTE =
  '`metrics` fields are `null` on a post whose author hides the counts on their posts from other accounts (your own posts always carry them); see the `PostMetrics` schema.';

/** Appended to the endpoints that return a post by id or the caller's own posts (sprint 05 #19). */
export const PIN_NOTE =
  '`pinnedOrder` is the post’s place among its author’s pinned profile posts (1 is the top, at most 3), or `null` when it is not pinned.';

/** Appended to `getPost` (sprint 06 #19). */
export const POLL_NOTE =
  "`poll` is `null` unless the post carries a poll. A ranked-choice poll has `ranked: true`; once it has ended, `poll.result` holds `winnerOptionId` (null when nobody ranked an option) and the instant-runoff `rounds` (each round's option tallies and the option eliminated at its end, null on the deciding round). When the author hides counts from you, tallies are whole percents and `percentOnly` is `true`. A quiz poll has `quiz: true`; its `correctOptionId` and `explanation` are `null` until you may know them: you wrote the post, you voted on the poll, or it has ended. A poll that is not a quiz has `quiz: false` and both `null`.";

export const POST_OBJECT = {
  id: 'ck_post123',
  content: 'hello world',
  audience: 'PUBLIC',
  sensitive: false,
  contentWarning: null,
  createdAt: '2026-06-30T10:00:00.000Z',
  metrics: {
    likes: 3,
    comments: 1,
    reposts: 0,
    views: 42,
  },
};

export const AUTHOR_OBJECT = {
  id: 'ck_user123',
  name: 'Ada',
  handle: 'ada',
  image: 'https://…',
};

/** A documentation example of a site notice's type, not an emitter (the notice-preview ratchet reads `type: 'SYSTEM'`). */
export const SYSTEM_TYPE = 'SYSTEM';
