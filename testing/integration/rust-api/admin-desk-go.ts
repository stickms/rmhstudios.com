/** The admin desk, g to o: library, Med Schools, background jobs, alarms, a held listing, a gift draw, the sweeps. */
import type { Case, Domain, World } from './cases';
import { insert } from './insert';
import { PgBoss } from 'pg-boss';

const id = ({ ids }: World, name: string) => `${ids.member.replace(/[^A-Za-z0-9]/g, '')}go${name}`;
const short = (world: World) =>
  world.ids.member
    .slice(-8)
    .toLowerCase()
    .replace(/[^a-z0-9]/g, 'x');
const day = (n: number) => new Date(Date.UTC(2026, 1, n)).toISOString();
const hex = (world: World, n: number) => `${Buffer.from(short(world)).toString('hex').slice(0, 15)}${n}`;

const audit = ({ ids }: World) => ({
  text: `select "adminId", action, "targetType", "targetId", detail from admin_audit_log
    where "adminId" = $1 and (action like 'library.%' or action like 'medschools.%' or action like 'market.held.%'
      or action like 'oncall.%' or action like 'jobs.%') order by action, "targetId", detail`,
  values: [ids.admin],
});
const forget = (world: World) => world.db.query(`delete from admin_audit_log where "adminId" = $1`, [world.ids.admin]);

// ── Library ──

async function books(world: World) {
  const { db, ids } = world;
  await forget(world);
  const book = (name: string, more: Record<string, unknown> = {}) => ({
    id: id(world, `b${name}`),
    slug: id(world, `b${name}`).toLowerCase(),
    title: `Book ${name} é "q"`,
    description: 'd',
    pages: 3,
    pdfKey: `library/${name}.pdf`,
    sizeBytes: 1,
    format: 'pdf',
    uploadedByUserId: ids.member,
    createdAt: day(1),
    official: false,
    position: 0,
    hidden: false,
    reported: false,
    toc: [{ title: 'One', page: 1, depth: 1 }, { page: 2 }],
    ...more,
  });
  await db.query("delete from library_document where id like '%gob_'");
  await insert(db, 'library_document', [
    book('A', { position: 2 }),
    book('B', { hidden: true, coverKey: 'c', format: 'epub', reported: true }),
    book('C', { uploadedByUserId: null, createdAt: day(2) }),
  ]);
}
const bookRows = (world: World) => [
  {
    text: `select id, title, description, official, hidden, reported, position from library_document
      where id like $1 order by id`,
    values: [`${id(world, 'b')}%`],
  },
  audit(world),
];

async function quota(world: World) {
  const { db, ids } = world;
  await forget(world);
  await db.query("delete from library_quota_request where id like '%goq_'");
  await db.query(`update "user" set "libraryUploadQuota" = null where id = $1`, [ids.member]);
  const ask = (name: string, more: Record<string, unknown> = {}) => ({
    id: id(world, `q${name}`),
    userId: ids.member,
    requestedTotal: 40,
    reason: `why ${name}`,
    status: 'pending',
    createdAt: day(1),
    ...more,
  });
  await insert(db, 'library_quota_request', [ask('A'), ask('B', { status: 'denied', decidedAt: day(2) })]);
}

const library: Case[] = [
  { endpoint: 'GET /api/admin/library', paths: ['/api/admin/library'], before: books },
  {
    endpoint: 'PATCH /api/admin/library/$id',
    paths: (w) => [`/api/admin/library/${id(w, 'bA')}`, '/api/admin/library/nothing', '/api/admin/library/no_such'],
    bodies: [
      { title: '  New  ', official: true },
      { description: ' d2 ', hidden: true, reported: false },
      { title: ' ' },
      { title: 'x'.repeat(201) },
      { description: 'x'.repeat(1001) },
      { title: 1 },
      {},
      [],
      '',
      '{',
    ],
    before: books,
    rows: bookRows,
  },
  {
    endpoint: 'POST /api/admin/library/reorder',
    paths: ['/api/admin/library/reorder'],
    bodies: (w) => [
      { ids: [id(w, 'bC'), id(w, 'bA'), id(w, 'bC')] },
      { ids: [id(w, 'bA'), 'gone'] },
      { ids: ['a b'] },
      { ids: [] },
      { ids: [1] },
      {},
    ],
    before: books,
    rows: bookRows,
  },
  { endpoint: 'GET /api/admin/library/quota-requests', paths: ['/api/admin/library/quota-requests'], before: quota },
  {
    endpoint: 'POST /api/admin/library/quota-requests',
    paths: ['/api/admin/library/quota-requests'],
    bodies: (w) => [
      { id: id(w, 'qA'), approve: true },
      { id: id(w, 'qA'), approve: true, grantedTotal: 7.9 },
      { id: id(w, 'qA'), approve: false },
      { id: id(w, 'qB'), approve: true },
      { id: 'nothing', approve: true },
      { id: id(w, 'qA') },
      {},
    ],
    before: quota,
    rows: (w) => [
      {
        text: `select id, status, "decidedByUserId", "decidedAt" is null as open from library_quota_request
          where id like $1 order by id`,
        values: [`${id(w, 'q')}%`],
      },
      { text: `select "libraryUploadQuota" from "user" where id = $1`, values: [w.ids.member] },
      // Node does not wait for this audit row, so it is read a moment later, by a function: a new statement inside it
      // sees what was written meanwhile.
      { text: 'select * from rust_go_late_audit($1)', values: [w.ids.admin] },
    ],
  },
];

