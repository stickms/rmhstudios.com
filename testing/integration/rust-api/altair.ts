import type { Domain, World } from './cases';
import { insert } from './insert';

const at = ({ ids }: World, name: string | number) => `${ids.member}-alt-${name}`;
const day = (n: number) => new Date(Date.UTC(2026, 0, n)).toISOString();
const paths = (path: string, queries: string[]) => queries.map((query) => `${path}?${query}`);

export const altair: Domain = {
  name: 'altair',
  async seed(world) {
    const { db, ids } = world;
    const members = [ids.member, ids.other, ids.admin, ids.banned];
    await insert(
      db,
      'AltairPlayer',
      [...members, null, null].map((userId, n) => ({
        id: at(world, `p${n}`),
        userId,
        username: at(world, `name ${n} "q" 👍`),
        // Two at one time and one count: the id decides.
        bestTime: 900_000 + Math.floor(n / 2) + 0.5,
        totalKills: 900_000 + n,
        totalXP: 900_000 - n,
        totalGold: 900_000 + (n % 3),
        totalTimeSurvived: 900_000 + n / 3,
        gamesPlayed: n,
      })),
    );
    await insert(
      db,
      'altair_coop_profile',
      members.map((userId, n) => ({
        id: at(world, `c${n}`),
        userId,
        totalCoopRuns: 800 + n,
        totalCoopWins: [500, 500, 0, 499][n],
        totalRevivesGiven: [0, 700, 700, 1][n],
        totalRevivesReceived: n,
        totalCoopKills: 10 * n,
        updatedAt: day(1),
      })),
    );
    const results = [
      {
        status: 'victory',
        gameTime: 12.5,
        kills: 3,
        level: 2,
        bossesDefeated: ['a'],
      },
      { status: 'dead', gameTime: 0, kills: 0, level: 0 },
      { status: 'victory', gameTime: -1, kills: 3, level: 2 },
      null,
    ];
    const statuses = [
      'verified',
      'rejected',
      'unverified',
      'submitted',
      'open',
      'expired',
      'abandoned',
    ];
    await insert(
      db,
      'altair_solo_run',
      Array.from({ length: 28 }, (_, n) => ({
        id: at(world, `run${String(n).padStart(2, '0')}`),
        userId: ids.member,
        seed: n,
        classId: 'knight',
        doubleTime: n % 2 === 0,
        loadout: { heat: n % 5 },
        status: statuses[n % 7],
        issuedAt: day(1 + Math.floor(n / 2)),
        expiresAt: day(40),
        result: results[n % 4],
        rejectReason: [null, 'timeout: secret detail', 'nonsense', ' error : x'][n % 4],
        coinsCredited: n,
        firstClearBonus: n % 3,
      })),
    );
    await insert(db, 'altair_meta_progress', [
      {
        id: at(world, 'meta'),
        userId: ids.member,
        coins: 120,
        upgrades: { b: 1, a: 2, '10': 3 },
        bestTimeSurvived: 100.25,
        updatedAt: day(1),
      },
    ]);
    await insert(
      db,
      'altair_match',
      Array.from({ length: 23 }, (_, n) => ({
        id: at(world, `m${String(n).padStart(2, '0')}`),
        lobbyId: 'lobby',
        playerCount: 3,
        victory: n % 2 === 0,
        durationMs: n % 3 ? n * 1000 : null,
        sharedKills: n,
        bossesDefeated: n % 4 ? ['a', 'b'] : null,
      })),
    );
    await insert(
      db,
      'altair_match_player',
      Array.from({ length: 23 }, (_, n) =>
        [ids.member, ids.other, ids.banned].map((userId, slot) => ({
          id: at(world, `mp${String(n).padStart(2, '0')}-${slot}`),
          matchId: at(world, `m${String(n).padStart(2, '0')}`),
          userId,
          userName: 'copied',
          classId: n % 3 ? 'knight' : 'ranger',
          slot,
          timeSurvived: n + 0.5,
          createdAt: day(1 + Math.floor(n / 2)),
        })),
      ).flat(),
    );
    return {};
  },
  cases: [
    {
      endpoint: 'GET /api/altair/leaderboard',
      paths: paths('/api/altair/leaderboard', [
        '',
        'type=time',
        'type=kills',
        'type=xp',
        'type=gold',
        'type=survival',
        'type=coop-wins',
        'type=coop-revives',
        'type=nothing',
        'type=',
        'type=xp&type=kills',
      ]),
    },
    {
      endpoint: 'GET /api/altair/heat',
      paths: ['/api/altair/heat'],
    },
    {
      endpoint: 'GET /api/altair/coop-place',
      paths: paths('/api/altair/coop-place', [
        'type=coop-wins',
        'type=coop-revives',
        'type=time',
        '',
      ]),
    },
    {
      endpoint: 'GET /api/altair/runs',
      paths: (world) => {
        const cursor = (ms: number, id: string) => Buffer.from(`${ms}.${id}`).toString('base64url');
        return paths('/api/altair/runs', [
          'kind=solo',
          'kind=coop',
          'kind=x',
          '',
          'kind=solo&cursor=',
          `kind=solo&cursor=${'a'.repeat(201)}`,
          `kind=solo&cursor=${cursor(Date.parse(day(8)), at(world, 'run15'))}`,
          `kind=coop&cursor=${cursor(Date.parse(day(8)), at(world, 'mp15-0'))}`,
          `kind=solo&cursor=${Buffer.from('nodot').toString('base64url')}`,
          `kind=coop&cursor=${cursor(1.5, 'x')}`,
        ]);
      },
    },
    {
      endpoint: 'GET /api/altair/run/status',
      paths: (world) =>
        paths('/api/altair/run/status', [
          `runId=${at(world, 'run00')}`,
          `runId=${at(world, 'run01')}`,
          'runId=nobody-at-all',
          'runId=short',
          `runId=${'x'.repeat(65)}`,
          '',
        ]),
    },
    { endpoint: 'GET /api/altair/meta', paths: ['/api/altair/meta'] },
  ],
};
