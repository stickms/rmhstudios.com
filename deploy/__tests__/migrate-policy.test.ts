import { spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { recordRelease } from '../release-state.mjs';

/**
 * deploy/migrate-policy.sh decides whether deploy.sh may skip `prisma migrate deploy`. Skipping a
 * needed migration ships code against a schema it does not have, so the tests are mostly about the doubts that must
 * keep the check, and one about the case it exists for. Runs against a real git repository and a real journal.
 */
const POLICY = resolve('deploy/migrate-policy.sh');
let repo: string;
let journal: string;
const sha: Record<string, string> = {};

function git(...args: string[]) {
  const result = spawnSync('git', args, { cwd: repo, encoding: 'utf8' });
  if (result.status !== 0) throw new Error(`git ${args.join(' ')}: ${result.stderr}`);
  return result.stdout.trim();
}
function commit(name: string, file: string, content: string) {
  mkdirSync(join(repo, file, '..'), { recursive: true });
  writeFileSync(join(repo, file), content);
  git('add', '-A');
  git('commit', '-q', '-m', name);
  sha[name] = git('rev-parse', 'HEAD');
}

// policy(force, lastSha, lastId, migrating, target) → "SKIP|RUN: <reason>"
function policy(args: string[], extra = '') {
  const quoted = args.map((a) => `'${a}'`).join(' ');
  const result = spawnSync(
    '/bin/bash',
    ['-c', `. ${POLICY}\n${extra}\nif migrate_check_skippable ${quoted}; then echo "SKIP: $MIGRATE_POLICY_REASON"; else echo "RUN: $MIGRATE_POLICY_REASON"; fi`],
    { cwd: repo, encoding: 'utf8', env: { ...process.env, GIT_BIN: 'git' }, timeout: 10_000 },
  );
  return result.stdout.trim();
}
function lastMigrating(self: string) {
  const result = spawnSync('/bin/bash', ['-c', `. ${POLICY}\nmigrate_last_migrating_release '${journal}' '${self}'`], {
    encoding: 'utf8',
    timeout: 10_000,
  });
  return result.stdout.trim();
}

beforeAll(() => {
  repo = mkdtempSync(join(tmpdir(), 'rmh-migrate-policy-'));
  journal = join(repo, '.journal');
  git('init', '-q');
  git('config', 'user.email', 'test@example.invalid');
  git('config', 'user.name', 'test');
  git('config', 'commit.gpgsign', 'false');
  commit('base', 'prisma/migrations/0001_init/migration.sql', 'CREATE TABLE a (id int);\n');
  commit('ui', 'app/page.tsx', 'export {}\n');
  commit('schema-only', 'prisma/schema/user.prisma', 'model User { id Int @id }\n');
  commit('migration', 'prisma/migrations/0002_b/migration.sql', 'CREATE TABLE b (id int);\n');
  commit('lock', 'prisma/migrations/migration_lock.toml', 'provider = "postgresql"\n');
});
afterAll(() => {
  if (repo) rmSync(repo, { recursive: true, force: true });
});

describe.skipIf(process.platform === 'win32')('migration check policy', () => {
  const ok = (target: string, last = sha.base, migrating = 'release-last success') =>
    policy(['0', last, 'release-last', migrating, target]);

  it('skips when nothing under prisma/migrations changed since the last successful release', () => {
    expect(ok(sha.ui)).toMatch(/^SKIP: nothing under prisma\/migrations changed since the last successful release/);
    // A schema file without a migration is not something `migrate deploy` would apply.
    expect(ok(sha['schema-only'])).toMatch(/^SKIP/);
  });

  it('runs the check when a migration (or the migration lock) changed', () => {
    expect(ok(sha.migration)).toBe(`RUN: prisma/migrations changed since ${sha.base.slice(0, 12)}`);
    expect(ok(sha.lock, sha.migration)).toMatch(/^RUN: prisma\/migrations changed/);
  });

  it('runs the check on DEPLOY_FORCE_MIGRATE_CHECK=1', () => {
    expect(policy(['1', sha.base, 'release-last', 'release-last success', sha.ui])).toBe(
      'RUN: DEPLOY_FORCE_MIGRATE_CHECK=1',
    );
  });

  it('runs the check with no successful release on record', () => {
    expect(policy(['0', '', '', '', sha.ui])).toMatch(/^RUN: no successful release on record/);
    expect(policy(['0', sha.base, '', 'release-last success', sha.ui])).toMatch(/^RUN: no successful release/);
  });

  it('runs the check when a later release reached the migrate stage and did not succeed', () => {
    expect(policy(['0', sha.base, 'release-last', 'release-later fail', sha.ui])).toMatch(
      /^RUN: the last release to reach the migrate stage \(release-later fail\) is not the last successful one/,
    );
    expect(policy(['0', sha.base, 'release-last', 'release-later rolledback', sha.ui])).toMatch(/^RUN/);
    expect(policy(['0', sha.base, 'release-last', 'release-last fail', sha.ui])).toMatch(/^RUN/);
    expect(policy(['0', sha.base, 'release-last', '', sha.ui])).toMatch(/none on record/);
    expect(policy(['0', sha.base, 'release-last', 'unreadable release-x.json', sha.ui])).toMatch(/^RUN/);
  });

  it('runs the check when the last successful commit is not in this clone, or git diff fails', () => {
    expect(ok(sha.ui, 'f'.repeat(40))).toBe(`RUN: the last successful commit ${'f'.repeat(12)} is not in this clone`);
    expect(ok('e'.repeat(40))).toMatch(/^RUN: git diff against .* failed/);
    expect(ok('not-a-sha')).toBe('RUN: no target commit to compare');
  });
});

describe.skipIf(process.platform === 'win32')('the last release to reach the migrate stage', () => {
  const s = 'a'.repeat(40);
  it('is the newest other release whose events include `migrate`, whatever its phase now', () => {
    rmSync(journal, { recursive: true, force: true });
    expect(lastMigrating('release-me')).toBe('');
    let now = 1_000;
    const record = (id: string, ...phases: string[]) => {
      for (const phase of phases) recordRelease(journal, id, s, phase, (now += 1_000));
    };
    record('release-old', 'queued', 'lock-acquired', 'migrate', 'success');
    expect(lastMigrating('release-me')).toBe('release-old success');
    // Queued, superseded and skipped releases never reached the migrate stage: they do not count.
    record('release-queued', 'queued');
    record('release-superseded', 'queued', 'superseded');
    record('release-skipped', 'queued', 'lock-acquired');
    expect(lastMigrating('release-me')).toBe('release-old success');
    // A release that migrated and then failed does.
    record('release-failed', 'queued', 'lock-acquired', 'migrate', 'services', 'fail');
    expect(lastMigrating('release-me')).toBe('release-failed fail');
    // The running release itself is never the answer.
    record('release-me', 'queued', 'lock-acquired', 'migrate');
    expect(lastMigrating('release-me')).toBe('release-failed fail');
    // live.json / last-successful.json are not release records.
    writeFileSync(join(journal, 'live.json'), '{"id":"release-x"}');
    expect(lastMigrating('release-me')).toBe('release-failed fail');
  });

  it('reports a record it cannot read, which the policy treats as doubt', () => {
    writeFileSync(join(journal, 'release-broken.json'), '{not json');
    expect(lastMigrating('release-me')).toBe('unreadable release-broken.json');
    rmSync(join(journal, 'release-broken.json'));
  });
});

/**
 * deploy.sh runs one `migrate deploy` container. It retries a failure that never reached the migrations (a container
 * that did not start, a database that refused the connection) and fails the release at once on everything else.
 */
describe.skipIf(process.platform === 'win32')('telling an unreachable database from a migration failure', () => {
  const kind = (output: string) =>
    spawnSync('/bin/bash', ['-c', `. ${POLICY}\nmigrate_failure_kind "$OUT"`], {
      encoding: 'utf8',
      env: { ...process.env, OUT: output },
      timeout: 10_000,
    }).stdout.trim();
  const unreachable = (output: string) =>
    spawnSync('/bin/bash', ['-c', `. ${POLICY}\nmigrate_output_unreachable "$OUT"`], {
      encoding: 'utf8',
      env: { ...process.env, OUT: output },
      timeout: 10_000,
    }).status === 0;
  const header =
    'Prisma schema loaded from prisma/schema\nDatasource "db": PostgreSQL database "rmh", schema "public" at "db:5432"\n\n';

  it('retries the connection errors that come before any migration', () => {
    expect(unreachable(`${header}Error: P1001: Can't reach database server at \`db:5432\``)).toBe(true);
    expect(unreachable(`${header}Error: P1002: The database server at \`db:5432\` was reached but timed out.`)).toBe(
      true,
    );
    expect(unreachable(`${header}Error: P1000: Authentication failed against database server`)).toBe(true);
    expect(unreachable('Error: P1017: Server has closed the connection.')).toBe(true);
  });

  // The old `migrate status` loop retried every failure that had not reached the database; these are the ones Prisma
  // reports without a P10xx code.
  it('retries Postgres refusing connections while it starts or has no slot left', () => {
    expect(kind(`${header}Error: Schema engine error:\nFATAL: the database system is starting up`)).toBe('unreachable');
    expect(kind(`${header}Error: Schema engine error:\nFATAL: sorry, too many clients already`)).toBe('unreachable');
    expect(kind(`${header}Error: Schema engine error:\nERROR: 57P03`)).toBe('unreachable');
    expect(kind(`${header}Error: connect ECONNREFUSED 10.0.0.5:5432`)).toBe('unreachable');
  });

  it('retries a container that never started, and says so apart from the database', () => {
    expect(kind('Error response from daemon: failed to create task for container: context deadline exceeded')).toBe(
      'no-prisma',
    );
    expect(
      kind('Error response from daemon: OCI runtime create failed: runc create failed: unable to start container'),
    ).toBe('no-prisma');
    expect(kind('')).toBe('no-prisma');
    expect(unreachable('')).toBe(false);
  });

  it('never retries a migration that started, a failed migration on record, or Prisma output it does not know', () => {
    expect(
      kind(
        `${header}2 migrations found in prisma/migrations\n\nApplying migration \`0002_b\`\nError: P1017: Server has closed the connection.`,
      ),
    ).toBe('failed');
    expect(kind(`${header}Error: P3009\n\nmigrate found failed migrations in the target database`)).toBe('failed');
    expect(kind(`${header}Error: P3018\n\nA migration failed to apply.\ncanceling statement due to lock timeout`)).toBe(
      'failed',
    );
    expect(kind(`${header}Error: something new`)).toBe('failed');
    // A connection error after a migration started is still a migration failure.
    expect(kind(`${header}Applying migration \`0002_b\`\nFATAL: the database system is shutting down`)).toBe('failed');
    expect(unreachable(`${header}Error: something new`)).toBe(false);
  });
});
