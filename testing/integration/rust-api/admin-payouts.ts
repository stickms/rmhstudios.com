/** The desk's decisions that move coins: redemptions, markets and wagers. */
import Redis from 'ioredis';
import type { Domain, World } from './cases';
import { insert } from './insert';
import { people } from './rows';

const id = ({ ids }: World, name: string) => `${ids.member}-apy-${name}`;
const day = (n: number) => new Date(Date.UTC(2026, 1, n)).toISOString();
const redis = process.env.REDIS_URL ? new Redis(process.env.REDIS_URL, { lazyConnect: true }) : null;
const WHO = ['maker', 'one', 'two', 'poor'];
const all = (world: World) => WHO.map((name) => id(world, name));
const mine = (world: World) => `${id(world, '')}%`;

async function coins(world: World) {
  const { db } = world;
  const users = all(world);
  await db.query('delete from notification where "userId" = any($1)', [users]);
  await db.query('delete from coin_transaction where "senderId" = any($1) or "recipientId" = any($1)', [users]);
  await db.query('delete from admin_audit_log where "targetId" like $1', [mine(world)]);
  await db.query('delete from redemption_request where id like $1', [mine(world)]);
  await db.query('delete from prediction_position where id like $1', [mine(world)]);
  await db.query('delete from prediction where id like $1', [mine(world)]);
  await db.query('delete from wager_match where id like $1', [mine(world)]);
  await db.query('delete from gift_membership where "userId" = any($1)', [users]);
  await db.query('delete from user_profile where "userId" = any($1)', [users]);
  for (const user of users) {
    for (const key of [`unread:notif:${user}`, `entitlements:tier:${user}`]) {
      await redis?.del(key);
      await redis?.publish('cache:invalidate', JSON.stringify({ type: 'key', key, origin: 'test' }));
    }
  }
  await insert(
    db,
    'user_profile',
    ['maker', 'one', 'two'].map((name) => ({
      id: id(world, `p-${name}`),
      userId: id(world, name),
      coins: 100,
      updatedAt: day(1),
    })),
  );
  await insert(db, 'coin_transaction', [
    { id: id(world, 'earned'), recipientId: id(world, 'maker'), amount: 5000, type: 'TIP', createdAt: day(1) },
    {
      id: id(world, 'sold'),
      recipientId: id(world, 'maker'),
      amount: 500,
      type: 'PURCHASE',
      entityType: 'build',
      createdAt: day(1),
    },
  ]);
}

async function redemptions(world: World) {
  await coins(world);
  const request = (name: string, more: Record<string, unknown> = {}) => ({
    id: id(world, name),
    userId: id(world, 'maker'),
    kind: 'PAYOUT',
    amountCoins: 1000,
    status: 'PENDING',
    createdAt: day(1),
    ...more,
  });
  await insert(world.db, 'redemption_request', [
    request('pending', { reviewNote: 'kept é', externalRef: 'old' }),
    request('credit', { kind: 'SUB_CREDIT', tierGranted: 'pro', monthsGranted: 2 }),
    request('approved', { status: 'APPROVED' }),
    request('done', { status: 'FULFILLED' }),
    request('over', { userId: id(world, 'poor') }),
  ]);
}

async function markets(world: World) {
  await coins(world);
  const market = (name: string, status: string) => ({
    id: id(world, name),
    title: `Will ${name}?`,
    creatorId: id(world, 'maker'),
    status,
    createdAt: day(1),
    updatedAt: day(1),
  });
  await insert(world.db, 'prediction', [
    market('waiting', 'PENDING'),
    market('open', 'OPEN'),
    market('closed', 'RESOLVED_NO'),
    market('denied', 'DENIED'),
  ]);
  await insert(
    world.db,
    'prediction_position',
    [
      ['one', 12.5, 0],
      ['two', 0.4, 7.6],
      ['poor', 3, 3],
    ].map(([who, yesShares, noShares]) => ({
      id: id(world, `pos-${who}`),
      predictionId: id(world, 'open'),
      userId: id(world, who as string),
      yesShares,
      noShares,
      updatedAt: day(1),
    })),
  );
}

async function wagers(world: World) {
  await coins(world);
  const match = (name: string, status: string, more: Record<string, unknown> = {}) => ({
    id: id(world, name),
    gameId: 'chess',
    challengerId: id(world, 'one'),
    opponentId: id(world, 'two'),
    stakeCoins: 50,
    potCoins: 100,
    rakeBps: 500,
    status,
    expiresAt: '2099-01-01T00:00:00Z',
    createdAt: day(1),
    updatedAt: day(1),
    ...more,
  });
  await insert(world.db, 'wager_match', [
    match('open', 'OPEN', { potCoins: 50 }),
    match('live', 'LIVE'),
    match('disputed', 'DISPUTED'),
    match('settled', 'SETTLED', { potCoins: 0 }),
    match('cancelled', 'CANCELLED', { potCoins: 0 }),
  ]);
}

