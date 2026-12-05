import { describe, expect, it } from 'vitest';
import { INTROSPECT_PROFILE } from './adapters/admit/queries';
import { admitProfileSchemaOwed, loadAutoProfileFields, runAdmitProfileSchema } from './run-admit-profile-schema';
import { ADMIT_GRAPHQL_PATH } from './sources';
import { createFakeHost, createFakePrisma, gqlKey } from './test-support';

const NOW = new Date('2026-12-02T03:00:00.000Z');
const KEY = gqlKey(ADMIT_GRAPHQL_PATH, INTROSPECT_PROFILE.operationName, {});
const scalar = (name: string) => ({ kind: 'SCALAR', name, ofType: null });
const ok = JSON.stringify({
  data: {
    __schema: {
      queryType: {
        fields: [{ name: 'getCycleTrackProfileByUserId', type: { kind: 'OBJECT', name: 'P', ofType: null } }],
      },
      types: [
        {
          name: 'P',
          kind: 'OBJECT',
          fields: [
            { name: 'gpa', type: scalar('Float') },
            { name: 'user_id', type: scalar('ID') },
          ],
        },
      ],
    },
  },
});
const log = { info: () => {}, warn: () => {}, error: () => {} };

function run(routes: Record<string, string | null>) {
  const fake = createFakePrisma();
  const host = createFakeHost(routes);
  const go = () =>
    runAdmitProfileSchema(
      { prisma: fake.prisma, host: host.host, shouldStop: () => false, log, now: () => NOW },
      { trigger: 'MANUAL' },
    );
  return { fake, host, go };
}

describe('runAdmitProfileSchema', () => {
  it('sends exactly one introspection request and stores the field list on the run', async () => {
    const t = run({ [KEY]: ok });
    const s = await t.go();
    expect(s.status).toBe('OK');
    expect(t.host.requestedPosts).toHaveLength(1);
    const row = (t.fake.tables.medSourceRun as Array<Record<string, unknown>>).find(
      (r) => r.job === 'admit-profile-schema',
    )!;
    expect(row.status).toBe('OK');
    expect(JSON.stringify(row.stats)).toContain('"gpa"');
    expect((row.stats as { typeName: string }).typeName).toBe('P');
  });

  it('introspection refused or an unusable reply fails the run after one request, storing no field list', async () => {
    for (const body of [
      JSON.stringify({ errors: [{ message: 'introspection disabled' }], data: null }),
      JSON.stringify({ data: { __schema: null } }),
    ]) {
      const t = run({ [KEY]: body });
      const s = await t.go();
      expect(s.status).toBe('FAILED');
      expect(t.host.requestedPosts).toHaveLength(1);
    }
  });
});

describe('the discovered field list', () => {
  const field = (name: string, auto: boolean) => ({
    name,
    type: 'Float',
    kind: 'SCALAR',
    keep: true,
    reason: null,
    auto,
  });
  const seed = (fake: ReturnType<typeof createFakePrisma>, runs: Array<Record<string, unknown>>) => {
    (fake.tables.medSourceRun ??= []).push(
      ...runs.map((r) => ({ source: 'ADMIT', job: 'admit-profile-schema', ...r })),
    );
  };

  it('is owed until one run finished OK, and the loader is empty until then', async () => {
    const fake = createFakePrisma();
    expect(await admitProfileSchemaOwed(fake.prisma)).toBe(true);
    expect(await loadAutoProfileFields(fake.prisma)).toEqual([]);
    seed(fake, [{ status: 'FAILED', startedAt: new Date('2026-12-01T00:00:00Z'), stats: {} }]);
    expect(await admitProfileSchemaOwed(fake.prisma)).toBe(true);
    seed(fake, [
      { status: 'OK', startedAt: new Date('2026-12-02T00:00:00Z'), stats: { fields: [field('gpa', true)] } },
    ]);
    expect(await admitProfileSchemaOwed(fake.prisma)).toBe(false);
  });

  it('returns only the auto fields of the newest OK run, re-checked against the identifier rules', async () => {
    const fake = createFakePrisma();
    seed(fake, [
      { status: 'OK', startedAt: new Date('2026-12-01T00:00:00Z'), stats: { fields: [field('old_field', true)] } },
      {
        status: 'OK',
        startedAt: new Date('2026-12-02T00:00:00Z'),
        stats: {
          fields: [
            field('mcat', true),
            field('gpa', true),
            field('ethnicity', false),
            field('display_name', true),
            { bad: 1 },
          ],
        },
      },
    ]);
    expect(await loadAutoProfileFields(fake.prisma)).toEqual(['gpa', 'mcat']);
  });
});
