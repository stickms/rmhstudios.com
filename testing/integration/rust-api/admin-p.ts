/** The admin desk's paths from p to z, and what a member sees of a takedown. A member who is no admin is refused. */
import type { Domain, World } from './cases';
import { insert } from './insert';

const id = ({ ids }: World, name: string | number) => `${ids.member}-adp-${name}`;
const day = (n: number) => new Date(Date.UTC(2026, 1, n)).toISOString();
const ago = (hours: number) => new Date(Date.now() - hours * 3_600_000).toISOString();

const removalRows = (world: World) => [
  {
    text: `select id, "reviewRequestedAt" is not null as asked, "reviewNote" from content_removal
      where id like $1 order by id`,
    values: [`${id(world, '')}%`],
  },
];

async function removals(world: World) {
  const { db, ids } = world;
  await db.query('delete from content_removal where id like $1', [`${id(world, '')}%`]);
  const removal = (name: string, more: Record<string, unknown> = {}) => ({
    id: id(world, name),
    reportId: id(world, `report-${name}`),
    entityType: 'study-deck',
    entityId: id(world, 'deck'),
    authorId: ids.member,
    removedAt: ago(24),
    reversible: true,
    ...more,
  });
  await insert(db, 'content_removal', [
    removal('open'),
    removal('late', { removedAt: ago(24 * 20) }),
    removal('final', { reversible: false, entityType: 'comment' }),
    removal('asked', { reviewRequestedAt: day(3), reviewNote: 'why "é"' }),
    removal('asked2', { reviewRequestedAt: day(2), authorId: ids.other, entityType: 'persona' }),
    removal('upheld', { reviewRequestedAt: day(2), reviewDecidedAt: day(5), reviewOutcome: 'upheld' }),
    removal('restored', { reviewRequestedAt: day(1), reviewDecidedAt: day(6), reviewOutcome: 'restored' }),
  ]);
}

