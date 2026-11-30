import { describe, expect, it } from 'vitest';
import { K_FLOOR } from './public-read';
import { buildFlows, FLOW_K_FLOOR, shownCount, type FlowRow } from './flows';
import type { MedEventType } from './types';

const d = (day: string) => new Date(`${day}T00:00:00.000Z`);
const row = (personHash: string, schoolId: string, day: string, eventType: MedEventType = 'INTERVIEW'): FlowRow => ({
  personHash,
  schoolId,
  eventType,
  occurredAt: d(day),
});
const plus = (day: string, days: number): string =>
  new Date(d(day).getTime() + days * 86_400_000).toISOString().slice(0, 10);
/** n people interviewed at X on `day`; the first `m` of them also at Y `gap` days later. */
function cohort(n: number, withY: number, y = 'Y', day = '2026-10-05', gapDays = 7): FlowRow[] {
  const out: FlowRow[] = [];
  for (let i = 0; i < n; i++) {
    out.push(row(`p${i}`, 'X', day));
    if (i < withY) out.push(row(`p${i}`, y, plus(day, gapDays)));
  }
  return out;
}

describe('FLOW_K_FLOOR and shownCount', () => {
  it('the floor is the site default of 3', () => {
    expect(FLOW_K_FLOOR).toBe(3);
    expect(FLOW_K_FLOOR).toBe(K_FLOOR);
  });
  it('counts to 20 are exact; above 20 they round down to a multiple of 5', () => {
    expect(shownCount(3)).toBe(3);
    expect(shownCount(20)).toBe(20);
    expect(shownCount(21)).toBe(20);
    expect(shownCount(27)).toBe(25);
    expect(shownCount(30)).toBe(30);
  });
});

describe('buildFlows', () => {
  it('a school with fewer than 3 people has no base, edges, weeks or outcomes', () => {
    expect(buildFlows(cohort(2, 2), 'X')).toEqual({ base: 0, edges: [], weeks: [], outcomes: [] });
  });

  it('keeps an edge of 3 and drops an edge of 2, even with a large base', () => {
    const rows = [...cohort(10, 3, 'Y'), ...cohort(10, 2, 'Z').filter((r) => r.schoolId === 'Z')];
    const out = buildFlows(rows, 'X');
    expect(out.base).toBe(10);
    expect(out.edges.map((e) => e.schoolId)).toEqual(['Y']);
  });

  it('pct is the whole-number share of the true base and medianGapDays is the median day gap', () => {
    const out = buildFlows(cohort(7, 5), 'X');
    expect(out.edges).toEqual([{ schoolId: 'Y', people: 5, pct: 71, medianGapDays: 7 }]);
  });

  it('a person with two rows at the same school counts once', () => {
    const rows = [...cohort(3, 3), row('p0', 'Y', '2026-10-30'), row('p0', 'X', '2026-10-20')];
    const out = buildFlows(rows, 'X');
    expect(out.base).toBe(3);
    expect(out.edges[0]!.people).toBe(3);
  });

  it('weeks bucket by the Monday of the interview at the school and drop buckets under 3', () => {
    const later = cohort(5, 0, 'Y', '2026-10-14')
      .map((r) => ({ ...r, personHash: `q${r.personHash}` }))
      .slice(0, 2);
    const out = buildFlows([...cohort(5, 0, 'Y', '2026-10-07'), ...later], 'X');
    expect(out.weeks).toEqual([{ weekStart: '2026-10-05', people: 5 }]);
  });

  it('sorts edges by people, then school id', () => {
    const rows = [
      ...cohort(8, 5, 'B'),
      ...cohort(8, 5, 'A').filter((r) => r.schoolId === 'A'),
      ...cohort(8, 6, 'C').filter((r) => r.schoolId === 'C'),
    ];
    expect(buildFlows(rows, 'X').edges.map((e) => e.schoolId)).toEqual(['C', 'A', 'B']);
  });

  it('decisions elsewhere never make an edge: only interviews do', () => {
    const rows = [...cohort(5, 0), ...[0, 1, 2, 3].map((i) => row(`p${i}`, 'Y', '2026-11-01', 'ACCEPTANCE'))];
    expect(buildFlows(rows, 'X').edges).toEqual([]);
  });
});

describe('buildFlows outcomes', () => {
  const withDecisions = (n: number, decisions: Array<MedEventType | null>): FlowRow[] => [
    ...cohort(n, 0),
    ...decisions.flatMap((t, i) => (t ? [row(`p${i}`, 'X', '2026-11-10', t)] : [])),
  ];

  it('counts accepted, waitlisted and rejected members of the base, each only at 3 or more', () => {
    const rows = withDecisions(10, [
      'ACCEPTANCE',
      'ACCEPTANCE',
      'ACCEPTANCE',
      'ACCEPTANCE',
      'WAITLIST',
      'WAITLIST',
      'WAITLIST',
      'REJECTION',
      'REJECTION',
      null,
    ]);
    expect(buildFlows(rows, 'X').outcomes).toEqual([
      { eventType: 'ACCEPTANCE', people: 4, pct: 40 },
      { eventType: 'WAITLIST', people: 3, pct: 30 },
    ]);
  });

  it('a person counts under their latest decision at the school', () => {
    const rows = [
      ...cohort(3, 0),
      ...[0, 1, 2].flatMap((i) => [
        row(`p${i}`, 'X', '2026-11-01', 'WAITLIST'),
        row(`p${i}`, 'X', '2026-12-01', 'ACCEPTANCE'),
      ]),
    ];
    expect(buildFlows(rows, 'X').outcomes).toEqual([{ eventType: 'ACCEPTANCE', people: 3, pct: 100 }]);
  });

  it('a decision from someone with no interview at the school does not count, and a withdrawal is not an outcome', () => {
    const rows = [
      ...cohort(3, 0),
      ...[0, 1, 2].map((i) => row(`p${i}`, 'X', '2026-11-10', 'WITHDRAWN')),
      ...['a', 'b', 'c'].map((p) => row(p, 'X', '2026-11-10', 'ACCEPTANCE')),
    ];
    expect(buildFlows(rows, 'X').outcomes).toEqual([]);
  });
});
