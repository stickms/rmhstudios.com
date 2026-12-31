/**
 * The jobs `rmh-jobs` may take over (web-rs/crates/jobs), each run by the handler the `jobs` worker registers and by
 * Rust on the same rows: both must leave the same database. And the queue itself: Rust takes the jobs of the names it
 * is given and no other.
 *
 * Needs a migrated database that may be emptied, and the built binary:
 *   RUST_JOBS_DATABASE_URL=postgres://…/rmh_jobs pnpm db:migrate (with it as DATABASE_URL)
 *   (cd web-rs && cargo build -p site-jobs)
 *   RUST_JOBS_DATABASE_URL=… pnpm test scripts/web-rs/__tests__/rust-jobs.test.ts
 * Without the variable it is skipped, and says nothing about the jobs.
 */
import { execFile, spawn } from 'node:child_process';
import { join } from 'node:path';
import { promisify } from 'node:util';
import { Client } from 'pg';
import { PgBoss } from 'pg-boss';
import { afterAll, beforeAll, describe, expect, it, vi } from 'vitest';
import { RUST_JOB_NAMES } from '@/server/jobs/rust-jobs';

const url = vi.hoisted(() => {
  const given = process.env.RUST_JOBS_DATABASE_URL;
  if (given) process.env.DATABASE_URL = given;
  return given;
});

const binary = join(__dirname, '../../../web-rs/target/debug/rmh-jobs');
const DAY = 86_400_000;
const NOW = new Date(Math.floor(Date.now() / 1000) * 1000);
/** A moment `days` and `ms` before NOW, as the columns hold it. */
const ago = (days: number, ms = 0) => new Date(NOW.getTime() - days * DAY - ms).toISOString().replace('Z', '');

const TABLES = [
  'user',
  'user_achievement',
  'achievement_rarity',
  'security_event',
  'user_mute',
  'handle_change',
  'sync_tombstone',
  'chat',
  'chat_message',
  'chat_message_edit',
  'chat_pin',
  'content_report',
  'rmhtube_room',
  'rmhtube_chat_message',
  'Song',
  'Chart',
  'ChartRevision',
  'DreamRiftCoopRun',
  'profile_plus',
  'profile_visit_day',
  'session',
  'verification',
  'notification',
  'rmheet',
  'rmheet_comment',
  'rmheet_comment_view',
  'discord_vibe_launch',
];

