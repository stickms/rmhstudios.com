import type { Domain } from './cases';
import { insert } from './insert';

export const cursedLogic: Domain = {
  name: 'cursed-logic',
  async seed({ db, ids }) {
    const metas = [
      { sector: 3.5, victory: 1, pacts: 9, more: 1 },
      { sector: '2', victory: 0.4 },
      {},
      { sector: -1 },
    ];
    await insert(
      db,
      'game_stat',
      [ids.member, ids.other, ids.admin, ids.banned].map((userId, n) => ({
        gameId: 'cursed-logic',
        userId,
        username: n === 2 ? null : `cursed é ${n}`,
        score: n === 1 ? 800 : 800 - (n >> 1),
        progress: n,
        meta: metas[n],
        updatedAt: `2026-02-0${n + 1}T00:00:00.000Z`,
      })),
    );
    return {};
  },
  cases: [
    {
      endpoint: 'GET /api/cursed-logic/leaderboard',
      paths: ['/api/cursed-logic/leaderboard'],
      fresh: true,
    },
  ],
};
