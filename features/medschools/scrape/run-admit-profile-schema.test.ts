import { describe, expect, it } from 'vitest';
import { INTROSPECT_PROFILE } from './adapters/admit/queries';
import { runAdmitProfileSchema } from './run-admit-profile-schema';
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