// ── Med Schools ──

async function schools(world: World) {
  const { db, ids } = world;
  await forget(world);
  const like = `${id(world, 'm')}%`;
  await db.query(`delete from med_school_alias_miss where id like $1`, [like]);
  await db.query(`delete from med_school_alias where "schoolId" like $1`, [like]);
  const school = (name: string, more: Record<string, unknown> = {}) => ({
    id: id(world, `m${name}`),
    slug: id(world, `m${name}`).toLowerCase(),
    name: `School ${name}`,
    shortName: name,
    degree: 'MD',
    city: 'c',
    state: 'NY',
    country: 'US',
    active: true,
    createdAt: day(1),
    updatedAt: day(1),
    ...more,
  });
  await insert(db, 'med_school', [school('A'), school('b'), school('Z', { active: false })]);
  await insert(db, 'med_school_alias', [
    {
      id: id(world, 'maK'),
      schoolId: id(world, 'mb'),
      source: 'CYCLETRACK',
      sourceKey: `${short(world)}-taken`,
      createdAt: day(1),
    },
    {
      id: id(world, 'maL'),
      schoolId: id(world, 'mA'),
      source: 'ADMIT',
      sourceKey: `${short(world)}-has`,
      createdAt: day(1),
    },
  ]);
  const miss = (name: string, source: string, key: string, seenCount: number) => ({
    id: id(world, `m${name}`),
    source,
    sourceKey: `${short(world)}-${key}`,
    seenCount,
    firstSeenAt: day(1),
    lastSeenAt: day(2),
    ignored: false,
  });
  await insert(db, 'med_school_alias_miss', [
    miss('x1', 'CYCLETRACK', 'new', 90009),
    miss('x2', 'CYCLETRACK', 'taken', 90008),
    miss('x3', 'ADMIT', 'other', 90007),
    miss('x4', 'SDN', 'thread', 90006),
  ]);
}
const aliasRows = (w: World) => [
  {
    text: `select id, "resolvedSchoolId", ignored from med_school_alias_miss where id like $1 order by id`,
    values: [`${id(w, 'm')}%`],
  },
  {
    text: `select "schoolId", source::text, "sourceKey" from med_school_alias where "schoolId" like $1 order by "sourceKey"`,
    values: [`${id(w, 'm')}%`],
  },
];

async function captured(world: World) {
  const { db } = world;
  await forget(world);
  await schools(world);
  const hashes = [`${hex(world, 1)}aaaa`, `${hex(world, 2)}aaaa`, `${hex(world, 2)}bbbb`];
  await insert(
    db,
    'med_admit_person_profile',
    hashes.map((personHash, n) => ({
      personHash,
      program: n === 1 ? null : 'REG',
      cycleYear: 2026,
      gpa: n ? 3.5 : null,
      mcat: 510,
      profile: { b: [1, 2.5], a: 'é' },
      fetchedAt: day(3),
    })),
  );
  await insert(
    db,
    'med_admit_person_event',
    (['INTERVIEW', 'ACCEPTANCE', 'WAITLIST'] as const).map((eventType, n) => ({
      id: id(world, `me${n}`),
      personHash: hashes[0],
      schoolId: id(world, 'mA'),
      cycleYear: 2026,
      eventType,
      occurredAt: day(3 - n),
      createdAt: day(1),
    })),
  );
}

async function limits(world: World) {
  const { db, ids } = world;
  await forget(world);
  await db.query(`delete from notification where "entityType" = 'medschools-qa-limit'`);
  await db.query(`delete from med_qa_limit_request where "userId" in ($1, $2)`, [ids.member, ids.other]);
  const ask = (name: string, userId: string, status: string, more: Record<string, unknown> = {}) => ({
    id: id(world, `l${name}`),
    userId,
    status,
    note: name,
    adminNote: '',
    revokeNote: '',
    createdAt: day(1),
    ...more,
  });
  await insert(db, 'med_qa_limit_request', [
    ask('p', ids.member, 'PENDING'),
    ask('a', ids.other, 'APPROVED', { decidedAt: day(2) }),
    ask('d', ids.member, 'DECLINED', { decidedAt: day(3) }),
    ask('r', ids.member, 'REVOKED', { decidedAt: day(2), revokedAt: day(4) }),
  ]);
}

