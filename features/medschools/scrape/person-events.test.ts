import { describe, expect, it } from 'vitest';
import { commitPersonEvents, prunePersonEvents, type PersonCandidate } from './person-events';
import { createFakePrisma } from './test-support';

const row = (over: Partial<PersonCandidate> = {}): PersonCandidate => ({
  personHash: 'p1',
  schoolId: 's1',
  cycleYear: 2026,
  program: 'REG',
  eventType: 'INTERVIEW',
  occurredAt: new Date('2026-10-02T00:00:00.000Z'),
  ...over,
});
const stored = (fake: ReturnType<typeof createFakePrisma>) =>
  fake.tables.medAdmitPersonEvent as Array<Record<string, unknown>>;

describe('commitPersonEvents', () => {
  it('writes interview events only', async () => {
    const fake = createFakePrisma();
    const n = await commitPersonEvents(fake.prisma, [
      row(),
      row({ eventType: 'ACCEPTANCE' }),
      row({ eventType: 'SECONDARY' }),
    ]);
    expect(n).toBe(1);
    expect(stored(fake)).toHaveLength(1);
  });

  it('keeps the earliest day for one (person, school, cycle) and is a no-op when repeated', async () => {
    const fake = createFakePrisma();
    await commitPersonEvents(fake.prisma, [row({ occurredAt: new Date('2026-10-09T00:00:00.000Z') }), row()]);
    expect(stored(fake)).toHaveLength(1);
    expect(stored(fake)[0]!.occurredAt).toEqual(new Date('2026-10-02T00:00:00.000Z'));
    await commitPersonEvents(fake.prisma, [row({ occurredAt: new Date('2026-10-20T00:00:00.000Z') })]);
    expect(stored(fake)[0]!.occurredAt).toEqual(new Date('2026-10-02T00:00:00.000Z'));
    await commitPersonEvents(fake.prisma, [row({ occurredAt: new Date('2026-09-28T00:00:00.000Z') })]);
    expect(stored(fake)[0]!.occurredAt).toEqual(new Date('2026-09-28T00:00:00.000Z'));
    expect(stored(fake)).toHaveLength(1);
  });

  it('stores one row per school for one person', async () => {
    const fake = createFakePrisma();
    await commitPersonEvents(fake.prisma, [row(), row({ schoolId: 's2' })]);
    expect(
      stored(fake)
        .map((r) => r.schoolId)
        .sort(),
    ).toEqual(['s1', 's2']);
  });
});

describe('prunePersonEvents', () => {
  it('keeps the current and two prior cycle years', async () => {
    const fake = createFakePrisma();
    await commitPersonEvents(
      fake.prisma,
      [2023, 2024, 2025, 2026].map((cycleYear) => row({ cycleYear })),
    );
    const gone = await prunePersonEvents(fake.prisma, 2026);
    expect(gone).toBe(1);
    expect(
      stored(fake)
        .map((r) => r.cycleYear)
        .sort(),
    ).toEqual([2024, 2025, 2026]);
  });
});
