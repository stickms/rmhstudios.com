import { games as catalog } from '@/lib/catalog';
import type { Case, Domain, World } from './cases';
import { insert } from './insert';
import { ago, people } from './rows';

const at = ({ ids }: World, name: string | number) => `${ids.member}-g-${name}`;
const readers = ({ ids }: World) => [ids.member, ids.other, ids.admin];
/** A game that is played elsewhere has no updates page. */
const offSite = catalog.find((game) => !game.href.startsWith('/'))?.id ?? 'gone';

const updatedAt = new Date().toISOString();

/** Puts the member's and the others' collections back as they are read and written. */
const collections: Case['before'] = async (world) => {
  const { db } = world;
  const all = readers(world);
  await db.query('delete from game_collection_item where "userId" = any($1)', [all]);
  await insert(
    db,
    'game_collection_item',
    all.flatMap((userId) => [
      { userId, collection: 'favorites', gameId: 'vega' },
      { userId, collection: 'Cosy Ones', gameId: 'vega' },
      { userId, collection: 'Cosy Ones', gameId: 'nightrail' },
      { userId, collection: 'Later', gameId: 'nightrail' },
      // Twenty: no room for another.
      ...(userId === world.ids.admin
        ? Array.from({ length: 18 }, (_, n) => ({
            userId,
            collection: `more ${n}`,
            gameId: 'vega',
          }))
        : []),
    ]),
  );
};
const collectionRows: Case['rows'] = (world) => [
  {
    text: 'select "userId", collection, "gameId" from game_collection_item where "userId" = any($1) order by 1, 2, 3',
    values: [readers(world)],
  },
];
const collectionCase = (path: string, bodies: unknown[]): Case => ({
  endpoint: `POST ${path}`,
  paths: [path],
  bodies: [...bodies, {}, [], 'x'],
  before: collections,
  rows: collectionRows,
});

const follows: Case['before'] = async (world) => {
  const { db, ids } = world;
  await db.query('delete from game_follow where "userId" = any($1)', [readers(world)]);
  await insert(db, 'game_follow', [
    { userId: ids.other, gameId: 'vega' },
    { userId: ids.member, gameId: 'nightrail' },
    { userId: ids.member, gameId: offSite },
  ]);
};
const followCase = (method: string): Case => ({
  endpoint: `${method} /api/games/$gameId/follow`,
  paths: ['vega', 'nightrail', offSite, 'gone'].map((game) => `/api/games/${game}/follow`),
  before: follows,
  rows: (world) => [
    {
      text: 'select "userId", "gameId" from game_follow where "userId" = any($1) order by 1, 2',
      values: [readers(world)],
    },
  ],
});

/** Reviews of "void-breaker": one of the member's, one of another's that a moderator removed. */
const reviews =
  (restricted: boolean): Case['before'] =>
  async (world) => {
    const { db, ids } = world;
    await db.query(
      `delete from game_review where "gameId" = 'void-breaker' and "userId" = any($1)`,
      [readers(world)],
    );
    await insert(db, 'game_review', [
      {
        id: at(world, 'wr1'),
        userId: ids.member,
        gameId: 'void-breaker',
        stars: 2,
        body: 'old',
        createdAt: ago(2, 'day'),
        updatedAt,
      },
      {
        id: at(world, 'wr2'),
        userId: ids.other,
        gameId: 'void-breaker',
        stars: 1,
        moderatedAt: ago(1, 'day'),
        createdAt: ago(2, 'day'),
        updatedAt,
      },
    ]);
    await db.query('delete from feature_restriction where "userId" = any($1)', [readers(world)]);
    if (restricted)
      await insert(db, 'feature_restriction', [
        {
          id: at(world, 'r1'),
          userId: ids.member,
          feature: 'comment',
          reason: 'x',
          expiresAt: '2099-01-01T00:00:00.000Z',
        },
        {
          id: at(world, 'r2'),
          userId: ids.other,
          feature: 'comment',
          reason: 'x',
        },
        {
          id: at(world, 'r3'),
          userId: ids.admin,
          feature: 'post',
          reason: 'x',
        },
      ]);
  };
const reviewRows: Case['rows'] = (world) => [
  {
    text: `select "userId", "gameId", stars, body, "moderatedAt" is null as kept from game_review
      where "gameId" = 'void-breaker' and "userId" = any($1) order by 1`,
    values: [readers(world)],
  },
];

