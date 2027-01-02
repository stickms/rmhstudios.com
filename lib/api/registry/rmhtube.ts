/** Developer API endpoints: RMHTube. */
import type { ApiEndpoint } from './types';

export const RMHTUBE_ENDPOINTS: ApiEndpoint[] = [
  // s10-14 api-rmhtube
  {
    method: 'GET',
    path: '/api/v1/me/rmhtube/watch-later',
    operationId: 'listMyWatchLater',
    group: 'RMHTube',
    scope: 'read:rmhtube',
    summary: 'List your Watch later',
    description:
      'Your RMHTube Watch later list, oldest first, in pages of up to 50 by a `(createdAt, id)` cursor. It is the same list as on the site, which keeps at most 200 videos (adding a 201st drops the oldest), so the API never lists more than those 200. Only your own.',
    paginated: true,
    params: [
      { name: 'limit', in: 'query', type: 'integer', description: 'Page size, 1–50 (default 50).' },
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
          id: 'clwl1',
          url: 'https://www.youtube.com/watch?v=dQw4w9WgXcQ',
          title: 'A video to watch later',
          createdAt: '2026-11-22T09:30:00.000Z',
        },
      ],
      nextCursor: null,
    },
  },
  {
    method: 'POST',
    path: '/api/v1/me/rmhtube/watch-later',
    operationId: 'addToWatchLater',
    group: 'RMHTube',
    scope: 'write:rmhtube',
    summary: 'Save a video to Watch later',
    description:
      "Saves a video URL to your Watch later, through the site's own function and the same URL rules (a fragment is dropped). Answers `201` with the new item, or `200` with the existing item when the URL is already saved. The list keeps the newest 200: adding a 201st drops the oldest. `title` defaults to the URL's host name.",
    idempotent: true,
    status: 201,
    requestBody: {
      fields: [
        { name: 'url', type: 'string', required: true, description: 'The video URL, up to 2048 characters.' },
        { name: 'title', type: 'string', description: 'A label, up to 256 characters.' },
      ],
      example: { url: 'https://www.youtube.com/watch?v=dQw4w9WgXcQ', title: 'A video to watch later' },
    },
    responseExample: {
      id: 'clwl1',
      url: 'https://www.youtube.com/watch?v=dQw4w9WgXcQ',
      title: 'A video to watch later',
      createdAt: '2026-11-22T09:30:00.000Z',
    },
  },
  {
    method: 'DELETE',
    path: '/api/v1/me/rmhtube/watch-later/{id}',
    operationId: 'removeFromWatchLater',
    group: 'RMHTube',
    scope: 'write:rmhtube',
    summary: 'Remove a video from Watch later',
    description:
      "Removes one of your own saved videos. Answers `204`. `404` for an id that is not yours or is already gone: another member's item is never reachable.",
    idempotent: true,
    status: 204,
    params: [{ name: 'id', in: 'path', type: 'string', description: 'The Watch later item id.', required: true }],
  },
  {
    method: 'GET',
    path: '/api/v1/rmhtube/parties',
    operationId: 'listRmhtubeParties',
    group: 'RMHTube',
    scope: 'read:rmhtube',
    summary: 'List upcoming watch parties',
    description:
      'The upcoming RMHTube watch parties you can see, soonest first, as the site lists them: your own (hosting or going, any visibility) and then public ones. A link-only party is listed only to its host and the people going. `going` is your own answer and `goingCount` the count the site shows; who else is going is not returned. Parties whose host is blocked by you or has blocked you are left out.',
    responseExample: {
      data: [
        {
          id: 'AB12CD',
          name: 'Friday film night',
          description: '',
          startsAt: '2026-11-27T19:00:00.000Z',
          isPublic: true,
          maxMembers: 20,
          host: { id: 'ck_user123', name: 'Ada' },
          goingCount: 4,
          going: false,
          isHost: false,
          closed: false,
        },
      ],
    },
  },
  {
    method: 'GET',
    path: '/api/v1/rmhtube/parties/{id}',
    operationId: 'getRmhtubeParty',
    group: 'RMHTube',
    scope: 'read:rmhtube',
    summary: 'Get a watch party',
    description:
      'One watch party by its room code. `404` when it does not exist or you cannot see it: a link-only party you neither host nor are going to is the same answer as a missing one, as is one whose host is in a block with you.',
    params: [{ name: 'id', in: 'path', type: 'string', description: 'The party room code.', required: true }],
    responseExample: {
      id: 'AB12CD',
      name: 'Friday film night',
      description: '',
      startsAt: '2026-11-27T19:00:00.000Z',
      isPublic: true,
      maxMembers: 20,
      host: { id: 'ck_user123', name: 'Ada' },
      goingCount: 4,
      going: false,
      isHost: false,
      closed: false,
    },
  },
  {
    method: 'PUT',
    path: '/api/v1/rmhtube/parties/{id}/going',
    operationId: 'setRmhtubePartyGoing',
    group: 'RMHTube',
    scope: 'write:rmhtube',
    summary: 'Say whether you are going to a watch party',
    description:
      'Sets your answer through the site\'s own `setGoing`, so the reminders and the going count behave as on the site. `{ "going": false }` takes it back. Answers the party. `404` for a party you cannot see (as in the read), `409 party_closed` when the host cancelled it or it has ended.',
    idempotent: true,
    params: [{ name: 'id', in: 'path', type: 'string', description: 'The party room code.', required: true }],
    requestBody: {
      fields: [
        { name: 'going', type: 'boolean', required: true, description: '`true` to go, `false` to take it back.' },
      ],
      example: { going: true },
    },
    responseExample: {
      id: 'AB12CD',
      name: 'Friday film night',
      description: '',
      startsAt: '2026-11-27T19:00:00.000Z',
      isPublic: true,
      maxMembers: 20,
      host: { id: 'ck_user123', name: 'Ada' },
      goingCount: 5,
      going: true,
      isHost: false,
      closed: false,
    },
  },
  {
    method: 'GET',
    path: '/api/v1/me/rmhtube/stats',
    operationId: 'getMyRmhtubeStats',
    group: 'RMHTube',
    scope: 'read:rmhtube',
    summary: 'Your RMHTube watch statistics',
    description:
      'Your own watch statistics exactly as the site shows them: the counters (`totalWatchTimeMinutes` in minutes), whether recording is `paused`, and the last 30 UTC days of minutes (zero-filled, oldest first, `day` as `YYYY-MM-DD`). Only yours. Pausing and clearing are done on the site.',
    responseExample: {
      counters: {
        totalWatchTimeMinutes: 640,
        videosWatched: 31,
        roomsCreated: 2,
        roomsJoined: 14,
        messagesSent: 120,
        reactionsUsed: 58,
      },
      paused: false,
      days: [{ day: '2026-11-22', minutes: 45 }],
    },
  },
];
