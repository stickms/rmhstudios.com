/** An admin's change of an account, and securing one. */
import type { Domain, World } from './cases';
import { insert } from './insert';
import { people } from './rows';

const id = ({ ids }: World, name: string) => `${ids.member}-aba-${name}`;
/** A handle is 20 letters at most. */
const handle = ({ ids }: World, name: string) =>
  `a${ids.member.replace(/[^a-z0-9]/gi, '').slice(-8)}_${name}`.toLowerCase();
const WHO = ['subject', 'holder', 'boss', 'gone'];
const all = (world: World) => WHO.map((name) => id(world, name));

async function accounts(world: World) {
  const { db } = world;
  const users = all(world);
  await db.query('delete from handle_change where "userId" = any($1)', [users]);
  await db.query('delete from security_event where "userId" = any($1)', [users]);
  await db.query('delete from admin_audit_log where "targetId" = any($1)', [users]);
  for (const name of WHO)
    await db.query(
      `update "user" set handle = $2, "handleChangedAt" = null, "isVerified" = false, "isAdmin" = $3, "banReason" = $4
        where id = $1`,
      [id(world, name), handle(world, name), name === 'boss', name === 'gone' ? 'account_deleted' : null],
    );
  await insert(db, 'handle_change', [
    {
      id: id(world, 'released'),
      userId: id(world, 'holder'),
      oldHandle: handle(world, 'old'),
      newHandle: handle(world, 'holder'),
      createdAt: new Date(Date.now() - 86_400_000).toISOString(),
    },
  ]);
}

async function live(world: World) {
  await accounts(world);
  const { db } = world;
  const member = id(world, 'subject');
  for (const table of ['session', 'developer_api_key', 'rmhcode_token', 'webhook_endpoint', 'calendar_feed'])
    await db.query(`delete from "${table}" where "userId" = $1`, [member]);
  await db.query('delete from moderator_note where "subjectId" = $1', [member]);
  await db.query('delete from notification where "userId" = $1', [member]);
  await db.query('delete from email_delivery where "userId" = $1', [member]);
  const later = '2099-01-01T00:00:00Z';
  const now = new Date().toISOString();
  await insert(db, 'session', [
    {
      id: id(world, 's'),
      userId: member,
      token: id(world, 'token'),
      expiresAt: later,
      updatedAt: now,
    },
  ]);
  await insert(db, 'developer_api_key', [
    {
      id: id(world, 'k'),
      userId: member,
      name: 'k',
      prefix: 'rmh_',
      hashedKey: id(world, 'hash'),
    },
  ]);
  await insert(db, 'rmhcode_token', [
    {
      id: id(world, 'c'),
      userId: member,
      token: id(world, 'code'),
      expiresAt: later,
    },
  ]);
  await insert(db, 'webhook_endpoint', [
    {
      id: id(world, 'on'),
      userId: member,
      url: 'https://example.test/a',
      secret: 'old',
      updatedAt: now,
    },
    {
      id: id(world, 'off'),
      userId: member,
      url: 'https://example.test/b',
      secret: 'old',
      enabled: false,
      updatedAt: now,
    },
  ]);
  await insert(db, 'calendar_feed', [{ id: id(world, 'f'), userId: member, token: id(world, 'feed') }]);
}

export const adminBAccounts: Domain = {
  name: 'admin-b-accounts',
  async seed(world) {
    await people(
      world.db,
      WHO.map((name) => ({
        id: id(world, name),
        name: `Aba ${name}`,
        email: `${id(world, name)}@example.test`,
      })),
    );
    return {};
  },
  cases: [
    {
      endpoint: 'PATCH /api/admin/users',
      paths: ['/api/admin/users'],
      bodies: (world) => {
        const of = (name: string, more: Record<string, unknown>) => ({
          userId: id(world, name),
          ...more,
        });
        return [
          of('subject', { isVerified: true }),
          of('subject', { isAdmin: true, handle: handle(world, 'new') }),
          of('subject', { handle: handle(world, 'holder') }),
          of('subject', { handle: handle(world, 'old') }),
          of('holder', { handle: handle(world, 'old') }),
          of('subject', { handle: handle(world, 'subject') }),
          of('boss', { handle: handle(world, 'new') }),
          of('subject', { handle: 'admin' }),
          of('subject', { handle: 'No' }),
          of('subject', {}),
          { userId: 'nothing', isVerified: true },
          { userId: world.ids.admin, isAdmin: false },
          '',
        ];
      },
      before: accounts,
      rows: (world) => [
        {
          text: 'select id, handle, "isVerified", "isAdmin" from "user" where id = any($1) order by id',
          values: [all(world)],
        },
        {
          text: 'select "userId", "oldHandle", "newHandle" from handle_change where "userId" = any($1) order by 1, 2, 3',
          values: [all(world)],
        },
        {
          text: 'select "userId", kind, detail from security_event where "userId" = any($1) order by 1, 2',
          values: [all(world)],
        },
        {
          text: 'select action, "targetId", detail from admin_audit_log where "targetId" = any($1) order by 1, 2, 3',
          values: [all(world)],
        },
      ],
    },
    {
      endpoint: 'POST /api/admin/users/$id/secure',
      paths: (world) => [...all(world), 'nothing', world.ids.admin].map((user) => `/api/admin/users/${user}/secure`),
      readers: ['nobody', 'member', 'admin', 'banned'],
      bodies: [
        {
          groups: ['sessions', 'tokens', 'webhooks', 'calendar', 'tokens'],
          reason: ' taken over é ',
        },
        { groups: ['calendar'], reason: 'x' },
        { groups: [], reason: 'x' },
        { groups: ['passwords'], reason: 'x' },
        { groups: ['sessions'], reason: '  ' },
        '',
      ],
      before: live,
      // Each server's own moment.
      unstable: ['at'],
      rows: (world) => {
        const member = [id(world, 'subject')];
        return [
          {
            text: `select (select count(*) from session where "userId" = $1) as sessions,
              (select count(*) from developer_api_key where "userId" = $1 and "revokedAt" is null) as keys,
              (select count(*) from rmhcode_token where "userId" = $1 and "revokedAt" is null) as tokens,
              (select count(*) from calendar_feed where "userId" = $1 and "rotatedAt" is null) as feeds,
              (select count(*) from security_event where "userId" = $1) as events,
              (select count(*) from email_delivery where "userId" = $1) as mails`,
            values: member,
          },
          {
            text: `select id, enabled, secret = 'old' as old from webhook_endpoint where "userId" = $1 order by id`,
            values: member,
          },
          {
            text: 'select body from moderator_note where "subjectId" = $1 order by body',
            values: member,
          },
          {
            text: 'select "entityType", preview, link from notification where "userId" = $1 order by 1, 2',
            values: member,
          },
          {
            text: 'select action, "targetId", detail from admin_audit_log where "targetId" = $1 order by 1, 2, 3',
            values: member,
          },
        ];
      },
    },
  ],
};
