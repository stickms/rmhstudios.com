/**
 * The upkeep queues of `rmh-jobs` beside Node's (see `jobs-harness.ts`). Stored files are a folder of this test's own
 * and DeepSeek is a server on this machine.
 */
import { existsSync, mkdirSync, mkdtempSync, readdirSync, rmSync, utimesSync, writeFileSync } from 'node:fs';
import { createServer, type Server } from 'node:http';
import type { AddressInfo } from 'node:net';
import { tmpdir } from 'node:os';
import { dirname, join, relative } from 'node:path';
import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest';
import { ago, jobsDatabase, NOW, type Register } from './jobs-harness';

const store = vi.hoisted(() => {
  for (const name of ['S3_ENDPOINT', 'S3_BUCKET', 'CDN_PURGE_URL', 'REDIS_URL']) delete process.env[name];
  const dir = `${process.env.TMPDIR ?? '/tmp'}/rust-jobs-upkeep-${process.pid}`;
  process.env.LOCAL_STORAGE_DIR = dir;
  return dir;
});

const { url, client, rust, compare } = jobsDatabase('upkeep');

const q = (value: string) => `'${value}'`;
const user = (id: string) => `insert into "user" (id, "updatedAt", "createdAt") values ('${id}', now(), '${ago(200)}')`;

// ── platform.maintenance and the prunes ──
const maintenance = () => [
  user('a'),
  user('b'),
  user('c'),
  `insert into user_profile (id, "userId", coins, "updatedAt") values ('pa', 'a', 10, '${ago(1)}')`,
  ...[2, 0].map(
    (days, i) =>
      `insert into site_idempotency_key (id, "userId", idempotency, method, path, "requestHash", "createdAt")
       values ('k${i}', 'a', 'x${i}', 'POST', '/p', 'h', '${ago(days)}')`,
  ),
  ...[8, 1].map(
    (days) => `insert into outbox_event (topic, payload, "deliveredAt") values ('t', '{}', '${ago(days)}')`,
  ),
  ...['EVERYONE', 'FOLLOWING'].map(
    (now, i) =>
      `insert into rmheet (id, "userId", content, "replyControl", "updatedAt") values ('r${i}', 'a', 'x', '${now}', '${ago(3)}')`,
  ),
  ...[0, 1].map(
    (i) =>
      `insert into pile_on_guard ("postId", "authorId", status, "previousControl", "expiresAt")
       values ('r${i}', 'a', 'ACTIVE', 'EVERYONE', '${ago(1)}')`,
  ),
  // Expired short of its goal; still open; already settled.
  ...[
    ['due', ago(1), 'null'],
    ['open', ago(-3), 'null'],
    ['paid', ago(2), q(ago(2))],
  ].map(
    ([id, ends, settled]) =>
      `insert into pool (id, "creatorId", purpose, "goalCoins", raised, "expiresAt", "settledAt")
       values ('${id}', 'a', 'creator-tip', 1000, 30, '${ends}', ${settled})`,
  ),
  ...[
    ['due', 'a', 5, 'null'],
    ['due', 'b', 7, 'null'],
    ['due', 'b', 9, q(ago(1))],
    ['open', 'c', 11, 'null'],
    ['paid', 'c', 13, 'null'],
  ].map(
    ([pool, who, coins, refunded]) =>
      `insert into pool_contribution ("poolId", "userId", coins, "refundedAt") values ('${pool}', '${who}', ${coins}, ${refunded})`,
  ),
  ...[31, 29].map(
    (days) =>
      `insert into music_share (id, token, "userId", kind, subject, "rowId", payload, "expiresAt")
       values ('m${days}', 't${days}', 'a', 'song', 's', 'r', '{}', '${ago(days)}')`,
  ),
  `insert into oauth_client (id, "clientId", "redirectUris") values ('o', 'cl', '{}')`,
  ...[1, -1].map(
    (days, i) =>
      `insert into oauth_refresh_token (id, token, "clientId", "userId", "expiresAt", "createdAt", scopes)
       values ('rt${i}', 'r${i}', 'cl', 'a', '${ago(days)}', '${ago(5)}', '{}')`,
  ),
  ...[
    ['x0', "'rt0'", -1],
    ['x1', "'rt1'", -1],
    ['x2', 'null', 1],
  ].map(
    ([id, refresh, days]) =>
      `insert into oauth_access_token (id, token, "clientId", "refreshId", "expiresAt", "createdAt", scopes)
       values ('${id}', '${id}', 'cl', ${refresh}, '${ago(days as number)}', '${ago(5)}', '{}')`,
  ),
];

