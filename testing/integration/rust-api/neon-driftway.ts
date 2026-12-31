import type { Domain } from './cases';
import { insert } from './insert';

export const neonDriftway: Domain = {
  name: 'neon-driftway',
  async seed({ db, ids }) {
    await insert(
      db,
      'NeonDriftwayPlayer',
      [ids.member, ids.other, ids.banned, null].map((userId, n) => ({
        id: `${ids.member}-ndw${n}`,
        username: `${ids.member}-ndw é ${n}`,
        userId,
        highScore: 9000 - n,
      })),
    );
    return {};
  },
  cases: [
    {
      endpoint: 'GET /api/neon-driftway/leaderboard',
      paths: ['/api/neon-driftway/leaderboard'],
      fresh: true,
    },
    {
      endpoint: 'GET /api/neon-driftway/livery',
      paths: ['/api/neon-driftway/livery'],
    },
    {
      endpoint: 'PUT /api/neon-driftway/livery',
      paths: ['/api/neon-driftway/livery'],
      bodies: [
        { code: 'ND1-00c8ff-ffffff-ff3366-4' },
        { code: 'ND1-00C8FF-ffffff-ff3366-4' },
        { code: 'ND1-00c8ff-ffffff-ff3366-5' },
        { code: 1 },
        {},
      ],
      before: async ({ db }) => {
        await db.query('delete from ndw_livery');
      },
      rows: () => [{ text: 'select "userId", code from ndw_livery order by 1' }],
    },
  ],
};
