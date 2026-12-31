import type { Domain, World } from './cases';
import { insert } from './insert';

const lists = async ({ db, ids }: World) => {
  const everyone = Object.values(ids);
  await db.query('delete from marathon_list where "userId" = any($1)', [everyone]);
  const list = (name: string, userId: string, day: number) => ({
    id: `ml-${name}`,
    userId,
    title: `List ${name} é "q"`,
    items: [{ title: 'One 👍', minutes: 90 }],
    deadline: '2026-03-01',
    shareId: `share-${name}`,
    createdAt: '2026-01-01T00:00:00.000Z',
    updatedAt: `2026-01-${String(day).padStart(2, '0')}T00:00:00.000Z`,
  });
  await insert(db, 'marathon_list', [
    list('mine', ids.member, 3),
    list('mine-2', ids.member, 4),
    list('theirs', ids.other, 3),
    // As many as there may be.
    ...Array.from({ length: 20 }, (_, n) => list(`full-${n}`, ids.admin, n + 1)),
  ]);
};

const tables = ({ ids }: World) => [
  {
    text: 'select "userId", title, items, deadline, length("shareId") as share from marathon_list where "userId" = any($1) order by 1, 2, 3, 4',
    values: [Object.values(ids)],
  },
];

const bodies = [
  {
    title: ' New é ',
    deadline: '2026-13-40',
    items: [{ minutes: 1, title: ' a ', extra: 1 }],
    more: true,
  },
  { title: 'x', deadline: '2026-01-01', items: [] },
  { title: 'x', deadline: '2026-1-1', items: [{ title: 'a', minutes: 1 }] },
  { title: 'x', deadline: '2026-01-01', items: [{ title: 'a', minutes: 0 }] },
  { title: 'x', deadline: '2026-01-01', items: [{ title: 'a', minutes: 1.5 }] },
  { title: ' ', deadline: '2026-01-01', items: [{ title: 'a', minutes: 1 }] },
  {
    title: 'x'.repeat(121),
    deadline: '2026-01-01',
    items: [{ title: 'a', minutes: 1 }],
  },
  {
    title: 'x',
    deadline: '2026-01-01',
    items: Array.from({ length: 151 }, () => ({ title: 'a', minutes: 1 })),
  },
  {},
];

const at = ['mine', 'theirs', 'nothing'].map((name) => `/api/marathon-lists/ml-${name}`);

export const marathonLists: Domain = {
  name: 'marathon-lists',
  cases: [
    {
      endpoint: 'GET /api/marathon-lists',
      paths: ['/api/marathon-lists'],
      before: lists,
    },
    {
      endpoint: 'POST /api/marathon-lists',
      paths: ['/api/marathon-lists'],
      bodies,
      before: lists,
      rows: tables,
      // A new list's id is its own.
      unstable: ['id'],
    },
    {
      endpoint: 'PUT /api/marathon-lists/$id',
      paths: at,
      bodies,
      before: lists,
      rows: tables,
    },
    {
      endpoint: 'DELETE /api/marathon-lists/$id',
      paths: at,
      before: lists,
      rows: tables,
    },
    {
      endpoint: 'GET /api/marathon-lists/shared/$shareId',
      paths: ['mine', 'theirs', 'nothing'].map(
        (name) => `/api/marathon-lists/shared/share-${name}`,
      ),
      before: lists,
    },
  ],
};
