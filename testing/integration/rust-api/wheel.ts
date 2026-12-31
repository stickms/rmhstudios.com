import type { Domain } from './cases';
import { insert } from './insert';

export const wheel: Domain = {
  name: 'wheel',
  async seed({ db, ids }) {
    await insert(db, 'daily_wheel_spin', [
      {
        id: `${ids.member}-wheel`,
        userId: ids.member,
        dateKey: new Date().toISOString().slice(0, 10),
        reward: 25,
        segment: 3,
      },
    ]);
    return {};
  },
  cases: [{ endpoint: 'GET /api/wheel', paths: ['/api/wheel'] }],
};
