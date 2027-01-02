/** The desk's insights and what members get of them. The tables are these cases' alone, and are put back whole. */
import type { Case, Domain, World } from './cases';
import { insert } from './insert';

const id = ({ ids }: World, name: string | number) => `${ids.member}-ins-${name}`.slice(-38);
const day = (n: number) => new Date(Date.UTC(2026, 0, n)).toISOString();
const ago = (days: number) => new Date(Date.now() - days * 86_400_000).toISOString();

const audit = ({ ids }: World, like: string) => ({
  text: `select "adminId", action, "targetType",
    case when "targetId" in (select id from experiment union select id from targeted_notice) then 'there' else "targetId" end as target,
    detail from admin_audit_log where "adminId" = $1 and action like $2 order by action, detail, target`,
  values: [ids.admin, like],
});

async function errorGroups(world: World) {
  const { db } = world;
  await db.query('delete from client_error_group');
  const group = (name: string, more: Record<string, unknown> = {}) => ({
    id: id(world, name),
    fingerprint: name,
    message: `Error ${name} "é" \u2028`,
    topFrame: 'at f',
    source: 'window',
    sampleUrl: 'https://example.test/x',
    count: 3,
    firstSeenAt: day(1),
    lastSeenAt: day(5),
    firstRelease: 'a',
    lastRelease: 'b',
    ...more,
  });
  await insert(db, 'client_error_group', [
    group('open'),
    group('tie'),
    group('resolved', { lastSeenAt: day(9), resolvedAt: day(10) }),
    group('regressed', { lastSeenAt: day(8), regressedAt: day(8) }),
  ]);
}

const errorRows = () => [
  {
    text: `select fingerprint, "resolvedAt" is null as open, "regressedAt" from client_error_group order by 1`,
  },
];

async function experiments(world: World) {
  const { db, ids } = world;
  await db.query('delete from experiment');
  await db.query('delete from admin_audit_log where "adminId" = $1 and action like \'experiment.%\'', [ids.admin]);
  const experiment = (name: string, more: Record<string, unknown> = {}) => ({
    id: id(world, name),
    key: name,
    name: `Name ${name}`,
    createdAt: day(2),
    ...more,
  });
  await insert(db, 'experiment', [
    experiment('draft'),
    experiment('running', {
      status: 'RUNNING',
      testPct: 100,
      startedAt: day(3),
    }),
    experiment('12', { status: 'RUNNING', testPct: 40, createdAt: day(3) }),
    experiment('stopped', { status: 'STOPPED', startedAt: day(3) }),
    experiment('even', { status: 'STOPPED', createdAt: day(1) }),
  ]);
  const exposure = (experimentId: string, userId: string, variant: string, convertedAt: string | null) => ({
    experimentId: id(world, experimentId),
    userId,
    variant,
    exposedAt: day(4),
    convertedAt,
  });
  await insert(db, 'experiment_exposure', [
    exposure('running', ids.other, 'test', day(5)),
    exposure('running', ids.admin, 'control', null),
    exposure('running', ids.banned, 'test', null),
    // Both arms at nothing: no spread.
    exposure('even', ids.other, 'test', null),
    exposure('even', ids.admin, 'control', null),
    exposure('stopped', ids.other, 'test', day(5)),
  ]);
}

const experimentRows = (world: World) => [
  {
    text: `select key, name, status, "testPct", "startedAt" = $1::timestamp as "startKept", "startedAt" is null as unstarted
      from experiment order by key`,
    values: [day(3)],
  },
  {
    text: `select "userId", variant, "convertedAt" is null as open from experiment_exposure order by "experimentId", 1`,
  },
  audit(world, 'experiment.%'),
];

async function notices(world: World) {
  const { db, ids } = world;
  await db.query('delete from targeted_notice');
  await db.query('delete from admin_audit_log where "adminId" = $1 and action like \'notice.%\'', [ids.admin]);
  const notice = (name: string, more: Record<string, unknown> = {}) => ({
    id: id(world, name),
    title: `Notice ${name}`,
    body: 'Body é',
    segment: 'all',
    startsAt: day(1),
    createdAt: day(2),
    ...more,
  });
  await insert(db, 'targeted_notice', [
    notice('old', { createdAt: day(1) }),
    notice('seen', { createdAt: day(20), linkUrl: '/news' }),
    notice('game', {
      createdAt: day(19),
      segment: 'game',
      segmentValue: 'case-game',
    }),
    notice('unplayed', {
      createdAt: day(18),
      segment: 'game',
      segmentValue: 'case-none',
    }),
    notice('new', { createdAt: day(17), segment: 'new' }),
    notice('zh', { createdAt: day(16), segment: 'locale', segmentValue: 'zh' }),
    notice('over', { createdAt: day(30), endsAt: day(3) }),
    notice('later', { createdAt: day(30), startsAt: '2099-01-01T00:00:00Z' }),
    notice('gone', { createdAt: day(30), archivedAt: day(3) }),
  ]);
  await insert(
    db,
    'targeted_notice_dismissal',
    [ids.member, ids.admin].map((userId) => ({
      noticeId: id(world, 'seen'),
      userId,
    })),
  );
  await db.query(`delete from activity where "entityId" = 'case-game'`);
  await insert(db, 'activity', [
    {
      userId: ids.other,
      verb: 'PLAYED',
      kind: 'game',
      entityId: 'case-game',
    },
  ]);
}

