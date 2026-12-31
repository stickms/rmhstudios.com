import type { Domain, World } from './cases';
import { insert } from './insert';

const hunt = async ({ db, ids }: World) => {
  await db.query("update hunt set active = false where id <> 'hunt-1'");
  await db.query('delete from hunt_progress where "huntId" = \'hunt-1\'');
  await insert(db, 'hunt', [{ id: 'hunt-1', title: 'The é "hunt"', active: true }]);
  await insert(
    db,
    'hunt_clue',
    [1, 2].map((position) => ({
      id: `hunt-1-${position}`,
      huntId: 'hunt-1',
      position,
      clueText: `Clue ${position} 👍`,
      hint: `Hint ${position}`,
      answer: `answer ${position}`,
      hiddenPath: position === 1 ? '/news' : '/games',
    })),
  );
  // `other` is on the second clue, the admin and the banned one have finished. The member has not looked yet.
  await insert(db, 'hunt_progress', [
    { id: 'hp-other', huntId: 'hunt-1', userId: ids.other, solved: 1 },
    ...[ids.admin, ids.banned].map((userId, n) => ({
      id: `hp-${userId}`,
      huntId: 'hunt-1',
      userId,
      solved: 2,
      finishedAt: '2026-01-02T00:00:00.000Z',
      durationMs: 5000 - n,
    })),
  ]);
};

export const delightHunt: Domain = {
  name: 'hunt',
  cases: [
    {
      endpoint: 'GET /api/hunt',
      paths: ['/api/hunt'],
      before: hunt,
      rows: ({ ids }) => [
        {
          text: 'select "userId", solved, "finishedAt", "durationMs" from hunt_progress where "userId" = any($1) and "huntId" = \'hunt-1\' order by 1',
          values: [Object.values(ids)],
        },
      ],
    },
    {
      endpoint: 'GET /api/hunt/marker',
      paths: [
        'path=/news',
        'path=/games',
        'path=%20/games%20',
        'path=//games',
        'path=games',
        'path=/a%20b',
        `path=/${'x'.repeat(199)}`,
        `path=/${'x'.repeat(200)}`,
        'path=',
        '',
      ].map((query) => `/api/hunt/marker?${query}`),
      before: hunt,
    },
  ],
};