const medschools: Case[] = [
  {
    endpoint: 'GET /api/admin/medschools/alias-misses',
    paths: ['/api/admin/medschools/alias-misses'],
    before: schools,
    anyOrder: ['misses', 'schools'],
  },
  {
    endpoint: 'POST /api/admin/medschools/alias-misses/ignore',
    paths: ['/api/admin/medschools/alias-misses/ignore'],
    bodies: (w) => [{ missId: id(w, 'mx1') }, { missId: 'nothing' }, { missId: '' }, {}],
    before: schools,
    rows: aliasRows,
  },
  {
    endpoint: 'POST /api/admin/medschools/alias-misses/map',
    paths: ['/api/admin/medschools/alias-misses/map'],
    bodies: (w) => [
      { missId: id(w, 'mx1'), schoolId: id(w, 'mA') },
      { missId: id(w, 'mx2'), schoolId: id(w, 'mA') },
      { missId: id(w, 'mx2'), schoolId: id(w, 'mb') },
      { missId: id(w, 'mx3'), schoolId: id(w, 'mA') },
      { missId: id(w, 'mx4'), schoolId: id(w, 'mA') },
      { missId: id(w, 'mx4'), schoolId: id(w, 'mZ') },
      { missId: id(w, 'mx4'), schoolId: 'nothing' },
      { missId: 'nothing', schoolId: id(w, 'mA') },
      { missId: id(w, 'mx4') },
    ],
    before: schools,
    rows: aliasRows,
    // The new alias has an id of its own on each side.
    unstable: ['aliasId'],
  },
  {
    endpoint: 'GET /api/admin/medschools/person-profiles',
    paths: (w) => [
      '/api/admin/medschools/person-profiles',
      `/api/admin/medschools/person-profiles?cursor=${hex(w, 1)}`,
      '/api/admin/medschools/person-profiles?cursor=no',
      '/api/admin/medschools/person-profiles?other=1',
    ],
    before: captured,
  },
  {
    endpoint: 'GET /api/admin/medschools/person-profiles/$hash',
    paths: (w) =>
      [hex(w, 1), hex(w, 2), '0000000000000000', 'nothex'].map((h) => `/api/admin/medschools/person-profiles/${h}`),
    before: captured,
    rows: (w) => [audit(w)],
  },
  {
    endpoint: 'GET /api/admin/medschools/qa-limit-requests',
    paths: ['/api/admin/medschools/qa-limit-requests'],
    before: limits,
  },
  {
    endpoint: 'POST /api/admin/medschools/qa-limit-requests',
    paths: ['/api/admin/medschools/qa-limit-requests'],
    bodies: (w) => [
      { id: id(w, 'lp'), action: 'approve', adminNote: '  yes é  ' },
      { id: id(w, 'lp'), action: 'decline' },
      { id: id(w, 'lp'), action: 'revoke' },
      { id: id(w, 'la'), action: 'revoke', adminNote: 'no more' },
      { id: id(w, 'la'), action: 'approve' },
      { id: 'nothing', action: 'approve' },
      { id: id(w, 'lp'), action: 'drop' },
      { id: id(w, 'lp'), action: 'approve', adminNote: 'a\u0000b' },
      {},
    ],
    before: limits,
    rows: (w) => [
      {
        text: `select id, status::text, "adminNote", "decidedBy", "revokedBy", "revokeNote", "decidedAt" is null as open
          from med_qa_limit_request where id like $1 order by id`,
        values: [`${id(w, 'l')}%`],
      },
      // Node waits for neither the audit row nor the notice.
      { text: 'select * from rust_go_late_audit($1)', values: [w.ids.admin] },
      { text: 'select * from rust_go_late_notices($1)', values: [`${id(w, 'l')}%`] },
    ],
  },
];

// ── The small tools ──

async function held(world: World) {
  const { db, ids } = world;
  await forget(world);
  await db.query(`delete from listing where id like $1`, [`${id(world, 'k')}%`]);
  const listing = (name: string, status: string) => ({
    id: id(world, `k${name}`),
    kind: 'COSMETIC',
    sellerId: ids.member,
    priceCoins: 10,
    status,
    createdAt: day(1),
    updatedAt: day(1),
    inventoryId: id(world, `ki${name}`),
    itemId: 'frame-none',
    foil: false,
    salesCount: 0,
  });
  await insert(db, 'listing', [listing('H', 'HELD'), listing('S', 'SOLD')]);
}