const noticeRows = (world: World) => [
  {
    text: `select title, body, "linkUrl", segment, "segmentValue", "endsAt", "archivedAt" is null as live, "createdById"
      from targeted_notice order by title, body`,
  },
  {
    text: `select "noticeId", "userId" from targeted_notice_dismissal order by 1, 2`,
  },
  audit(world, 'notice.%'),
];

const INSIGHTS = '/api/admin/insights';
const write = (
  endpoint: string,
  bodies: Case['bodies'],
  before: (world: World) => Promise<void>,
  rows: Case['rows'],
): Case => ({
  endpoint,
  paths: [endpoint.split(' ')[1]!],
  bodies,
  before,
  rows,
});

export const adminInsights: Domain = {
  name: 'admin-insights',
  async seed(world) {
    const { db } = world;
    await db.query('delete from route_view_day');
    await insert(db, 'route_view_day', [
      { route: '/', day: ago(1), views: 50 },
      { route: '/news', day: ago(2), views: 3 },
      { route: '/news', day: ago(3), views: 4 },
      { route: '/blog', day: ago(200), views: 9 },
      { route: '(other)', day: ago(5), views: 2 },
      { route: '/zz-gone', day: ago(5), views: 1 },
    ]);
    await db.query('delete from page_speed_day');
    const speed = (route: string, metric: string, bucket: number, samples: number, device = 'mobile', days = 1) => ({
      day: ago(days),
      route,
      device,
      metric,
      bucket,
      samples,
    });
    await insert(db, 'page_speed_day', [
      speed('/', 'TTFB', 30, 10),
      speed('/', 'TTFB', 40, 2, 'desktop'),
      // The 75th percentile ends a bucket exactly, then falls inside one.
      ...[50, 56, 58, 60].map((bucket) => speed('/', 'LCP', bucket, 3)),
      speed('/', 'LCP', 62, 7, 'desktop'),
      speed('/', 'CLS', 0, 5),
      speed('/library', 'CLS', 48, 5),
      speed('/library', 'TTFB', 51, 12, 'unknown', 20),
      speed('/u', 'INP', 33, 4),
      speed('/u', 'FCP', 33, 4),
      speed('(other)', 'TTFB', 12, 1, 'tablet'),
      speed('/games', 'TTFB', 12, 1, 'tablet', 60),
      speed('/blog', 'TTFB', 12, 1, 'tablet', 120),
    ]);
    await db.query('delete from cohort_retention');
    const cohort = (week: string, weeksLater: number, active: number) => ({
      cohortWeek: week,
      weeksLater,
      cohortSize: week === '2026-01-12' ? 0 : 7,
      active,
      computedAt: day(20 + weeksLater),
    });
    await insert(db, 'cohort_retention', [
      cohort('2026-01-05', 0, 7),
      cohort('2026-01-05', 1, 3),
      cohort('2026-01-05', 2, 1),
      cohort('2026-01-12', 0, 0),
    ]);
    return {};
  },
  cases: [
    {
      endpoint: `GET ${INSIGHTS}/routes`,
      paths: [`${INSIGHTS}/routes`],
      fresh: true,
    },
    {
      endpoint: `GET ${INSIGHTS}/speed`,
      paths: [
        `${INSIGHTS}/speed`,
        `${INSIGHTS}/speed?days=1`,
        `${INSIGHTS}/speed?days=28`,
        `${INSIGHTS}/speed?days=90&device=mobile`,
        `${INSIGHTS}/speed?device=desktop`,
        `${INSIGHTS}/speed?days=2`,
        `${INSIGHTS}/speed?device=watch`,
      ],
    },
    {
      endpoint: `GET ${INSIGHTS}/errors`,
      paths: [`${INSIGHTS}/errors`],
      before: errorGroups,
    },
    {
      endpoint: `PATCH ${INSIGHTS}/errors`,
      paths: [`${INSIGHTS}/errors`],
      bodies: (world: World) => [
        { id: id(world, 'open'), resolved: true },
        { id: id(world, 'regressed'), resolved: true },
        { id: id(world, 'regressed'), resolved: false },
        { id: id(world, 'resolved'), resolved: false },
        { id: 'nothing', resolved: true },
        { id: '', resolved: true },
        { id: 'x'.repeat(41), resolved: true },
        { id: id(world, 'open'), resolved: 'yes' },
        { id: id(world, 'open') },
        [],
      ],
      before: errorGroups,
      rows: errorRows,
    },
    {
      endpoint: `GET ${INSIGHTS}/experiments`,
      paths: [`${INSIGHTS}/experiments`],
      before: experiments,
    },
    write(
      `POST ${INSIGHTS}/experiments`,
      [
        { key: ' fresh-one ', name: ' Name é ' },
        { key: 'with-share', name: 'n', testPct: 7, extra: true },
        { key: 'draft', name: 'taken' },
        { key: 'Big', name: 'n' },
        { key: '-a', name: 'n' },
        { key: 'a', name: 'n' },
        { key: 'a'.repeat(63), name: 'n' },
        { key: 'a'.repeat(64), name: 'n' },
        { key: 'ok', name: '  ' },
        { key: 'ok', name: 'n', testPct: 0 },
        { key: 'ok', name: 'n', testPct: 101 },
        { key: 'ok', name: 'n', testPct: 1.5 },
        { key: 'ok', name: 'n', testPct: null },
        { key: 'ok', name: 'n', testPct: '5' },
      ],
      experiments,
      experimentRows,
    ),
    write(
      `PATCH ${INSIGHTS}/experiments`,
      (world: World) => [
        { id: id(world, 'draft'), status: 'RUNNING' },
        { id: id(world, 'draft'), testPct: 10 },
        { id: id(world, 'stopped'), status: 'RUNNING', testPct: 90 },
        { id: id(world, 'running'), status: 'RUNNING' },
        { id: id(world, 'running'), testPct: 5 },
        { id: id(world, 'running'), status: 'STOPPED' },
        { id: id(world, 'running') },
        { id: id(world, 'draft'), status: 'DRAFT' },
        { id: 'nothing', status: 'STOPPED' },
        { id: id(world, 'draft'), status: 'PAUSED' },
        { id: id(world, 'draft'), testPct: 0 },
        { status: 'RUNNING' },
      ],
      experiments,
      experimentRows,
    ),
    {
      endpoint: 'GET /api/experiments',
      paths: ['/api/experiments'],
      before: experiments,
      fresh: true,
    },
    {
      ...write(
        'POST /api/experiments',
        [
          { key: 'running', event: 'expose' },
          { key: 'running', event: 'convert' },
          { key: '12', event: 'expose' },
          { key: 'draft', event: 'expose' },
          { key: 'nothing', event: 'convert' },
          { key: 'x'.repeat(65), event: 'expose' },
          { key: 'running', event: 'click' },
          { key: 'running' },
        ],
        experiments,
        experimentRows,
      ),
      fresh: true,
    },
    {
      endpoint: `GET ${INSIGHTS}/notices`,
      paths: [`${INSIGHTS}/notices`],
      before: notices,
    },
    write(
      `POST ${INSIGHTS}/notices`,
      [
        { title: ' T ', body: ' B é ', segment: 'all' },
        {
          title: 'T',
          body: 'B',
          segment: 'all',
          segmentValue: 'kept-in-the-log',
          linkUrl: ' /news ',
          endsAt: '2099-01-02T03:04:05.678Z',
        },
        { title: 'T', body: 'B', segment: 'new', segmentValue: 'x' },
        { title: 'T', body: 'B', segment: 'game', segmentValue: 'g' },
        { title: 'T', body: 'B', segment: 'game' },
        { title: 'T', body: 'B', segment: 'locale', segmentValue: 'ar' },
        { title: 'T', body: 'B', segment: 'locale', segmentValue: 'xx' },
        { title: 'T', body: 'B', segment: 'locale' },
        { title: 'T', body: 'B', segment: 'all', linkUrl: '//evil.test' },
        { title: 'T', body: 'B', segment: 'all', linkUrl: 'http://a.test' },
        { title: 'T', body: 'B', segment: 'all', linkUrl: 'https://a.test' },
        { title: 'T', body: 'B', segment: 'all', linkUrl: '' },
        { title: 'T', body: 'B', segment: 'all', endsAt: '2099-01-02' },
        { title: 'T', body: 'B', segment: 'all', endsAt: null },
        { title: '', body: 'B', segment: 'all' },
        { title: 'x'.repeat(121), body: 'B', segment: 'all' },
        { title: 'T', body: 'B', segment: 'everyone' },
      ],
      notices,
      noticeRows,
    ),
    write(
      `DELETE ${INSIGHTS}/notices`,
      (world: World) => [{ id: id(world, 'old') }, { id: id(world, 'gone') }, { id: 'nothing' }, { id: '' }, {}],
      notices,
      noticeRows,
    ),
    {
      endpoint: 'GET /api/notices/active',
      paths: [
        '/api/notices/active',
        '/api/notices/active?locale=zh',
        '/api/notices/active?locale=en',
        '/api/notices/active?locale=too-long-a-locale',
      ],
      before: notices,
      fresh: true,
    },
    write(
      'POST /api/notices/dismiss',
      (world: World) => [
        { id: id(world, 'old') },
        { id: id(world, 'seen') },
        { id: id(world, 'gone') },
        { id: 'nothing' },
        { id: 'x'.repeat(41) },
        {},
      ],
      notices,
      noticeRows,
    ),
    {
      endpoint: `GET ${INSIGHTS}/cohorts`,
      paths: [`${INSIGHTS}/cohorts`],
    },
  ],
};
