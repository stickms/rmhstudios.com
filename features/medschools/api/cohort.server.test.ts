import { readFileSync } from 'node:fs';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const m = vi.hoisted(() => {
  const d = () => ({
    findMany: vi.fn(async (..._a: unknown[]): Promise<unknown[]> => []),
    findFirst: vi.fn(async (..._a: unknown[]): Promise<unknown> => null),
    findUnique: vi.fn(async (..._a: unknown[]): Promise<unknown> => null),
    count: vi.fn(async (..._a: unknown[]): Promise<number> => 0),
    groupBy: vi.fn(async (..._a: unknown[]): Promise<unknown[]> => []),
  });
  return {
    medSchool: d(),
    medCycleCount: d(),
    medCycleEvent: d(),
    medAdmitPersonEvent: d(),
    medAdmitPersonProfile: d(),
    $queryRaw: vi.fn(async (..._a: unknown[]): Promise<unknown[]> => []),
  };
});
vi.mock('@/lib/prisma.server', () => ({ prisma: m }));
const tracker = vi.hoisted(() => ({ getTracker: vi.fn() }));
vi.mock('./tracker.server', () => tracker);
const stats = vi.hoisted(() => ({ statsForBuilder: vi.fn() }));
vi.mock('./stats.server', () => stats);

import { getCohort } from './cohort.server';

const NOW = new Date('2027-11-21T00:30:00Z');
const school = {
  id: 's1',
  slug: 'duke',
  name: 'Duke',
  shortName: 'Duke',
  degree: 'MD',
  city: 'D',
  state: 'NC',
  website: null,
  interviewFormat: null,
  interviewType: null,
};
const at = (day: string) => new Date(`${day}T00:00:00.000Z`);
const trackerOf = (apps: Array<{ slug: string; program?: 'REG' | 'PHD'; interview?: string }>) => ({
  cycle: {
    cycleYear: 2027,
    applications: apps.map((a, i) => ({
      id: `a${i}`,
      school: { slug: a.slug },
      program: a.program ?? 'REG',
      milestones: a.interview ? [{ type: 'INTERVIEW', date: a.interview }] : [],
    })),
  },
});
/** n members interviewed at s1 (all), the first half also at s9. */
function members(n: number) {
  const rows: Array<Record<string, unknown>> = [];
  for (let i = 0; i < n; i++) {
    rows.push({
      personHash: `hash-${i}`,
      schoolId: 's1',
      eventType: 'INTERVIEW',
      occurredAt: at('2027-10-04'),
      program: 'REG',
    });
    if (i < n / 2)
      rows.push({
        personHash: `hash-${i}`,
        schoolId: 's9',
        eventType: 'INTERVIEW',
        occurredAt: at('2027-10-11'),
        program: 'REG',
      });
  }
  return rows;
}

beforeEach(() => {
  for (const delegate of Object.values(m).filter((x) => 'findMany' in x) as Array<(typeof m)['medSchool']>) {
    delegate.findMany.mockReset().mockResolvedValue([]);
    delegate.findFirst.mockReset().mockResolvedValue(null);
  }
  tracker.getTracker.mockReset();
  stats.statsForBuilder.mockReset().mockResolvedValue(null);
});

describe('getCohort', () => {
  it('is null for an unknown school and reads nothing private', async () => {
    m.medSchool.findFirst.mockResolvedValue(null);
    expect(await getCohort('user-1', 'nope', { cycle: 2027 }, NOW)).toBeNull();
    expect(tracker.getTracker).not.toHaveBeenCalled();
  });

  it('with no tracker applications it is the public cohort of the school', async () => {
    m.medSchool.findFirst.mockResolvedValue(school);
    tracker.getTracker.mockResolvedValue({ cycle: null });
    const res = (await getCohort('user-1', 'duke', { cycle: 2027 }, NOW))!;
    expect(res.mode).toBe('school');
    expect(res.basis).toEqual([]);
    expect(res.base).toBeNull();
  });

  it('builds the flows from exactly the nearest 30 of many members, mode you, naming only the signals used', async () => {
    m.medSchool.findFirst.mockResolvedValue(school);
    tracker.getTracker.mockResolvedValue(trackerOf([{ slug: 'duke', interview: '2027-10-04' }, { slug: 'yale' }]));
    m.medSchool.findMany
      .mockResolvedValueOnce([
        { id: 's1', slug: 'duke' },
        { id: 's9', slug: 'yale' },
      ])
      .mockResolvedValueOnce([{ id: 's9', slug: 'yale', name: 'Yale', shortName: 'Yale' }]);
    const rows = members(60);
    m.medAdmitPersonEvent.findMany
      .mockResolvedValueOnce(rows.filter((r) => r.schoolId === 's1').map((r) => ({ personHash: r.personHash })))
      .mockResolvedValueOnce(rows);
    const res = (await getCohort('user-1', 'duke', { cycle: 2027 }, NOW))!;
    expect(res.mode).toBe('you');
    expect(res.base).toBe(30);
    expect(res.basis).toEqual(expect.arrayContaining(['schools', 'program', 'timing']));
    expect(res.edges.map((e) => e.slug)).toEqual(['yale']);
    const body = JSON.stringify(res);
    expect(body).not.toContain('hash-');
    expect(body).not.toContain('personHash');
  });

  it('with fewer than 5 similar members it falls back to the public cohort', async () => {
    m.medSchool.findFirst.mockResolvedValue(school);
    tracker.getTracker.mockResolvedValue(trackerOf([{ slug: 'duke' }]));
    m.medSchool.findMany.mockResolvedValueOnce([{ id: 's1', slug: 'duke' }]);
    m.medAdmitPersonEvent.findMany.mockResolvedValueOnce(
      members(3)
        .filter((r) => r.schoolId === 's1')
        .map((r) => ({ personHash: r.personHash })),
    );
    const res = (await getCohort('user-1', 'duke', { cycle: 2027 }, NOW))!;
    expect(res.mode).toBe('school');
  });

  it('reads only the columns it needs and never a profile body', async () => {
    m.medSchool.findFirst.mockResolvedValue(school);
    tracker.getTracker.mockResolvedValue(trackerOf([{ slug: 'duke' }]));
    m.medSchool.findMany.mockResolvedValueOnce([{ id: 's1', slug: 'duke' }]);
    const rows = members(40);
    m.medAdmitPersonEvent.findMany
      .mockResolvedValueOnce(rows.filter((r) => r.schoolId === 's1').map((r) => ({ personHash: r.personHash })))
      .mockResolvedValueOnce(rows);
    await getCohort('user-1', 'duke', { cycle: 2027 }, NOW);
    for (const [args] of m.medAdmitPersonProfile.findMany.mock.calls) {
      expect(Object.keys((args as { select: Record<string, boolean> }).select).sort()).toEqual([
        'gpa',
        'mcat',
        'personHash',
        'program',
      ]);
    }
  });
});

describe('the route', () => {
  const src = readFileSync('features/medschools/api/medschools.me.cohort.server.ts', 'utf8');
  it('is private: no public cache, a write-tier rate limit, and the viewer comes from the session only', () => {
    expect(src).not.toMatch(/visibility:\s*'public'/);
    expect(src).toMatch(/rateLimit:\s*'write'/);
    expect(src).toMatch(/session\.user\.id/);
  });
});
