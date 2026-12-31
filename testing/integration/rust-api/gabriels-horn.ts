import type { Domain, World } from './cases';
import { insert } from './insert';

const at = ({ ids }: World, name: string | number) => `${ids.member}-gh-${name}`;

export const gabrielsHorn: Domain = {
  name: 'gabriels-horn',
  async seed(world) {
    const { db, ids } = world;
    await insert(
      db,
      'GabrielsHornPlayer',
      [ids.member, ids.other, ids.admin, ids.banned, null, null].map((userId, n) => ({
        id: at(world, n),
        userId,
        username: at(world, `name ${n}`),
        gamesPlayed: n === 5 ? 0 : 1000 + (n % 2),
        wins: 900 + Math.floor(n / 2),
        bestHand: n % 2 ? n : null,
      })),
    );
    await insert(db, 'gabriels_horn_table_read', [
      {
        id: at(world, 'read'),
        userId: ids.member,
        games: 3,
        lies: 2,
        lieClaimMs: 1500,
        updatedAt: new Date(Date.UTC(2026, 0, 1)).toISOString(),
      },
    ]);
    return {};
  },
  cases: [
    {
      endpoint: 'GET /api/gabriels-horn/leaderboard',
      paths: ['', 'limit=1', 'limit=50', 'limit=0', 'limit=51', 'limit=x', 'limit=1&limit=2'].map(
        (query) => `/api/gabriels-horn/leaderboard?${query}`,
      ),
    },
    {
      endpoint: 'GET /api/gabriels-horn/table-read',
      paths: ['/api/gabriels-horn/table-read'],
    },
  ],
};
