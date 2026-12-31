/** An admin's coins: adding, taking, the same attempt again, and undoing. */
import Redis from 'ioredis';
import type { Domain, World } from './cases';
import { insert } from './insert';
import { people } from './rows';

const id = ({ ids }: World, name: string) => `${ids.member}-acn-${name}`;
const day = (n: number) => new Date(Date.UTC(2026, 1, n)).toISOString();
const redis = process.env.REDIS_URL ? new Redis(process.env.REDIS_URL, { lazyConnect: true }) : null;
const WHO = ['rich', 'poor', 'gone', 'bare'];
const all = (world: World) => WHO.map((name) => id(world, name));

async function purse(world: World) {
  const { db, ids } = world;
  const users = all(world);
  await db.query('delete from notification where "userId" = any($1)', [users]);
  await db.query('delete from coin_adjustment where "userId" = any($1)', [users]);
  await db.query('delete from coin_transaction where "senderId" = any($1) or "recipientId" = any($1)', [users]);
  await db.query('delete from admin_audit_log where "targetId" = any($1)', [users]);
  await db.query('delete from user_profile where "userId" = any($1)', [users]);
  await db.query('update "user" set "banReason" = \'account_deleted\' where id = $1', [id(world, 'gone')]);
  await insert(db, 'user_profile', [
    { id: id(world, 'p-rich'), userId: id(world, 'rich'), coins: 500, updatedAt: day(1) },
    { id: id(world, 'p-poor'), userId: id(world, 'poor'), coins: 3, updatedAt: day(1) },
  ]);
  const transaction = (name: string, key: string, more: Record<string, unknown>) => ({
    id: id(world, `t-${name}`),
    amount: 50,
    type: 'ADMIN',
    idempotencyKey: key,
    createdAt: day(1),
    ...more,
  });
  await insert(db, 'coin_transaction', [
    transaction('done', 'coin-adjustment:usedkey-0001', { recipientId: id(world, 'rich') }),
    transaction('spent', 'coin-adjustment:usedkey-0002', { recipientId: id(world, 'poor') }),
    transaction('orphan', 'coin-adjustment:usedkey-0003', { recipientId: id(world, 'rich') }),
  ]);
  const adjustment = (name: string, more: Record<string, unknown>) => ({
    id: id(world, `a-${name}`),
    adminId: ids.admin,
    delta: 50,
    reason: 'goodwill',
    createdAt: day(1),
    ...more,
  });
  await insert(db, 'coin_adjustment', [
    adjustment('done', { userId: id(world, 'rich'), transactionId: id(world, 't-done') }),
    adjustment('spent', { userId: id(world, 'poor'), transactionId: id(world, 't-spent') }),
    adjustment('undone', { userId: id(world, 'rich'), transactionId: 'none-1', reversedById: 'x' }),
    adjustment('undo', {
      userId: id(world, 'rich'),
      transactionId: 'none-2',
      reversesId: 'y',
      reason: 'reversal',
      delta: -50,
    }),
    adjustment('debit', { userId: id(world, 'poor'), transactionId: 'none-3', delta: -7, adminId: null }),
  ]);
  for (const user of users) {
    const key = `unread:notif:${user}`;
    await redis?.del(key);
  }
}

const rows = (world: World) => [
  { text: 'select "userId", coins from user_profile where "userId" = any($1) order by 1', values: [all(world)] },
  {
    text: `select "senderId", "recipientId", amount, type, note, "entityType", "idempotencyKey" from coin_transaction
      where "senderId" = any($1) or "recipientId" = any($1) order by "idempotencyKey"`,
    values: [all(world)],
  },
  {
    text: `select "userId", "adminId", delta, reason, note, "reversedById" is null as standing, "reversesId"
      from coin_adjustment where "userId" = any($1) order by "userId", delta, reason, "reversesId"`,
    values: [all(world)],
  },
  {
    text: `select "userId", type, "entityType", preview, "previewKey", link from notification where "userId" = any($1)
      order by "userId", preview`,
    values: [all(world)],
  },
  {
    text: `select "adminId", action, "targetType", "targetId", regexp_replace(detail, 'adjustment [^)]*', 'adjustment') as detail
      from admin_audit_log where "targetId" = any($1) order by action, "targetId", detail`,
    values: [all(world)],
  },
];

const add = { direction: 'add', amount: 1500, reason: 'goodwill', key: 'newkey-00001' };

export const adminCoins: Domain = {
  name: 'admin-coins',
  async seed(world) {
    await people(
      world.db,
      WHO.map((name) => ({ id: id(world, name), name: `Coin ${name}`, email: `${id(world, name)}@example.test` })),
    );
    return {};
  },
  cases: [
    {
      endpoint: 'POST /api/admin/users/$id/coins',
      paths: (world) =>
        [...WHO.map((name) => id(world, name)), 'nobody', 'deleted-user', 'x'.repeat(65)].map(
          (user) => `/api/admin/users/${user}/coins`,
        ),
      bodies: [
        add,
        { ...add, direction: 'remove', amount: 4, reason: 'exploit_clawback', note: ' é ' },
        { ...add, direction: 'remove', amount: 100000 },
        { ...add, amount: 100001 },
        { ...add, amount: 100001, confirmAmount: 100001 },
        { ...add, reason: 'correction' },
        { ...add, reason: 'correction', note: '   ' },
        { ...add, amount: 0 },
        { ...add, amount: 1.5 },
        { ...add, key: 'short' },
        { ...add, amount: 50, key: 'usedkey-0001' },
        { ...add, amount: 51, key: 'usedkey-0001' },
        { ...add, amount: 50, key: 'usedkey-0003' },
        {},
      ],
      before: purse,
      rows,
      unstable: ['adjustment.id', 'createdAt', 'id'],
    },
    {
      endpoint: 'POST /api/admin/users/$id/coins/$adjustmentId/reverse',
      paths: (world) =>
        [
          ['rich', 'done'],
          ['poor', 'spent'],
          ['poor', 'debit'],
          ['rich', 'undone'],
          ['rich', 'undo'],
          ['poor', 'done'],
          ['gone', 'done'],
          ['rich', 'nothing'],
        ].map(([who, name]) => `/api/admin/users/${id(world, who!)}/coins/${id(world, `a-${name}`)}/reverse`),
      before: purse,
      rows,
      unstable: ['createdAt', 'id'],
    },
  ],
};