compare({
  tables: [
    'user',
    'user_profile',
    'coin_transaction',
    'site_idempotency_key',
    'outbox_event',
    'rmheet',
    'pile_on_guard',
    'pool',
    'pool_contribution',
    'music_share',
    'oauth_client',
    'oauth_refresh_token',
    'oauth_access_token',
  ],
  clocked: { coin_transaction: ['id', 'createdAt'], user_profile: ['id', 'createdAt', 'updatedAt'] },
  seed: maintenance,
  register: async () => [(await import('@/lib/jobs/maintenance.server')).registerMaintenanceCrons as Register],
  jobs: [{ name: 'platform.maintenance' }],
});

const communities = () => [
  user('a'),
  `insert into community (id, slug, name, "createdById") values ('c', 'c', 'c', 'a')`,
  `insert into community_mod_action ("communityId", action, "createdAt")
   select 'c', 'x', '${ago(366)}' from generate_series(1, 1500)`,
  `insert into community_mod_action ("communityId", action, "createdAt") values ('c', 'x', '${ago(364)}')`,
];

compare({
  tables: ['user', 'community', 'community_mod_action'],
  seed: communities,
  register: async () => [(await import('@/lib/communities/jobs.server')).registerCommunityCrons as Register],
  jobs: [{ name: 'communities.modlog-prune' }],
});

const cohorts = () => [
  // Signups in two whole weeks of the window, one bot, and activity by both routes.
  ...[
    ['a', 30, false],
    ['b', 30, false],
    ['c', 9, false],
    ['bot', 9, true],
    ['old', 200, false],
  ].map(
    ([id, days, bot]) =>
      `insert into "user" (id, "isBot", "updatedAt", "createdAt") values ('${id}', ${bot}, now(), '${ago(days as number)}')`,
  ),
  ...[
    ['a', 28],
    ['a', 9],
    ['c', 1],
    ['bot', 1],
  ].map(
    ([who, days]) =>
      `insert into activity ("userId", verb, kind, "entityId", at)
       values ('${who}', (enum_range(null::"ActivityVerb"))[1], 'k', 'e${days}', '${ago(days as number)}')`,
  ),
  `insert into session (id, "userId", token, "expiresAt", "updatedAt", "createdAt")
   values ('s', 'b', 's', '${ago(-1)}', now(), '${ago(16)}')`,
];

compare({
  tables: ['user', 'activity', 'session', 'cohort_retention'],
  seed: cohorts,
  register: async () => [(await import('@/lib/jobs/maintenance.server')).registerMaintenanceCrons as Register],
  jobs: [{ name: 'ops.cohort-retention' }],
});

