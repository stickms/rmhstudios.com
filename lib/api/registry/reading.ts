/** Developer API endpoints: reading. */
import type { ApiEndpoint } from './types';

export const READING_ENDPOINTS: ApiEndpoint[] = [
  // s07-12 api-reading
  {
    method: 'GET',
    path: '/api/v1/me/highlights',
    operationId: 'listMyHighlights',
    group: 'Reading',
    scope: 'read:reading',
    summary: 'List your highlights and notes',
    description:
      'Your highlights and notes on library books, blog posts and news, newest first. Private notes are returned because they are yours; a wildcard key (`read:*`, `*`) can read them too. With `since` (ISO 8601) you get the highlights **updated** after that instant instead, ordered by `updatedAt` then `id` ascending, so a sync can store the last `updatedAt` it saw and ask again from there; follow `nextCursor` (a cursor from one mode does not work in the other). A highlight whose document has been removed is returned with `document: null` (as in the example); otherwise `document` is `{ title, url }`. To learn which highlights were deleted, ask `GET /api/v1/me/deleted?kind=highlight&since=…`. Highlights cannot be created through the API.',
    paginated: true,
    params: [
      { name: 'limit', in: 'query', type: 'integer', description: 'Page size, 1–100 (default 30).' },
      { name: 'cursor', in: 'query', type: 'string', description: 'Opaque cursor from a previous `nextCursor`.' },
      { name: 'kind', in: 'query', type: 'string', description: 'Only `library`, `blog` or `news` highlights.' },
      {
        name: 'since',
        in: 'query',
        type: 'string',
        description: 'Only highlights updated after this ISO 8601 instant, oldest update first.',
      },
      {
        name: 'hasNote',
        in: 'query',
        type: 'boolean',
        description: '`true` for highlights with a note, `false` for those without.',
      },
      { name: 'visibility', in: 'query', type: 'string', description: '`public` or `private`.' },
    ],
    responseExample: {
      data: [
        {
          id: 'clhl1',
          kind: 'library',
          key: 'meditations',
          document: null,
          quote: 'You have power over your mind, not outside events.',
          note: null,
          isPublic: false,
          createdAt: '2026-11-01T09:00:00.000Z',
          updatedAt: '2026-11-20T18:30:00.000Z',
        },
      ],
      nextCursor: null,
    },
  },
  {
    method: 'PATCH',
    path: '/api/v1/me/highlights/{id}',
    operationId: 'updateMyHighlight',
    group: 'Reading',
    scope: 'write:reading',
    summary: 'Edit a highlight',
    description:
      'Change the note and/or visibility of one of your highlights. `note: null` or an empty string clears the note. It runs the same function as the site, so the public-highlight rules apply; the API cannot supply the passage positions the reader computes, so a highlight made public here is public but does not count toward "popular passages". A highlight that is not yours is a 404.',
    idempotent: true,
    params: [{ name: 'id', in: 'path', type: 'string', description: 'The highlight id.', required: true }],
    requestBody: {
      fields: [
        { name: 'note', type: 'string | null', description: 'Up to 2000 characters; null or empty clears it.' },
        { name: 'isPublic', type: 'boolean', description: 'Show the highlight and its note publicly.' },
      ],
      example: { note: 'Re-read before the review.' },
    },
    responseExample: {
      id: 'clhl1',
      kind: 'library',
      key: 'meditations',
      document: null,
      quote: 'You have power over your mind, not outside events.',
      note: null,
      isPublic: false,
      createdAt: '2026-11-01T09:00:00.000Z',
      updatedAt: '2026-11-20T18:30:00.000Z',
    },
  },
  {
    method: 'DELETE',
    path: '/api/v1/me/highlights/{id}',
    operationId: 'deleteMyHighlight',
    group: 'Reading',
    scope: 'write:reading',
    summary: 'Delete a highlight',
    description:
      'Permanently delete one of your highlights and its note. The deletion is kept as a tombstone for 90 days, so a `since` sync finds it through `GET /api/v1/me/deleted`.',
    idempotent: true,
    status: 204,
    params: [{ name: 'id', in: 'path', type: 'string', description: 'The highlight id.', required: true }],
  },
  {
    method: 'GET',
    path: '/api/v1/me/shelves',
    operationId: 'listMyShelves',
    group: 'Reading',
    scope: 'read:reading',
    summary: 'List your shelves',
    description:
      'Your shelf entries (`want`, `reading`, `read`), most recently changed first, up to 500. Optionally only one shelf.',
    params: [{ name: 'shelf', in: 'query', type: 'string', description: '`want`, `reading` or `read`.' }],
    responseExample: {
      data: [
        {
          slug: 'meditations',
          title: 'Meditations',
          shelf: 'want',
          pages: 254,
          finishedAt: null,
          updatedAt: '2026-11-10T08:00:00.000Z',
        },
      ],
    },
  },
  {
    method: 'PUT',
    path: '/api/v1/me/shelves/{slug}',
    operationId: 'setMyShelf',
    group: 'Reading',
    scope: 'write:reading',
    summary: 'Put a book on a shelf',
    description:
      "Shelve a library book, moving it if it is already shelved. Marking it `read` stamps `finishedAt` (now, or the date already there, or the one you send) and it counts toward that year's reading goal. A slug that is not a library book is a 404.",
    idempotent: true,
    params: [{ name: 'slug', in: 'path', type: 'string', description: 'The library book slug.', required: true }],
    requestBody: {
      fields: [
        { name: 'shelf', type: 'string', required: true, description: '`want`, `reading` or `read`.' },
        { name: 'pages', type: 'integer', description: 'Page count, used only when the book has none of its own.' },
        {
          name: 'finishedAt',
          type: 'string | null',
          description: 'ISO 8601 finish date; only with `read`, not in the future.',
        },
      ],
      example: { shelf: 'read', finishedAt: '2026-11-10T00:00:00.000Z' },
    },
    responseExample: {
      slug: 'meditations',
      title: 'Meditations',
      shelf: 'want',
      pages: 254,
      finishedAt: null,
      updatedAt: '2026-11-10T08:00:00.000Z',
    },
  },
  {
    method: 'DELETE',
    path: '/api/v1/me/shelves/{slug}',
    operationId: 'removeMyShelf',
    group: 'Reading',
    scope: 'write:reading',
    summary: 'Take a book off your shelves',
    description: 'Remove the shelf entry. A book that is not on your shelves is a 404.',
    idempotent: true,
    status: 204,
    params: [{ name: 'slug', in: 'path', type: 'string', description: 'The library book slug.', required: true }],
  },
  {
    method: 'GET',
    path: '/api/v1/me/reading-goal',
    operationId: 'getMyReadingGoal',
    group: 'Reading',
    scope: 'read:reading',
    summary: 'Get your reading goal',
    description:
      "Your goal for a year and how far along you are: books and pages finished that year and `done` in the goal's unit. `goal` is `null` when you set none, otherwise `{ unit, target, books, pages, done }`. Setting the goal stays on the site.",
    params: [
      {
        name: 'year',
        in: 'query',
        type: 'integer',
        description: 'The year, 2000–2200 (default the current UTC year).',
      },
    ],
    responseExample: {
      year: 2026,
      goal: null,
    },
  },
];
