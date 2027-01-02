/** Developer API endpoints: the caller's account. */
import { PAGE_PARAMS, QUIET_COUNTS_NOTE, POST_OBJECT, AUTHOR_OBJECT, SYSTEM_TYPE } from './shared';
import type { ApiEndpoint } from './types';

export const ACCOUNT_ENDPOINTS: ApiEndpoint[] = [
  // ─── Account ────────────────────────────────────────────────────────────
  {
    method: 'GET',
    path: '/api/v1/me',
    operationId: 'getMe',
    group: 'Account',
    scope: 'read:profile',
    summary: 'Get your account',
    description: 'The authenticated key owner’s account summary, tier, and stats.',
    responseExample: {
      id: 'ck_user123',
      name: 'Ada',
      handle: 'ada',
      image: 'https://…',
      createdAt: '2026-01-02T03:04:05.000Z',
      tier: 'pro',
      stats: {
        coins: 1234,
        xp: 5200,
        level: 7,
        followers: 12,
        following: 30,
        posts: 88,
      },
    },
  },
  {
    method: 'GET',
    path: '/api/v1/me/notifications',
    operationId: 'listMyNotifications',
    group: 'Account',
    scope: 'read:notifications',
    summary: 'List your notifications',
    description:
      'Your notifications, newest first. A notice the site wrote carries its translation `key` and `params` so a client can show it in your language; `preview` stays the English text. Both are `null` on a plain notification. The cursor is `<createdAt>|<id>`, so notifications created at the same instant are never skipped; the older bare-time cursor is still accepted.',
    paginated: true,
    params: [
      ...PAGE_PARAMS,
      {
        name: 'unread',
        in: 'query',
        type: 'boolean',
        description: 'When `true`, only unread notifications.',
      },
    ],
    responseExample: {
      data: [
        {
          id: 'ck_n1',
          type: 'FOLLOW',
          actor: AUTHOR_OBJECT,
          preview: null,
          key: null,
          params: null,
          link: '/u/ada',
          read: false,
          createdAt: '2026-06-30T09:00:00.000Z',
        },
        {
          id: 'ck_n0',
          type: SYSTEM_TYPE,
          actor: null,
          preview: 'Achievement unlocked: First post',
          key: 'achievement-unlocked',
          params: { name: 'First post' },
          link: '/achievements',
          read: true,
          createdAt: '2026-06-29T09:00:00.000Z',
        },
      ],
      nextCursor: null,
    },
  },
  {
    method: 'GET',
    path: '/api/v1/me/bookmarks',
    operationId: 'listMyBookmarks',
    group: 'Account',
    scope: 'read:bookmarks',
    summary: 'List your bookmarks',
    description:
      'Posts you have bookmarked, newest first. With `since` you get only the bookmarks made after that instant; a post you un-bookmarked is reported by `GET /api/v1/me/deleted?kind=bookmark`. ' +
      QUIET_COUNTS_NOTE,
    paginated: true,
    params: [
      ...PAGE_PARAMS,
      {
        name: 'since',
        in: 'query',
        type: 'string',
        description: 'Only bookmarks made after this ISO 8601 instant.',
      },
    ],
    responseExample: {
      data: [
        {
          ...POST_OBJECT,
          author: AUTHOR_OBJECT,
          bookmarkedAt: '2026-06-29T12:00:00.000Z',
        },
      ],
      nextCursor: null,
    },
  },
  {
    method: 'GET',
    path: '/api/v1/me/following',
    operationId: 'listMyFollowing',
    group: 'Account',
    scope: 'read:profile',
    summary: 'List who you follow',
    description: 'Users the authenticated account follows.',
    paginated: true,
    params: PAGE_PARAMS,
    responseExample: {
      data: [AUTHOR_OBJECT],
      nextCursor: null,
    },
  },
  {
    method: 'GET',
    path: '/api/v1/me/followers',
    operationId: 'listMyFollowers',
    group: 'Account',
    scope: 'read:profile',
    summary: 'List your followers',
    description: 'Users who follow the authenticated account.',
    paginated: true,
    params: PAGE_PARAMS,
    responseExample: {
      data: [AUTHOR_OBJECT],
      nextCursor: null,
    },
  },
];
