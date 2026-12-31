/** Strikes, timeouts, removal reviews and webhooks turned off: each writes, records and tells somebody. */
import Redis from 'ioredis';
import type { Domain, World } from './cases';
import { insert } from './insert';
import { people } from './rows';

const id = ({ ids }: World, name: string) => `${ids.member}-aac-${name}`;
const day = (n: number) => new Date(Date.UTC(2026, 1, n)).toISOString();
const redis = process.env.REDIS_URL ? new Redis(process.env.REDIS_URL, { lazyConnect: true }) : null;

const SUBJECTS = ['subject', 'twice', 'gone', 'boss', 'banned'];

async function subjects(world: World) {
  const { db, ids } = world;
  const all = SUBJECTS.map((name) => id(world, name));
  await db.query('delete from notification where "userId" = any($1)', [all]);
  await db.query('delete from user_strike where "userId" = any($1)', [all]);
  await db.query('delete from feature_restriction where "userId" = any($1)', [all]);
  await db.query('delete from session where "userId" = any($1)', [all]);
  await db.query('delete from admin_audit_log where "targetId" = any($1) or "targetId" like $2', [
    all,
    `${id(world, '')}%`,
  ]);
  await db.query('update "user" set "bannedUntil" = null, "banReason" = null where id = any($1)', [all]);
  await db.query('update "user" set "banReason" = \'account_deleted\' where id = $1', [id(world, 'gone')]);
  await db.query('update "user" set "bannedUntil" = $2, "banReason" = \'manual\' where id = $1', [
    id(world, 'banned'),
    '2099-01-01T00:00:00Z',
  ]);
  const strike = (who: string, n: number) => ({
    id: id(world, `s-${who}-${n}`),
    userId: id(world, who),
    adminId: ids.admin,
    reason: 'before',
    createdAt: day(n),
  });
  await insert(db, 'user_strike', [strike('twice', 1), strike('twice', 2), strike('banned', 1), strike('banned', 2)]);
  await insert(db, 'session', [
    {
      id: id(world, 'session'),
      userId: id(world, 'twice'),
      token: id(world, 'token'),
      expiresAt: '2099-01-01T00:00:00Z',
      updatedAt: day(1),
    },
  ]);
  await insert(db, 'feature_restriction', [
    { id: id(world, 'fr-live'), userId: id(world, 'subject'), feature: 'post', reason: 'r', adminId: ids.admin },
    { id: id(world, 'fr-lifted'), userId: id(world, 'subject'), feature: 'vibe', reason: 'r', liftedAt: day(2) },
    { id: id(world, 'fr-odd'), userId: id(world, 'subject'), feature: 'nothing', reason: 'r' },
  ]);
  const keys = all.flatMap((user) => [`unread:notif:${user}`, `feature-restrictions:${user}`]);
  for (const key of keys) {
    await redis?.del(key);
    await redis?.publish('cache:invalidate', JSON.stringify({ type: 'key', key, origin: 'test' }));
  }
}

const told = (world: World) => [
  {
    text: `select "userId", type, "entityType", preview, "previewKey", link, read from notification
      where "userId" = any($1) order by "userId", "previewKey", "entityType"`,
    values: [SUBJECTS.map((name) => id(world, name))],
  },
  {
    text: `select "adminId", action, "targetType", "targetId", regexp_replace(detail, 'removal .*', 'removal') as detail
      from admin_audit_log where "adminId" = $1 and ("targetId" = any($2) or "targetId" like $3)
      order by action, "targetId", detail`,
    values: [world.ids.admin, SUBJECTS.map((name) => id(world, name)), `${id(world, '')}%`],
  },
];

async function reviews(world: World) {
  const { db, ids } = world;
  await subjects(world);
  await db.query('delete from content_removal where id like $1', [`${id(world, '')}%`]);
  await db.query('update flashcard_deck set "moderatedAt" = $2 where id = $1', [id(world, 'deck'), day(3)]);
  const removal = (name: string, more: Record<string, unknown> = {}) => ({
    id: id(world, name),
    reportId: id(world, `report-${name}`),
    entityType: 'study-deck',
    entityId: id(world, 'deck'),
    authorId: id(world, 'subject'),
    removedAt: day(1),
    reversible: true,
    reviewRequestedAt: day(2),
    ...more,
  });
  await insert(db, 'content_removal', [
    removal('asked'),
    removal('unasked', { reviewRequestedAt: null }),
    removal('done', { reviewDecidedAt: day(3), reviewOutcome: 'upheld' }),
    removal('final', { reversible: false, entityType: 'comment' }),
  ]);
  void ids;
}

async function hooks(world: World) {
  const { db } = world;
  await subjects(world);
  const all = ['on', 'off'].map((name) => id(world, name));
  await db.query('delete from webhook_delivery where "endpointId" = any($1)', [all]);
  await db.query('delete from webhook_endpoint where id = any($1)', [all]);
  const hook = (name: string, more: Record<string, unknown> = {}) => ({
    id: id(world, name),
    userId: id(world, 'subject'),
    url: `https://hooks.test/services/abc/${name}`,
    secret: 's',
    events: ['post.created'],
    createdAt: day(1),
    updatedAt: day(1),
    ...more,
  });
  await insert(db, 'webhook_endpoint', [
    hook('on'),
    hook('off', { enabled: false, adminDisabledAt: day(2), adminDisabledReason: 'old' }),
  ]);
  await insert(db, 'webhook_delivery', [
    { id: id(world, 'd1'), endpointId: id(world, 'on'), event: 'post.created', payload: {}, status: 'PENDING' },
    { id: id(world, 'd2'), endpointId: id(world, 'on'), event: 'post.created', payload: {}, status: 'DELIVERED' },
  ]);
}

