/** Memberships an admin gives and takes back, and reports their reporter withdraws. */
import Redis from 'ioredis';
import type { Domain, World } from './cases';
import { insert } from './insert';
import { people } from './rows';

const id = ({ ids }: World, name: string) => `${ids.member}-agr-${name}`;
const day = (n: number) => new Date(Date.UTC(2026, 1, n)).toISOString();
const redis = process.env.REDIS_URL ? new Redis(process.env.REDIS_URL, { lazyConnect: true }) : null;
const WHO = ['subject', 'gone', 'owner'];
const all = (world: World) => WHO.map((name) => id(world, name));

async function memberships(world: World) {
  const { db } = world;
  const users = all(world);
  await db.query('delete from gift_membership where "userId" = any($1)', [users]);
  await db.query('delete from notification where "userId" = any($1)', [users]);
  await db.query('delete from admin_audit_log where "targetId" = any($1)', [users]);
  await db.query('update "user" set "banReason" = \'account_deleted\' where id = $1', [id(world, 'gone')]);
  for (const user of users) {
    for (const key of [`unread:notif:${user}`, `entitlements:tier:${user}`]) await redis?.del(key);
  }
  await insert(db, 'gift_membership', [
    { id: id(world, 'running'), userId: id(world, 'subject'), tier: 'pro', expiresAt: '2099-01-01T00:00:00Z' },
    { id: id(world, 'over'), userId: id(world, 'subject'), tier: 'starter', expiresAt: day(1) },
  ]);
}

async function reports(world: World) {
  const { db, ids } = world;
  await db.query('delete from content_report where id like $1', [`${id(world, '')}%`]);
  await db.query('delete from rmhbox_pack where id like $1', [`${id(world, '')}%`]);
  await db.query('delete from music_song where id like $1', [`${id(world, '')}%`]);
  await db.query('delete from notification where "userId" = $1', [id(world, 'owner')]);
  const pack = (name: string, more: Record<string, unknown> = {}) => ({
    id: id(world, name),
    code: `${name.slice(0, 2)}${ids.member.slice(0, 4)}`,
    ownerId: id(world, 'owner'),
    name: 'p',
    prompts: [],
    promptCount: 0,
    hidden: true,
    reportCount: 3,
    autoHiddenAt: day(2),
    ...more,
  });
  await insert(db, 'rmhbox_pack', [pack('pack'), pack('held', { moderatedAt: day(3) }), pack('busy')]);
  await insert(db, 'music_song', [
    {
      id: id(world, 'song'),
      ownerId: id(world, 'owner'),
      title: 'La é',
      score: {},
      bytes: 1,
      hidden: true,
      autoHiddenAt: day(2),
      reportCount: 3,
      updatedAt: day(1),
    },
  ]);
  const report = (name: string, more: Record<string, unknown> = {}) => ({
    id: id(world, `r-${name}`),
    reporterId: ids.member,
    reason: 'SPAM',
    entityType: 'rmhbox-pack',
    entityId: id(world, name),
    createdAt: day(2),
    ...more,
  });
  await insert(db, 'content_report', [
    report('pack'),
    report('held'),
    report('busy'),
    report('another', { reporterId: ids.other, entityId: id(world, 'busy') }),
    report('song', { entityType: 'music-song' }),
    report('taken', { status: 'REVIEWING' }),
    report('done', { status: 'DISMISSED', withdrawnAt: day(3) }),
  ]);
}

export const adminGrants: Domain = {
  name: 'admin-grants',
  async seed(world) {
    await people(
      world.db,
      WHO.map((name) => ({ id: id(world, name), name: `Grant ${name}`, email: `${id(world, name)}@example.test` })),
    );
    return {};
  },
  cases: [
    {
      endpoint: 'POST /api/admin/users/$id/grant-membership',
      paths: (world) => [...all(world), 'nobody'].map((user) => `/api/admin/users/${user}/grant-membership`),
      readers: ['nobody', 'member', 'admin'],
      bodies: [
        { tier: 'pro', months: 2 },
        { tier: 'starter', months: 24 },
        { revoke: true },
        { tier: 'pro', months: 25 },
        { tier: 'x', months: 1, revoke: true },
        { revoke: false },
        '',
      ],
      before: memberships,
      // A new grant ends some months after each server's own moment.
      unstable: ['expiresAt'],
      rows: (world) => [
        {
          text: `select "userId", tier, "gifterId", "expiresAt" > '2098-01-01' as far from gift_membership
            where "userId" = any($1) order by 1, 2, 4`,
          values: [all(world)],
        },
        {
          text: `select "userId", "entityType", "entityId", preview from notification where "userId" = any($1) order by 1, 3`,
          values: [all(world)],
        },
        {
          text: `select action, "targetId", detail from admin_audit_log where "targetId" = any($1) order by 1, 2`,
          values: [all(world)],
        },
      ],
    },
    {
      endpoint: 'POST /api/account/reports/$id/withdraw',
      paths: (world) =>
        ['pack', 'held', 'busy', 'another', 'song', 'taken', 'done', 'nothing'].map(
          (name) => `/api/account/reports/${id(world, `r-${name}`)}/withdraw`,
        ),
      before: reports,
      rows: (world) => [
        {
          text: `select id, status, "withdrawnAt" is null as standing, "reporterNotifiedAt" is null as untold
            from content_report where id like $1 order by id`,
          values: [`${id(world, '')}%`],
        },
        {
          text: `select id, hidden, "autoHiddenAt" is null as shown, "reportCount" from rmhbox_pack where id like $1
            union all select id, hidden, "autoHiddenAt" is null, "reportCount" from music_song where id like $1 order by 1`,
          values: [`${id(world, '')}%`],
        },
        {
          text: `select "entityId", preview, link from notification where "userId" = $1`,
          values: [id(world, 'owner')],
        },
      ],
    },
  ],
};