function seed(): string[] {
  const at = (days: number, ms = 0) => `'${ago(days, ms)}'`;
  const user = (id: string, extra = '', value = '') =>
    `insert into "user"(id,"updatedAt"${extra}) values ('${id}',${at(0)}${value})`;
  const chartId = '00000000-0000-4000-8000-000000000001';
  return [
    user('u1'),
    user('u2'),
    user('gone', ',"banReason"', ",'account_deleted'"),
    user('banned', ',"bannedUntil"', `,${at(-30)}`),
    ...['u1:a', 'u2:a', 'banned:a', 'u1:b', 'banned:c'].map((pair) => {
      const [who, what] = pair.split(':');
      return `insert into user_achievement(id,"userId","achievementId","updatedAt") values ('${pair}','${who}','${what}',${at(0)})`;
    }),
    `insert into achievement_rarity("achievementId",holders,pct,"computedAt") values ('a',9,9,${at(1)}),('old',1,1,${at(1)})`,
    ...[400, 365, 364, 1].map(
      (d) => `insert into security_event("userId",kind,"createdAt") values ('u1','k',${at(d)}),('u2','k',${at(d, 1)})`,
    ),
    // Expired, at the moment, later, and for ever.
    `insert into user_mute(id,"muterId","mutedId","expiresAt") values ('m1','u1','u2',${at(1)}),('m2','u2','u1',${at(0)}),('m3','u1','gone',${at(-1)}),('m4','u2','gone',null)`,
    ...[
      ['h1', 'gone', 31],
      ['h2', 'gone', 30],
      ['h3', 'gone', 29],
      ['h4', 'u1', 90],
    ].map(
      ([id, who, d]) =>
        `insert into handle_change(id,"userId","oldHandle","newHandle","createdAt") values ('${id}','${who}','o','n',${at(d as number)})`,
    ),
    ...[91, 90, 89].map(
      (d) =>
        `insert into sync_tombstone("userId",kind,"entityId","deletedAt") values ('u1','deck','e${d}',${at(d)}),('u1','deck','f${d}',${at(d, 1)})`,
    ),
    `insert into chat(id,kind) values ('dm','dm'),('group','group')`,
    // Expired, to expire, never; reported ones in a DM and in a group.
    ...(['dm', 'group'] as const).flatMap((chat) =>
      (
        [
          ['x', at(1)],
          ['now', at(0)],
          ['later', at(-1)],
          ['never', 'null'],
          ['reported', at(1)],
          ['dismissed', at(1)],
        ] as const
      ).flatMap(([name, expires]) => [
        `insert into chat_message(id,"chatId","senderId",content,"expiresAt") values ('${chat}-${name}','${chat}','u1','c',${expires})`,
        `insert into chat_pin(id,"scopeKey","messageId","pinnedById") values ('p-${chat}-${name}','s','${chat}-${name}','u1')`,
      ]),
    ),
    `insert into content_report(id,"reporterId",reason,"entityType","entityId",status) values
      ('r1','u2','SPAM','dm','dm-reported','PENDING'),('r2','u2','SPAM','dm','dm-dismissed','DISMISSED'),
      ('r3','u2','SPAM','dm','group-reported','PENDING'),('r4','u2','SPAM','dm','reviewing','REVIEWING'),
      ('r5','u2','SPAM','tube-chat','t3','PENDING')`,
    ...['reviewing', 'plain', 'fresh'].map(
      (name) => `insert into chat_message(id,"chatId","senderId",content) values ('${name}','dm','u1','c')`,
    ),
    `insert into chat_message_edit(id,"messageId",content,"replacedAt") values
      ('e1','reviewing','c',${at(40)}),('e2','plain','c',${at(40)}),('e3','plain','c',${at(30)}),('e4','fresh','c',${at(1)}),
      ('e5','plain','c',${at(30, 1)}),('e6','dm-dismissed','c',${at(40)}),('e7','dm-reported','c',${at(40)})`,
    `insert into rmhtube_room(id,"hostId","updatedAt") values ('room','u1',${at(0)}),('quiet','u1',${at(0)})`,
    // 205 messages in a busy room, all old but two; a quiet room keeps even ancient ones.
    `insert into rmhtube_chat_message(id,"roomId","userId","userName",content,"createdAt")
      select 't'||i,'room','u1','n','c', timestamp ${at(200)} + i * interval '1 minute' from generate_series(1,205) i`,
    `update rmhtube_chat_message set "createdAt" = ${at(1)} where id in ('t1','t2')`,
    `insert into rmhtube_chat_message(id,"roomId","userId","userName",content,"createdAt") values ('q','quiet','u1','n','c',${at(900)})`,
    `insert into "Song"(id,title,artist,duration,"audioUrl","uploadedBy","updatedAt") values ('s','t','a',1,'u','u1',${at(0)})`,
    `insert into "Chart"(id,"songId","authorId",difficulty,name,notes,"chartHash","updatedAt") values ('${chartId}','s','u1','d','n','[]','h',${at(0)})`,
    // Thirty-five autosaves of one day, a second day twice, days past the window, a named and a published one.
    ...Array.from(
      { length: 35 },
      (_, i) =>
        `insert into "ChartRevision"("chartId",notes,kind,"createdAt") values ('${chartId}','[]','autosave',${at(1, i)})`,
    ),
    ...[
      ['autosave', at(3)],
      ['autosave', at(3, 1)],
      ['autosave', at(31)],
      ['autosave', at(40)],
      ['manual', at(50)],
      ['publish', at(50)],
    ].map(
      ([kind, when]) =>
        `insert into "ChartRevision"("chartId",notes,kind,"createdAt") values ('${chartId}','[]','${kind}',${when})`,
    ),
    `insert into "DreamRiftCoopRun"(id,players,"startedAt","finishedAt") values
      ('old','[]',${at(2)},null),('edge','[]',${at(1)},null),('new','[]',${at(0)},null),('done','[]',${at(9)},${at(9)}),('before','[]',null,null)`,
    `insert into profile_plus("userId","updatedAt") values ('u1',${at(0)})`,
    ...[0, 1, 2, 3, 30].map(
      (d) => `insert into profile_visit_day("profileId",day,visitor) values ('u1',${at(d)},'v${d}')`,
    ),
    `insert into session(id,"userId",token,"expiresAt","updatedAt") values ('s1','u1','a',${at(1)},${at(0)}),('s2','u1','b',${at(-1)},${at(0)}),('s3','u1','c',${at(0)},${at(0)})`,
    `insert into verification(id,identifier,value,"expiresAt") values ('v1','i','v',${at(1)}),('v2','i','v',${at(-1)})`,
    `insert into notification(id,"userId",type,"createdAt") select 'n'||i, 'u1', 'FOLLOW', timestamp ${at(1)} - i * interval '1 minute' from generate_series(1,1003) i`,
    `insert into notification(id,"userId",type,"createdAt") values ('old','u2','FOLLOW',${at(91)}),('edge','u2','FOLLOW',${at(90)}),('new','u2','FOLLOW',${at(1)})`,
    `insert into rmheet(id,"userId",content,"updatedAt","deletedAt","deletedByAdmin") values
      ('live','u1','c',${at(0)},null,false),('gone','u1','c',${at(0)},${at(40)},false),('held','u1','c',${at(0)},${at(40)},true),('recent','u1','c',${at(0)},${at(1)},false)`,
    `insert into rmheet_comment(id,"rmheetId","userId",content,"updatedAt") values ('c','live','u1','c',${at(0)})`,
    `insert into rmheet_comment_view(id,"commentId","userId","createdAt") values ('w1','c','u1',${at(91)}),('w2','c','u2',${at(89)})`,
    `insert into discord_vibe_launch(id,"channelId",slug,"createdAt") values ('l1','c','s',${at(0, 31 * 60_000)}),('l2','c','s',${at(0, 29 * 60_000)})`,
  ];
}

