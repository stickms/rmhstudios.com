import type { Domain } from './cases';
import { insert } from './insert';

export const vega: Domain = {
  name: 'vega',
  async seed({ db, ids }) {
    await insert(
      db,
      'VegaPlayer',
      [ids.member, ids.other, ids.admin, ids.banned, null].map((userId, n) => ({
        id: `${ids.member}-vega-${n}`,
        userId,
        username: `${ids.member}-vega name ${n}`,
        highestLevel: 7_000_000 + Math.floor(n / 2),
        highestLoop: n % 2,
        updatedAt: new Date(Date.UTC(2026, 0, n + 1)).toISOString(),
      })),
    );
    return {};
  },
  cases: [{ endpoint: 'GET /api/vega/leaderboard', paths: ['/api/vega/leaderboard'] }],
};
