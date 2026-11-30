import { globSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

/**
 * The interview flows' privacy pins, read from the source (the thing to hold is an absence): the server-only person
 * table is touched only by the Admit writer, the one flows loader and tests; no public module, DTO or response shape
 * carries a person key; and the engine that aggregates it imports no database.
 */
const read = (f: string) => readFileSync(f, 'utf8');
const code = (f: string) =>
  read(f)
    .replace(/\/\*[\s\S]*?\*\//g, '')
    .replace(/^\s*\/\/.*$/gm, '');
const sources = (...roots: string[]) =>
  roots
    .flatMap((r) => globSync(`${r}/**/*.{ts,tsx}`).map(String))
    .filter((f) => !/node_modules|\.test\.|\.gen\./.test(f))
    .sort();

const ALLOWED = new Set([
  'features/medschools/scrape/person-events.ts',
  'features/medschools/scrape/types.ts',
  'features/medschools/scrape/test-support.ts',
  'features/medschools/api/read.server.ts',
]);

describe('interview flows privacy pins', () => {
  it('only the writer, the scrape types and fakes, and the flows loader name the person table', () => {
    const users = sources('features', 'lib', 'app', 'server', 'components', 'hooks').filter((f) =>
      /medAdmitPersonEvent|MedAdmitPersonEvent|med_admit_person_event/.test(code(f)),
    );
    expect(users.filter((f) => !ALLOWED.has(f))).toEqual([]);
    expect(users).toContain('features/medschools/scrape/person-events.ts');
    expect(users).toContain('features/medschools/api/read.server.ts');
  });

  it('the flows loader only reads the table; no other read module touches it', () => {
    const src = code('features/medschools/api/read.server.ts');
    for (const m of src.matchAll(/medAdmitPersonEvent\.(\w+)/g)) expect(m[1]).toBe('findMany');
    for (const f of sources('features/medschools/api').filter((x) => x !== 'features/medschools/api/read.server.ts')) {
      expect(code(f), f).not.toMatch(/personHash|PersonEvent/);
    }
  });

  it('no contract, query or UI module carries a person key', () => {
    for (const f of [
      'features/medschools/medschools.contract.ts',
      'features/medschools/medschools.queries.ts',
      ...sources('features/medschools/ui'),
    ]) {
      expect(code(f), f).not.toMatch(/personHash|personKey|PersonEvent/);
    }
  });

  it('the flow engine is pure: no database, no scrape or api import', () => {
    const src = code('features/medschools/engine/flows.ts');
    expect(src).not.toMatch(/prisma|from '\.\.\/(scrape|api)|@\/lib\/prisma/);
  });

  it('the public flows route is anonymous, cached and never names the table', () => {
    const src = code('features/medschools/api/medschools.schools.$slug.flows.server.ts');
    expect(src).toMatch(/auth: 'none'/);
    expect(src).toMatch(/visibility: 'public'/);
    expect(src).not.toMatch(/PersonEvent|personHash|prisma/);
  });

  it('person keys are only built inside the Admit adapter, never logged', () => {
    for (const f of sources('features/medschools/scrape').filter(
      (x) => !/adapters\/admit\/(member-key|client)\.ts$/.test(x),
    )) {
      expect(code(f), f).not.toMatch(/admitPersonKey\(/);
    }
    for (const f of sources('features/medschools/scrape')) {
      for (const m of code(f).matchAll(/(?:log|console)\.\w+\(([^;]*)\)/g)) {
        expect(m[1], `${f}: ${m[0]}`).not.toMatch(/personKey|personHash/);
      }
    }
  });
});
