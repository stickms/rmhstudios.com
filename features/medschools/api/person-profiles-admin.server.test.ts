import { readFileSync } from 'node:fs';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const m = vi.hoisted(() => {
  const d = () => ({
    findMany: vi.fn(async (..._a: unknown[]): Promise<unknown[]> => []),
    groupBy: vi.fn(async (..._a: unknown[]): Promise<unknown[]> => []),
  });
  return { medAdmitPersonProfile: d(), medAdmitPersonEvent: d(), medSchool: d() };
});
vi.mock('@/lib/prisma.server', () => ({ prisma: m }));
const audit = vi.hoisted(() => ({ logAdminAction: vi.fn(async () => {}) }));
vi.mock('@/lib/admin-audit.server', () => audit);

import { getPersonProfile, listPersonProfiles, PROFILE_PREFIX_LEN } from './person-profiles-admin.server';

const HASH_A = 'a'.repeat(16) + '1'.repeat(48);
const HASH_B = 'b'.repeat(16) + '2'.repeat(48);

beforeEach(() => {
  for (const d of Object.values(m)) {
    d.findMany.mockReset().mockResolvedValue([]);
    d.groupBy.mockReset().mockResolvedValue([]);
  }
  audit.logAdminAction.mockReset();
});

describe('listPersonProfiles', () => {
  it('lists prefixes with counts only: no full hash, no profile body, no stats', async () => {
    m.medAdmitPersonProfile.findMany.mockResolvedValue([
      { personHash: HASH_A, program: 'REG', cycleYear: 2027 },
      { personHash: HASH_B, program: null, cycleYear: 2027 },
    ]);
    m.medAdmitPersonEvent.groupBy.mockResolvedValue([
      { personHash: HASH_A, eventType: 'INTERVIEW', _count: { _all: 3 } },
      { personHash: HASH_A, eventType: 'ACCEPTANCE', _count: { _all: 1 } },
    ]);
    const res = await listPersonProfiles();
    expect(res.rows).toEqual([
      { hashPrefix: 'a'.repeat(16), program: 'REG', cycleYear: 2027, interviews: 3, decisions: 1 },
      { hashPrefix: 'b'.repeat(16), program: null, cycleYear: 2027, interviews: 0, decisions: 0 },
    ]);
    const body = JSON.stringify(res);
    expect(body).not.toContain(HASH_A);
    expect(body).not.toContain('profile');
    expect(body).not.toContain('gpa');
    const [args] = m.medAdmitPersonProfile.findMany.mock.calls[0] as [{ select: Record<string, boolean> }];
    expect(Object.keys(args.select).sort()).toEqual(['cycleYear', 'personHash', 'program']);
  });

  it('pages by prefix: 50 a page, a cursor that is a prefix and a next prefix when more remain', async () => {
    m.medAdmitPersonProfile.findMany.mockResolvedValue(
      Array.from({ length: 51 }, (_, i) => ({
        personHash: i.toString(16).padStart(16, '0') + '0'.repeat(48),
        program: 'REG',
        cycleYear: 2027,
      })),
    );
    const res = await listPersonProfiles('0'.repeat(16));
    expect(res.rows).toHaveLength(50);
    expect(res.next).toBe(res.rows[49]!.hashPrefix);
    const [args] = m.medAdmitPersonProfile.findMany.mock.calls[0] as [
      { where: { personHash: { gt: string } }; take: number },
    ];
    expect(args.take).toBe(51);
    expect(args.where.personHash.gt).toBe('0'.repeat(16) + 'g');
  });
});

describe('getPersonProfile', () => {
  const row = {
    personHash: HASH_A,
    program: 'REG',
    cycleYear: 2027,
    gpa: 3.9,
    mcat: 520,
    profile: { major: 'biology' },
    fetchedAt: new Date('2027-11-01T00:00:00Z'),
  };

  it('returns the stored profile and events, and writes one audit entry naming only the prefix', async () => {
    m.medAdmitPersonProfile.findMany.mockResolvedValue([row]);
    m.medAdmitPersonEvent.findMany.mockResolvedValue([
      { schoolId: 's1', eventType: 'INTERVIEW', occurredAt: new Date('2027-10-04T00:00:00Z') },
    ]);
    m.medSchool.findMany.mockResolvedValue([{ id: 's1', slug: 'duke' }]);
    const res = await getPersonProfile('admin-1', 'a'.repeat(PROFILE_PREFIX_LEN));
    expect(res).toMatchObject({ hashPrefix: 'a'.repeat(16), gpa: 3.9, mcat: 520, profile: { major: 'biology' } });
    expect(res).not.toBe('not-found');
    expect(JSON.stringify(res)).not.toContain(HASH_A);
    expect((res as { events: unknown[] }).events).toEqual([
      { schoolSlug: 'duke', eventType: 'INTERVIEW', occurredAt: '2027-10-04T00:00:00.000Z' },
    ]);
    expect(audit.logAdminAction).toHaveBeenCalledTimes(1);
    expect(audit.logAdminAction).toHaveBeenCalledWith('admin-1', 'medschools.person-profile.view', {
      targetType: 'med_person_profile',
      targetId: 'a'.repeat(16),
    });
  });

  it('is not-found for no match and ambiguous for two, and audits neither', async () => {
    expect(await getPersonProfile('admin-1', 'c'.repeat(16))).toBe('not-found');
    m.medAdmitPersonProfile.findMany.mockResolvedValue([row, { ...row, personHash: 'a'.repeat(16) + '9'.repeat(48) }]);
    expect(await getPersonProfile('admin-1', 'a'.repeat(16))).toBe('ambiguous');
    expect(audit.logAdminAction).not.toHaveBeenCalled();
  });
});

describe('the routes', () => {
  const list = readFileSync('features/medschools/api/admin.medschools.person-profiles.server.ts', 'utf8');
  const detail = readFileSync('features/medschools/api/admin.medschools.person-profiles.$hash.server.ts', 'utf8');
  it('are admin-only, never cached, and there is no export route', () => {
    for (const src of [list, detail]) {
      expect(src).toMatch(/auth:\s*'admin'/);
      expect(src).not.toMatch(/cache:/);
    }
    expect(detail).toMatch(/\[0-9a-f\]\{16\}/);
  });
});