async function exchanges(world: World) {
  const { db, ids } = world;
  const make = async (name: string, kind: string, status: string, seed: number | null, excluded: boolean) => {
    const exchangeId = id(world, `g${name}`);
    await insert(db, 'gift_exchange', [
      {
        id: exchangeId,
        organizerId: ids.member,
        kind,
        title: 't',
        drawAt: day(1),
        revealAt: day(2),
        status,
        seed,
        createdAt: day(1),
      },
    ]);
    const members = [ids.member, ids.other, ids.admin, ids.banned];
    await insert(
      db,
      'gift_exchange_member',
      members.map((userId, n) => ({
        id: id(world, `g${name}${n}`),
        exchangeId,
        userId,
        recipientId: members[(n + 1) % 4],
        excludeIds: excluded ? (n === 0 ? [ids.other, ids.admin, ids.banned] : []) : n === 1 ? [ids.admin] : [],
        tracks: n < 3 ? [{ t: 1 }] : [],
        createdAt: day(1),
      })),
    );
  };
  for (let seed = 1; seed <= 6; seed++)
    await make(`s${seed}`, seed > 4 ? 'MIXTAPE' : 'GIFT', 'DRAWN', seed * 1234567, false);
  await make('none', 'GIFT', 'DRAWN', 5, true);
  await make('open', 'GIFT', 'OPEN', null, false);
}

async function sweeps(world: World) {
  const { db, ids } = world;
  await forget(world);
  await insert(
    db,
    'admin_audit_log',
    ['{"targets":3,"deleted":2.7,"failed":-1,"capped":true}', '{"targets":', null].map((detail, n) => ({
      id: id(world, `s${n}`),
      adminId: ids.admin,
      action: n === 1 ? 'media_clip_sweep_run' : 'media_sweep_run',
      targetType: 'media-sweep',
      detail,
      createdAt: new Date(Date.UTC(2030, 0, n + 1)).toISOString(),
    })),
  );
}

async function alarms(world: World) {
  const { db } = world;
  await forget(world);
  await db.query('delete from ops_alarm_override');
  await db.query('delete from ops_metric_minute');
  await db.query('delete from ops_deploy_event');
  await insert(db, 'ops_alarm_override', [
    { key: 'A09|http.latency|ssr|p95|10m', threshold: 100, muted: false, updatedAt: day(1) },
    { key: 'B03|process.event_loop_p99|*|value|5m', threshold: null, muted: true, updatedAt: day(1) },
  ]);
  // Held still for both servers: minutes well inside every window.
  const at = (ago: number) => new Date(Math.floor(Date.now() / 60_000) * 60_000 - ago * 60_000).toISOString();
  const rows: [string, string, number, number, number | null][] = [
    ['http.latency', 'ssr', 1, 200, 300.123],
    ['http.latency', 'ssr', 2, 100, 90],
    ['http.latency', 'api', 2, 0, 5],
    ['http.5xx_pct', 'api', 1, 60, null],
    ['process.heap_pct', 'web', 1, 0, null],
    ['process.event_loop_p99', 'web', 1, 0, null],
    // One with an alarm and one whose chart has none.
    ['crossing.dropped_pct', '', 1, 2000, null],
    ['crossing.hosts', '', 2, 0, null],
  ];
  await insert(
    db,
    'ops_metric_minute',
    rows.map(([metric, dim, ago, count, p95], n) => ({
      id: 900000 + n,
      at: at(ago),
      metric,
      dim,
      count,
      p95,
      value: 90 + n / 3,
    })),
  );
  await insert(db, 'ops_deploy_event', [{ id: 900000, at: at(3), sha: 'abc', status: 'success' }]);
}

const tools: Case[] = [
  {
    endpoint: 'POST /api/admin/market/$id',
    paths: (w) => ['kH', 'kS', 'kNone'].map((name) => `/api/admin/market/${id(w, name)}`),
    bodies: [{ action: 'release' }, { action: 'cancel' }, { action: 'other' }, {}],
    before: held,
    rows: (w) => [
      {
        text: `select id, status::text, "closedAt" is null as open, "reviewedAt" is null as unseen, "updatedAt" > $2 as touched
          from listing where id like $1 order by id`,
        values: [`${id(w, 'k')}%`, day(1)],
      },
      audit(w),
    ],
  },
  {
    endpoint: 'GET /api/admin/gift-exchanges/$id/verify',
    paths: (w) =>
      ['gs1', 'gs2', 'gs3', 'gs4', 'gs5', 'gs6', 'gnone', 'gopen', 'gnothing'].map(
        (name) => `/api/admin/gift-exchanges/${id(w, name)}/verify`,
      ),
    before: exchanges,
  },
  { endpoint: 'GET /api/admin/media-sweep', paths: ['/api/admin/media-sweep'], before: sweeps },
  { endpoint: 'GET /api/admin/oncall-rules', paths: ['/api/admin/oncall-rules'], before: alarms },
  {
    endpoint: 'PATCH /api/admin/oncall-rules',
    paths: ['/api/admin/oncall-rules'],
    bodies: [
      { key: 'A09|http.latency|ssr|p95|10m', threshold: 12.5, muted: false },
      { key: 'A09|http.latency|ssr|p95|10m', threshold: null, muted: false },
      { key: 'B02|process.heap_pct|*|value|10m', threshold: null, muted: true },
      { key: 'nothing', threshold: 1, muted: false },
      { key: 'A09|http.latency|ssr|p95|10m', threshold: -1, muted: false },
      { key: 'A09|http.latency|ssr|p95|10m', muted: false },
    ],
    before: alarms,
    rows: (w) => [{ text: `select key, threshold, muted, "updatedBy" from ops_alarm_override order by key` }, audit(w)],
  },
  {
    endpoint: 'GET /api/admin/oncall-series',
    paths: ['1h', '24h', '7d', '2d']
      .map((range) => `/api/admin/oncall-series?range=${range}`)
      .concat('/api/admin/oncall-series'),
    before: alarms,
    fresh: true,
  },
];

