/**
 * Applies the migrations in `drizzle/` that a database does not have yet.
 *
 *     node scripts/db/migrate.mjs                      # apply what is pending
 *     node scripts/db/migrate.mjs status               # list it; exit 1 when anything is pending or failed
 *     node scripts/db/migrate.mjs resolve <name> applied|rolled-back   # after a failure was put right by hand
 *
 * Why not Drizzle's own `migrate()`: it runs every pending file in one transaction, and 101 of ours build an index
 * CONCURRENTLY, which Postgres refuses inside one. A file here runs the way the first 576 were written for: with a `$$`
 * body in it, as one transaction; with none, one statement after another and each on its own.
 *
 * Each file is recorded in `schema_migration` before it runs and marked when it ends. One that failed stays recorded,
 * and nothing more is applied until somebody has looked: part of it may be in the database. What an earlier release's
 * `prisma migrate` recorded is taken over, on every run, so that a release rolled back and forward keeps one history.
 *
 * The connection is `DATABASE_DIRECT_URL`, or `DATABASE_URL`: never through PgBouncer, whose transaction mode loses the
 * session lock that keeps two deploys apart. Exit codes, which deploy/migrate-policy.sh reads: 0 done, 1 a migration
 * failed or is recorded as failed, 3 the database could not be reached and nothing ran.
 *
 * Plain JavaScript with `pg` alone: it runs from the web image.
 */
import { createHash } from 'node:crypto';
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import pg from 'pg';

export const MIGRATIONS = join(dirname(fileURLToPath(import.meta.url)), '..', '..', 'drizzle');
const TABLE = 'schema_migration';
/** The number `prisma migrate` locks on, so that an older release's deploy and this one keep out of each other's way. */
const LOCK = 72707369;
const LOCK_WAIT_MS = 10_000;

/** SQLSTATEs and socket errors of a database that is not there yet, as opposed to a migration that is wrong. */
const UNREACHABLE = /^(08|28|3D000|53300|57P0[123]|ECONN|ENOTFOUND|EAI_AGAIN|ETIMEDOUT|EPIPE|EHOSTUNREACH)/;

export class MigrationError extends Error {}

/** @returns {{ name: string, sql: string, checksum: string }[]} in the order they apply */
export function readMigrations(/** @type {string} */ dir = MIGRATIONS) {
  return readdirSync(dir, { withFileTypes: true })
    .filter((entry) => entry.isDirectory() && existsSync(join(dir, entry.name, 'migration.sql')))
    .map((entry) => entry.name)
    .sort()
    .map((name) => {
      const sql = readFileSync(join(dir, name, 'migration.sql'), 'utf8');
      return { name, sql, checksum: createHash('sha256').update(sql).digest('hex') };
    });
}

/**
 * What to send for a script: all of it at once when it has a `$$` body, and otherwise its statements, split at the
 * semicolons that end one (not those in a string, a quoted name or a comment).
 * @returns {string[]}
 */
export function splitStatements(/** @type {string} */ sql) {
  const token =
    /--[^\n]*|\/\*[\s\S]*?\*\/|\b[eE]'(?:[^'\\]|\\[\s\S]|'')*'|'(?:[^']|'')*'|"(?:[^"]|"")*"|\$(?:[A-Za-z_]\w*)?\$|;/g;
  const statements = [];
  let from = 0;
  let says = '';
  let last = 0;
  for (const match of sql.matchAll(token)) {
    says += sql.slice(last, match.index);
    last = match.index + match[0].length;
    if (match[0].startsWith('$')) return [sql];
    if (match[0] !== ';') {
      if (!/^(--|\/\*)/.test(match[0])) says += match[0];
      continue;
    }
    if (says.trim()) statements.push(sql.slice(from, match.index).trim());
    from = last;
    says = '';
  }
  if ((says + sql.slice(last)).trim()) statements.push(sql.slice(from).trim());
  return statements;
}

async function openHistory(/** @type {pg.Client} */ client, /** @type {(line: string) => void} */ log = () => {}) {
  await client.query(`create table if not exists ${TABLE} (
    name text primary key,
    checksum text not null,
    started_at timestamptz not null default now(),
    finished_at timestamptz,
    error text
  )`);
  const { rows } = await client.query(`select to_regclass('_prisma_migrations') is not null as old,
    to_regclass('"user"') is not null and not exists (select from ${TABLE}) as pushed`);
  if (!rows[0].old) {
    if (rows[0].pushed)
      throw new MigrationError(
        'This database has tables and no record of migrations: it was made by the old `pnpm db:push`. ' +
          'Drop it, create it empty and run this again; to keep its rows, copy them out first.',
      );
    // Three migrations of 2026 read when an earlier one ran from this table. Gone with the connection.
    await client.query(`create temp view _prisma_migrations as select name as migration_name, started_at, finished_at,
      null::timestamptz as rolled_back_at from ${TABLE}`);
    return;
  }
  // A failure is taken over once, with the rest: after that `resolve` here is what settles it.
  const { rowCount } = await client.query(`insert into ${TABLE} (name, checksum, started_at, finished_at, error)
    select distinct on (migration_name) migration_name, checksum, started_at, finished_at, logs
    from _prisma_migrations where rolled_back_at is null and (finished_at is not null or not exists (select from ${TABLE}))
    order by migration_name, started_at desc on conflict do nothing`);
  if (rowCount) log(`Took over the history of ${rowCount} migrations from _prisma_migrations.`);
}

