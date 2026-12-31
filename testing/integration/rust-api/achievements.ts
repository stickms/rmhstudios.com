import type { Case, Domain, World } from './cases';
import { insert } from './insert';

/** The reader's tracked rows, as they are before each write. */
const reset = async ({ db, ids }: World) => {
  const everyone = Object.values(ids);
  await db.query('delete from achievement_track where "userId" = any($1)', [everyone]);
  await insert(
    db,
    'achievement_track',
    ['social.first_post', 'social.posts_10'].map((achievementId, n) => ({
      userId: ids.member,
      achievementId,
      createdAt: `2026-01-0${n + 1}T00:00:00.000Z`,
    })),
  );
  // Five already, for the cap.
  await insert(
    db,
    'achievement_track',
    [1, 2, 3, 4, 5].map((n) => ({
      userId: ids.other,
      achievementId: `held-${n}`,
      createdAt: `2026-01-0${n}T00:00:00.000Z`,
    })),
  );
};

const tracked = ({ ids }: World) => [
  {
    text: 'select "userId", "achievementId", "notifiedPct" from achievement_track where "userId" = any($1) order by 1, 2',
    values: [Object.values(ids)],
  },
];

const write = (method: string): Case => ({
  endpoint: `${method} /api/achievements/tracked/$achievementId`,
  paths: [
    'social.first_post',
    'social.posts_10',
    'social.posts_100',
    'special.night_owl',
    'nothing',
    'held-1',
    'x'.repeat(70),
  ]
    .map((id) => `/api/achievements/tracked/${id}`)
    .concat('/api/achievements/tracked/%F0%9F%91%8D'),
  before: reset,
  rows: tracked,
});

export const achievements: Domain = {
  name: 'achievements',
  async seed({ db, ids }) {
    // One secret, which the reader has not found.
    await insert(db, 'achievement_rarity', [
      { achievementId: 'social.first_post', holders: 4, pct: 0.5 },
      { achievementId: 'social.posts_10', holders: 1, pct: 0.004 },
      { achievementId: 'social.posts_100', holders: 0, pct: 0 },
    ]);
    await insert(db, 'user_achievement', [
      {
        id: `${ids.member}-ach-1`,
        userId: ids.member,
        achievementId: 'social.posts_10',
        progress: 1,
        unlockedAt: '2026-02-01T00:00:00.000Z',
        updatedAt: '2026-02-01T00:00:00.000Z',
      },
      {
        id: `${ids.other}-ach-1`,
        userId: ids.other,
        achievementId: 'social.first_post',
        progress: 999999,
        unlockedAt: '2026-02-02T00:00:00.000Z',
        updatedAt: '2026-02-02T00:00:00.000Z',
      },
      {
        id: `${ids.other}-ach-2`,
        userId: ids.other,
        achievementId: 'special.night_owl',
        progress: 1,
        unlockedAt: '2026-02-03T00:00:00.000Z',
        updatedAt: '2026-02-03T00:00:00.000Z',
      },
    ]);
    return {};
  },
  cases: [
    {
      endpoint: 'GET /api/achievements/compare',
      paths: ({ ids }) =>
        [
          '',
          `with=${ids.other}`,
          `with=${ids.member}`,
          `with=${ids.admin}`,
          `with=${ids.banned}`,
          `with=%20${ids.other}%20`,
          `with=${ids.member}&with=${ids.other}`,
          'with=nobody',
          'with=',
          'with=a%20b',
          `with=${'x'.repeat(64)}`,
          `with=${'x'.repeat(65)}`,
        ].map((query) => `/api/achievements/compare?${query}`),
    },
    {
      endpoint: 'GET /api/achievements/tracked',
      paths: ['/api/achievements/tracked'],
      before: reset,
    },
    write('PUT'),
    write('DELETE'),
  ],
};