const threads: Case['before'] = async (world) => {
  const { db, ids } = world;
  const thread = (name: string, authorId: string) => ({
    id: at(world, name),
    gameId: 'vega',
    authorId,
    title: 't',
    body: 'b',
    replyCount: name === 't1' ? 1 : 0,
    createdAt: ago(60, 'day'),
    lastPostAt: ago(60, 'day'),
  });
  await db.query('delete from game_thread where id like $1', [`${at(world, 't')}%`]);
  await db.query('delete from notification where "entityId" like $1', [`${at(world, 't')}%`]);
  await insert(db, 'game_thread', [thread('t1', ids.member), thread('t2', ids.other)]);
  await insert(db, 'game_thread_post', [
    // t2 counts no reply although it has one.
    {
      id: at(world, 'p1'),
      threadId: at(world, 't1'),
      authorId: ids.member,
      body: 'r',
    },
    {
      id: at(world, 'p2'),
      threadId: at(world, 't2'),
      authorId: ids.other,
      body: 'r',
    },
  ]);
  await insert(db, 'notification', [
    {
      id: at(world, 'tn'),
      userId: ids.other,
      type: 'SYSTEM',
      entityType: 'hub-thread',
      entityId: at(world, 't1'),
    },
  ]);
};
const threadRows: Case['rows'] = (world) => [
  {
    text: 'select id, "replyCount", locked, pinned from game_thread where id like $1 order by id',
    values: [`${at(world, 't')}%`],
  },
  {
    text: 'select id from game_thread_post where id like $1 order by id',
    values: [`${at(world, 'p')}%`],
  },
  {
    text: 'select id from notification where "entityId" like $1 order by id',
    values: [`${at(world, 't')}%`],
  },
];

const showcaseRows: Case['rows'] = (world) => [
  {
    text: 'select "userId", "achievementIds", badges, background, frame from game_profile_showcase where "userId" = any($1) order by 1',
    values: [readers(world)],
  },
];
const showcased: Case['before'] = async (world) => {
  const { db, ids } = world;
  await db.query('delete from game_profile_showcase where "userId" = any($1)', [readers(world)]);
  await insert(db, 'game_profile_showcase', [
    {
      userId: ids.other,
      achievementIds: ['kept'],
      badges: ['vega:normal'],
      background: 'bg:vega',
      updatedAt,
    },
  ]);
  for (const userId of [ids.member, ids.other]) {
    await insert(db, 'game_badge', [
      { userId, gameId: 'nightrail', level: 5 },
      { userId, gameId: 'nightrail', foil: true, level: 5 },
    ]);
    await insert(
      db,
      'user_achievement',
      ['one', 'two', 'locked'].map((name) => ({
        id: `${userId}-sc-${name}`,
        userId,
        achievementId: `sc-${name}`,
        unlockedAt: name === 'locked' ? null : ago(40, 'day'),
        updatedAt,
      })),
    );
  }
};