// ── Background jobs ──

const lookup: Case[] = [];
const QUEUE = 'rust-go-test';
const job = (world: World, n: number) =>
  `${Buffer.from(short(world)).toString('hex').slice(0, 8)}-0000-4000-8000-00000000000${n}`;

/** pg-boss makes its tables when the first worker or sender starts, and the web app alone may have started neither. */
async function tables({ db }: World) {
  const { rows } = await db.query(`select to_regclass('pgboss.queue') as made`);
  if (rows[0].made) return;
  const boss = new PgBoss({ connectionString: process.env.DATABASE_URL!, supervise: false, schedule: false, max: 1 });
  await boss.start();
  await boss.stop();
}

async function queue(world: World) {
  const { db } = world;
  await tables(world);
  await forget(world);
  await db.query(
    `insert into pgboss.queue (name, policy, retry_limit, retry_delay, retry_backoff, expire_seconds,
       retention_seconds, deletion_seconds, partition, table_name)
     values ($1, 'standard', 2, 0, false, 900, 1000000, 604800, false, 'job_common') on conflict do nothing`,
    [QUEUE],
  );
  await db.query(`update pgboss.queue set failed_count = 2, total_count = 5, ready_count = 1 where name = $1`, [QUEUE]);
  await db.query(`delete from pgboss.job where name = $1`, [QUEUE]);
  await db.query(`delete from pgboss.schedule where name = $1`, [QUEUE]);
  await db.query(`insert into pgboss.schedule (name, key, cron, timezone) values ($1, '', '17 3 * * *', 'UTC')`, [
    QUEUE,
  ]);
  const states = ['failed', 'failed', 'created', 'retry', 'completed', 'cancelled'];
  for (const [n, state] of states.entries()) {
    await db.query(
      `insert into pgboss.job (id, name, state, data, output, created_on, start_after, keep_until, completed_on,
         policy, retry_limit)
       values ($1, $2, $3, $4, $5, $6, '2026-02-01', '2030-02-01', $7, 'standard', 2)`,
      [
        job(world, n),
        QUEUE,
        state,
        JSON.stringify({
          to: 'é',
          password: 'x',
          deep: { apiKey: 1, list: [1.5, {}, []] },
          long: 'é'.repeat(n ? 1 : 9000),
        }),
        state === 'failed' ? JSON.stringify({ message: `\n  boom ${'x'.repeat(300)}\nmore` }) : null,
        `2026-02-0${n + 1}T00:00:00.123456Z`,
        ['created', 'retry'].includes(state) ? null : '2026-02-09',
      ],
    );
  }
}
const jobRows = (w: World) => [
  {
    text: `select id, state::text, retry_limit, completed_on is null as open, start_after > '2026-03-01' as moved,
      keep_until > '2030-02-02' as kept from pgboss.job where name = $1 order by id`,
    values: [QUEUE],
  },
  audit(w),
];

const jobs: Case[] = [
  {
    endpoint: 'GET /api/admin/jobs',
    paths: ['/api/admin/jobs'],
    before: queue,
  },
  {
    endpoint: 'GET /api/admin/jobs/$queue',
    paths: (w) =>
      [
        'failed',
        'retry',
        'active',
        'created',
        'no',
        `failed&after=2026-02-02T00:00:00.123456Z_${job(w, 1)}`,
        'failed&after=x',
      ]
        .map((state) => `/api/admin/jobs/${QUEUE}?state=${state}`)
        .concat(`/api/admin/jobs/${QUEUE}`, '/api/admin/jobs/nothing?state=failed', '/api/admin/jobs/No?state=failed'),
    before: queue,
  },
  {
    endpoint: 'GET /api/admin/jobs/$queue/$id',
    paths: (w) => [
      `/api/admin/jobs/${QUEUE}/${job(w, 0)}`,
      `/api/admin/jobs/${QUEUE}/${job(w, 2)}`,
      `/api/admin/jobs/${QUEUE}/00000000-0000-4000-8000-000000000000`,
      `/api/admin/jobs/${QUEUE}/nothing`,
      `/api/admin/jobs/nothing/${job(w, 0)}`,
    ],
    before: queue,
  },
  {
    endpoint: 'POST /api/admin/jobs/$queue/actions',
    paths: [`/api/admin/jobs/${QUEUE}/actions`, '/api/admin/jobs/nothing/actions'],
    bodies: (w) => [
      ...['retry', 'cancel', 'delete'].map((action) => ({
        action,
        ids: [0, 1, 2, 3, 4, 5, 0].map((n) => job(w, n)).join(', '),
      })),
      { action: 'delete', ids: job(w, 2) },
      { action: 'delete', ids: 'x' },
      { action: 'drop', ids: job(w, 0) },
      {},
    ],
    before: queue,
    rows: jobRows,
  },
];