// ── the balance ──
/** Filled in once the fake server has a port. */
const balanceEnv: Record<string, string> = {};
const asked = { list: [] as string[], answer: '' };
let deepseek: Server;
beforeAll(async () => {
  deepseek = createServer((request, response) => {
    asked.list.push(`${request.method} ${request.url} ${request.headers.authorization}`);
    response.writeHead(200, { 'content-type': 'application/json' });
    response.end(asked.answer);
  });
  await new Promise<void>((done) => deepseek.listen(0, '127.0.0.1', done));
  balanceEnv.DEEPSEEK_BASE_URL = `http://127.0.0.1:${(deepseek.address() as AddressInfo).port}/v1/`;
  balanceEnv.DEEPSEEK_API_KEY = 'test-key';
  const row = (currency: string, total: string) => ({
    currency,
    total_balance: total,
    granted_balance: '0.00',
    topped_up_balance: ' 12.345678 ',
  });
  asked.answer = JSON.stringify({ is_available: true, balance_infos: [row('USD', '110.00'), row('CNY', '3')] });
});
afterAll(() => {
  deepseek?.close();
});

const balances = () =>
  [401, 399].map(
    (days) =>
      `insert into deepseek_balance_snapshot (id, "createdAt", "hourBucket", currency, "isAvailable",
         "totalBalance", "grantedBalance", "toppedUpBalance", source)
       values ('d${days}', '${ago(days)}', '${ago(days)}', 'USD', true, 1, 1, 1, 'cron')`,
  );

// ── stored files ──
const files = (root = store): string[] =>
  !existsSync(root)
    ? []
    : readdirSync(root, { recursive: true, withFileTypes: true })
        .filter((entry) => entry.isFile())
        .map((entry) => relative(store, join(entry.parentPath, entry.name)))
        .sort();

/** A file written `days` ago. */
function put(key: string, days: number) {
  const file = join(store, key);
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, 'x');
  const at = new Date(NOW.getTime() - days * 86_400_000);
  utimesSync(file, at, at);
}
function plant() {
  rmSync(store, { recursive: true, force: true });
  for (const key of ['a', 'b', 'c', 'kept', 'linked', 'post', 'fresh', 'gone', 'recent', 'lost'])
    put(`rmharks/${key}.webp`, 100);
  put('rmharks/a-400.webp', 100);
  put('card-sound/s.mp3', 100);
  put('user-avatars/z.webp', 100);
  put('profile-pronunciation/a.webm', 8);
  put('profile-pronunciation/named.webm', 8);
  put('profile-pronunciation/new.webm', 6);
  put('rmh-research/pdf/old.pdf', 31);
  put('rmh-research/pdf/old.json', 31);
  put('rmh-research/pdf/new.pdf', 29);
}

const media = (id: string, key: string, status: string, days: number, post = 'null', attached = 'null') =>
  `insert into "Media" (id, "userId", key, url, "contentType", bytes, status, "createdAt", "postId", "attachedAt")
   values ('${id}', 'a', '${key}', 'u/${key}', 'image/webp', 1, '${status}', '${ago(days)}', ${post}, ${attached})`;
const uploads = () => [
  `insert into feature_flag (key, enabled, "rolloutPercent", "updatedAt") values ('media-sweep', true, 100, now())`,
  user('a'),
  `insert into rmheet (id, "userId", content, "updatedAt", "deletedAt") values ('dead', 'a', 'x', now(), '${ago(91)}')`,
  `insert into rmheet (id, "userId", content, "updatedAt", "deletedAt") values ('binned', 'a', 'x', now(), '${ago(89)}')`,
  `insert into rmheet (id, "userId", content, "updatedAt", "imageUrls") values ('live', 'a', 'x', now(), '{u/rmharks/linked.webp}')`,
  media('1', 'rmharks/a.webp', 'PENDING', 2),
  media('2', 'rmharks/b.webp', 'ATTACHED', 100, "'dead'"),
  media('3', 'rmharks/c.webp', 'ATTACHED', 100, 'null', q(ago(100))),
  media('4', 'rmharks/kept.webp', 'ATTACHED', 100),
  media('5', 'rmharks/linked.webp', 'PENDING', 2),
  media('6', 'rmharks/post.webp', 'ATTACHED', 100, "'binned'"),
  media('7', 'rmharks/fresh.webp', 'PENDING', 0),
  media('8', 'card-sound/s.mp3', 'PENDING', 2),
  media('9', 'user-avatars/z.webp', 'PENDING', 2),
  `insert into profile_plus ("userId", "pronunciationKey", "updatedAt") values ('a', 'profile-pronunciation/named.webm', now())`,
];

