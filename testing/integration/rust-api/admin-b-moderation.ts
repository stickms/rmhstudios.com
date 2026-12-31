/** The grouped moderation queue, the bug bounty's triage and the preview of a spam sweep. */
import type { Domain, World } from './cases';
import { insert } from './insert';
import { people } from './rows';

const id = ({ ids }: World, name: string) => `${ids.member}-abm-${name}`;
const day = (n: number) => new Date(Date.UTC(2026, 0, n)).toISOString();

async function securityReports(world: World) {
  const { db } = world;
  await db.query('delete from security_report where id like $1', [`${id(world, '')}%`]);
  await db.query('delete from admin_audit_log where "targetId" like $1', [`${id(world, '')}%`]);
  const report = (name: string, n: number, more: Record<string, unknown> = {}) => ({
    id: id(world, name),
    title: `T "${name}" é 🐞`,
    category: 'OTHER',
    severity: 'LOW',
    description: 'd',
    createdAt: day(n),
    updatedAt: day(n),
    ...more,
  });
  await insert(db, 'security_report', [
    report('new', 2),
    report('same', 2, { reporterEmail: 'a@example.test', adminNotes: 'n' }),
    report('done', 1, { status: 'RESOLVED', userId: world.ids.member }),
  ]);
}

async function sweepRows(world: World) {
  const { db } = world;
  await db.query('delete from moderation_sweep where "subjectId" = $1', [id(world, 'spammer')]);
}

export const adminBModeration: Domain = {
  name: 'admin-b-moderation',
  async seed(world) {
    await people(
      world.db,
      ['spammer', 'accused', 'boss'].map((name) => ({
        id: id(world, name),
        name: `Abm ${name}`,
        email: `${id(world, name)}@example.test`,
        isAdmin: name === 'boss',
      })),
    );
    const report = (name: string, reporterId: string, more: Record<string, unknown>) => ({
      id: id(world, name),
      reporterId,
      reason: 'SPAM',
      entityType: 'rmhark',
      entityId: id(world, 'post'),
      targetUserId: id(world, 'accused'),
      createdAt: day(3),
      ...more,
    });
    await insert(world.db, 'rmheet', [
      {
        id: id(world, 'post'),
        userId: id(world, 'accused'),
        content: ' a  "post"\n é 🐞 ',
        updatedAt: day(1),
      },
    ]);
    await insert(world.db, 'content_report', [
      report('one', world.ids.member, {}),
      report('two', world.ids.other, {
        reason: 'HATE',
        details: 'd é',
        createdAt: day(4),
      }),
      report('person', world.ids.other, {
        entityType: 'user',
        entityId: id(world, 'accused'),
        createdAt: day(5),
      }),
      report('done', world.ids.other, {
        status: 'RESOLVED',
        entityId: id(world, 'gone'),
        targetUserId: null,
      }),
      // A kind whose words are Node's, in a status of its own so that the other pages do not hold it.
      report('ride', world.ids.other, {
        status: 'REVIEWING',
        entityType: 'ride',
        entityId: id(world, 'ride'),
      }),
    ]);
    const posts = Array.from({ length: 6 }, (_, n) => ({
      id: id(world, `spam-${n}`),
      userId: id(world, 'spammer'),
      content: `buy   now ${'x'.repeat(n * 40)}`,
      likeCount: n % 2,
      createdAt: day(10 + n),
      updatedAt: day(10 + n),
    }));
    await insert(world.db, 'rmheet', posts);
    await insert(
      world.db,
      'rmheet_comment',
      posts.map((post, n) => ({
        ...post,
        id: id(world, `reply-${n}`),
        rmheetId: id(world, 'post'),
      })),
    );
    return {};
  },
  cases: [
    {
      endpoint: 'GET /api/admin/reports/groups',
      paths: [
        '',
        '?status=PENDING&sort=oldest',
        '?sort=newest&min=2',
        '?reasons=HATE,nothing,SPAM',
        '?entityType=rmhark',
        '?entityType=user&cursor=0',
        '?status=RESOLVED',
        '?status=DISMISSED',
        '?cursor=25',
        '?min=a',
        '?status=OPEN',
        '?entityType=nothing',
        `?reasons=${'x'.repeat(201)}`,
      ].map((query) => `/api/admin/reports/groups${query}`),
      nodes: () => ['/api/admin/reports/groups?status=REVIEWING&entityType=ride'],
      nodesAs: 'admin',
    },
    {
      endpoint: 'GET /api/admin/security-reports',
      paths: ['', '?status=NEW', '?status=RESOLVED', '?status=ALL', `?status=${'x'.repeat(41)}`].map(
        (query) => `/api/admin/security-reports${query}`,
      ),
      before: securityReports,
    },
    {
      endpoint: 'POST /api/admin/security-reports',
      paths: ['/api/admin/security-reports'],
      bodies: (world) => [
        { id: id(world, 'new'), status: 'TRIAGING' },
        { id: id(world, 'same'), adminNotes: '' },
        { id: id(world, 'same'), status: 'nothing', adminNotes: 'é' },
        { id: id(world, 'new') },
        { id: id(world, 'nothing'), status: 'NEW' },
        { id: id(world, 'done'), delete: true },
        { id: id(world, 'nothing'), delete: true },
        { id: '' },
        '',
      ],
      before: securityReports,
      rows: (world) => [
        {
          text: 'select id, status, "adminNotes" from security_report where id like $1 order by id',
          values: [`${id(world, '')}%`],
        },
        {
          text: 'select action, "targetId", detail from admin_audit_log where "targetId" like $1 order by 1, 2, 3',
          values: [`${id(world, '')}%`],
        },
      ],
    },
    {
      endpoint: 'POST /api/admin/sweeps',
      paths: ['/api/admin/sweeps'],
      bodies: (world) => {
        const asked = (more: Record<string, unknown> = {}) => ({
          subjectId: id(world, 'spammer'),
          from: day(9),
          to: day(20),
          reason: 'spam and more é',
          ...more,
        });
        return [
          asked(),
          asked({ includePosts: false, strike: true }),
          asked({ includeReplies: false }),
          asked({ includePosts: false, includeReplies: false }),
          asked({ from: day(20), to: day(9) }),
          asked({ from: day(1), to: '2026-03-01T00:00:00Z' }),
          asked({ to: '2999-01-01T00:00:00Z' }),
          asked({ subjectId: id(world, 'boss') }),
          asked({ subjectId: 'nothing' }),
          asked({ reason: 'short' }),
          asked({ from: 'never' }),
          '',
        ];
      },
      before: sweepRows,
      // The row is new on each side.
      unstable: ['id', 'createdAt'],
      rows: (world) => [
        {
          text: `select "adminId", "windowFrom", "windowTo", "includePosts", "includeReplies", reason, "withStrike",
            status, phase, "postCount", "replyCount" from moderation_sweep where "subjectId" = $1`,
          values: [id(world, 'spammer')],
        },
      ],
    },
  ],
};
