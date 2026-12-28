import { describe, expect, it } from 'vitest';
import { readMigrations, splitStatements } from '../migrate.mjs';

describe('splitStatements', () => {
  it('splits at the semicolons that end a statement', () => {
    expect(splitStatements('CREATE TABLE a (id int);\nCREATE INDEX b ON a (id);\n')).toEqual([
      'CREATE TABLE a (id int)',
      'CREATE INDEX b ON a (id)',
    ]);
  });

  it('leaves semicolons in strings, quoted names and comments alone', () => {
    const sql = `-- one; two\nINSERT INTO a VALUES ('x;y''z;', E'\\';');\n/* a; b */ ALTER TABLE "odd;name" ADD c int`;
    expect(splitStatements(sql)).toHaveLength(2);
  });

  it('sends a file with a $$ body whole, so that it is one transaction', () => {
    const sql = `LOCK TABLE a;\nDO $$ BEGIN PERFORM 1; END $$;\nDROP TABLE b;`;
    expect(splitStatements(sql)).toEqual([sql]);
  });

  it('sends nothing for a file of comments', () => {
    expect(splitStatements('-- nothing to do;\n\n')).toEqual([]);
  });
});

describe('the migrations in drizzle/', () => {
  const all = readMigrations();

  it('are read in order, each with something to run', () => {
    expect(all.length).toBeGreaterThan(570);
    expect(all.map((m) => m.name)).toEqual(all.map((m) => m.name).sort());
    for (const m of all) expect(splitStatements(m.sql).length, m.name).toBeGreaterThan(0);
  });

  it('build an index concurrently only where each statement runs on its own', () => {
    const inside = all.filter(
      (m) =>
        /^\s*(CREATE|DROP)\s+(UNIQUE\s+)?INDEX\s+CONCURRENTLY/im.test(m.sql) && splitStatements(m.sql)[0] === m.sql,
    );
    expect(inside.filter((m) => /\$\$/.test(m.sql)).map((m) => m.name)).toEqual([]);
  });
});