export const adminActions: Domain = {
  name: 'admin-actions',
  async seed(world) {
    const { db, ids } = world;
    await people(
      db,
      SUBJECTS.map((name) => ({
        id: id(world, name),
        name: `Act ${name}`,
        email: `${id(world, name)}@example.test`,
        isAdmin: name === 'boss',
      })),
    );
    await insert(db, 'flashcard_deck', [
      { id: id(world, 'deck'), userId: id(world, 'subject'), title: 'Deck', updatedAt: day(1) },
    ]);
    void ids;
    return {};
  },
  cases: [
    {
      endpoint: 'POST /api/admin/users/$id/strike',
      paths: (world) => [...SUBJECTS, 'nobody'].map((name) => `/api/admin/users/${id(world, name)}/strike`),
      bodies: [
        { reason: 'be kind é' },
        { reason: 'days', expiresDays: 30, entityType: 'rmhark', entityId: 'x' },
        { reason: '' },
        { reason: 'x'.repeat(501) },
        { reason: 'n', expiresDays: 0 },
        { reason: 'n', expiresDays: null },
        {},
        '',
      ],
      before: subjects,
      rows: (world) => [
        ...told(world),
        {
          text: `select "userId", reason, "entityType", "entityId", "expiresAt" is null as forever from user_strike
            where "userId" = any($1) order by "userId", reason`,
          values: [SUBJECTS.map((name) => id(world, name))],
        },
        {
          text: `select id, "banReason", "bannedUntil" is null as free,
            (select count(*) from session s where s."userId" = u.id) as sessions from "user" u where id = any($1) order by id`,
          values: [SUBJECTS.map((name) => id(world, name))],
        },
      ],
    },
    {
      endpoint: 'POST /api/admin/users/$id/restrictions',
      paths: (world) =>
        [...['subject', 'gone', 'boss', 'nobody'].map((name) => id(world, name)), world.ids.admin].map(
          (user) => `/api/admin/users/${user}/restrictions`,
        ),
      bodies: [
        { feature: 'post', reason: ' loud é ', durationDays: 3 },
        { feature: 'persona', reason: 'r', durationDays: null },
        { feature: 'casino', reason: 'r', durationDays: 3 },
        { feature: 'post', reason: '  ', durationDays: 3 },
        { feature: 'post', reason: 'x'.repeat(501), durationDays: 3 },
        { feature: 'post', durationDays: 3 },
        { feature: 'post', reason: 4, durationDays: 3 },
        { feature: 'post', reason: 'r' },
        { feature: 'post', reason: 'r', durationDays: 0 },
        { feature: 'post', reason: 'r', durationDays: 4000 },
        { feature: 'post', reason: 'r', durationDays: 1.5 },
        { feature: 'post', reason: 'r', durationDays: '1' },
        {},
        [],
      ],
      before: subjects,
      // Each server makes its own at its own moment.
      unstable: ['id', 'createdAt', 'expiresAt'],
      rows: (world) => [
        {
          text: `select "userId", feature, reason, "expiresAt" is null as forever, "liftedAt" is null as live
            from feature_restriction where "userId" = any($1) order by "userId", feature, reason`,
          values: [SUBJECTS.map((name) => id(world, name))],
        },
        {
          // The end of a timeout is in the words, and differs by when each server made it.
          text: `select "userId", "entityType", "previewKey", left(preview, 30) as preview from notification
            where "userId" = any($1) order by 1, 3`,
          values: [SUBJECTS.map((name) => id(world, name))],
        },
      ],
    },
    {
      endpoint: 'DELETE /api/admin/restrictions/$id',
      paths: (world) =>
        ['fr-live', 'fr-lifted', 'fr-odd', 'nothing'].map((name) => `/api/admin/restrictions/${id(world, name)}`),
      before: subjects,
      rows: (world) => [
        ...told(world),
        {
          text: `select feature, "liftedAt" is null as live, "liftedById" from feature_restriction
            where "userId" = $1 order by feature`,
          values: [id(world, 'subject')],
        },
      ],
    },
    {
      endpoint: 'POST /api/admin/removal-reviews/$id',
      paths: (world) =>
        ['asked', 'unasked', 'done', 'final', 'nothing'].map((name) => `/api/admin/removal-reviews/${id(world, name)}`),
      bodies: [{ action: 'uphold' }, { action: 'restore' }, { action: 'x' }, {}],
      before: reviews,
      rows: (world) => [
        ...told(world),
        {
          text: `select id, "reviewOutcome", "reviewedById", "reviewDecidedAt" is null as open from content_removal
            where id like $1 order by id`,
          values: [`${id(world, '')}%`],
        },
        { text: 'select "moderatedAt" is null as back from flashcard_deck where id = $1', values: [id(world, 'deck')] },
      ],
    },
    {
      endpoint: 'PATCH /api/admin/webhooks/$id',
      paths: (world) => ['on', 'off', 'nothing'].map((name) => `/api/admin/webhooks/${id(world, name)}`),
      bodies: [
        { disable: { reason: ' it floods é ' } },
        { disable: null },
        { disable: { reason: 'no' } },
        { disable: {} },
        {},
      ],
      before: hooks,
      unstable: ['adminDisabledAt'],
      rows: (world) => [
        ...told(world),
        {
          text: `select id, enabled, "adminDisabledReason", "adminDisabledById", "adminDisabledAt" is null as free
            from webhook_endpoint where id like $1 order by id`,
          values: [`${id(world, '')}%`],
        },
        {
          text: `select id, status, error from webhook_delivery where "endpointId" like $1 order by id`,
          values: [`${id(world, '')}%`],
        },
      ],
    },
  ],
};