type Handler = (jobs?: unknown[]) => Promise<unknown>;

/** The handlers as the jobs worker registers them, by queue. */
async function nodeHandlers(): Promise<Map<string, Handler>> {
  const handlers = new Map<string, Handler>();
  const boss = {
    createQueue: async () => undefined,
    schedule: async () => undefined,
    work: async (name: string, ...args: unknown[]) => {
      handlers.set(name, args.at(-1) as Handler);
    },
  };
  const registrations = await Promise.all([
    import('@/lib/jobs/maintenance.server').then((m) => m.registerMaintenanceCrons),
    import('@/lib/auth/security-log.server').then((m) => m.registerSecurityLogPrune),
    import('@/lib/moderation/mute-expiry-jobs.server').then((m) => m.registerMuteExpiryCron),
    import('@/lib/account/handle-change-jobs.server').then((m) => m.registerHandleChangeCron),
    import('@/lib/sync/tombstones.server').then((m) => m.registerTombstonePruneCron),
    import('@/lib/messages/edit-history.server').then((m) => m.registerMessageEditPruneCron),
    import('@/lib/rmhtube/chat-reports.server').then((m) => m.registerChatPruneCron),
    import('@features/slice-it/engine/revision-prune.server').then((m) => m.registerRevisionPruneCron),
    import('@features/dream-rift/engine/coop-prune.server').then((m) => m.registerCoopPruneCron),
    import('@/lib/profile/visit-sweep.server').then((m) => m.registerProfileVisitSweepCron),
    import('@/lib/chat-plus/expiry.server').then((m) => m.registerChatExpiryCron),
    import('@/lib/cleanup-job.server').then((m) => m.registerCleanupCron),
  ]);
  for (const register of registrations) await register(boss as never);
  return handlers;
}