export const gamesDomain: Domain = {
  name: 'games',
  async seed(world) {
    const { db, ids } = world;
    const { member, other, admin } = ids;
    const friend = at(world, 'friend');
    const blocked = at(world, 'blocked');
    const gone = at(world, 'gone');
    await people(db, [
      { id: friend, name: 'A "friend" é', playtimePrivacy: 'followers' },
      { id: blocked, name: 'Blocked' },
      { id: gone, name: 'Gone', banReason: 'account_deleted' },
    ]);
    await insert(
      db,
      'follow',
      [friend, blocked, gone].map((followingId, n) => ({
        id: at(world, `f${n}`),
        followerId: member,
        followingId,
        createdAt: ago(n, 'hour'),
      })),
    );
    await insert(db, 'user_block', [{ id: at(world, 'b'), blockerId: blocked, blockedId: member }]);
    for (const userId of [friend, blocked, gone]) {
      await insert(db, 'game_playtime_day', [
        { userId, gameId: 'vega', day: ago(1, 'day'), seconds: 100 },
        { userId, gameId: 'vega', day: ago(2, 'day'), seconds: 50 },
        { userId, gameId: 'vega', day: ago(20, 'day'), seconds: 9 },
      ]);
      await insert(db, 'game_playtime', [
        {
          userId,
          gameId: 'vega',
          totalSeconds: 3600,
          // In a game for as long as the run takes.
          lastHeartbeatAt: ago(-60, 'minute'),
          lastPlayedAt: ago(0),
        },
      ]);
      await insert(db, 'game_badge', [
        { userId, gameId: 'vega', level: 2, craftedAt: ago(1, 'day') },
      ]);
    }
    // Reviews of "nightrail" by everybody, with votes, awards and time on record.
    const authors = [member, other, admin, friend];
    await insert(
      db,
      'game_review',
      authors.map((userId, n) => ({
        id: at(world, `rv${n}`),
        userId,
        gameId: 'nightrail',
        stars: 5 - n,
        body: n ? `Review "${n}" 👍` : null,
        createdAt: ago(n + 1, 'day'),
        updatedAt,
        moderatedAt: n === 2 ? ago(1, 'hour') : null,
      })),
    );
    await insert(db, 'game_review_vote', [
      { reviewId: at(world, 'rv3'), userId: member, helpful: true },
      { reviewId: at(world, 'rv3'), userId: other, helpful: true },
      { reviewId: at(world, 'rv1'), userId: member, helpful: false },
      { reviewId: at(world, 'rv1'), userId: admin, helpful: true },
    ]);
    await insert(
      db,
      'content_award',
      ['a', 'a', 'b'].map((awardId, n) => ({
        id: at(world, `aw${n}`),
        awardId,
        giverId: authors[n],
        entityType: 'review',
        entityId: at(world, 'rv1'),
      })),
    );
    await insert(db, 'game_playtime', [
      {
        userId: other,
        gameId: 'nightrail',
        totalSeconds: 77,
        lastHeartbeatAt: ago(9, 'day'),
        lastPlayedAt: ago(9, 'day'),
      },
      {
        userId: friend,
        gameId: 'nightrail',
        totalSeconds: 88,
        lastHeartbeatAt: ago(9, 'day'),
        lastPlayedAt: ago(9, 'day'),
      },
    ]);
    await insert(
      db,
      'game_guide',
      [member, other, admin].flatMap((authorId, n) =>
        [true, false].map((published) => ({
          id: at(world, `gu${n}${published}`),
          authorId,
          gameId: 'nightrail',
          title: `Guide ${n}`,
          body: 'b',
          published,
          moderatedAt: n === 2 && published ? ago(1, 'day') : null,
          createdAt: ago(9, 'day'),
          updatedAt: ago(n * 2 + (published ? 0 : 1), 'day'),
        })),
      ),
    );
    // Two of one moment at the edge of a page.
    await insert(
      db,
      'game_patch_note',
      Array.from({ length: 45 }, (_, n) => ({
        id: at(world, `pn${String(n).padStart(2, '0')}`),
        gameId: 'nightrail',
        version: `g.${n}`,
        title: `Note ${n}`,
        body: 'Body é',
        createdAt: new Date(Date.UTC(2026, 0, 1) - (n >> 1) * 1000),
      })),
    );
    return {};
  },
  cases: [
    followCase('GET'),
    followCase('PUT'),
    followCase('DELETE'),
    {
      endpoint: 'GET /api/games/$gameId/updates',
      paths: (world) => {
        const of = (query: string) => `/api/games/nightrail/updates?${query}`;
        const ms = Date.UTC(2026, 0, 1) - 9000;
        return [
          '/api/games/nightrail/updates',
          of(`cursor=${ms}_${at(world, 'pn19')}`),
          of(`cursor=${ms}_zzz`),
          of('cursor=1_a'),
          of('cursor=x'),
          of('cursor='),
          of('cursor=-1_a'),
          of(`cursor=${'9'.repeat(16)}_a`),
          of(`cursor=${'x'.repeat(81)}`),
          `/api/games/${offSite}/updates`,
          '/api/games/gone/updates',
        ];
      },
    },
    {
      endpoint: 'GET /api/games/$id/guides',
      paths: ['nightrail', 'vega', 'gone'].map((game) => `/api/games/${game}/guides`),
    },
    {
      endpoint: 'GET /api/games/$id/reviews',
      paths: [
        '/api/games/nightrail/reviews',
        '/api/games/nightrail/reviews?sort=recent',
        '/api/games/nightrail/reviews?sort=x&sort=recent',
        '/api/games/lights-out/reviews',
        '/api/games/gone/reviews',
      ],
      fresh: true,
    },
    {
      endpoint: 'PUT /api/games/$id/review',
      paths: ['/api/games/void-breaker/review', '/api/games/gone/review'],
      bodies: [
        { stars: 5 },
        { stars: 1, body: '  é 👍  ' },
        { stars: 3, body: null },
        { stars: 3, body: 'x'.repeat(2001) },
        { stars: 0 },
        { stars: 6 },
        { stars: 2.5 },
        { stars: '3' },
        {},
      ],
      before: reviews(false),
      rows: reviewRows,
      fresh: true,
      readers: ['nobody', 'member', 'other', 'banned'],
    },
    {
      endpoint: 'PUT /api/games/$id/review',
      paths: ['/api/games/void-breaker/review'],
      bodies: [{ stars: 4, body: 'timed out' }],
      before: reviews(true),
      rows: reviewRows,
      fresh: true,
    },
    {
      endpoint: 'DELETE /api/games/$id/review',
      paths: ['/api/games/void-breaker/review', '/api/games/vega-none/review'],
      before: reviews(false),
      rows: reviewRows,
      fresh: true,
    },
    {
      endpoint: 'GET /api/games/friends/activity',
      paths: ['/api/games/friends/activity'],
      fresh: true,
    },
    collectionCase('/api/games/collections/item', [
      { collection: 'favorites', gameId: 'nightrail', on: true },
      { collection: 'favorites', gameId: 'vega', on: false },
      { collection: 'cosy ones', gameId: 'void-breaker', on: true },
      { collection: 'COSY ONES', gameId: 'vega', on: false },
      { collection: '  New \u0001 name ', gameId: 'vega', on: true },
      { collection: 'Favorites', gameId: 'vega', on: true },
      { collection: '  ', gameId: 'vega', on: true },
      { collection: 'x'.repeat(41), gameId: 'vega', on: true },
      { collection: 'Later', gameId: 'gone', on: true },
      { collection: 'Later', gameId: 'vega', on: 'yes' },
    ]),
    collectionCase('/api/games/collections/delete', [
      { collection: 'favorites' },
      { collection: 'Favorites' },
      { collection: 'COSY ones' },
      { collection: 'none' },
      { collection: '' },
    ]),
    collectionCase('/api/games/collections/rename', [
      { from: 'cosy ones', to: 'COSY ONES' },
      { from: 'cosy ones', to: 'Warm' },
      { from: 'cosy ones', to: 'later' },
      { from: 'none', to: 'Warm' },
      { from: 'favorites', to: 'Warm' },
      { from: 'Later', to: 'favorites' },
      { from: 'Later', to: '' },
    ]),
    collectionCase('/api/games/collections/import', [
      { ids: ['nightrail', 'vega', 'gone', 'void-breaker', 'nightrail'] },
      { ids: [] },
      { ids: [1] },
      { ids: ['x'.repeat(65)] },
      { ids: Array.from({ length: 201 }, () => 'vega') },
    ]),
    {
      endpoint: 'POST /api/games/customize',
      paths: ['/api/games/customize'],
      bodies: [
        { background: 'bg:nightrail:foil', frame: 'frame:nightrail:5' },
        { background: 'bg:vega-none', frame: 'frame:nightrail:4' },
        { background: null, frame: null },
        { background: null },
        { background: 'x'.repeat(81), frame: null },
        {},
      ],
      before: showcased,
      rows: showcaseRows,
    },
    {
      endpoint: 'POST /api/games/showcase',
      paths: ['/api/games/showcase'],
      bodies: [
        {
          achievements: ['sc-two', 'sc-locked', 'sc-one', 'sc-two', 'none'],
          badges: ['nightrail:foil', 'nightrail:normal', 'gone:normal'],
        },
        { achievements: [], badges: [] },
        { achievements: Array(13).fill('a'), badges: [] },
        { achievements: [] },
      ],
      before: showcased,
      rows: showcaseRows,
    },
    {
      endpoint: 'POST /api/games/hub/delete',
      paths: ['/api/games/hub/delete'],
      bodies: (world) => [
        ...['t1', 't2', 'none'].map((name) => ({
          kind: 'thread',
          id: at(world, name),
        })),
        ...['p1', 'p2', 'none'].map((name) => ({
          kind: 'post',
          id: at(world, name),
        })),
        { kind: 'guide', id: 'x' },
        { kind: 'thread' },
      ],
      before: threads,
      rows: threadRows,
    },
    {
      endpoint: 'POST /api/games/hub/moderate',
      paths: ['/api/games/hub/moderate'],
      bodies: (world) => [
        ...['lock', 'unlock', 'pin', 'unpin', 'x'].map((action) => ({
          threadId: at(world, 't1'),
          action,
        })),
        { threadId: 'none', action: 'pin' },
        {},
      ],
      before: threads,
      rows: threadRows,
    },
  ],
};