// ── The lookup ──

/** An id of the shape the lookup asks about. */
const cuid = (world: World, n: number) =>
  `c${Buffer.from(short(world)).toString('hex').slice(0, 20)}${String(n).padStart(4, '0')}`;

async function findable(world: World) {
  const { db, ids } = world;
  await forget(world);
  const slug = `rgl-${short(world)}`;
  await insert(db, 'community', [
    { id: cuid(world, 1), slug, name: 'Lookup é', isPrivate: false, createdById: ids.member, createdAt: day(1) },
  ]);
  await insert(db, 'rmheet', [
    {
      id: cuid(world, 2),
      userId: ids.member,
      content: `  a\n\n  post ${'é'.repeat(100)}`,
      createdAt: day(2),
      updatedAt: day(2),
    },
  ]);
  await insert(db, 'rmheet_comment', [
    {
      id: cuid(world, 3),
      rmheetId: cuid(world, 2),
      userId: ids.other,
      content: 'c',
      createdAt: day(2),
      updatedAt: day(2),
      hiddenAt: day(3),
    },
  ]);
  await insert(db, 'content_report', [
    {
      id: cuid(world, 4),
      reporterId: ids.other,
      entityType: 'rmhark',
      entityId: cuid(world, 2),
      reason: 'SPAM',
      status: 'PENDING',
      createdAt: day(3),
    },
  ]);
  await insert(db, 'moderator_note', [
    {
      id: cuid(world, 5),
      subjectId: ids.member,
      authorId: ids.admin,
      body: 'secret',
      createdAt: day(3),
      updatedAt: day(3),
    },
  ]);
  await insert(db, 'library_document', [
    {
      id: cuid(world, 6),
      slug,
      title: 'L',
      description: '',
      pages: 1,
      pdfKey: 'library/x.pdf',
      sizeBytes: 1,
      format: 'pdf',
      createdAt: day(1),
      hidden: true,
      reported: true,
    },
  ]);
  await insert(db, 'game_jam', [
    {
      id: cuid(world, 7),
      slug,
      title: 'J',
      description: '',
      theme: 't',
      startsAt: day(1),
      submitEndsAt: day(2),
      ratingEndsAt: day(3),
      createdById: ids.member,
      createdAt: day(1),
    },
  ]);
}

const lookupAudit = (w: World) => ({
  text: `select action, "targetType", "targetId", detail from admin_audit_log
    where "adminId" = $1 and action like 'admin.lookup%' order by action, detail`,
  values: [w.ids.admin],
});

const pasted = (w: World) => [
  `@h_${w.ids.member.toLowerCase()}`,
  `h_${w.ids.other.toLowerCase()}`.slice(0, 20),
  w.ids.member,
  `/u/${w.ids.member}`,
  cuid(w, 1),
  cuid(w, 2),
  cuid(w, 3),
  cuid(w, 4),
  cuid(w, 5),
  '00000000-0000-4000-8000-000000000000',
  '12',
  `https://rmhstudios.com/c/rgl-${short(w)}`,
  `/library/rgl-${short(w)}`,
  `/jams/rgl-${short(w)}`,
  `/news/nothing`,
  `/blog/nothing`,
  '/nowhere',
  'https://example.com/x',
  '??',
];

lookup.push(
  {
    endpoint: 'GET /api/admin/lookup',
    paths: (w) =>
      pasted(w)
        .map((q) => `/api/admin/lookup?q=${encodeURIComponent(q)}`)
        .concat('/api/admin/lookup', '/api/admin/lookup?q=%20', '/api/admin/lookup?q=a%40b.co'),
    before: findable,
    rows: (w) => [lookupAudit(w)],
  },
  {
    endpoint: 'POST /api/admin/lookup',
    paths: ['/api/admin/lookup'],
    bodies: (w) => [
      { items: [...pasted(w), ' ', pasted(w)[0], 'integ-nobody@example.com'] },
      { items: [] },
      { items: [' '] },
      { items: Array.from({ length: 51 }, (_, n) => `x${n}`) },
      { items: [1] },
      {},
    ],
    before: findable,
    rows: (w) => [lookupAudit(w)],
  },
);

// ── Content moderation ──

