/** Flags, blocks, the pile-on guard and the free month. */
import Redis from 'ioredis';
import type { Domain, World } from './cases';
import { insert } from './insert';

const id = ({ ids }: World, name: string) => `${ids.member}-ms-${name}`;
const day = (n: number) => new Date(Date.UTC(2026, 1, n)).toISOString();

const post = (world: World, name: string) => id(world, name).slice(-40);

async function guards(world: World) {
  const { db, ids } = world;
  const names = ['offered', 'active', 'other', 'dismissed', 'lost'];
  const posts = names.map((name) => post(world, name));
  await db.query('delete from pile_on_guard where "postId" = any($1)', [posts]);
  await db.query('delete from rmheet where id = any($1)', [posts]);
  await insert(
    db,
    'rmheet',
    names
      .filter((name) => name !== 'lost')
      .map((name) => ({
        id: post(world, name),
        userId: ids.member,
        content: 'c',
        replyControl: name === 'active' ? 'FOLLOWING' : 'EVERYONE',
        createdAt: day(1),
        updatedAt: day(1),
      })),
  );
  await insert(
    db,
    'pile_on_guard',
    names.map((name) => ({
      postId: post(world, name),
      authorId: name === 'other' ? ids.other : ids.member,
      status: name === 'active' ? 'ACTIVE' : name === 'dismissed' ? 'DISMISSED' : 'OFFERED',
      previousControl: 'EVERYONE',
      expiresAt: name === 'active' ? '2027-01-01T00:00:00Z' : null,
    })),
  );
}

const redis = process.env.REDIS_URL ? new Redis(process.env.REDIS_URL, { lazyConnect: true }) : null;

/** The rows go behind the servers' backs, so what either keeps of the reader's plan goes too. */
async function unclaimed(world: World) {
  const { db, ids } = world;
  await db.query('delete from promo_claim where "userId" = any($1)', [Object.values(ids)]);
  await db.query('delete from gift_membership where "userId" = any($1)', [Object.values(ids)]);
  for (const member of Object.values(ids)) {
    const key = `entitlements:tier:${member}`;
    await redis?.del(key);
    await redis?.publish('cache:invalidate', JSON.stringify({ type: 'key', key, origin: 'test' }));
  }
  await new Promise((done) => setTimeout(done, 15));
}

export const memberSafety: Domain = {
  name: 'member-safety',
  async seed(world) {
    const { db, ids } = world;
    await insert(
      db,
      'feature_flag',
      [
        { key: `ms-off-${ids.member}`, enabled: false },
        { key: `ms-full-${ids.member}`, enabled: true, rolloutPercent: 100 },
        { key: `ms-half-${ids.member}`, enabled: true, rolloutPercent: 50 },
        {
          key: `ms-allow-${ids.member}`,
          enabled: true,
          rolloutPercent: 0,
          allowUserIds: [ids.member],
          denyUserIds: [ids.other],
        },
        { key: `ms-deny-${ids.member}`, enabled: true, rolloutPercent: 100, denyUserIds: [ids.member] },
      ].map((flag) => ({ updatedAt: day(1), ...flag })),
    );
    await insert(db, 'user_block', [
      { id: id(world, 'b1'), blockerId: ids.member, blockedId: ids.banned, createdAt: day(1) },
      { id: id(world, 'b2'), blockerId: ids.member, blockedId: ids.other, createdAt: day(2) },
    ]);
    await guards(world);
    await db.query('delete from user_block where id like $1', [`${id(world, '')}%`]);
    return {};
  },
  cases: [
    { endpoint: 'GET /api/flags', paths: ['/api/flags'], fresh: true },
    { endpoint: 'GET /api/moderation/block', paths: ['/api/moderation/block'] },
    {
      endpoint: 'GET /api/safety/pile-on',
      paths: (world) =>
        [
          ...['offered', 'active', 'other', 'nothing'].map((name) => `?post=${post(world, name)}`),
          '',
          `?post=${'x'.repeat(41)}`,
        ].map((q) => `/api/safety/pile-on${q}`),
    },
    {
      endpoint: 'POST /api/safety/pile-on',
      paths: ['/api/safety/pile-on'],
      bodies: (world) => [
        ...['offered', 'active', 'other', 'dismissed', 'lost'].flatMap((name) =>
          ['accept', 'dismiss', 'undo'].map((action) => ({ postId: post(world, name), action })),
        ),
        { postId: 'nothing', action: 'accept' },
        { postId: 'nothing', action: 'x' },
        {},
      ],
      before: guards,
      rows: (world) => [
        {
          text: `select "postId", status, "expiresAt" is null as open from pile_on_guard where "authorId" in ($1, $2) order by 1`,
          values: [world.ids.member, world.ids.other],
        },
        {
          text: `select id, "replyControl" from rmheet where id = any($1) order by 1`,
          values: [['offered', 'active', 'other', 'dismissed'].map((name) => post(world, name))],
        },
      ],
      // A day after the moment each server accepted at.
      unstable: ['expiresAt'],
    },
    { endpoint: 'GET /api/promo/free-month', paths: ['/api/promo/free-month'], before: unclaimed, fresh: true },
    {
      endpoint: 'POST /api/promo/free-month',
      paths: ['/api/promo/free-month'],
      before: unclaimed,
      fresh: true,
      rows: (world) => [
        {
          text: 'select "userId", promo from promo_claim where "userId" = any($1) order by 1',
          values: [Object.values(world.ids)],
        },
        {
          text: 'select "userId", tier, "gifterId", "expiresAt" > now() + interval \'29 days\' as later from gift_membership where "userId" = any($1) order by 1',
          values: [Object.values(world.ids)],
        },
      ],
    },
  ],
};
