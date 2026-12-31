import type { Domain } from './cases';
import { insert } from './insert';
import { currentSeasonId } from '@/lib/battlepass/season';

export const battlepass: Domain = {
  name: 'battlepass',
  async seed({ db, ids }) {
    await insert(db, 'user_season_progress', [
      {
        id: 'bp-member',
        userId: ids.member,
        seasonId: currentSeasonId(),
        seasonXp: 1234,
        premium: true,
        claimedFree: [1, 2],
        claimedPaid: [],
        updatedAt: '2026-01-01T00:00:00.000Z',
      },
    ]);
    return {};
  },
  cases: [
    {
      endpoint: 'GET /api/battlepass',
      paths: ['/api/battlepass'],
      fresh: true,
    },
  ],
};
