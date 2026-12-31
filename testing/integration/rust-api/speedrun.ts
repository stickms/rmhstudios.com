import type { Domain, World } from './cases';
import { insert } from './insert';

const at = ({ ids }: World, name: string | number) => `${ids.member}-sr-${name}`;
const day = (n: number) => new Date(Date.UTC(2026, 0, n)).toISOString();
const paths = (path: string, queries: string[]) => queries.map((query) => `${path}?${query}`);

export const speedrun: Domain = {
  name: 'speedrun',
  async seed(world) {
    const { db, ids } = world;
    const members = [ids.member, ids.other, ids.admin, ids.banned];
    // Boards of a slug of this run's own, in two versions, and a closed one that ranks by score.
    const slug = ids.member.slice(-12).toLowerCase();
    await insert(
      db,
      'speedrun_category',
      [
        ['lights-out', '1', 'time', true],
        ['lights-out', '2', 'time', true],
        ['slice-it', '1', 'score', false],
        ['gone', '1', 'odd', true],
      ].map(([game, version, metric, active], n) => ({
        id: at(world, `cat${n}`),
        game,
        slug,
        version,
        metric,
        active,
        name: `Board "${n}"`,
        rules: 'Rules & 👍',
      })),
    );
    const replays = Array.from({ length: 30 }, (_, n) => ({
      id: at(world, `replay${n}`),
      userId: members[n % 4],
      game: 'lights-out',
      version: '1',
      score: n % 3 ? n : null,
      durationMs: 1000 + n,
      data: {},
      sizeBytes: 2,
      createdAt: day(1 + Math.floor(n / 2)),
    }));
    await insert(db, 'game_replay', replays);
    await insert(
      db,
      'speedrun_entry',
      Array.from({ length: 24 }, (_, n) => {
        const status = ['verified', 'verified', 'pending', 'rejected'][Math.floor(n / 4) % 4];
        return {
          id: at(world, `entry${String(n).padStart(2, '0')}`),
          categoryId: at(world, `cat${n % 3}`),
          userId: members[n % 4],
          replayId: at(world, `replay${n}`),
          timeMs: 5000 - Math.floor(n / 2),
          score: n % 5 ? n % 7 : null,
          status,
          rejectReason: n % 2 ? `why ${n}` : null,
          verifiedAt: status === 'verified' ? day(3) : null,
          reviewedById: n % 3 ? ids.admin : null,
          reviewedAt: n % 3 ? day(2 + n) : null,
          createdAt: day(1 + n),
        };
      }),
    );
    return { speedrunSlug: slug };
  },
  cases: [
    {
      endpoint: 'GET /api/speedrun/categories',
      paths: paths('/api/speedrun/categories', [
        '',
        'game=lights-out',
        'game=slice-it',
        'game=slice-it&includeInactive=1',
        'includeInactive=0',
        'includeInactive=x',
        'game=nothing',
        'game=',
        `game=${'x'.repeat(33)}`,
      ]),
    },
    {
      endpoint: 'GET /api/speedrun/leaderboard',
      paths: ({ seeded }) => {
        const slug = seeded.speedrunSlug;
        return paths('/api/speedrun/leaderboard', [
          `game=lights-out&slug=${slug}`,
          `game=lights-out&slug=${slug}&version=1`,
          `game=lights-out&slug=${slug}&version=9`,
          `game=slice-it&slug=${slug}`,
          `game=lights-out&slug=${slug}&limit=1`,
          `game=lights-out&slug=${slug}&limit=201`,
          `game=lights-out&slug=nothing`,
          `game=lights-out`,
          '',
        ]);
      },
    },
    {
      endpoint: 'GET /api/speedrun/replays',
      paths: paths('/api/speedrun/replays', [
        'game=lights-out',
        'game=lights-out&limit=2',
        'game=lights-out&limit=0',
        'game=nothing',
        '',
      ]),
    },
    { endpoint: 'GET /api/speedrun/runs', paths: ['/api/speedrun/runs'] },
    {
      endpoint: 'GET /api/speedrun/queue',
      paths: paths('/api/speedrun/queue', ['view=pending', 'view=decided', 'view=x', '']),
    },
    {
      endpoint: 'GET /api/speedrun/verify',
      paths: paths('/api/speedrun/verify', ['', 'limit=2', 'limit=0', 'limit=201', 'limit=x']),
    },
  ],
};
