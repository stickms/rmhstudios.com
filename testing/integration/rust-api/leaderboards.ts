import { GAME_SCORE_RULES } from '@/lib/game/registry';
import type { Case, Domain, World } from './cases';
import { insert } from './insert';
import { ago, people } from './rows';

const at = ({ ids }: World, name: string | number) => `${ids.member}-b-${name}`;
const OWN = [
  'void-breaker',
  'neon-driftway',
  'nightrail',
  'signal-forge',
  'synapse-storm',
  'vega',
  'laundry-sort',
  'slice-it',
];
/** A game in the shared table, one where less is better, and Cursed Logic, which is in it too. */
const shared = GAME_SCORE_RULES.find(
  (rules) => !OWN.includes(rules.id) && rules.id !== 'cursed-logic',
)!.id;
const lower = GAME_SCORE_RULES.find((rules) => rules.direction === 'lower-is-better')?.id ?? shared;
const BOARDS = [...new Set([...OWN, 'cursed-logic', shared, lower])];

const updatedAt = new Date().toISOString();

const bests: Case['before'] = async (world) => {
  const { db, ids } = world;
  await db.query('delete from game_personal_best where "userId" = any($1) and "gameId" = any($2)', [
    [ids.member, ids.other],
    [shared, 'vega'],
  ]);
  await insert(
    db,
    'game_personal_best',
    [ids.member, ids.other].flatMap((userId, who) =>
      [1, 2, 3].map((n) => ({
        id: 900_000 + who * 10 + n,
        userId,
        gameId: shared,
        score: n * 10,
        previous: n === 1 ? null : (n - 1) * 10,
        progress: n === 2 ? null : n,
        createdAt: ago(1, 'day'),
      })),
    ),
  );
};

