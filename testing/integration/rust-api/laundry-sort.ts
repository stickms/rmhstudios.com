import type { Domain, World } from './cases';
import { insert } from './insert';

const at = ({ ids }: World, name: string | number) => `${ids.member}-ls-${name}`;

export const laundrySort: Domain = {
  name: 'laundry-sort',
  async seed(world) {
    const { db, ids } = world;
    await insert(
      db,
      'LaundryPlayer',
      [ids.member, ids.other, ids.admin, ids.banned, null, null].map((userId, n) => ({
        id: at(world, n),
        userId,
        username: at(world, `name ${n}`),
        highScore: n === 5 ? 0 : 8_000_000 + Math.floor(n / 2),
        versusPlayed: n % 3,
        versusWins: n % 3,
        versusBest: n % 2,
        bestCombo: n,
        totalSorted: n * 7,
      })),
    );
    return {};
  },
  cases: [
    {
      endpoint: 'GET /api/laundry-sort/leaderboard',
      paths: [
        '',
        'mode=solo',
        'mode=versus',
        'limit=1',
        'limit=50',
        'limit=%202',
        'limit=0',
        'limit=51',
        'limit=1.5',
        'limit=',
        'limit=x',
        'mode=',
        'mode=x',
        'limit=2&limit=x',
      ].map((query) => `/api/laundry-sort/leaderboard?${query}`),
    },
  ],
};
