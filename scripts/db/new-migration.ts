/**
 * Writes a migration for what changed in `lib/db/schema`: `pnpm db:migration <name>`.
 *
 * Drizzle Kit compares two versions of the schema and writes the SQL between them. The older one is not a stored
 * snapshot (2 MB of JSON for every migration) but the schema files as of the last commit that touched `drizzle/`: CI
 * holds that the two agree there (scripts/db/verify-schema.ts). No database is needed.
 *
 * Read the SQL before committing it. Drizzle writes a plain `CREATE INDEX`, which locks a busy table, and cannot know
 * the backfill a new required column needs: scripts/check-migration-safety.ts says what must change.
 */
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { generateDrizzleJson, generateMigration } from 'drizzle-kit/api-postgres';
import { KEYS_FILE, keysSource } from './gen-keys';

const ROOT = resolve(import.meta.dirname, '../..');
const BASE = join(ROOT, '.cache/db-base');
const SCHEMA = 'lib/db/schema';
const git = (...args: string[]): string =>
  execFileSync('git', args, { cwd: ROOT, encoding: 'utf8', maxBuffer: 1 << 28 }).trim();

export const schemaOf = async (dir: string): Promise<Record<string, unknown>> => ({
  ...((await import(pathToFileURL(join(dir, SCHEMA, 'tables.ts')).href)) as object),
});

function checkOutBase(): string {
  const commit = git('log', '-1', '--format=%H', '--', 'drizzle');
  rmSync(BASE, { recursive: true, force: true });
  for (const file of git('ls-tree', '-r', '--name-only', commit, '--', SCHEMA, 'lib/db/json.ts').split('\n')) {
    const path = join(BASE, file);
    mkdirSync(join(path, '..'), { recursive: true });
    writeFileSync(path, execFileSync('git', ['show', `${commit}:${file}`], { cwd: ROOT, maxBuffer: 1 << 28 }));
  }
  if (!existsSync(join(BASE, SCHEMA))) throw new Error(`${commit.slice(0, 12)} has no ${SCHEMA} to compare with`);
  return BASE;
}

async function main(name: string | undefined): Promise<void> {
  if (!name || !/^[a-z0-9_]+$/.test(name)) throw new Error('usage: pnpm db:migration <name_in_snake_case>');
  const open = git('status', '--porcelain', '--', 'drizzle');
  if (open) throw new Error(`drizzle/ has changes that are not committed yet:\n${open}\nCommit or delete them first.`);
  writeFileSync(KEYS_FILE, keysSource());
  const before = await generateDrizzleJson(await schemaOf(checkOutBase()));
  const after = await generateDrizzleJson(await schemaOf(ROOT), before.id);
  const statements = await generateMigration(before, after);
  if (!statements.length) {
    process.stdout.write('lib/db/schema has not changed since the last migration.\n');
    return;
  }
  const stamp = new Date().toISOString().replaceAll(/\D/g, '').slice(0, 14);
  const dir = join(ROOT, 'drizzle', `${stamp}_${name}`);
  mkdirSync(dir);
  writeFileSync(join(dir, 'migration.sql'), `${statements.join('\n').trim()}\n`);
  process.stdout.write(
    `drizzle/${stamp}_${name}/migration.sql: ${statements.length} statements. Read it before you commit it.\n`,
  );
}

if (process.argv[1] === import.meta.filename) await main(process.argv[2]);
