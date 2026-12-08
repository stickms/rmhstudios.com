import { describe, expect, it } from 'vitest';
import { groupByDay } from '../notification-days';

const row = (iso: string) => ({ iso });
const at = (r: { iso: string }) => new Date(r.iso);

describe('groupByDay', () => {
  const now = new Date(2026, 11, 8, 10, 0);

  it('puts rows under today, yesterday and then one head per earlier day, newest first', () => {
    const rows = [
      row(new Date(2026, 11, 8, 9, 40).toISOString()),
      row(new Date(2026, 11, 8, 0, 5).toISOString()),
      row(new Date(2026, 11, 7, 23, 59).toISOString()),
      row(new Date(2026, 11, 5, 12, 0).toISOString()),
      row(new Date(2026, 11, 5, 8, 0).toISOString()),
    ];
    const sections = groupByDay(rows, at, now);
    expect(sections.map((s) => [s.bucket, s.items.length])).toEqual([
      ['today', 2],
      ['yesterday', 1],
      ['earlier', 2],
    ]);
  });

  it('crosses a month boundary for yesterday', () => {
    const first = new Date(2026, 11, 1, 9, 0);
    const sections = groupByDay([row(new Date(2026, 10, 30, 22, 0).toISOString())], at, first);
    expect(sections[0]?.bucket).toBe('yesterday');
  });

  it('returns nothing for no rows', () => {
    expect(groupByDay([], at, now)).toEqual([]);
  });
});