async function content(world: World) {
  const { db, ids } = world;
  await forget(world);
  const c = (n: number) => cuid(world, 100 + n);
  const slug = `rgm-${short(world)}`;
  await db.query(`delete from notification where "userId" in ($1, $2)`, [ids.member, ids.other]);
  await db.query(`delete from user_strike where "userId" = $1`, [ids.other]);
  await db.query(`delete from feature_restriction where "userId" = $1`, [ids.other]);
  await db.query(`delete from post_hashtag where "rmheetId" = any($1)`, [[c(1), c(2), c(3)]]);
  await db.query(`delete from rmheet_edit where "rmheetId" = any($1)`, [[c(1), c(2), c(3)]]);
  await db.query(`delete from rmheet where id = any($1)`, [[c(1), c(2), c(3)]]);
  await db.query(`delete from community where id = $1`, [c(5)]);
  await db.query(`delete from group_call where id = any($1)`, [[c(6), c(7)]]);
  await db.query(`delete from vibe_page where id = any($1)`, [[c(8), c(9)]]);
  await db.query(`delete from ai_persona where id = $1`, [c(10)]);
  await db.query(`delete from hashtag where tag like 'rgm%'`);
  await db.query(`update "user" set "postCount" = 5, "bannedUntil" = null, "banReason" = null where id = $1`, [
    ids.other,
  ]);
  await insert(db, 'community', [
    { id: c(5), slug, name: 'Mod é', isPrivate: false, createdById: ids.other, createdAt: day(1), postCount: 3 },
  ]);
  const post = (n: number, more: Record<string, unknown> = {}) => ({
    id: c(n),
    userId: ids.other,
    content: `post ${n} #rgmOne #rgm2 ${'long '.repeat(20)}`,
    createdAt: day(2),
    updatedAt: day(2),
    ...more,
  });
  await insert(db, 'rmheet', [
    post(1, { communityId: c(5), pinnedCommentId: null, unlockPrice: 3 }),
    post(2, { communityId: c(5) }),
    post(3, { deletedAt: day(3), deletedByAdmin: true }),
  ]);
  await insert(db, 'hashtag', [{ id: c(20), tag: 'rgmone', postCount: 4, createdAt: day(1), updatedAt: day(1) }]);
  await insert(db, 'post_hashtag', [
    { id: c(21), hashtagId: c(20), rmheetId: c(1), createdAt: day(2) },
    { id: c(22), hashtagId: c(20), rmheetId: c(2), createdAt: day(2) },
  ]);
  await insert(db, 'rmheet_comment', [
    { id: c(4), rmheetId: c(2), userId: ids.other, content: 'reply', createdAt: day(2), updatedAt: day(2) },
  ]);
  await db.query(`update rmheet set "pinnedCommentId" = $1 where id = $2`, [c(4), c(2)]);
  await insert(db, 'group_call', [
    { id: c(6), hostId: ids.other, origin: 'ADHOC', status: 'ACTIVE', title: 'Room', createdAt: day(1) },
    { id: c(7), hostId: ids.other, origin: 'ADHOC', status: 'ACTIVE', createdAt: day(1) },
  ]);
  const vibe = (n: number, status: string) => ({
    id: c(n),
    slug: `${slug}-${n}`,
    prompt: 'a   neon city',
    html: '',
    conversationHistory: [],
    title: '',
    status,
    ownerId: ids.other,
    createdAt: day(1),
    updatedAt: day(1),
  });
  await insert(db, 'vibe_page', [vibe(8, 'ready'), vibe(9, 'removed')]);
  await insert(db, 'ai_persona', [
    { id: c(10), ownerId: ids.other, name: 'P', systemPrompt: 's', createdAt: day(1), updatedAt: day(1) },
  ]);
}

const contentRows = (w: World) => {
  const like = `${cuid(w, 100).slice(0, 21)}%`;
  const q = (text: string, value: unknown = like) => ({ text, values: [value] });
  return [
    q(`select id, content, "deletedAt" is null as live, "deletedByAdmin", "deletedBy", "pinnedCommentId" is null as unpinned,
      "editedAt" is null as unedited from rmheet where id like $1 order by id`),
    q(`select "rmheetId", content from rmheet_edit where "rmheetId" like $1 order by 1`),
    q(
      `select content, "deletedAt" is null as live, "deletedByAdmin", "deletedBy" from rmheet_comment where id like $1`,
    ),
    { text: `select tag, "postCount" from hashtag where tag like 'rgm%' order by tag` },
    q(
      `select "rmheetId", h.tag from post_hashtag l join hashtag h on h.id = l."hashtagId" where "rmheetId" like $1 order by 1, 2`,
    ),
    q(`select "postCount", "bannedUntil" is null as free from "user" where id = $1`, w.ids.other),
    q(`select name, description, "postCount" from community where id like $1`),
    q(`select id, title from group_call where id like $1 order by id`),
    q(`select id, title, description, status from vibe_page where id like $1 order by id`),
    q(`select name, tagline from ai_persona where id like $1`),
    q(
      `select reason, "entityType", "entityId", "expiresAt" is null as forever from user_strike where "userId" = $1`,
      w.ids.other,
    ),
    q(
      `select feature, reason, "expiresAt" is null as forever from feature_restriction where "userId" = $1`,
      w.ids.other,
    ),
    q(
      `select type::text, preview, "previewKey", link from notification where "userId" = $1 and "entityType" in ('moderation', 'strike')
      order by preview`,
      w.ids.other,
    ),
    {
      text: `select action, "targetType", "targetId", detail from admin_audit_log
        where "adminId" = $1 and (action like 'content.%' or action like 'user.%') order by action, "targetId", detail`,
      values: [w.ids.admin],
    },
  ];
};

