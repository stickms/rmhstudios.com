import type { Domain, World } from './cases';
import { insert } from './insert';

const at = ({ ids }: World, name: string | number) => `${ids.member}-dr-${name}`;
const day = (n: number) => new Date(Date.UTC(2026, 0, n)).toISOString();
const paths = (path: string, queries: string[]) => queries.map((query) => `${path}?${query}`);

const player = (slot: number, more: Record<string, unknown> = {}) => ({
  slot,
  name: `Guest "${slot}" 👍 with a name that goes on and on`,
  charId: 'rei',
  score: 100 + slot,
  ...more,
});

/** A run the hub started just now, which the member hosts and has not filed. */
async function open(world: World) {
  const { db, ids } = world;
  await db.query('delete from "DreamRiftCoopRun" where id = $1', [at(world, 'open')]);
  await insert(db, 'DreamRiftCoopRun', [
    {
      id: at(world, 'open'),
      hostUserId: ids.member,
      playerCount: 2,
      memberIds: [ids.member, '', '', ''],
      players: [],
      createdAt: day(1),
      startedAt: new Date(Date.now() - 60_000).toISOString(),
    },
  ]);
}

export const dreamRift: Domain = {
  name: 'dream-rift',
  async seed(world) {
    const { db, ids } = world;
    const members = [ids.member, ids.other, ids.admin, ids.banned];
    await insert(
      db,
      'DreamRiftPlayer',
      [...members, null].map((userId, n) => ({
        id: at(world, `p${n}`),
        userId,
        username: at(world, n),
        highScoreEasy: 9_000_000 + (n % 2),
        highScoreNormal: 9_000_000 + n,
        highScoreHard: 9_000_000 - n,
        highScoreLunatic: 9_000_000,
        spellsCaptured: n,
      })),
    );
    await insert(
      db,
      'DreamRiftCoopRun',
      Array.from({ length: 26 }, (_, n) => {
        const old = n % 5 === 0;
        const who = members[n % 4];
        return {
          id: at(world, `run${String(n).padStart(2, '0')}`),
          hostUserId: ids.member,
          difficulty: n % 7 === 0 ? 'hard' : 'normal',
          combinedScore: 30_000_000 + Math.floor(n / 2),
          timeSurvived: 20_000 - n,
          playerCount: 4,
          // A member, another, a guest and somebody who was erased.
          memberIds: old ? [] : [ids.member, who, '', 'deleted-user'],
          players: [
            player(0, old ? { account: { id: ids.member, name: 'stale' } } : {}),
            player(1, old ? { account: { id: who } } : {}),
            player(2),
            player(3, old ? { account: { id: 'nobody-now' } } : {}),
          ],
          createdAt: day(1 + Math.floor(n / 3)),
          startedAt: old ? null : day(1),
          finishedAt: old || n === 3 ? null : day(2 + Math.floor(n / 4)),
        };
      }),
    );
    return {};
  },
  cases: [
    {
      endpoint: 'GET /api/dream-rift/leaderboard',
      paths: paths('/api/dream-rift/leaderboard', [
        '',
        'difficulty=easy',
        'difficulty=Normal',
        'difficulty=hard',
        'difficulty=lunatic',
        'difficulty=x',
      ]),
    },
    {
      endpoint: 'GET /api/dream-rift/coop',
      paths: paths('/api/dream-rift/coop', [
        '',
        'difficulty=hard',
        'difficulty=easy',
        'metric=time',
        'difficulty=normal&metric=combined',
        'difficulty=x',
        'metric=x',
      ]),
    },
    {
      endpoint: 'GET /api/dream-rift/coop/mine',
      paths: (world) => {
        const cursor = Buffer.from(`${Date.parse(day(5))}.${at(world, 'run13')}`).toString(
          'base64url',
        );
        return paths('/api/dream-rift/coop/mine', [
          '',
          `cursor=${cursor}`,
          'cursor=',
          `cursor=${Buffer.from('nodot').toString('base64url')}`,
        ]);
      },
    },
    {
      endpoint: 'POST /api/dream-rift/coop',
      paths: ['/api/dream-rift/coop'],
      before: open,
      bodies: (world) => {
        const body = {
          runId: at(world, 'open'),
          difficulty: 'normal',
          combinedScore: 1234.5,
          timeSurvived: 99.4,
          stageReached: 2.5,
          cleared: true,
          players: [
            { slot: 0, name: '  Me  ', charId: 'rei', score: 10.5 },
            {
              slot: 1,
              name: `  ${'long name '.repeat(3)}  `,
              charId: 'x',
              score: 0,
            },
          ],
        };
        const [first, second] = body.players;
        return [
          body,
          { ...body, runId: 'nothing' },
          { ...body, runId: at(world, 'run00') },
          { ...body, players: [first] },
          { ...body, players: [first, first] },
          { ...body, players: [second, { ...second, slot: 2 }] },
          { ...body, players: [first, second, { ...second, slot: 2 }] },
          { ...body, players: [first, { ...second, slot: 4 }] },
          { ...body, players: [first, { ...second, score: 10_000_001 }] },
          { ...body, combinedScore: -1 },
          { ...body, stageReached: 0 },
          { ...body, cleared: 'yes' },
          { ...body, difficulty: 'x'.repeat(17) },
          {},
          '[]',
        ];
      },
      rows: (world) => [
        {
          text: `select "combinedScore", "timeSurvived", "stageReached", cleared, players, "finishedAt" is not null as done
            from "DreamRiftCoopRun" where id = $1`,
          values: [at(world, 'open')],
        },
      ],
    },
  ],
};