const money = (world: World) => [
  // Node tells the member after it has answered.
  { text: 'select pg_sleep(0.08)' },
  { text: 'select "userId", coins from user_profile where "userId" = any($1) order by 1', values: [all(world)] },
  {
    text: `select "senderId", "recipientId", amount, type, note, "entityType", "entityId", "idempotencyKey"
      from coin_transaction where "senderId" = any($1) or "recipientId" = any($1) order by "recipientId", amount, note`,
    values: [all(world)],
  },
  {
    text: `select "userId", type, "entityType", "entityId", preview, "previewKey", link from notification
      where "userId" = any($1) order by "userId", preview`,
    values: [all(world)],
  },
  {
    text: `select "adminId", action, "targetType", "targetId", detail from admin_audit_log where "targetId" like $1
      order by action, "targetId"`,
    values: [mine(world)],
  },
];

export const adminPayouts: Domain = {
  name: 'admin-payouts',
  async seed(world) {
    await people(
      world.db,
      WHO.map((name) => ({ id: id(world, name), name: `Pay ${name}`, email: `${id(world, name)}@example.test` })),
    );
    return {};
  },
  cases: [
    {
      endpoint: 'POST /api/admin/redemptions/$id',
      paths: (world) =>
        ['pending', 'credit', 'approved', 'done', 'over', 'nothing'].map(
          (name) => `/api/admin/redemptions/${id(world, name)}`,
        ),
      bodies: [
        { action: 'approve' },
        { action: 'reject', note: 'no é' },
        { action: 'fulfill', externalRef: 'ref-1' },
        { action: 'x' },
        { action: 'approve', note: 'x'.repeat(501) },
      ],
      // Each reader is asked everything; the others are refused as at every desk endpoint.
      readers: ['nobody', 'member', 'admin'],
      before: redemptions,
      rows: (world) => [
        ...money(world),
        {
          text: `select id, status, "reviewedById", "reviewNote", "externalRef", "reviewedAt" is null as unread,
            "fulfilledAt" is null as unmet from redemption_request where id like $1 order by id`,
          values: [mine(world)],
        },
        {
          text: 'select "userId", tier from gift_membership where "userId" = any($1) order by 1',
          values: [all(world)],
        },
      ],
    },
    {
      endpoint: 'POST /api/admin/predictions/$id/moderate',
      paths: (world) =>
        ['waiting', 'open', 'nothing'].map((name) => `/api/admin/predictions/${id(world, name)}/moderate`),
      bodies: [{ action: 'approve' }, { action: 'deny' }, { action: 'x' }, {}],
      before: markets,
      rows: (world) => [
        ...money(world),
        { text: 'select id, status from prediction where id like $1 order by id', values: [mine(world)] },
      ],
    },
    {
      endpoint: 'POST /api/admin/predictions/$id/resolve',
      paths: (world) =>
        ['waiting', 'open', 'closed', 'denied', 'nothing'].map(
          (name) => `/api/admin/predictions/${id(world, name)}/resolve`,
        ),
      bodies: [{ outcome: 'YES' }, { outcome: 'NO' }, { outcome: 'x' }, {}],
      before: markets,
      rows: (world) => [
        ...money(world),
        {
          text: `select id, status, "resolvedAt" is null as open from prediction where id like $1 order by id`,
          values: [mine(world)],
        },
        { text: 'select id, settled from prediction_position where id like $1 order by id', values: [mine(world)] },
      ],
    },
    {
      endpoint: 'POST /api/admin/wager/$id/resolve',
      paths: (world) =>
        ['open', 'live', 'disputed', 'settled', 'cancelled', 'nothing'].map(
          (name) => `/api/admin/wager/${id(world, name)}/resolve`,
        ),
      bodies: (world) => [
        { winnerId: null },
        { winnerId: id(world, 'one'), note: 'é seen' },
        { winnerId: id(world, 'two') },
        { winnerId: id(world, 'maker') },
        { winnerId: '' },
        {},
        '',
      ],
      readers: ['nobody', 'member', 'admin'],
      before: wagers,
      rows: (world) => [
        ...money(world),
        {
          text: `select id, status, "potCoins", "winnerId", "resultSource", "adminNote", "settledAt" is null as unsettled
            from wager_match where id like $1 order by id`,
          values: [mine(world)],
        },
      ],
    },
  ],
};
