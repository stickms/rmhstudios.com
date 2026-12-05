import { describe, expect, it } from 'vitest';
import { commitPersonProfile } from './person-profiles';
import { createFakePrisma } from './test-support';

const NOW = new Date('2026-12-01T10:00:00.000Z');
const row = (over: Record<string, unknown> = {}) => ({
  personHash: 'p1',
  program: 'REG' as const,
  cycleYear: 2027,
  stats: { gpa: 3.9, mcat: 520 },
  profile: { gpa: 3.9, mcat: 520, major: 'biology' },
  ...over,
});

describe('commitPersonProfile', () => {
  it('stores one row per person and overwrites it on a later fetch', async () => {
    const fake = createFakePrisma();
    await commitPersonProfile(fake.prisma, row(), NOW);
    await commitPersonProfile(fake.prisma, row({ stats: { gpa: 3.95, mcat: 521 }, profile: { gpa: 3.95 } }), NOW);
    const rows = (fake.tables.medAdmitPersonProfile ?? []) as Array<Record<string, unknown>>;
    expect(rows).toHaveLength(1);
    expect(rows[0]).toMatchObject({ personHash: 'p1', gpa: 3.95, mcat: 521, cycleYear: 2027, program: 'REG' });
    expect(rows[0]!.profile).toEqual({ gpa: 3.95 });
  });

  it('keeps exactly the pinned columns', async () => {
    const fake = createFakePrisma();
    await commitPersonProfile(fake.prisma, row(), NOW);
    const r = (fake.tables.medAdmitPersonProfile as Array<Record<string, unknown>>)[0]!;
    expect(
      Object.keys(r)
        .filter((k) => k !== 'id')
        .sort(),
    ).toEqual(['cycleYear', 'fetchedAt', 'gpa', 'mcat', 'personHash', 'profile', 'program']);
  });
});
