/** Developer API endpoints: search. */
import { QUIET_COUNTS_NOTE, POST_OBJECT, AUTHOR_OBJECT } from './shared';
import type { ApiEndpoint } from './types';

export const SEARCH_ENDPOINTS: ApiEndpoint[] = [
  // s08-14 api-search
  {
    method: 'GET',
    path: '/api/v1/search/posts',
    operationId: 'searchPosts',
    group: 'Search',
    scope: 'read:search',
    paginated: true,
    params: [
      {
        name: 'q',
        in: 'query',
        type: 'string',
        description:
          "The query, 1–200 characters. Free text plus the site's operators: `from:@handle`, `in:community-slug`, `has:media`, `before:YYYY-MM-DD`, `after:YYYY-MM-DD`. Operators alone return matching posts newest first.",
        required: true,
      },
      { name: 'limit', in: 'query', type: 'integer', description: 'Page size, 1–50 (default 20).' },
      {
        name: 'cursor',
        in: 'query',
        type: 'string',
        description:
          'Opaque cursor from a previous `nextCursor` to fetch the next page. Ranked results page through the best 120 matches.',
      },
    ],
    summary: 'Search public posts',
    description:
      "Keyword search over public, free posts with the site's operators. Posts in private communities, posts by members who blocked you or whom you blocked or muted, and posts by banned or deleted members never appear. Semantic search is not available. Each call counts as 3 requests against the daily quota. " +
      QUIET_COUNTS_NOTE,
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
    path: '/api/v1/search/people',
    operationId: 'searchPeople',
    group: 'Search',
    scope: 'read:search',
    params: [
      {
        name: 'q',
        in: 'query',
        type: 'string',
        description: 'A name, handle or display name, 1–100 characters.',
        required: true,
      },
      { name: 'limit', in: 'query', type: 'integer', description: 'Page size, 1–25 (default 10).' },
    ],
    summary: 'Search people',
    description:
      'Find members by name, handle or display name. Only public profile fields are returned. Members who blocked you or whom you blocked, and banned, deleted or deletion-scheduled accounts, never appear. Each call counts as 3 requests against the daily quota. There is one page: `nextCursor` is always `null`.',
    responseExample: {
      data: [
        {
          ...AUTHOR_OBJECT,
          bio: null,
          location: null,
          website: null,
          createdAt: '2026-01-05T10:00:00.000Z',
        },
      ],
      nextCursor: null,
    },
  },
];
