import { describe, expect, it } from 'vitest';
import { buildFlows, FLOW_K_FLOOR, shownCount, type FlowRow } from './flows';

const d = (day: string) => new Date(`${day}T00:00:00.000Z`);
const row = (personHash: string, schoolId: string, day: string): FlowRow => ({
  personHash,
  schoolId,
  occurredAt: d(day),
});
/** n people interviewed at X on `day`; the first `m` of them also at Y `gap` days later. */
function cohort(n: number, withY: number, y = 'Y', day = '2026-10-05', gapDays = 7): FlowRow[] {
  const out: FlowRow[] = [];
  for (let i = 0; i < n; i++) {
    out.push(row(`p${i}`, 'X', day));
    if (i < withY)
      out.push(row(`p${i}`, y, new Date(d(day).getTime() + gapDays * 86_400_000).toISOString().slice(0, 10)));
  }
  return out;
}

describe('FLOW_K_FLOOR and shownCount', () => {
  it('the floor is 4', () => expect(FLOW_K_FLOOR).toBe(4));
  it('counts to 20 are exact; above 20 they round down to a multiple of 5', () => {
    expect(shownCount(4)).toBe(4);
    expect(shownCount(20)).toBe(20);
    expect(shownCount(21)).toBe(20);
    expect(shownCount(27)).toBe(25);
    expect(shownCount(30)).toBe(30);
  });
});

describe('buildFlows', () => {
  it('a school with fewer than 4 people has no base, edges or weeks', () => {
    expect(buildFlows(cohort(3, 3), 'X')).toEqual({ base: 0, edges: [], weeks: [] });
  });

  it('keeps an edge of 4 and drops an edge of 3, even with a large base', () => {
    const rows = [
      ...cohort(10, 4, 'Y'),
      ...cohort(10, 3, 'Z')
        .filter((r) => r.schoolId === 'Z')
        .map((r) => ({ ...r })),
    ];
    const out = buildFlows(rows, 'X');
    expect(out.base).toBe(10);
    expect(out.edges.map((e) => e.schoolId)).toEqual(['Y']);
  });

  it('pct is the whole-number share of the true base and medianGapDays is the median day gap', () => {
    const out = buildFlows(cohort(7, 5), 'X');
    expect(out.edges).toEqual([{ schoolId: 'Y', people: 5, pct: 71, medianGapDays: 7 }]);
  });

  it('a person with two rows at the same school counts once', () => {
    const rows = [...cohort(4, 4), row('p0', 'Y', '2026-10-30'), row('p0', 'X', '2026-10-20')];
    const out = buildFlows(rows, 'X');
    expect(out.base).toBe(4);
    expect(out.edges[0]!.people).toBe(4);
  });

  it('weeks bucket by the Monday of the interview at the school and drop buckets under 4', () => {
    const rows = [
      ...cohort(5, 0, 'Y', '2026-10-07'),
      ...cohort(5, 0, 'Y', '2026-10-14')
        .map((r) => ({ ...r, personHash: `q${r.personHash}` }))
        .slice(0, 3),
    ];
    const out = buildFlows(rows, 'X');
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
});
