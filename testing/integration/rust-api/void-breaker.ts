import type { Domain } from './cases';
import { insert } from './insert';

export const voidBreaker: Domain = {
  name: 'void-breaker',
  async seed({ db, ids }) {
    await insert(
      db,
      'VoidBreakerPlayer',
      [ids.member, ids.other, ids.admin, ids.banned, null].map((userId, n) => ({
        id: `${ids.member}-void-${n}`,
        userId,
        username: `${ids.member}-void name ${n}`,
        highScore: 7_000_000 + Math.floor(n / 2),
      })),
    );
    return {};
  },
  cases: [
    {
      endpoint: 'GET /api/void-breaker/leaderboard',
      paths: ['/api/void-breaker/leaderboard'],
    },
  ],
};