async function lock(/** @type {pg.Client} */ client) {
  const until = Date.now() + LOCK_WAIT_MS;
  for (;;) {
    const { rows } = await client.query('select pg_try_advisory_lock($1) as held', [LOCK]);
    if (rows[0].held) return;
    if (Date.now() > until) throw Object.assign(new Error('another migration run holds the lock'), { code: '57P03' });
    await new Promise((resolve) => setTimeout(resolve, 250));
  }
}

/**
 * @param {pg.Client} client a connected client
 * @param {{ dir?: string, log?: (line: string) => void }} [options]
 * @returns {Promise<string[]>} the names of the migrations applied
 */
export async function migrate(client, { dir = MIGRATIONS, log = () => {} } = {}) {
  await lock(client);
  try {
    await openHistory(client, log);
    const pending = await pendingOf(client, dir);
    log(`${pending.length} pending of ${readMigrations(dir).length} migrations.`);
    for (const { name, sql, checksum } of pending) {
      log(`Applying migration ${name}`);
      await client.query(`insert into ${TABLE} (name, checksum) values ($1, $2)`, [name, checksum]);
      try {
        for (const statement of splitStatements(sql)) await client.query(statement);
      } catch (error) {
        // The file may have opened a transaction of its own.
        await client.query('rollback').catch(() => {});
        const reason = error instanceof Error ? error.message : String(error);
        await client.query(`update ${TABLE} set error = $2 where name = $1`, [name, reason]).catch(() => {});
        throw new MigrationError(`Migration ${name} failed: ${reason}`, { cause: error });
      }
      // A migration may set a session's search_path or timeouts; the next one starts without them.
      await client.query('reset search_path');
      await client.query(`update ${TABLE} set finished_at = now() where name = $1`, [name]);
    }
    return pending.map((one) => one.name);
  } finally {
    await client.query('select pg_advisory_unlock($1)', [LOCK]).catch(() => {});
  }
}

async function pendingOf(/** @type {pg.Client} */ client, /** @type {string} */ dir) {
  const { rows } = await client.query(`select name, finished_at, error from ${TABLE}`);
  const failed = rows.find((row) => !row.finished_at);
  if (failed)
    throw new MigrationError(
      `Migration ${failed.name} is recorded as failed${failed.error ? `: ${failed.error}` : ' or still running'}. ` +
        `Put the database right, then: node scripts/db/migrate.mjs resolve ${failed.name} applied|rolled-back`,
    );
  const done = new Set(rows.map((row) => row.name));
  return readMigrations(dir).filter((one) => !done.has(one.name));
}

async function main(/** @type {string[]} */ [command = 'apply', name, outcome]) {
  const connectionString = process.env.DATABASE_DIRECT_URL || process.env.DATABASE_URL;
  if (!connectionString) throw new Error('DATABASE_DIRECT_URL or DATABASE_URL is required');
  const client = new pg.Client({ connectionString, connectionTimeoutMillis: 10_000 });
  client.on('error', () => {});
  await client.connect();
  try {
    if (command === 'apply') {
      const applied = await migrate(client, { log: (line) => process.stdout.write(`${line}\n`) });
      process.stdout.write(applied.length ? `Applied ${applied.length} migrations.\n` : 'Nothing to apply.\n');
    } else if (command === 'status') {
      await openHistory(client);
      const pending = await pendingOf(client, MIGRATIONS);
      for (const one of pending) process.stdout.write(`pending ${one.name}\n`);
      process.stdout.write(pending.length ? '' : 'Up to date.\n');
      process.exitCode = pending.length ? 1 : 0;
    } else if (command === 'resolve' && name && (outcome === 'applied' || outcome === 'rolled-back')) {
      const { rowCount } = await client.query(
        outcome === 'applied'
          ? `update ${TABLE} set finished_at = now(), error = null where name = $1 and finished_at is null`
          : `delete from ${TABLE} where name = $1 and finished_at is null`,
        [name],
      );
      if (!rowCount) throw new MigrationError(`No failed migration named ${name} is on record`);
      process.stdout.write(`${name} is marked as ${outcome}.\n`);
    } else throw new Error('usage: migrate.mjs [apply | status | resolve <name> applied|rolled-back]');
  } finally {
    await client.end();
  }
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  try {
    process.loadEnvFile();
  } catch {
    // No .env: the environment has it.
  }
  try {
    await main(process.argv.slice(2));
  } catch (error) {
    const { code = '', message } = /** @type {Error & { code?: string }} */ (error);
    const unreachable =
      !(error instanceof MigrationError) && (UNREACHABLE.test(code) || /timeout expired|terminated/i.test(message));
    process.stderr.write(`${unreachable ? 'Database not reachable' : 'Migration error'}: ${message || code}\n`);
    process.exitCode = unreachable ? 3 : 1;
  }
}