const fileTables = ['user', 'rmheet', 'Media', 'profile_plus', 'feature_flag', 'deepseek_balance_snapshot'];
const { reset, snapshot } = compare({
  tables: fileTables,
  clocked: { deepseek_balance_snapshot: ['id', 'createdAt', 'hourBucket'] },
  seed: () => [...uploads(), ...balances()],
  register: async () => [
    (await import('@/lib/media/sweep-jobs.server')).registerMediaSweepCron as Register,
    (await import('@/lib/jobs/maintenance.server')).registerMaintenanceCrons as Register,
  ],
  jobs: [{ name: 'ops.deepseek-balance', env: balanceEnv }],
});

describe.skipIf(!url)('upkeep jobs in Rust: files, and two runs at once', () => {
  afterAll(() => rmSync(store, { recursive: true, force: true }));

  it('asks for the balance as Node does', () => {
    expect(asked.list).toHaveLength(2);
    expect(new Set(asked.list)).toEqual(new Set(['GET /user/balance Bearer test-key']));
  });

  async function node(register: (boss: never) => Promise<unknown>) {
    let handler!: (jobs: unknown[]) => Promise<unknown>;
    await register({
      createQueue: async () => undefined,
      schedule: async () => undefined,
      work: async (_name: string, ...args: unknown[]) => {
        handler = args.at(-1) as typeof handler;
      },
    } as never);
    vi.useFakeTimers({ toFake: ['Date'], now: NOW });
    try {
      await handler([]);
    } finally {
      vi.useRealTimers();
    }
  }

  it.each([
    ['media.sweep', async () => (await import('@/lib/media/sweep-jobs.server')).registerMediaSweepCron],
    ['media.clip-sweep', async () => (await import('@/lib/media/sweep-jobs.server')).registerClipSweepCron],
    ['research.pdf-prune', async () => (await import('@/lib/rmh-research/pdf-prune-jobs.server')).registerPdfPruneCron],
  ] as const)(
    '%s leaves the rows and files Node leaves',
    async (name, register) => {
      await reset();
      plant();
      const before = files();
      await node((await register()) as Register);
      const after = { rows: await snapshot(), files: files() };
      expect(after.files).not.toEqual(before);

      await reset();
      plant();
      await rust(['run', name, String(NOW.getTime())], { LOCAL_STORAGE_DIR: store });
      expect({ rows: await snapshot(), files: files() }).toEqual(after);
    },
    60_000,
  );

  it('refunds each contribution once when two runs meet', async () => {
    const refunds = async () =>
      (
        await client.query(
          `select "recipientId" || ' ' || amount as r from coin_transaction where "entityType" = 'pool' order by 1`,
        )
      ).rows.map((row: { r: string }) => row.r);
    await client.query(`truncate "user", coin_transaction, pool cascade`);
    for (const statement of maintenance().filter((s) => /into ("user"|user_profile |pool )|into pool_/.test(s)))
      await client.query(statement);
    await client.query(
      `insert into pool_contribution ("poolId", "userId", coins) select 'due', 'c', 1 from generate_series(1, 450)`,
    );
    await Promise.all([1, 2].map(() => rust(['run', 'platform.maintenance', String(NOW.getTime())])));
    const paid = await refunds();
    expect(paid).toHaveLength(452);
    const { rows } = await client.query(
      `select (select sum(coins)::int from user_profile where "userId" = 'c') as c,
              (select "refundedAt" is not null from pool where id = 'due') as marked`,
    );
    expect(rows[0].marked).toBe(true);
    expect(rows[0].c - 450).toBeGreaterThan(0);
  }, 60_000);
});
