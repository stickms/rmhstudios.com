/**
 * The site moved from Prisma to Drizzle (December 2026) for memory and speed: its client cost a process 100 to 345 MB,
 * and a small read two to three times as long. It comes back through a dependency (better-auth ships an adapter for
 * it) or an old branch, and nobody would notice until a container ran out of memory, so this holds it out.
 */
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

const ROOT = join(import.meta.dirname, '..', '..');
const read = (file: string): string => readFileSync(join(ROOT, file), 'utf8');

describe('Prisma', () => {
  it('is not a dependency, direct or of a dependency', () => {
    const { dependencies, devDependencies } = JSON.parse(read('package.json')) as Record<
      string,
      Record<string, string>
    >;
    const direct = Object.keys({ ...dependencies, ...devDependencies });
    expect(direct.filter((name) => /prisma/i.test(name))).toEqual([]);
    // The lockfile's `packages:` keys: a package's own optional peer list may still name it.
    expect(read('pnpm-lock.yaml').match(/^ {2}'?(@prisma\/|prisma@|@better-auth\/prisma)[^\n]*/gm) ?? []).toEqual([]);
  });

  it('has no schema directory: tables are in lib/db/schema and migrations in drizzle/', () => {
    expect(existsSync(join(ROOT, 'prisma'))).toBe(false);
    expect(existsSync(join(ROOT, 'prisma.config.ts'))).toBe(false);
  });
});
