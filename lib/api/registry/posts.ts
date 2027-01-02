/** Developer API endpoints: posts, engagement and the feed. */
import { PAGE_PARAMS, QUIET_COUNTS_NOTE, PIN_NOTE, POLL_NOTE, POST_OBJECT, AUTHOR_OBJECT } from './shared';
import type { ApiEndpoint } from './types';

export const POSTS_ENDPOINTS: ApiEndpoint[] = [
  // ─── Posts ──────────────────────────────────────────────────────────────
  {
    method: 'GET',
    path: '/api/v1/posts',
    operationId: 'listMyPosts',
    group: 'Posts',
    scope: 'read:posts',
    summary: 'List your posts',
    description: 'Your recent posts, newest first. ' + PIN_NOTE,
    paginated: true,
    params: PAGE_PARAMS,
    responseExample: {
      data: [
        {
          ...POST_OBJECT,
          pinnedOrder: null,
        },
      ],
      nextCursor: '2026-06-20T10:00:00.000Z',
    },
  },
  {
    method: 'POST',
    path: '/api/v1/posts',
    operationId: 'createPost',
    group: 'Posts',
    scope: 'write:posts',
    idempotent: true,
    status: 201,
    summary: 'Create a post',
    description: 'Create a post on your account. Awards XP and progresses quests exactly like the in-app composer.',
    requestBody: {
      fields: [
        {
          name: 'content',
          type: 'string',
          description: '1–280 characters. Optional if at least one `media_ids` entry is supplied.',
        },
        {
          name: 'media_ids',
          type: 'string[]',
          description: 'Up to 4 media ids from POST /api/v1/images.',
        },
        {
          name: 'audience',
          type: 'string',
          description: '`PUBLIC` (default), `FOLLOWERS`, or `PRIVATE`.',
        },
        {
          name: 'communityId',
          type: 'string',
          description:
            'Post into this community instead of only your timeline. Needs the `write:communities` scope as well as `write:posts`, and you must be a member. The community\'s own rules apply (flair, verification, AutoMod, image descriptions, bans and timeouts): a held post answers `202` with `{ "status": "held", "id": … }`, an AutoMod removal `422` with the rule name, and a refusal the gate\'s `code` (a ban or timeout also carries `endsAt`).',
        },
        {
          name: 'flairId',
          type: 'string',
          description: 'A flair of that community (needs `communityId`); required when the community requires one.',
        },
        {
          name: 'media_alts',
          type: 'string[]',
          description:
            'With `communityId`: a description for each `media_ids` image, in order. A community can require one on every image.',
        },
        {
          name: 'poll',
          type: 'object',
          description:
            'A poll on the post (not with `communityId`): `question`, 2 to 4 `options` (strings), optional `multiSelect` and `durationHours` (1 to 720). A quiz adds `quiz: true`, `correctIndex` (the zero-based position of the one correct option) and an optional `explanation` of at most 280 characters; a quiz is single choice, so it cannot also set `multiSelect`. A post may carry just a poll, with no `content`.',
        },
      ],
      example: {
        content: 'Posted via the API!',
        audience: 'PUBLIC',
      },
    },
    responseExample: {
      id: 'ck_post123',
      content: 'Posted via the API!',
      audience: 'PUBLIC',
      createdAt: '2026-06-30T10:00:00.000Z',
    },
  },
  {
    method: 'GET',
    path: '/api/v1/posts/{id}',
    operationId: 'getPost',
    group: 'Posts',
    scope: 'read:posts',
    summary: 'Get a post',
    description:
      'Fetch a single post by id. Returns public posts and your own posts; otherwise 404. ' +
      QUIET_COUNTS_NOTE +
      ' ' +
      PIN_NOTE +
      ' ' +
      POLL_NOTE,
    params: [
      {
        name: 'id',
        in: 'path',
        required: true,
        type: 'string',
        description: 'The post id.',
      },
    ],
    responseExample: {
      ...POST_OBJECT,
      pinnedOrder: null,
      poll: null,
      author: AUTHOR_OBJECT,
    },
  },
  {
    method: 'DELETE',
    path: '/api/v1/posts/{id}',
    operationId: 'deletePost',
    group: 'Posts',
    scope: 'write:posts',
    idempotent: true,
    status: 204,
    summary: 'Delete a post',
    description: 'Soft-delete one of your own posts. Returns 204 on success.',
    params: [
      {
        name: 'id',
        in: 'path',
        required: true,
        type: 'string',
        description: 'The post id.',
      },
    ],
  },

  // ─── Engagement ───────────────────────────────────────────────────────────
  {
    method: 'POST',
    path: '/api/v1/posts/{id}/like',
    operationId: 'likePost',
    group: 'Engagement',
    scope: 'write:likes',
    idempotent: true,
    summary: 'Like a post',
    description:
      'Like a post. Idempotent — liking an already-liked post is a no-op. `likeCount` is `null` when the post’s author hides the counts on their posts.',
    params: [
      {
        name: 'id',
        in: 'path',
        required: true,
        type: 'string',
        description: 'The post id.',
      },
    ],
    responseExample: {
      liked: true,
      likeCount: 4,
    },
  },
  {
    method: 'DELETE',
    path: '/api/v1/posts/{id}/like',
    operationId: 'unlikePost',
    group: 'Engagement',
    scope: 'write:likes',
    idempotent: true,
    summary: 'Unlike a post',
    description: 'Remove your like from a post.',
    params: [
      {
        name: 'id',
        in: 'path',
        required: true,
        type: 'string',
        description: 'The post id.',
      },
    ],
    responseExample: {
      liked: false,
      likeCount: 3,
    },
  },
  {
    method: 'GET',
    path: '/api/v1/posts/{id}/comments',
    operationId: 'listComments',
    group: 'Engagement',
    scope: 'read:feed',
    paginated: true,
    summary: 'List a post’s comments',
    description: 'Top-level comments on a post, newest first.',
    params: [
      {
        name: 'id',
        in: 'path',
        required: true,
        type: 'string',
        description: 'The post id.',
      },
      ...PAGE_PARAMS,
    ],
    responseExample: {
      data: [
        {
          id: 'ck_c1',
          content: 'nice',
          createdAt: '2026-06-30T10:01:00.000Z',
          author: AUTHOR_OBJECT,
        },
      ],
      nextCursor: null,
    },
  },
  {
    method: 'POST',
    path: '/api/v1/posts/{id}/comments',
    operationId: 'createComment',
    group: 'Engagement',
    scope: 'write:comments',
    idempotent: true,
    status: 201,
    summary: 'Comment on a post',
    description:
      'Add a comment (or threaded reply) to a post. The same rules apply as on the site: a post whose author limits replies (people they follow, or people they mention) refuses anyone else with `403 forbidden`, and `parent_id` must be a comment on this post (`404 not_found` otherwise). On a community’s post the community’s own rules apply (bans and timeouts, verification, AutoMod): a held comment answers `202` with `{ "status": "held", "id": … }` and is published only if a moderator approves it, an AutoMod removal `422 automod_removed` with the rule name, a ban or timeout `403 forbidden`, and any other refusal the gate’s own `code`.',
    params: [
      {
        name: 'id',
        in: 'path',
        required: true,
        type: 'string',
        description: 'The post id.',
      },
    ],
    requestBody: {
      fields: [
        {
          name: 'content',
          type: 'string',
          required: true,
          description: '1–280 characters.',
        },
        {
          name: 'parent_id',
          type: 'string',
          description: 'Comment id to reply to (optional).',
        },
      ],
      example: {
        content: 'Great post!',
      },
    },
    responseExample: {
      id: 'ck_c1',
      content: 'Great post!',
      createdAt: '2026-06-30T10:01:00.000Z',
      author: AUTHOR_OBJECT,
    },
  },
  {
    method: 'POST',
    path: '/api/v1/posts/{id}/bookmark',
    operationId: 'bookmarkPost',
    group: 'Engagement',
    scope: 'write:bookmarks',
    idempotent: true,
    summary: 'Bookmark a post',
    description: 'Add a post to your bookmarks.',
    params: [
      {
        name: 'id',
        in: 'path',
        required: true,
        type: 'string',
        description: 'The post id.',
      },
    ],
    responseExample: {
      bookmarked: true,
    },
  },
  {
    method: 'DELETE',
    path: '/api/v1/posts/{id}/bookmark',
    operationId: 'unbookmarkPost',
    group: 'Engagement',
    scope: 'write:bookmarks',
    idempotent: true,
    summary: 'Remove a bookmark',
    description: 'Remove a post from your bookmarks.',
    params: [
      {
        name: 'id',
        in: 'path',
        required: true,
        type: 'string',
        description: 'The post id.',
      },
    ],
    responseExample: {
      bookmarked: false,
    },
  },

  // ─── Feed ────────────────────────────────────────────────────────────────
  {
    method: 'GET',
    path: '/api/v1/feed',
    operationId: 'getFeed',
    group: 'Feed',
    scope: 'read:feed',
    paginated: true,
    params: PAGE_PARAMS,
    summary: 'Get the public feed',
    description: 'The public global feed. Only public, free, non-community posts are returned. ' + QUIET_COUNTS_NOTE,
    responseExample: {
      data: [
        {
          ...POST_OBJECT,
          author: AUTHOR_OBJECT,
        },
      ],
      nextCursor: '2026-06-20T09:59:00.000Z',
    },
  },
];
