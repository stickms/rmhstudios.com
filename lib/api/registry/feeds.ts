/** Developer API endpoints: feeds, study practice and deletions to sync. */
import { QUIET_COUNTS_NOTE, POST_OBJECT, AUTHOR_OBJECT } from './shared';
import type { ApiEndpoint } from './types';

export const FEEDS_ENDPOINTS: ApiEndpoint[] = [
  // Sprint 09 (docs/autonomous/sprint-09/plan.md §Anchors)
  // s09-08 api-feeds
  {
    method: 'GET',
    path: '/api/v1/me/feeds',
    operationId: 'listMyFeeds',
    group: 'Feeds',
    scope: 'read:feeds',
    summary: 'List your feeds',
    description:
      'Your feeds, lists, saved searches and keyword alerts, newest first. `kind` is `feed`, `list`, `search` or `alert`; `query` and `types` describe a saved search or alert, `tags` and `keywords` a feed. Only your own are listed.',
    paginated: true,
    params: [
      {
        name: 'kind',
        in: 'query',
        type: 'string',
        description: 'Only this kind: `feed`, `list`, `search` or `alert`.',
      },
      { name: 'limit', in: 'query', type: 'integer', description: 'Page size, 1–50 (default 20).' },
      {
        name: 'cursor',
        in: 'query',
        type: 'string',
        description: 'Opaque cursor from a previous `nextCursor` to fetch the next page.',
      },
    ],
    responseExample: {
      data: [
        {
          id: 'clfeed1',
          kind: 'feed',
          name: 'Rust news',
          description: null,
          visibility: 'PRIVATE',
          pinned: false,
          tags: ['rust'],
          keywords: ['release'],
          query: null,
          types: ['post'],
          notify: false,
          subscribers: 0,
          createdAt: '2026-11-19T09:00:00.000Z',
          updatedAt: '2026-11-20T21:14:00.000Z',
        },
      ],
      nextCursor: null,
    },
  },
  {
    method: 'GET',
    path: '/api/v1/me/feeds/{id}',
    operationId: 'getMyFeed',
    group: 'Feeds',
    scope: 'read:feeds',
    summary: 'Get one of your feeds',
    description:
      "One of your feeds with `members`, the handles of its people (a list, or a feed with people). Another member's feed is a `404`, private or not.",
    params: [{ name: 'id', in: 'path', type: 'string', description: 'The feed id.', required: true }],
    responseExample: {
      ...{
        id: 'clfeed1',
        kind: 'feed',
        name: 'Rust news',
        description: null,
        visibility: 'PRIVATE',
        pinned: false,
        tags: ['rust'],
        keywords: ['release'],
        query: null,
        types: ['post'],
        notify: false,
        subscribers: 0,
        createdAt: '2026-11-19T09:00:00.000Z',
        updatedAt: '2026-11-20T21:14:00.000Z',
      },
      members: ['ada'],
    },
  },
  {
    method: 'GET',
    path: '/api/v1/feeds/{id}/posts',
    operationId: 'listFeedPosts',
    group: 'Feeds',
    scope: 'read:feeds',
    summary: "Read a feed's posts",
    description:
      "The posts of a feed or list as the site pages them for you, newest first: your own feed, or one its owner published or shared by link. Needs `read:posts` as well as `read:feeds`. Authors you blocked or muted, who blocked you, or who are banned or deleted never appear. A saved search or keyword alert is `409 not_a_timeline`; another member's private feed is a `404`. " +
      QUIET_COUNTS_NOTE,
    paginated: true,
    params: [
      { name: 'id', in: 'path', type: 'string', description: 'The feed id.', required: true },
      { name: 'limit', in: 'query', type: 'integer', description: 'Page size, 1–50 (default 20).' },
      {
        name: 'cursor',
        in: 'query',
        type: 'string',
        description: 'Opaque cursor from a previous `nextCursor` to fetch the next page.',
      },
    ],
    responseExample: {
      data: [
        {
          ...POST_OBJECT,
          author: AUTHOR_OBJECT,
        },
      ],
      nextCursor: null,
    },
  },
  {
    method: 'PUT',
    path: '/api/v1/me/feeds/{id}/members',
    operationId: 'replaceListMembers',
    group: 'Feeds',
    scope: 'write:feeds',
    summary: "Replace a list's members",
    description:
      "Make the list's members exactly these handles (case-insensitive, at most 500; an empty array clears the list). Handles that match no account, a deleted or banned account, or a member blocked in either direction are not added and come back in `skipped` with the reason `not_found` or `blocked`; a member who left the list stays off it and comes back as `left`. Only your own lists: a feed that is not a list, or another member's, is a `404`.",
    idempotent: true,
    params: [{ name: 'id', in: 'path', type: 'string', description: 'The list id.', required: true }],
    requestBody: {
      fields: [
        {
          name: 'handles',
          type: 'string[]',
          required: true,
          description: 'The handles of the members, with or without a leading `@`. At most 500.',
        },
      ],
      example: { handles: ['ada', 'grace'] },
    },
    responseExample: {
      id: 'clfeed1',
      memberCount: 1,
      members: ['ada'],
      skipped: [{ handle: 'grace', reason: 'blocked' }],
    },
  },

  // s09-09 api-practice
  {
    method: 'GET',
    path: '/api/v1/me/typing',
    operationId: 'getMyTyping',
    group: 'Practice',
    scope: 'read:practice',
    summary: 'Your typing summary',
    description:
      'Your RMHType profile, one per difficulty that you have played (totals, bests, averages and streaks; `bestWpm` is words per minute, accuracies are percentages, `totalTimeMs` is milliseconds), and your touch-typing lesson progress (best speed and accuracy, stars, attempts, `completedAt`). Only your own. Multiplayer match history and ghost replays are not included.',
    responseExample: {
      profiles: [
        {
          difficulty: 'medium',
          totalGamesPlayed: 42,
          totalWins: 17,
          bestWpm: 88.5,
          bestWpmAccuracy: 97.2,
          avgWpm: 71.3,
          bestAccuracy: 99.1,
          avgAccuracy: 95.4,
          totalCharsTyped: 18250,
          totalTimeMs: 2640000,
          currentStreak: 3,
          bestStreak: 9,
          updatedAt: '2026-11-20T10:00:00.000Z',
        },
      ],
      lessons: [
        {
          lessonId: 'home-row-1',
          bestWpm: 32.5,
          bestAccuracy: 98,
          stars: 3,
          attempts: 4,
          completedAt: null,
        },
      ],
    },
  },
  {
    method: 'GET',
    path: '/api/v1/me/typing/daily',
    operationId: 'listMyTypingDaily',
    group: 'Practice',
    scope: 'read:practice',
    summary: 'Your daily typing entries',
    description:
      'Your entries for the daily passage, oldest first, one per day. `day` is the stored UTC day as `YYYYMMDD`. `wpm`, `accuracy` (a percentage) and `timeMs` are `null` for a day started but not finished in time (`finishedAt` is then set, or `null` if it was never closed). `from` and `to` take `YYYYMMDD` or `YYYY-MM-DD`; the range spans at most 366 days and defaults to the last 30.',
    params: [
      { name: 'from', in: 'query', type: 'string', description: 'First day, inclusive. Default: 29 days before `to`.' },
      { name: 'to', in: 'query', type: 'string', description: 'Last day, inclusive. Default: today (UTC).' },
    ],
    responseExample: {
      from: '20261120',
      to: '20261121',
      data: [
        { day: '20261120', passageId: 'p-142', wpm: null, accuracy: null, timeMs: null, finishedAt: null },
        {
          day: '20261121',
          passageId: 'p-143',
          wpm: 74.2,
          accuracy: 96.5,
          timeMs: 38200,
          finishedAt: '2026-11-21T08:15:00.000Z',
        },
      ],
    },
  },
  {
    method: 'GET',
    path: '/api/v1/me/typing/keys',
    operationId: 'listMyTypingKeys',
    group: 'Practice',
    scope: 'read:practice',
    summary: 'Your per-key typing figures',
    description:
      'Your per-key counters with derived figures, slowest first (`weakness` is `msPerKey` inflated by `errorRate`; higher is worse). Only keys with at least `minAttempts` attempts are returned. `msPerKey` is the mean time per key in milliseconds and `errorRate` runs from 0 to 1. The list is empty while key statistics are switched off on the site.',
    params: [
      {
        name: 'layout',
        in: 'query',
        type: 'string',
        description:
          'Only this layout: `qwerty`, `azerty`, `dvorak` or `colemak`. Default: every layout you have data for.',
      },
    ],
    responseExample: {
      minAttempts: 5,
      data: [
        {
          key: 'q',
          layout: 'qwerty',
          attempts: 24,
          errors: 6,
          totalMs: 9120,
          msPerKey: 380,
          errorRate: 0.25,
          weakness: 760,
        },
      ],
    },
  },
  {
    method: 'GET',
    path: '/api/v1/me/music/practice',
    operationId: 'listMyMusicPractice',
    group: 'Practice',
    scope: 'read:practice',
    summary: 'Your music practice entries',
    description:
      'Your RMH Music practice entries, newest first. `kind` is the activity (`song`, `sprint`, `cards`) and `refId` what was practised. `mode` is the song or sprint mode and `score` the result, both `null` when the activity has none; `durationMs` is `null` when the client did not say.',
    paginated: true,
    params: [
      { name: 'since', in: 'query', type: 'string', description: 'Only entries at or after this ISO 8601 instant.' },
      { name: 'limit', in: 'query', type: 'integer', description: 'Page size, 1–100 (default 50).' },
      {
        name: 'cursor',
        in: 'query',
        type: 'string',
        description: 'Opaque cursor from a previous `nextCursor` to fetch the next page.',
      },
    ],
    responseExample: {
      data: [
        {
          id: 1042,
          kind: 'cards',
          refId: 'scales-major',
          mode: null,
          score: null,
          durationMs: null,
          createdAt: '2026-11-21T18:30:00.000Z',
        },
        {
          id: 1041,
          kind: 'song',
          refId: 'ode-to-joy',
          mode: 'wait',
          score: 920,
          durationMs: 180000,
          createdAt: '2026-11-20T18:00:00.000Z',
        },
      ],
      nextCursor: null,
    },
  },
  {
    method: 'GET',
    path: '/api/v1/me/focus-sessions',
    operationId: 'listMyFocusSessions',
    group: 'Practice',
    scope: 'read:practice',
    summary: 'Your focus sessions',
    description:
      'Your RMHStudy focus sessions, newest first. Times are in milliseconds. `endedAt` is `null` for a session that has not been closed. The first page (no `cursor`) also carries a `summary` with your weekly goal in minutes and your time zone, each `null` when unset.',
    paginated: true,
    params: [
      {
        name: 'since',
        in: 'query',
        type: 'string',
        description: 'Only sessions started at or after this ISO 8601 instant.',
      },
      { name: 'limit', in: 'query', type: 'integer', description: 'Page size, 1–100 (default 50).' },
      {
        name: 'cursor',
        in: 'query',
        type: 'string',
        description: 'Opaque cursor from a previous `nextCursor` to fetch the next page.',
      },
    ],
    responseExample: {
      summary: { weeklyGoalMinutes: null, timeZone: null },
      data: [
        {
          id: 'clfocus1',
          focusTimeMs: 1500000,
          breakTimeMs: 300000,
          sessionsInRun: 2,
          startedAt: '2026-11-21T09:00:00.000Z',
          endedAt: null,
        },
      ],
      nextCursor: null,
    },
  },

  // s09-10 api-sync-deletions
  {
    method: 'GET',
    path: '/api/v1/me/deleted',
    operationId: 'listMyDeleted',
    group: 'Account',
    scope: 'read:reading',
    summary: 'List what you deleted',
    description:
      "Deletions of one `kind` after `since`, oldest first, so an app keeping a copy of your highlights, decks, cards, bookmarks or shelf entries can drop what you removed on the site. `kind` is `highlight`, `deck`, `card`, `bookmark` or `shelf_entry`. Each item is `{ id, kind, deletedAt }` and carries no content. `id` is the highlight, deck or card id, the bookmarked post's id, or the book's slug. The scope is the read scope of the kind: `read:reading` for `highlight` and `shelf_entry`, `read:study` for `deck` and `card`, `read:bookmarks` for `bookmark` (the scope listed here is the first; the others are checked per kind). Deletions are kept 90 days: a `since` older than that is `410 sync_window_expired` and the client must resync in full. Without `since` you get every deletion still kept. Deleting a deck is one `deck` item and none for its cards. A bookmark or shelf entry you add again after deleting it has a later time than its tombstone: apply a deletion only when its `deletedAt` is later than the item you hold.",
    paginated: true,
    params: [
      {
        name: 'kind',
        in: 'query',
        type: 'string',
        required: true,
        description: '`highlight`, `deck`, `card`, `bookmark` or `shelf_entry`.',
      },
      {
        name: 'since',
        in: 'query',
        type: 'string',
        description: 'Only deletions after this ISO 8601 instant. At most 90 days ago, or `410 sync_window_expired`.',
      },
      { name: 'cursor', in: 'query', type: 'string', description: 'Opaque cursor from a previous `nextCursor`.' },
      { name: 'limit', in: 'query', type: 'integer', description: 'Page size, 1–500 (default 100).' },
    ],
    responseExample: {
      data: [{ id: 'clhl1', kind: 'highlight', deletedAt: '2026-11-22T12:00:00.000Z' }],
      nextCursor: null,
    },
  },
];