export const leaderboards: Domain = {
  name: 'leaderboards',
  async seed(world) {
    const { db, ids } = world;
    const { member, other, admin } = ids;
    const hidden = at(world, 'hidden');
    const extra = [0, 1, 2].map((n) => at(world, `u${n}`));
    await people(db, [
      { id: hidden, name: 'Hidden' },
      { id: extra[0], name: 'Quoted "é"', handle: at(world, 'h0') },
      { id: extra[1], name: 'Bot', isBot: true },
      { id: extra[2], name: '' },
    ]);
    await insert(db, 'user_profile', [
      {
        id: at(world, 'ph'),
        userId: hidden,
        hideFromLeaderboards: true,
        xp: 999_999,
        updatedAt,
      },
      ...extra.map((userId, n) => ({
        id: at(world, `p${n}`),
        userId,
        xp: 500_000 - n,
        displayName: n ? null : 'Shown',
        updatedAt,
      })),
    ]);
    const all = [member, other, admin, hidden, ...extra];
    for (const [n, userId] of all.entries()) {
      // Scores of their own each, so that no two are tied.
      const score = 100_000 - n * 100;
      const player = { username: at(world, `name${n}`), userId, updatedAt };
      const tables: [string, Record<string, unknown>][] = [
        ['VoidBreakerPlayer', { highScore: score, bestWave: n }],
        ['NeonDriftwayPlayer', { highScore: score, bestDistance: n }],
        ['NightrailPlayer', { highScore: score, bestDistance: n }],
        ['SignalForgePlayer', { highScore: score, floorReached: n + 1 }],
        ['VegaPlayer', { highestLevel: score, highestLoop: n + 1 }],
        ['LaundryPlayer', { highScore: score, gamesPlayed: n + 1 }],
        ['Player', { totalScore: score, gamesPlayed: n + 1 }],
      ];
      for (const [table, more] of tables)
        await insert(db, table, [{ id: crypto.randomUUID(), ...player, ...more }]);
      await insert(db, 'synapse_storm_player', [
        {
          id: at(world, `ss${n}`),
          userId,
          highScore: score,
          maxCombo: n,
          puzzlesSolved: n * 2,
          peakDifficulty: 1.5 + n,
          totalTime: 12.25 * n,
          updatedAt: ago(n, 'hour'),
        },
      ]);
      await insert(
        db,
        'game_stat',
        [shared, lower, 'cursed-logic']
          .filter((game, i, games) => games.indexOf(game) === i)
          .map((gameId) => ({
            id: 800_000 + n * 10 + BOARDS.indexOf(gameId),
            gameId,
            userId,
            username: n % 2 ? null : at(world, `stat${n}`),
            score,
            progress: n,
            updatedAt: ago(n, 'hour'),
          })),
      );
    }
    // Friends both ways, and one way only.
    await insert(
      db,
      'follow',
      [
        [member, other],
        [other, member],
        [member, hidden],
        [hidden, member],
        [member, extra[0]],
      ].map(([followerId, followingId], n) => ({
        id: at(world, `f${n}`),
        followerId,
        followingId,
        createdAt: ago(n, 'hour'),
      })),
    );
    const community = at(world, 'com').replaceAll(/[^0-9a-z]/g, '');
    const cuid = `c${community}`;
    await insert(db, 'community', [
      {
        id: cuid,
        slug: cuid,
        name: 'Board',
        createdById: member,
      },
    ]);
    await insert(
      db,
      'community_member',
      [member, admin, hidden, extra[0]].map((userId, n) => ({
        id: at(world, `cm${n}`),
        communityId: cuid,
        userId,
        joinedAt: ago(n, 'hour'),
      })),
    );
    // Versus matches: a finished one for each moment, one that runs, one left early.
    const rivals = [
      other,
      hidden,
      `guest:${at(world, 's')}`,
      `deleted:${at(world, 's')}`,
      extra[0]!,
    ];
    for (let n = 0; n < 25; n += 1) {
      const lobbyId = at(world, `l${n}`);
      const match = at(world, `m${n}`);
      await insert(db, 'ss_lobby', [
        {
          id: lobbyId,
          code: at(world, `c${n}`),
          hostUserId: member,
          updatedAt,
        },
      ]);
      await insert(db, 'ss_match', [
        {
          id: match,
          lobbyId,
          seed: n,
          startAt: ago(n + 1, 'hour'),
          endAt: n % 3 ? ago(n, 'hour') : null,
          status: n === 3 ? 'RUNNING' : 'FINISHED',
        },
      ]);
      const seat = (place: number, userId: string, score: number, finished: boolean) => ({
        id: at(world, `s${n}-${place}`),
        matchId: match,
        lobbyId,
        userId,
        displayName: 'd',
        score,
        maxCombo: n,
        finishedAt: finished ? ago(n, 'hour') : null,
        // Two of one moment.
        lastUpdateAt: ago(n >> 1, 'hour'),
      });
      await insert(db, 'ss_player_match', [
        seat(0, member, 50, n !== 4),
        seat(1, rivals[n % 5]!, n * 5, n !== 6),
        ...(n === 0 ? [seat(2, admin, 50, true)] : []),
      ]);
    }
    return { community: cuid };
  },
  cases: [
    {
      endpoint: 'GET /api/games/$id/leaderboard',
      paths: [
        ...BOARDS.map((game) => `/api/games/${game}/leaderboard?limit=100`),
        ...['', '?limit=', '?limit=3', '?limit=x', '?limit=-1', '?limit=2.9', '?limit=1000'].map(
          (query) => `/api/games/vega/leaderboard${query}`,
        ),
        `/api/games/${shared}/leaderboard?limit=2`,
        '/api/games/gone/leaderboard',
      ],
      fresh: true,
    },
    {
      endpoint: 'GET /api/leaderboards/$gameId',
      paths: ({ seeded }) => {
        const community = seeded.leaderboards!;
        const of = (game: string, query: string) => `/api/leaderboards/${game}?${query}`;
        return [
          ...BOARDS.flatMap((game) => [
            of(game, 'limit=3'),
            of(game, 'limit=3&cursor=2'),
            of(game, 'scope=friends'),
            of(game, `scope=community&communityId=${community}&limit=2`),
          ]),
          `/api/leaderboards/${shared}`,
          of('vega', 'limit=100&cursor=500'),
          of(shared, 'limit=100&cursor=499'),
          of('vega', 'scope=community'),
          of('vega', 'scope=community&communityId=cnone000'),
          of('vega', 'scope=community&communityId=x'),
          of('vega', 'scope=country'),
          of('vega', 'window=week'),
          of('gone', 'window=week'),
          ...[
            'scope=x',
            'window=x',
            'limit=0',
            'limit=101',
            'limit=',
            'cursor=-1',
            'cursor=501',
            'cursor=1.5',
          ].map((query) => of('vega', query)),
        ];
      },
      fresh: true,
    },
    {
      endpoint: 'GET /api/leaderboards/players',
      paths: [
        '/api/leaderboards/players',
        '/api/leaderboards/players?scope=friends',
        '/api/leaderboards/players?scope=x',
      ],
      fresh: true,
    },
    {
      endpoint: 'GET /api/games/$id/personal-bests',
      paths: [shared, 'vega', 'gone'].map((game) => `/api/games/${game}/personal-bests`),
      before: bests,
    },
    {
      endpoint: 'DELETE /api/games/$id/personal-bests',
      paths: [shared, 'vega', 'gone'].map((game) => `/api/games/${game}/personal-bests`),
      before: bests,
      rows: ({ ids }) => [
        {
          text: 'select "userId", "gameId", score from game_personal_best where "userId" = any($1) and "gameId" = any($2) order by 1, 2, 3',
          values: [
            [ids.member, ids.other],
            [shared, 'vega'],
          ],
        },
      ],
    },
    {
      endpoint: 'GET /api/games/synapse-storm/leaderboard',
      paths: ['', '?limit=1', '?limit=50', '?limit=100', '?limit=x', '?limit=0'].map(
        (query) => `/api/games/synapse-storm/leaderboard${query}`,
      ),
      fresh: true,
    },
    {
      endpoint: 'GET /api/games/synapse-storm/save',
      paths: ['/api/games/synapse-storm/save'],
    },
    {
      endpoint: 'GET /api/games/synapse-storm/matches',
      paths: (world) => {
        const of = (query: string) => `/api/games/synapse-storm/matches?${query}`;
        const token = (text: string) => Buffer.from(text).toString('base64url');
        const seat = (n: number, place: number) => at(world, `s${n}-${place}`);
        return [
          '/api/games/synapse-storm/matches',
          of(`cursor=${token(`${Date.now()}.zzz`)}`),
          of(`cursor=${token('0.a')}`),
          of(`cursor=${token('x.a')}`),
          of(`cursor=${token('12')}`),
          of('cursor=%3F'),
          of('cursor='),
          of(`cursor=${'a'.repeat(201)}`),
          // A rival, a hidden one, one's own seat, a guest's.
          of(`with=${seat(0, 1)}`),
          of(`with=${seat(1, 1)}`),
          of(`with=${seat(0, 0)}`),
          of(`with=${seat(2, 1)}`),
          of('with=none'),
          of('with='),
        ];
      },
      // Node reads the seats of a match in whatever order the table has them.
      anyOrder: ['others'],
    },
    {
      endpoint: 'GET /api/games/synapse-storm/rivals',
      paths: ['/api/games/synapse-storm/rivals'],
    },
  ],
};
