/** Developer API endpoints: users and media. */
import { PAGE_PARAMS, QUIET_COUNTS_NOTE, POST_OBJECT, AUTHOR_OBJECT } from './shared';
import type { ApiEndpoint } from './types';

export const USERS_ENDPOINTS: ApiEndpoint[] = [
  // ─── Users ───────────────────────────────────────────────────────────────
  {
    method: 'GET',
    path: '/api/v1/users/{handle}',
    operationId: 'getUser',
    group: 'Users',
    scope: 'read:users',
    summary: 'Get a public profile',
    description: 'A public user profile by handle.',
    params: [
      {
        name: 'handle',
        in: 'path',
        required: true,
        type: 'string',
        description: 'The user’s handle (without @).',
      },
    ],
    responseExample: {
      id: 'ck_user123',
      name: 'Ada',
      handle: 'ada',
      image: 'https://…',
      bio: 'builder',
      createdAt: '2026-01-02T03:04:05.000Z',
      stats: {
        followers: 12,
        following: 30,
        posts: 88,
        level: 7,
      },
    },
  },
  {
    method: 'GET',
    path: '/api/v1/users/{handle}/posts',
    operationId: 'listUserPosts',
    group: 'Users',
    scope: 'read:users',
    paginated: true,
    summary: 'List a user’s public posts',
    description: 'A user’s public posts, newest first. ' + QUIET_COUNTS_NOTE,
    params: [
      {
        name: 'handle',
        in: 'path',
        required: true,
        type: 'string',
        description: 'The user’s handle.',
      },
      ...PAGE_PARAMS,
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
    method: 'GET',
    path: '/api/v1/users/{handle}/followers',
    operationId: 'listUserFollowers',
    group: 'Users',
    scope: 'read:users',
    paginated: true,
    summary: 'List a user’s followers',
    description:
      'Users who follow this user. Answers 403 `list_private` when the member keeps the list private from the key’s account. Blocked accounts are left out.',
    params: [
      {
        name: 'handle',
        in: 'path',
        required: true,
        type: 'string',
        description: 'The user’s handle.',
      },
      ...PAGE_PARAMS,
    ],
    responseExample: {
      data: [AUTHOR_OBJECT],
      nextCursor: null,
    },
  },
  {
    method: 'GET',
    path: '/api/v1/users/{handle}/following',
    operationId: 'listUserFollowing',
    group: 'Users',
    scope: 'read:users',
    paginated: true,
    summary: 'List who a user follows',
    description:
      'Users this user follows. Answers 403 `list_private` when the member keeps the list private from the key’s account. Blocked accounts are left out.',
    params: [
      {
        name: 'handle',
        in: 'path',
        required: true,
        type: 'string',
        description: 'The user’s handle.',
      },
      ...PAGE_PARAMS,
    ],
    responseExample: {
      data: [AUTHOR_OBJECT],
      nextCursor: null,
    },
  },
  {
    method: 'POST',
    path: '/api/v1/users/{handle}/follow',
    operationId: 'followUser',
    group: 'Users',
    scope: 'write:follows',
    idempotent: true,
    summary: 'Follow a user',
    description: 'Follow a user. Idempotent.',
    params: [
      {
        name: 'handle',
        in: 'path',
        required: true,
        type: 'string',
        description: 'The user’s handle.',
      },
    ],
    responseExample: {
      following: true,
    },
  },
  {
    method: 'DELETE',
    path: '/api/v1/users/{handle}/follow',
    operationId: 'unfollowUser',
    group: 'Users',
    scope: 'write:follows',
    idempotent: true,
    summary: 'Unfollow a user',
    description: 'Stop following a user.',
    params: [
      {
        name: 'handle',
        in: 'path',
        required: true,
        type: 'string',
        description: 'The user’s handle.',
      },
    ],
    responseExample: {
      following: false,
    },
  },

  // ─── Media ───────────────────────────────────────────────────────────────
  {
    method: 'POST',
    path: '/api/v1/images',
    operationId: 'uploadImage',
    group: 'Media',
    scope: 'write:media',
    status: 201,
    summary: 'Upload an image',
    description:
      'Upload one image (multipart/form-data, field `image`, max 5 MB) and receive an opaque `media_id` to attach to a post via `media_ids`, or, with `surface=flashcard`, to set on a flashcard side as `{ media_id, alt }`. Unattached media expires ~24h after upload.',
    requestBody: {
      contentType: 'multipart/form-data',
      fields: [
        {
          name: 'image',
          type: 'file',
          required: true,
          description: 'png/jpg/webp/gif, max 5 MB (png/jpg/webp only with `surface=flashcard`).',
        },
        {
          name: 'surface',
          type: 'string',
          description:
            'Optional. `flashcard` stores the picture for a flashcard side: still images only, metadata stripped. Omit it for a post image.',
        },
      ],
    },
    responseExample: {
      id: 'media_abc',
      type: 'image',
      expires_at: '2026-07-01T10:00:00.000Z',
    },
  },
];
