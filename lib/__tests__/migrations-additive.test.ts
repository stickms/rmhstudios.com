import { execFileSync } from 'node:child_process';
import { cpSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { findBreakingChanges } from '../../.github/scripts/check-migrations-additive.mjs';

describe('additive migration gate', () => {
  it('allows additive changes', () => {
    expect(
      findBreakingChanges(`
        CREATE TABLE "Flag" ("id" TEXT NOT NULL, CONSTRAINT "Flag_pkey" PRIMARY KEY ("id"));
        ALTER TABLE "User" ADD COLUMN "bio" TEXT;
        ALTER TABLE "User" ADD COLUMN "tier" INTEGER NOT NULL DEFAULT 0;
        CREATE INDEX "User_bio_idx" ON "User"("bio");
        ALTER TYPE "Role" ADD VALUE 'mod';
        DROP INDEX "old_idx";
      `),
    ).toEqual([]);
  });
  it.each([
    ['DROP TABLE "Old";', 'DROP TABLE'],
    ['ALTER TABLE "User" DROP COLUMN "bio";', 'DROP COLUMN'],
    ['ALTER TABLE "User" RENAME COLUMN "a" TO "b";', 'RENAME'],
    ['ALTER TABLE "User" RENAME TO "Person";', 'RENAME'],
    ['ALTER TABLE "User" ALTER COLUMN "a" SET NOT NULL;', 'SET NOT NULL'],
    ['ALTER TABLE "User" ALTER COLUMN "a" DROP DEFAULT;', 'DROP DEFAULT'],
    ['ALTER TABLE "User" ALTER COLUMN "a" TYPE BIGINT;', 'column type'],
    ['ALTER TABLE "User" ADD COLUMN "a" TEXT NOT NULL;', 'NOT NULL column'],
    ['DROP TYPE "Role";', 'DROP TYPE'],
  ])('flags %s', (sql, expected) => {
    expect(findBreakingChanges(sql).join()).toContain(expected);
  });
  it('ignores keywords inside comments and string literals', () => {
    expect(findBreakingChanges(`-- DROP TABLE x\nINSERT INTO "T"("n") VALUES ('drop column y');`)).toEqual([]);
  });
  it('honours an explained opt-out, but not a bare one', () => {
    const sql = 'ALTER TABLE "User" DROP COLUMN "bio";';
    expect(findBreakingChanges(`-- rmh:contract-ok bio unused since #900\n${sql}`)).toEqual([]);
    expect(findBreakingChanges(`-- rmh:contract-ok\n${sql}`)).not.toEqual([]);
  });
  it('judges a migration by content: a moved one is history, a new one is not', () => {
    const repo = mkdtempSync(join(tmpdir(), 'migrations-'));
    const git = (...args: string[]) =>
      execFileSync('git', ['-c', 'user.name=t', '-c', 'user.email=t@t', ...args], { cwd: repo, encoding: 'utf8' });
    const add = (path: string, sql: string) => {
      mkdirSync(join(repo, path), { recursive: true });
      writeFileSync(join(repo, path, 'migration.sql'), sql);
    };
    const commit = () => {
      git('add', '-A');
      git('commit', '-qm', 'x');
    };
    const check = () =>
      execFileSync('node', [join(process.cwd(), '.github/scripts/check-migrations-additive.mjs'), 'HEAD~1'], {
        cwd: repo,
        encoding: 'utf8',
        env: { ...process.env, BASE_SHA: '' },
        stdio: 'pipe',
      });
    try {
      git('init', '-q');
      add('old/1_drop', 'DROP TABLE "Old";');
      commit();
      mkdirSync(join(repo, 'drizzle'));
      cpSync(join(repo, 'old'), join(repo, 'drizzle'), { recursive: true });
      rmSync(join(repo, 'old'), { recursive: true });
      commit();
      expect(check()).toContain('additive');
      add('drizzle/2_drop', 'DROP TABLE "Other";');
      commit();
      expect(check).toThrow(/drizzle\/2_drop\/migration\.sql::DROP TABLE/);
    } finally {
      rmSync(repo, { recursive: true, force: true });
    }
  });
});
