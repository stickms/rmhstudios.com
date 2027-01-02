/** Developer API endpoints: characters. */
import type { ApiEndpoint } from './types';

export const CHARACTERS_ENDPOINTS: ApiEndpoint[] = [
  // s12-13 api-characters
  {
    method: 'GET',
    path: '/api/v1/me/characters',
    operationId: 'listMyCharacters',
    group: 'RMHCharacters',
    scope: 'read:characters',
    summary: 'List your characters',
    description:
      "Your RMHCharacters sheets, most recently edited first. `summary` is the one a party sees, computed by the site's own rules engine: armor class, hit points, conditions, Perception (passive in 5e), speed and initiative. A sheet the rules data can no longer read is left out. Never cached (`Cache-Control: private, no-store`).",
    paginated: true,
    params: [
      { name: 'limit', in: 'query', type: 'integer', description: 'Page size, 1–50 (default 25).' },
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
          id: '0b9f6c1e-5d1a-4a0e-9d57-6a3f1d2c8e11',
          system: 'dnd5e',
          name: 'Brienne',
          level: 5,
          summary: {
            system: 'dnd5e',
            name: 'Brienne',
            level: 5,
            ancestry: null,
            classes: [{ name: 'Fighter', level: 5 }],
            ac: 18,
            hp: { current: 38, max: 44, temp: 0 },
            conditions: ['Poisoned'],
            perception: 13,
            speed: 30,
            initiative: 2,
          },
          updatedAt: '2026-11-24T19:30:00.000Z',
        },
      ],
      nextCursor: null,
    },
  },
  {
    method: 'GET',
    path: '/api/v1/me/characters/{id}',
    operationId: 'getMyCharacter',
    group: 'RMHCharacters',
    scope: 'read:characters',
    summary: 'Get one of your characters',
    description:
      "One of your characters: the list fields plus `sheet`, the stored sheet as the site keeps it, without the `portrait` image (it is large); `portrait` says whether the sheet had one. Your own `notes` are part of the sheet. Another member's character is `404 not_found`. Never cached.",
    params: [{ name: 'id', in: 'path', type: 'string', description: 'The character id.', required: true }],
    responseExample: {
      data: {
        id: '0b9f6c1e-5d1a-4a0e-9d57-6a3f1d2c8e11',
        system: 'dnd5e',
        name: 'Brienne',
        level: 5,
        summary: {
          system: 'dnd5e',
          name: 'Brienne',
          level: 5,
          ancestry: null,
          classes: [{ name: 'Fighter', level: 5 }],
          ac: 18,
          hp: { current: 38, max: 44, temp: 0 },
          conditions: ['Poisoned'],
          perception: 13,
          speed: 30,
          initiative: 2,
        },
        updatedAt: '2026-11-24T19:30:00.000Z',
        portrait: false,
        sheet: { id: '0b9f6c1e-5d1a-4a0e-9d57-6a3f1d2c8e11', system: 'dnd5e', name: 'Brienne', notes: '' },
      },
    },
  },
  {
    method: 'GET',
    path: '/api/v1/me/parties',
    operationId: 'listMyParties',
    group: 'RMHCharacters',
    scope: 'read:characters',
    summary: 'List your parties',
    description:
      "The parties you run (`role` `gm`) or play in (`player`), most recently changed first, with the game master's name and the number of players. Never cached.",
    responseExample: {
      data: [
        {
          id: 'clparty1',
          name: 'Thursday table',
          system: 'dnd5e',
          role: 'player',
          gm: 'Ada',
          members: 4,
        },
      ],
    },
  },
  {
    method: 'GET',
    path: '/api/v1/me/parties/{id}',
    operationId: 'getMyParty',
    group: 'RMHCharacters',
    scope: 'read:characters',
    summary: 'Get one of your parties',
    description:
      "One party as the site shows it to you: each member's name and the summary of the character they brought, the turn order and `turnIndex`, the line whose turn it is. A member's `summary` is `null` when the sheet cannot be read. A player you are blocked with (either way) has `name` `A player` and `nameHidden: true` (on the turn order too), and `summary` is `null`; `name` keeps that English text, so a client that translates reads `nameHidden`. Never another player's sheet or notes, and never the invite code. A party you are not in, or have left, is `404 not_found`. Never cached.",
    params: [{ name: 'id', in: 'path', type: 'string', description: 'The party id.', required: true }],
    responseExample: {
      data: {
        id: 'clparty1',
        name: 'Thursday table',
        system: 'dnd5e',
        role: 'player',
        gm: 'Ada',
        members: [
          {
            userId: 'cluser1',
            name: 'Ada',
            nameHidden: false,
            joinedAt: '2026-11-01T18:00:00.000Z',
            isGm: true,
            summary: {
              system: 'dnd5e',
              name: 'Brienne',
              level: 5,
              ancestry: null,
              classes: [{ name: 'Fighter', level: 5 }],
              ac: 18,
              hp: { current: 38, max: 44, temp: 0 },
              conditions: ['Poisoned'],
              perception: 13,
              speed: 30,
              initiative: 2,
            },
          },
        ],
        order: [
          { id: 'line2', kind: 'extra', userId: null, name: 'Goblin', nameHidden: false, value: 12 },
          { id: 'line1', kind: 'member', userId: 'cluser1', name: 'Ada', nameHidden: false, value: 17 },
        ],
        turnIndex: 0,
      },
    },
  },
];
