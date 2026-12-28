/**
 * Proves that `lib/db/schema` and the migrations describe one database: `pnpm db:verify`.
 *
 * It makes two scratch databases on the server of `DATABASE_URL`, one by replaying `drizzle/` and one from the schema
 * files, and compares their catalogs: columns with types and defaults, keys, indexes with their conditions, checks and
 * enums. A difference is a model with no migration, or a migration the schema does not know of. The scratch databases
 * are dropped at the end; the one `DATABASE_URL` names is not touched.
 */
import { randomBytes } from 'node:crypto';
import { resolve } from 'node:path';
import { generateDrizzleJson, generateMigration } from 'drizzle-kit/api-postgres';
import pg from 'pg';
import { migrate } from './migrate.mjs';
import { schemaOf } from './new-migration';

const CATALOG = `
  select 'column ' || c.relname || '.' || a.attname || ' ' || format_type(a.atttypid, a.atttypmod)
      || case when a.attnotnull then ' not null' else '' end || case when a.attidentity <> '' then ' identity' else '' end
      || case when a.attgenerated <> '' then ' generated' else '' end || coalesce(' default ' || pg_get_expr(d.adbin, d.adrelid), '') as line
    from pg_attribute a join pg_class c on c.oid = a.attrelid left join pg_attrdef d on d.adrelid = a.attrelid and d.adnum = a.attnum
    where c.relnamespace = 'public'::regnamespace and c.relkind in ('r', 'p') and a.attnum > 0 and not a.attisdropped
  union all
  select 'constraint ' || conrelid::regclass || ' ' || conname || ' ' || pg_get_constraintdef(oid)
    from pg_constraint where connamespace = 'public'::regnamespace and contype <> 'n'
  union all
  select 'index ' || indexdef || case when i.indisvalid then '' else ' INVALID' end
    from pg_indexes x join pg_index i on i.indexrelid = format('%I.%I', x.schemaname, x.indexname)::regclass where x.schemaname = 'public'
  union all
  select 'enum ' || t.typname || ' ' || string_agg(e.enumlabel, ',' order by e.enumsortorder)
    from pg_type t join pg_enum e on e.enumtypid = t.oid where t.typnamespace = 'public'::regnamespace group by t.typname`;
const FUNCTIONS = `
  select pg_get_functiondef(p.oid) as sql from pg_proc p
    where p.pronamespace = 'public'::regnamespace and p.prokind = 'f'
      and not exists (select from pg_depend d where d.objid = p.oid and d.deptype = 'e')`;

/** The migrator's own tables. */
const BOOKKEEPING = /\b(schema_migration|_prisma_migrations)\b/;
/** Postgres keeps a default as it was written: an empty list as `ARRAY[]` or `'{}'`, one as `1` or `1.0`. */
const spell = (line: string): string =>
  line.replace(/ default \(*(ARRAY\[\]|'\{\}')::.*$/, " default '{}'").replace(/( default -?\d+)\.0$/, '$1');

async function catalog(client: pg.Client): Promise<Set<string>> {
  const { rows } = await client.query<{ line: string }>(CATALOG);
  return new Set(rows.map((row) => spell(row.line)).filter((line) => !BOOKKEEPING.test(line)));
}

async function main(): Promise<void> {
  const url = process.env.DATABASE_DIRECT_URL || process.env.DATABASE_URL;
  if (!url) throw new Error('DATABASE_URL must name a server where scratch databases may be made');
  const admin = new pg.Client({ connectionString: url });
  await admin.connect();
  const names = ['history', 'schema'].map((kind) => `verify_${kind}_${randomBytes(4).toString('hex')}`);
  const clients: pg.Client[] = [];
  try {
    for (const name of names) {
      await admin.query(`create database ${name}`);
      const target = new URL(url);
      target.pathname = `/${name}`;
      const client = new pg.Client({ connectionString: target.href });
      await client.connect();
      clients.push(client);
    }
    const [history, schema] = clients as [pg.Client, pg.Client];
    const applied = await migrate(history);

    // Functions and extensions are not part of a Drizzle schema: they come from the history.
    const { rows: extensions } = await history.query<{ extname: string }>(
      "select extname from pg_extension where extname <> 'plpgsql'",
    );
    for (const { extname } of extensions)
      await schema.query(`create extension if not exists ${pg.escapeIdentifier(extname)}`);
    await schema.query('set check_function_bodies = off');
    for (const { sql } of (await history.query<{ sql: string }>(FUNCTIONS)).rows) await schema.query(sql);

    const hasVector = extensions.some((e) => e.extname === 'vector');
    const statements = await generateMigration(
      await generateDrizzleJson({}),
      await generateDrizzleJson(await schemaOf(resolve(import.meta.dirname, '../..'))),
    );
    // The embeddings migration skips itself on a server without pgvector, and so does this.
    for (const sql of statements) if (hasVector || !/"embedding"/.test(sql)) await schema.query(sql);

    const [fromHistory, fromSchema] = [await catalog(history), await catalog(schema)];
    const missing = [...fromSchema].filter((line) => !fromHistory.has(line)).sort();
    const extra = [...fromHistory].filter((line) => !fromSchema.has(line)).sort();
    for (const line of missing) process.stdout.write(`only in lib/db/schema: ${line}\n`);
    for (const line of extra) process.stdout.write(`only in drizzle/:       ${line}\n`);
    if (missing.length || extra.length) {
      process.stdout.write(
        '\nThe schema and the migrations disagree. Write the migration with `pnpm db:migration <name>`.\n',
      );
      process.exitCode = 1;
    } else {
      process.stdout.write(
        `${applied.length} migrations and lib/db/schema agree on ${fromHistory.size} catalog entries${hasVector ? '' : ' (without pgvector: embedding not compared)'}.\n`,
      );
    }
  } finally {
    for (const client of clients) await client.end();
    for (const name of names) await admin.query(`drop database if exists ${name}`);
    await admin.end();
  }
}

await main();
