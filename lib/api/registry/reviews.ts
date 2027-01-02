/** Developer API endpoints: reviews. */
import type { ApiEndpoint } from './types';

export const REVIEWS_ENDPOINTS: ApiEndpoint[] = [
  // Sprint 12
  // s12-12 api-reviews
  {
    method: 'GET',
    path: '/api/v1/me/decks/{id}/review',
    operationId: 'getMyDeckReview',
    group: 'Study',
    scope: 'read:study',
    summary: 'Get the cards due for review',
    description:
      'The cards the site’s review queue would show you now for this deck, in its order: scheduled cards that are due, then new cards within the deck’s daily pace (suspended cards are left out). A deck you edit or a public deck is reviewed on your own schedule. Each card has its text, pictures with their descriptions, its `externalId` and its `schedule` (`state` is `new` or `review`). A cloze card is one deletion (`clozeIndex`); an occlusion card is one mask (`clozeIndex` is the mask id). Card sounds are never returned. Grade a card with `POST /api/v1/me/decks/{id}/cards/{cardId}/review`. A deck you may not read is 404.',
    params: [
      {
        name: 'id',
        in: 'path',
        type: 'string',
        description: 'The deck id.',
        required: true,
      },
      {
        name: 'limit',
        in: 'query',
        type: 'integer',
        description: 'Cards to return, 1–50 (default 20).',
      },
    ],
    responseExample: {
      data: [
        {
          id: 'clcard1',
          kind: 'basic',
          front: 'hablar',
          back: 'to speak',
          clozeIndex: null,
          externalId: null,
          frontImage: null,
          backImage: null,
          occlusion: null,
          schedule: {
            state: 'new',
            dueAt: null,
            intervalDays: 0,
          },
        },
        {
          id: 'clcard2',
          kind: 'basic',
          front: 'comer',
          back: 'to eat',
          clozeIndex: null,
          externalId: 'verbs-002',
          frontImage: null,
          backImage: null,
          occlusion: null,
          schedule: {
            state: 'review',
            dueAt: '2026-11-25T08:00:00.000Z',
            intervalDays: 6,
          },
        },
      ],
    },
  },
  {
    method: 'POST',
    path: '/api/v1/me/decks/{id}/cards/{cardId}/review',
    operationId: 'gradeMyDeckCard',
    group: 'Study',
    scope: 'write:study-reviews',
    summary: 'Grade a card',
    description:
      'Grade one card (`again`, `hard`, `good` or `easy`) on your own schedule. It is the same review as one in the browser: the schedule, your history and the leech rule are the site’s, so it shows up on your statistics. It earns no daily quest progress or XP. Send `Idempotency-Key` so a retry never grades twice. `cardId` is a card id from `GET /api/v1/me/decks/{id}/review` (a generated cloze or occlusion card included). A card that is not in the deck, or is not one you may read, is 404; a card you suspended is 409. At most 120 grades a minute. Needs the explicit `write:study-reviews` scope, which `*` and `write:*` do not include.',
    idempotent: true,
    params: [
      {
        name: 'id',
        in: 'path',
        type: 'string',
        description: 'The deck id.',
        required: true,
      },
      {
        name: 'cardId',
        in: 'path',
        type: 'string',
        description: 'The card id.',
        required: true,
      },
    ],
    requestBody: {
      fields: [
        {
          name: 'grade',
          type: 'string',
          required: true,
          description: 'How well you knew it: `again`, `hard`, `good` or `easy`.',
        },
      ],
      example: {
        grade: 'good',
      },
    },
    responseExample: {
      data: {
        dueAt: '2026-11-26T08:00:00.000Z',
        intervalDays: 1,
        leech: false,
      },
    },
  },
];