export const adminP: Domain = {
  name: 'admin-p',
  async seed(world) {
    const { db, ids } = world;
    const { member, other, admin } = ids;
    await insert(db, 'flashcard_deck', [{ id: id(world, 'deck'), userId: member, title: 'Deck é', updatedAt: day(1) }]);
    await removals(world);

    const hook = (name: string, more: Record<string, unknown> = {}) => ({
      id: id(world, `hook-${name}`),
      userId: member,
      url: `https://Example.test/services/abcdefghij0123456789klmnop/${name}?key=s3cretvalue`,
      secret: 'x',
      events: ['post.created'],
      createdAt: day(2),
      updatedAt: day(2),
      ...more,
    });
    await insert(db, 'webhook_endpoint', [
      hook('a'),
      hook('b', { failureCount: 3, userId: other, url: 'https://hooks.test:8443/short', createdAt: day(3) }),
      hook('c', { enabled: false, failureCount: 25, url: 'http://user:pw@other.test/abc123abc123abc123' }),
      hook('d', { enabled: false, adminDisabledAt: day(4), adminDisabledReason: 'spam', events: [] }),
      hook('e', { enabled: false, url: 'not a url' }),
      ...Array.from({ length: 52 }, (_, n) => hook(`m${n}`, { createdAt: day(1), url: `https://many.test/p${n}` })),
    ]);
    const url = 'https://Example.test/services/abcdefghij0123456789klmnop/a?key=s3cretvalue';
    const errors = [
      null,
      `POST ${url} failed: 500`,
      'no route /services/abcdefghij0123456789klmnop/a?key=s3cretvalue and s3cretvalue alone',
      'redirect to https://elsewhere.test/x/y?z=1 refused (Bearer abc.def-ghi123) token 0123456789012345678901234567890123',
      `${'é'.repeat(190)} ${url}`,
      '',
    ];
    await insert(
      db,
      'webhook_delivery',
      errors.map((error, n) => ({
        id: id(world, `delivery-${n}`),
        endpointId: id(world, 'hook-a'),
        event: 'post.created',
        payload: {},
        status: ['PENDING', 'FAILED', 'DELIVERED'][n % 3],
        error,
        responseStatus: n ? 500 : null,
        durationMs: n ? n * 11 : null,
        createdAt: ago(n + 1),
      })),
    );

    const sweep = (name: string, more: Record<string, unknown>) => ({
      id: id(world, `sweep-${name}`),
      subjectId: other,
      adminId: admin,
      windowFrom: day(1),
      windowTo: day(2),
      reason: 'a long enough reason',
      createdAt: day(3),
      ...more,
    });
    await insert(db, 'moderation_sweep', [
      sweep('preview', { status: 'PREVIEW' }),
      sweep('done', { status: 'DONE', removedCount: 2, postCount: 2, finishedAt: day(4) }),
      sweep('failed', { status: 'FAILED', removedCount: 0, error: 'é', subjectId: member, createdAt: day(5) }),
      sweep('undone', { status: 'UNDONE', undoneAt: day(6), createdAt: day(6) }),
    ]);

    await insert(db, 'content_report', [
      {
        id: id(world, 'report1'),
        reporterId: other,
        reason: 'SPAM',
        entityType: 'user',
        entityId: member,
        targetUserId: member,
        details: 'say "é"',
        createdAt: day(2),
      },
      {
        id: id(world, 'report2'),
        reporterId: member,
        reason: 'HATE',
        entityType: 'rmhark',
        entityId: 'x',
        createdAt: day(2),
      },
      {
        id: id(world, 'report3'),
        reporterId: member,
        reason: 'HATE',
        entityType: 'rmhark',
        entityId: 'y',
        status: 'DISMISSED',
        withdrawnAt: day(3),
        createdAt: day(3),
      },
    ]);
    await insert(db, 'prediction', [
      {
        id: id(world, 'market1'),
        title: 'é?',
        creatorId: member,
        status: 'OPEN',
        b: 100,
        qYes: 37.5,
        qNo: 2,
        volume: 3,
        createdAt: day(2),
        updatedAt: day(2),
      },
      {
        id: id(world, 'market2'),
        title: 'two',
        creatorId: other,
        status: 'PENDING',
        b: 100,
        qYes: 0,
        qNo: 9000,
        volume: 0,
        createdAt: day(3),
        updatedAt: day(3),
        closesAt: day(9),
      },
    ]);
    await insert(db, 'qotd_prompt', [
      { id: id(world, 'q-today'), text: 'Today é', dayKey: new Date().toISOString().slice(0, 10), createdById: admin },
      { id: id(world, 'q-next'), text: 'Later', dayKey: '2099-01-01', createdById: admin },
      { id: id(world, 'q-queued'), text: 'Queued', createdById: admin, createdAt: day(1) },
    ]);
    await insert(db, 'user_strike', [
      { id: id(world, 'strike1'), userId: member, adminId: admin, reason: 'one é', createdAt: day(2) },
      { id: id(world, 'strike2'), userId: member, adminId: admin, reason: 'two', createdAt: day(3), expiresAt: day(4) },
      {
        id: id(world, 'strike3'),
        userId: member,
        adminId: admin,
        reason: 'three',
        createdAt: day(5),
        appealStatus: 'OVERTURNED',
        entityType: 'rmhark',
        entityId: 'x',
      },
    ]);
    await insert(db, 'feature_restriction', [
      { id: id(world, 'fr1'), userId: member, feature: 'post', reason: 'r', createdAt: day(2) },
      { id: id(world, 'fr2'), userId: member, feature: 'vibe', reason: 'r2', createdAt: day(3), liftedAt: day(4) },
      { id: id(world, 'fr3'), userId: member, feature: 'nothing', reason: 'r3', createdAt: day(4) },
    ]);
    await insert(
      db,
      'coin_adjustment',
      [0, 1, 2].map((n) => ({
        id: id(world, `adj${n}`),
        userId: member,
        adminId: n === 2 ? null : admin,
        delta: n ? -n : 5,
        reason: ['goodwill', 'reversal', 'unheard-of'][n],
        note: n ? null : 'é',
        transactionId: id(world, `tx${n}`),
        reversesId: n === 1 ? id(world, 'adj0') : null,
        reversedById: n === 0 ? id(world, 'adj1') : null,
        createdAt: day(2 + n),
      })),
    );
    await insert(db, 'passkey', [
      {
        id: id(world, 'passkey'),
        name: 'key é',
        publicKey: 'p',
        userId: member,
        credentialID: id(world, 'cred'),
        counter: 0,
        deviceType: 'singleDevice',
        backedUp: false,
        createdAt: day(2),
      },
    ]);
    await insert(db, 'account', [
      {
        id: id(world, 'account'),
        userId: member,
        accountId: '1',
        providerId: 'discord',
        createdAt: day(2),
        updatedAt: day(2),
      },
    ]);
    return {};
  },
  cases: [
    {
      endpoint: 'GET /api/admin/reports',
      paths: (world) =>
        [
          '',
          '?status=DISMISSED&limit=1',
          '?status=x&limit=2',
          `?cursor=${id(world, 'report2')}&limit=2`,
          '?cursor=nothing',
        ].map((q) => `/api/admin/reports${q}`),
    },
    { endpoint: 'GET /api/admin/qotd', paths: ['/api/admin/qotd'] },
    { endpoint: 'GET /api/admin/predictions', paths: ['/api/admin/predictions'] },
    {
      endpoint: 'GET /api/admin/webhooks',
      paths: (world) =>
        [
          '',
          '?filter=failing',
          '?filter=auto_disabled',
          '?filter=admin_disabled',
          '?filter=all',
          '?filter=x',
          '?owner=@nobody',
          '?host=example.test',
          '?host=hooks.test',
          '?host=%20MANY.test%20',
          '?host=a%2Fb',
          '?host=a%5Cb',
          '?host=',
          '?cursor=bad',
          `?cursor=${Date.parse(day(2))}_zzz`,
          '?cursor=1_a',
        ].map((q) => `/api/admin/webhooks${q}`),
    },
    {
      endpoint: 'GET /api/admin/webhooks/$id',
      paths: (world) =>
        ['hook-a', 'hook-b', 'hook-c', 'hook-d', 'hook-e', 'nothing'].map(
          (name) => `/api/admin/webhooks/${id(world, name)}`,
        ),
    },
    {
      endpoint: 'GET /api/admin/sweeps',
      paths: (world) =>
        [
          '',
          `?subject=${world.ids.other.slice(0, 40)}`,
          '?subject=nothing',
          '?subject=',
          `?subject=${'x'.repeat(41)}`,
        ].map((q) => `/api/admin/sweeps${q}`),
    },
    {
      endpoint: 'GET /api/admin/removal-reviews',
      paths: ['', '?status=pending', '?status=decided', '?status=x'].map((q) => `/api/admin/removal-reviews${q}`),
    },
    { endpoint: 'GET /api/moderation/removals', paths: ['/api/moderation/removals'] },
    {
      endpoint: 'POST /api/moderation/removals/$id/review',
      paths: (world) =>
        ['open', 'late', 'final', 'asked', 'asked2', 'nothing'].map(
          (name) => `/api/moderation/removals/${id(world, name)}/review`,
        ),
      bodies: [{}, { note: '  please é 👍 ' }, { note: '   ' }, { note: 'x'.repeat(501) }, { note: 3 }, ''],
      before: removals,
      rows: removalRows,
    },
    {
      endpoint: 'GET /api/admin/users',
      paths: (world) =>
        [
          '?limit=3',
          '?q=Rec&limit=5',
          '?q=%25&limit=2',
          '?accounts=bots&limit=3',
          '?accounts=people&limit=3',
          `?cursor=${world.ids.member}&limit=4`,
          '?cursor=nothing&limit=2',
          '?q=zzzznothing',
          `?q=${world.ids.member}`,
          '?limit=x&q=example.test',
        ].map((q) => `/api/admin/users${q}`),
    },
    {
      endpoint: 'GET /api/admin/users/$id/moderation',
      paths: (world) =>
        [world.ids.member, world.ids.banned, world.ids.other, 'nothing'].map(
          (who) => `/api/admin/users/${who}/moderation`,
        ),
    },
    {
      endpoint: 'GET /api/admin/users/$id/coins',
      paths: (world) =>
        [world.ids.member, world.ids.other, 'nothing', 'deleted-user', 'x'.repeat(65)].map(
          (who) => `/api/admin/users/${who}/coins`,
        ),
    },
    {
      endpoint: 'GET /api/admin/users/$id/secure',
      paths: (world) =>
        [world.ids.member, world.ids.other, world.ids.admin, 'nothing', 'deleted-user'].map(
          (who) => `/api/admin/users/${who}/secure`,
        ),
      // Each reader's own sign-in is one of the sessions, and both servers make more as they go.
      unstable: ['sessions'],
    },
  ],
};
