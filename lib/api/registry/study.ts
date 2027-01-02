/** Developer API endpoints: game webhooks and flashcards. */
import type { ApiEndpoint } from './types';

export const GAME_WEBHOOKS_AND_STUDY_ENDPOINTS: ApiEndpoint[] = [
  // Sprint 06 (docs/autonomous/sprint-06/plan.md §Anchors)
  // s06-12 game-webhooks
  {
    method: 'GET',
    path: '/api/v1/me/personal-bests',
    operationId: 'listMyPersonalBests',
    group: 'Games',
    scope: 'read:games',
    paginated: true,
    summary: 'List your personal bests',
    description:
      'Your current personal best in each game, ordered by game id. `previousScore` is the best before this one (null for a first score). No rank is returned. Other members’ bests are not readable. The same data is sent by the `personal_best.created` webhook event: `{ "event": "personal_best.created", "created": "2026-11-20T21:14:00.000Z", "data": { "gameId": "altair", "gameTitle": "Altair", "score": 4200, "previousScore": 3900, "achievedAt": "2026-11-20T21:14:00.000Z" } }`. The `achievement.unlocked` event carries `{ "achievementId": "game.altair.first_run", "name": "Into the Black", "gameId": "altair", "unlockedAt": "2026-11-20T21:14:00.000Z" }`.',
    params: [
      {
        name: 'gameId',
        in: 'query',
        type: 'string',
        description: 'Only this game.',
      },
      {
        name: 'since',
        in: 'query',
        type: 'string',
        description: 'ISO 8601 time; only games whose current best was set at or after it.',
      },
      {
        name: 'limit',
        in: 'query',
        type: 'integer',
        description: 'Page size, 1–100 (default 20).',
      },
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
          gameId: 'altair',
          gameTitle: 'Altair',
          score: 4200,
          previousScore: null,
          achievedAt: '2026-11-20T21:14:00.000Z',
        },
      ],
      nextCursor: null,
    },
  },

  // s06-13 api-flashcards
  {
    method: 'GET',
    path: '/api/v1/me/decks',
    operationId: 'listMyDecks',
    group: 'Study',
    scope: 'read:study',
    summary: 'List your decks',
    description:
      'Your flashcard decks, newest change first. `dueCount` is how many cards are due now; `suspended` is how many the key owner has set aside (not in `dueCount`). Only your own decks are listed.',
    paginated: true,
    params: [
      {
        name: 'limit',
        in: 'query',
        type: 'integer',
        description: 'Page size, 1–100 (default 20).',
      },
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
          id: 'cldeck1',
          title: 'Spanish verbs',
          description: null,
          isPublic: false,
          cardCount: 2,
          dueCount: 2,
          suspended: 0,
          updatedAt: '2026-11-20T21:14:00.000Z',
        },
      ],
      nextCursor: null,
    },
  },
  {
    method: 'POST',
    path: '/api/v1/me/decks',
    operationId: 'createMyDeck',
    group: 'Study',
    scope: 'write:study',
    summary: 'Create a deck',
    description: 'Create an empty deck. At most 200 decks per account.',
    idempotent: true,
    status: 201,
    requestBody: {
      fields: [
        {
          name: 'title',
          type: 'string',
          required: true,
          description: '1–100 characters.',
        },
        {
          name: 'description',
          type: 'string',
          description: 'Up to 500 characters.',
        },
        {
          name: 'isPublic',
          type: 'boolean',
          description: 'List the deck in the public marketplace (default false).',
        },
      ],
      example: {
        title: 'Spanish verbs',
        description: null,
        isPublic: false,
      },
    },
    responseExample: {
      id: 'cldeck1',
      title: 'Spanish verbs',
      description: null,
      isPublic: false,
      cardCount: 2,
      dueCount: 2,
      suspended: 0,
      updatedAt: '2026-11-20T21:14:00.000Z',
    },
  },
  {
    method: 'GET',
    path: '/api/v1/me/decks/{id}',
    operationId: 'getMyDeck',
    group: 'Study',
    scope: 'read:study',
    summary: 'Get a deck',
    description: 'One of your decks. A deck that is not yours is 404.',
    params: [
      {
        name: 'id',
        in: 'path',
        type: 'string',
        description: 'The deck id.',
        required: true,
      },
    ],
    responseExample: {
      id: 'cldeck1',
      title: 'Spanish verbs',
      description: null,
      isPublic: false,
      cardCount: 2,
      dueCount: 2,
      suspended: 0,
      updatedAt: '2026-11-20T21:14:00.000Z',
    },
  },
  {
    method: 'PATCH',
    path: '/api/v1/me/decks/{id}',
    operationId: 'updateMyDeck',
    group: 'Study',
    scope: 'write:study',
    summary: 'Update a deck',
    description: 'Change the title, description or visibility. An empty description clears it.',
    idempotent: true,
    params: [
      {
        name: 'id',
        in: 'path',
        type: 'string',
        description: 'The deck id.',
        required: true,
      },
    ],
    requestBody: {
      fields: [
        {
          name: 'title',
          type: 'string',
          description: '1–100 characters.',
        },
        {
          name: 'description',
          type: 'string',
          description: 'Up to 500 characters; empty clears it.',
        },
        {
          name: 'isPublic',
          type: 'boolean',
          description: 'Public in the marketplace.',
        },
      ],
      example: {
        title: 'Spanish verbs, set 1',
      },
    },
    responseExample: {
      id: 'cldeck1',
      title: 'Spanish verbs',
      description: null,
      isPublic: false,
      cardCount: 2,
      dueCount: 2,
      suspended: 0,
      updatedAt: '2026-11-20T21:14:00.000Z',
    },
  },
  {
    method: 'DELETE',
    path: '/api/v1/me/decks/{id}',
    operationId: 'deleteMyDeck',
    group: 'Study',
    scope: 'write:study',
    summary: 'Delete a deck',
    description: 'Permanently delete the deck, its cards and their review history.',
    idempotent: true,
    status: 204,
    params: [
      {
        name: 'id',
        in: 'path',
        type: 'string',
        description: 'The deck id.',
        required: true,
      },
    ],
  },
  {
    method: 'GET',
    path: '/api/v1/me/decks/{id}/cards',
    operationId: 'listMyDeckCards',
    group: 'Study',
    scope: 'read:study',
    summary: 'List a deck’s cards',
    description:
      'The cards you wrote, in deck order. Cards generated from them (the reverse side of a reversible card, one card per cloze deletion or occlusion mask) are not listed. `frontImage` and `backImage` are `{ url, alt }` or `null`. `frontSound` and `backSound` are `{ url, transcript, durationMs }` or `null`: a sound you recorded on the site, read-only here, and private to you. `occlusion` is `{ mode, masks }` on a `kind: "occlusion"` card and `null` on every other kind.',
    paginated: true,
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
        description: 'Page size, 1–100 (default 20).',
      },
      {
        name: 'cursor',
        in: 'query',
        type: 'string',
        description: 'Opaque cursor from a previous `nextCursor` to fetch the next page.',
      },
      {
        name: 'since',
        in: 'query',
        type: 'string',
        description:
          'Only cards created after this ISO 8601 instant, still in deck order. Editing a card does not change its creation time; deleted cards are in `GET /api/v1/me/deleted?kind=card`.',
      },
    ],
    responseExample: {
      data: [
        {
          id: 'clcard1',
          kind: 'basic',
          front: 'hablar',
          back: 'to speak',
          position: 0,
          externalId: null,
          frontImage: null,
          backImage: null,
          frontSound: null,
          backSound: null,
          occlusion: null,
        },
      ],
      nextCursor: null,
    },
  },
  {
    method: 'POST',
    path: '/api/v1/me/decks/{id}/cards',
    operationId: 'createMyDeckCards',
    group: 'Study',
    scope: 'write:study',
    summary: 'Add cards',
    description:
      'Add 1 to 100 cards in one request, all or nothing: one invalid card, a duplicate `externalId`, or a deck over its 2,000-card limit (generated cards count) writes nothing. Reversible, cloze and occlusion cards get their generated cards exactly as in the editor. `kind` is `basic`, `reversible`, `cloze` (a cloze card has only `front`, with `{{c1::answer}}` deletions) or `occlusion` (a front picture and `occlusion` masks; each mask is one card).',
    idempotent: true,
    status: 201,
    params: [
      {
        name: 'id',
        in: 'path',
        type: 'string',
        description: 'The deck id.',
        required: true,
      },
    ],
    requestBody: {
      fields: [
        {
          name: 'cards',
          type: 'object[]',
          required: true,
          description:
            '1–100 cards: `{ kind?, front, back?, externalId?, frontImage?, backImage?, occlusion? }`. `front` and `back` up to 500 characters (a cloze `front` up to 1000; an occlusion card’s `front` is an optional prompt and its `back` an optional note); `externalId` up to 100 characters, unique in the deck. A picture is `{ media_id, alt }`: `media_id` from `POST /api/v1/images` with `surface=flashcard`, `alt` a required description (up to 1,000 characters). A cloze card takes a picture on the back only. An occlusion card needs a front picture (a still image) and `occlusion: { mode: "hide-all" | "hide-one", masks: [{ id?, x, y, w, h, label }] }`: 1–20 masks in picture-relative units (0–1, at least 0.02 wide and tall, inside the picture), `label` the answer (up to 200 characters); a mask with no `id` takes the next free one.',
        },
      ],
      example: {
        cards: [
          {
            front: 'hablar',
            back: 'to speak',
            externalId: null,
          },
          {
            kind: 'reversible',
            front: 'comer',
            back: 'to eat',
          },
        ],
      },
    },
    responseExample: {
      data: [
        {
          id: 'clcard1',
          kind: 'basic',
          front: 'hablar',
          back: 'to speak',
          position: 0,
          externalId: null,
          frontImage: null,
          backImage: null,
          frontSound: null,
          backSound: null,
          occlusion: null,
        },
      ],
      cardCount: 2,
    },
  },
  {
    method: 'PATCH',
    path: '/api/v1/me/decks/{id}/cards/{cardId}',
    operationId: 'updateMyDeckCard',
    group: 'Study',
    scope: 'write:study',
    summary: 'Update a card',
    description:
      'Change a card’s kind, front, back, pictures or occlusion masks. Its review history stays (a mask keeps its card when you send its `id` back); its generated cards are regenerated in place. A generated card is 404.',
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
          name: 'kind',
          type: 'string',
          description: '`basic`, `reversible`, `cloze` or `occlusion`.',
        },
        {
          name: 'front',
          type: 'string',
          description: 'The front (a cloze card’s whole text; an occlusion card’s optional prompt).',
        },
        {
          name: 'back',
          type: 'string',
          description: 'The back.',
        },
        {
          name: 'frontImage',
          type: 'object',
          description:
            'A picture for this side: `{ media_id, alt }`, where `media_id` is an upload of yours from `POST /api/v1/images` with `surface=flashcard` and `alt` is the description a screen reader reads (required, up to 1,000 characters). `null` removes the picture. A cloze card takes a picture on the back only. You can have pictures on at most 500 cards.',
        },
        {
          name: 'backImage',
          type: 'object',
          description: 'The picture on the back, the same shape as `frontImage`.',
        },
        {
          name: 'occlusion',
          type: 'object',
          description:
            'The masks of an occlusion card: `{ mode: "hide-all" | "hide-one", masks: [{ id?, x, y, w, h, label }] }`. Send back the `id`s a read returned so each mask keeps its card’s review history. `null` clears them (a card changed to another kind).',
        },
      ],
      example: {
        back: 'to talk, to speak',
      },
    },
    responseExample: {
      id: 'clcard1',
      kind: 'basic',
      front: 'hablar',
      back: 'to speak',
      position: 0,
      externalId: null,
      frontImage: null,
      backImage: null,
      frontSound: null,
      backSound: null,
      occlusion: null,
    },
  },
  {
    method: 'DELETE',
    path: '/api/v1/me/decks/{id}/cards/{cardId}',
    operationId: 'deleteMyDeckCard',
    group: 'Study',
    scope: 'write:study',
    summary: 'Delete a card',
    description: 'Delete a card with its generated cards and review history.',
    idempotent: true,
    status: 204,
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
  },
  {
    method: 'PUT',
    path: '/api/v1/me/decks/{id}/cards/by-external-id/{externalId}',
    operationId: 'upsertMyDeckCard',
    group: 'Study',
    scope: 'write:study',
    summary: 'Create or update a card by external id',
    description:
      'Create the card keyed by your own id in this deck, or update it. The same body sent twice changes nothing the second time. 201 when created, 200 when the card already existed.',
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
        name: 'externalId',
        in: 'path',
        type: 'string',
        description: 'Your own id for the card, up to 100 characters, unique in the deck.',
        required: true,
      },
    ],
    requestBody: {
      fields: [
        {
          name: 'kind',
          type: 'string',
          description: '`basic` (default), `reversible`, `cloze` or `occlusion`.',
        },
        {
          name: 'front',
          type: 'string',
          required: true,
          description: 'The front. Optional for an occlusion card, where it is the prompt.',
        },
        {
          name: 'back',
          type: 'string',
          description: 'The back (not used by cloze cards).',
        },
        {
          name: 'frontImage',
          type: 'object',
          description:
            'A picture for this side: `{ media_id, alt }`, where `media_id` is an upload of yours from `POST /api/v1/images` with `surface=flashcard` and `alt` is the description a screen reader reads (required, up to 1,000 characters). `null` removes the picture. A cloze card takes a picture on the back only. You can have pictures on at most 500 cards. A side you leave out keeps its picture.',
        },
        {
          name: 'backImage',
          type: 'object',
          description: 'The picture on the back, the same shape as `frontImage`.',
        },
        {
          name: 'occlusion',
          type: 'object',
          description:
            'The masks of an occlusion card, as for `POST …/cards`. Send back the `id`s a read returned so each mask keeps its card’s review history.',
        },
      ],
      example: {
        front: 'hablar',
        back: 'to speak',
      },
    },
    responseExample: {
      id: 'clcard1',
      kind: 'basic',
      front: 'hablar',
      back: 'to speak',
      position: 0,
      externalId: 'verbs-001',
      frontImage: null,
      backImage: null,
      frontSound: null,
      backSound: null,
      occlusion: null,
    },
  },
  {
    method: 'GET',
    path: '/api/v1/me/decks/{id}/due',
    operationId: 'getMyDeckDue',
    group: 'Study',
    scope: 'read:study',
    summary: 'Get due counts',
    description:
      'How many cards in the deck are due now and in the next 24 hours (suspended cards are not counted), for a “you have 40 cards due” widget. No card content. To fetch the cards themselves use `GET /api/v1/me/decks/{id}/review`.',
    params: [
      {
        name: 'id',
        in: 'path',
        type: 'string',
        description: 'The deck id.',
        required: true,
      },
    ],
    responseExample: {
      deckId: 'cldeck1',
      dueNow: 40,
      dueNext24h: 12,
      asOf: '2026-11-20T21:14:00.000Z',
    },
  },
];
