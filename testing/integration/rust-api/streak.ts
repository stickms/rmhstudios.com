import type { Domain } from './cases';
import { insert } from './insert';

const day = (ago: number) => new Date(Date.now() - ago * 86_400_000);

export const streak: Domain = {
  name: 'streak',
  async seed({ db, ids }) {
    // One who checked in two days ago and can bridge it, one whose streak is over.
    for (const [userId, ago, freezeTokens] of [
      [ids.member, 2, 1],
      [ids.other, 3, 0],
      [ids.admin, 0, 0],
    ] as const)
      await insert(db, 'streak', [
        {
          userId,
          kind: 'daily',
          current: 9,
          longest: 30,
          totalDays: 50,
          freezeTokens,
          lastDay: day(ago).toISOString().slice(0, 10),
          updatedAt: day(ago).toISOString(),
        },
      ]);
    await insert(
      db,
      'coin_transaction',
      [401, 30, 3, 2].map((ago, n) => ({
        id: `${ids.member}-streak-${n}`,
        recipientId: ids.member,
        amount: 5 + n,
        type: 'REWARD',
        entityType: 'streak',
        createdAt: day(ago).toISOString(),
      })),
    );
    return {};
  },
  cases: [{ endpoint: 'GET /api/streak', paths: ['/api/streak'] }],
};
