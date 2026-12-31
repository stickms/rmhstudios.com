/** Bans, which sign an account out, and appeals of strikes. */
import type { Domain, World } from './cases';
import { insert } from './insert';
import { people } from './rows';

const id = ({ ids }: World, name: string) => `${ids.member}-abn-${name}`;
const day = (n: number) => new Date(Date.UTC(2026, 1, n)).toISOString();
const WHO = ['subject', 'boss', 'gone', 'banned'];
const all = (world: World) => WHO.map((name) => id(world, name));

async function subjects(world: World) {
  const { db, ids } = world;
  const users = all(world);
  await db.query('delete from session where "userId" = any($1)', [users]);
  await db.query('delete from admin_audit_log where "targetId" = any($1)', [users]);
  await db.query('update "user" set "bannedUntil" = null, "banReason" = null where id = any($1)', [users]);
  await db.query('update "user" set "banReason" = \'account_deleted\' where id = $1', [id(world, 'gone')]);
  await db.query('update "user" set "bannedUntil" = \'2099-01-01\', "banReason" = \'old\' where id = $1', [
    id(world, 'banned'),
  ]);
  await insert(
    db,
    'session',
    ['subject', 'banned'].map((name) => ({
      id: id(world, `session-${name}`),
      userId: id(world, name),
      token: id(world, `token-${name}`),
      expiresAt: '2099-01-01T00:00:00Z',
      updatedAt: day(1),
    })),
  );
  void ids;
}

async function strikes(world: World) {
  const { db, ids } = world;
  await db.query('delete from user_strike where id like $1', [`${id(world, '')}%`]);
  await db.query('delete from notification where "entityType" = \'admin-review\' and "userId" = $1', [ids.admin]);
  const strike = (name: string, more: Record<string, unknown> = {}) => ({
    id: id(world, name),
    userId: ids.member,
    adminId: ids.admin,
    reason: 'r',
    createdAt: new Date(Date.now() - 3_600_000).toISOString(),
    ...more,
  });
  await insert(db, 'user_strike', [
    strike('fresh'),
    strike('old', { createdAt: day(1) }),
    strike('appealed', { appealStatus: 'UPHELD' }),
    strike('theirs', { userId: ids.other }),
  ]);
}

export const adminBan: Domain = {
  name: 'admin-ban',
  async seed(world) {
    await people(
      world.db,
      WHO.map((name) => ({
        id: id(world, name),
        name: `Ban ${name}`,
        email: `${id(world, name)}@example.test`,
        isAdmin: name === 'boss',
      })),
    );
    return {};
  },
  cases: [
    {
      endpoint: 'POST /api/admin/users/$id/ban',
      paths: (world) => [...all(world), 'nobody', world.ids.admin].map((user) => `/api/admin/users/${user}/ban`),
      readers: ['nobody', 'member', 'admin', 'banned'],
      bodies: [
        { reason: 'spam é' },
        { durationDays: 3 },
        { durationDays: null, reason: '' },
        { unban: true },
        { unban: false, durationDays: 0 },
        { reason: 'x'.repeat(501) },
        '',
      ],
      before: subjects,
      // The end of a ban of some days is each server's own moment.
      unstable: ['until'],
      rows: (world) => [
        {
          text: `select id, "banReason", "bannedUntil" is null as free, "bannedUntil" > '9000-01-01' as for_ever,
            (select count(*) from session s where s."userId" = u.id) as sessions from "user" u where id = any($1) order by id`,
          values: [all(world)],
        },
        {
          text: `select action, "targetId", detail from admin_audit_log where "targetId" = any($1) order by 1, 2`,
          values: [all(world)],
        },
      ],
    },
    {
      endpoint: 'POST /api/account/strikes/$id/appeal',
      paths: (world) =>
        ['fresh', 'old', 'appealed', 'theirs', 'nothing'].map(
          (name) => `/api/account/strikes/${id(world, name)}/appeal`,
        ),
      bodies: [{ text: '  I did not do this, please look again é  ' }, { text: 'too short' }, { text: 3 }, {}],
      before: strikes,
      rows: (world) => [
        {
          text: `select id, "appealStatus", "appealText", "appealedAt" is null as never from user_strike where id like $1 order by id`,
          values: [`${id(world, '')}%`],
        },
        {
          text: `select "entityId", "previewKey", preview, link from notification where "entityType" = 'admin-review' and "userId" = $1`,
          values: [world.ids.admin],
        },
      ],
    },
  ],
};