describe.skipIf(!url)('jobs in Rust, beside Node', () => {
  const client = new Client({ connectionString: url });

  async function reset(): Promise<void> {
    await client.query(`truncate ${TABLES.map((t) => `"${t}"`).join(',')} restart identity cascade`);
    for (const statement of seed()) await client.query(statement);
  }

  async function snapshot(): Promise<Record<string, string[]>> {
    const out: Record<string, string[]> = {};
    for (const table of TABLES) {
      // When a rarity was computed is the database's own clock.
      const row = table === 'achievement_rarity' ? `to_jsonb(t) - 'computedAt'` : 'to_jsonb(t)';
      const { rows } = await client.query(`select (${row})::text as r from "${table}" t order by 1`);
      out[table] = rows.map((r: { r: string }) => {
        // A moment the seed did not give (a column's default) is that of the insert, which differs between the two
        // seedings. It is just after NOW; what the seed gives is at or before it, or days after.
        const read = JSON.parse(r.r) as Record<string, unknown>;
        for (const [key, value] of Object.entries(read)) {
          if (typeof value !== 'string' || !/^\d{4}-\d\d-\d\dT/.test(value)) continue;
          const since = Date.parse(`${value}Z`) - NOW.getTime();
          if (since > 0 && since < DAY / 2) delete read[key];
        }
        return JSON.stringify(read);
      });
      out[table].sort();
    }
    return out;
  }

  const rust = (name: string, env: Record<string, string> = {}) =>
    promisify(execFile)(binary, ['run', name, String(NOW.getTime())], {
      env: { DATABASE_URL: url!, ...env },
    });

  beforeAll(async () => {
    await client.connect();
  });
  afterAll(async () => {
    await client.end();
  });

  const settings: Array<[string, Record<string, string>]> = [
    ...RUST_JOB_NAMES.map((name): [string, Record<string, string>] => [name, {}]),
    [
      'ops.data-cleanup',
      {
        CLEANUP_HARD_DELETE_POSTS: 'true',
        CLEANUP_NOTIFICATION_MAX_PER_USER: '2',
        CLEANUP_BATCH_SIZE: '1',
        CLEANUP_MAX_BATCHES: '3',
      },
    ],
  ];

  it.each(settings)(
    '%s %o leaves what Node leaves',
    async (name, env) => {
      for (const [key, value] of Object.entries(env)) vi.stubEnv(key, value);
      const handler = (await nodeHandlers()).get(name)!;
      await reset();
      const before = await snapshot();

      vi.useFakeTimers({ toFake: ['Date'], now: NOW });
      try {
        await handler([]);
      } finally {
        vi.useRealTimers();
        vi.unstubAllEnvs();
      }
      const node = await snapshot();
      expect(node, 'the rows give the job something to do').not.toEqual(before);

      await reset();
      await rust(name, env);
      expect(await snapshot()).toEqual(node);
    },
    60_000,
  );

  it('takes from the queue the jobs it is given and no other, and keeps a failed one for a retry', async () => {
    const boss = new PgBoss({ connectionString: url!, supervise: false, schedule: false });
    await boss.start();
    const names = ['security-log.prune', 'moderation.mutes.expire', 'profile.visit-sweep'];
    for (const name of names) {
      await boss.deleteQueue(name).catch(() => undefined);
      await boss.createQueue(name, { retryLimit: 1, retryDelay: 600 });
      await boss.send(name, {});
    }
    await reset();
    // `profile.visit-sweep` fails: its table is not there.
    await client.query('alter table profile_visit_day rename to profile_visit_day_away');
    const worker = spawn(binary, [], {
      env: { DATABASE_URL: url!, JOBS_RUST: 'security-log.prune, profile.visit-sweep,outbox.drain' },
      stdio: 'ignore',
    });
    const state = async (name: string) => {
      const { rows } = await client.query(
        'select state::text, retry_count, output, start_after > now() as later from pgboss.job where name = $1',
        [name],
      );
      return rows[0] as { state: string; retry_count: number; output: unknown; later: boolean };
    };
    try {
      await vi.waitFor(
        async () => {
          expect((await state('security-log.prune')).state).toBe('completed');
          expect((await state('profile.visit-sweep')).state).toBe('retry');
        },
        { timeout: 20_000, interval: 200 },
      );
      expect((await state('profile.visit-sweep')).later).toBe(true);
      expect(JSON.stringify((await state('profile.visit-sweep')).output)).toContain('profile_visit_day');
      expect((await state('moderation.mutes.expire')).state).toBe('created');
    } finally {
      const ended = new Promise((resolve) => worker.once('exit', resolve));
      worker.kill('SIGTERM');
      expect(await ended).toBe(0);
      await client.query('alter table profile_visit_day_away rename to profile_visit_day');
      for (const name of names) await boss.deleteQueue(name);
      await boss.stop({ graceful: false });
    }
  }, 60_000);
});
