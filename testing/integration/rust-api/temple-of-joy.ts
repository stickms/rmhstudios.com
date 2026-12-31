import type { Domain, World } from './cases';
import { insert } from './insert';

const save = {
  lifetimeJoy: 1.5e120,
  playtime: 7300.5,
  b: [1, '👍'],
  '2': null,
};

async function restore(world: World) {
  const { db, ids } = world;
  await db.query('delete from temple_of_joy_save where "userId" = any($1)', [Object.values(ids)]);
  await insert(
    db,
    'temple_of_joy_save',
    [
      [ids.member, save],
      [ids.other, { lifetimeJoy: 5, playtime: 3599 }],
    ].map(([userId, saveData]) => ({
      id: `${userId}-toj`,
      userId,
      saveData,
      updatedAt: new Date(Date.UTC(2026, 0, 1)).toISOString(),
    })),
  );
}

const rows = ({ ids }: World) => [
  {
    text: 'select "userId", "saveData" from temple_of_joy_save where "userId" = any($1) order by "userId"',
    values: [Object.values(ids)],
  },
];

export const templeOfJoy: Domain = {
  name: 'temple-of-joy',
  async seed(world) {
    await restore(world);
    return {};
  },
  cases: [
    {
      endpoint: 'GET /api/temple-of-joy/save',
      paths: ['/api/temple-of-joy/save'],
      before: restore,
    },
    {
      endpoint: 'GET /api/temple-of-joy/efficiency',
      paths: ['/api/temple-of-joy/efficiency'],
      before: restore,
    },
    {
      endpoint: 'POST /api/temple-of-joy/save',
      paths: ['/api/temple-of-joy/save'],
      before: restore,
      rows,
      bodies: [
        { saveData: save },
        { saveData: [] },
        { saveData: {} },
        { saveData: 5 },
        { saveData: 'x' },
        { saveData: null },
        {},
        '[1]',
        'not json',
        { saveData: { text: 'é'.repeat(499_980) } },
        { saveData: { text: 'é'.repeat(500_000) } },
      ],
    },
    {
      endpoint: 'DELETE /api/temple-of-joy/save',
      paths: ['/api/temple-of-joy/save'],
      before: restore,
      rows,
    },
  ],
};