lookup.push({
  endpoint: 'POST /api/admin/moderation/content',
  paths: ['/api/admin/moderation/content'],
  bodies: (w) => {
    const c = (n: number) => cuid(w, 100 + n);
    const on = (entityType: string, n: number, action: string, more: Record<string, unknown> = {}) => ({
      entityType,
      entityId: c(n),
      action,
      reason: ' because é ',
      ...more,
    });
    return [
      on('rmhark', 1, 'remove', { strike: { expiresDays: 3 }, restrict: { feature: 'post', durationDays: null } }),
      on('rmhark', 3, 'remove'),
      on('rmhark', 3, 'restore', { strike: {} }),
      on('rmhark', 1, 'restore'),
      on('rmhark', 1, 'edit', { fields: { content: '  new words  ', other: 'x' } }),
      on('rmhark', 1, 'edit', { fields: { content: ' ' } }),
      on('rmhark', 1, 'edit'),
      on('comment', 4, 'remove'),
      on('comment', 4, 'restore'),
      on('comment', 4, 'edit', { fields: { content: 'c2' }, strike: {} }),
      on('community', 5, 'remove'),
      on('community', 5, 'restore'),
      on('community', 5, 'edit', { fields: { name: 'N2', description: '' } }),
      on('community', 5, 'edit', { fields: { name: 'x'.repeat(61) } }),
      on('space', 6, 'remove', { restrict: { feature: 'space', durationDays: 2 } }),
      on('space', 7, 'remove'),
      on('space', 6, 'edit', { fields: { title: 'T2' } }),
      on('vibe', 8, 'remove'),
      on('vibe', 9, 'remove'),
      on('vibe', 9, 'restore'),
      on('vibe', 8, 'edit', { fields: { title: 'V', description: 'd' } }),
      on('persona', 10, 'remove'),
      on('persona', 10, 'edit', { fields: { tagline: 't' } }),
      on('persona', 11, 'remove'),
      on('dm', 1, 'remove'),
      on('rmhark', 1, 'drop'),
      on('rmhark', 1, 'remove', { reason: '  ' }),
      on('rmhark', 1, 'remove', { reason: 'x'.repeat(501) }),
      on('rmhark', 1, 'remove', { fields: { a: 1 } }),
      on('rmhark', 1, 'remove', { fields: [] }),
      on('rmhark', 1, 'remove', { strike: null }),
      on('rmhark', 1, 'remove', { strike: { expiresDays: 1.5 } }),
      on('rmhark', 1, 'remove', { restrict: { feature: 'post' } }),
      on('rmhark', 1, 'remove', { restrict: { feature: 'post', durationDays: 0 } }),
      { entityType: 'rmhark', entityId: '', action: 'remove', reason: 'r' },
      {},
      [],
    ];
  },
  before: content,
  rows: contentRows,
  // New rows have ids of their own on each side.
  unstable: ['restrictionId'],
});

export const adminDeskGo: Domain = {
  name: 'admin-desk-go',
  seed: async ({ db }) => {
    await db.query(`create or replace function rust_go_late_audit(by text)
      returns table (action text, target text, detail text) language plpgsql volatile as $$
      begin
        perform pg_sleep(0.3);
        return query select a.action::text, a."targetId"::text, a.detail::text from admin_audit_log a
          where a."adminId" = by and (a.action like 'library.%' or a.action like 'medschools.qa%') order by 1, 2, 3;
      end $$`);
    await db.query(`create or replace function rust_go_late_notices(like_id text)
      returns table (who text, kind text, entity text, words text, key text, params text, link text)
      language plpgsql volatile as $$
      begin
        perform pg_sleep(0.3);
        return query select n."userId"::text, n.type::text, n."entityId"::text, n.preview::text, n."previewKey"::text,
          n."previewParams"::text, n.link::text from notification n
          where n."entityType" = 'medschools-qa-limit' and n."entityId" like like_id order by 3, 4;
      end $$`);
    return {};
  },
  cases: [...library, ...medschools, ...tools, ...jobs, ...lookup],
};
