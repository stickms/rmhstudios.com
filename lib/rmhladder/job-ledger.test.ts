import { describe, expect, it } from 'vitest';
import { arrivalWeeks, daysUntil, evidenceTens, inWeek, weekStart } from './job-ledger';

const DAY = 86_400_000;

describe('weekStart', () => {
  it('is the UTC Monday at midnight', () => {
    // 2026-12-07 is a Monday; 2026-12-13 a Sunday of the same week.
    expect(weekStart(new Date('2026-12-07T15:00:00Z')).toISOString()).toBe('2026-12-07T00:00:00.000Z');
    expect(weekStart(new Date('2026-12-13T23:59:00Z')).toISOString()).toBe('2026-12-07T00:00:00.000Z');
    expect(weekStart(new Date('2026-12-06T00:00:00Z')).toISOString()).toBe('2026-11-30T00:00:00.000Z');
  });
});

describe('arrivalWeeks', () => {
  const now = new Date('2026-12-09T12:00:00Z');
  it('gives twelve weeks, oldest first, the last being this week', () => {
    const weeks = arrivalWeeks([], now);
    expect(weeks).toHaveLength(12);
    expect(weeks[11]!.start).toBe(Date.parse('2026-12-07T00:00:00Z'));
    expect(weeks[0]!.start).toBe(weeks[11]!.start - 11 * 7 * DAY);
  });
  it('counts rows into their week and drops unusable or out-of-window dates', () => {
    const weeks = arrivalWeeks(
      ['2026-12-08T00:00:00Z', new Date('2026-12-07T01:00:00Z'), '2026-11-30T10:00:00Z', null, 'nope', '2020-01-01', '2027-03-01'],
      now,
    );
    expect(weeks[11]!.count).toBe(2);
    expect(weeks[10]!.count).toBe(1);
    expect(weeks.reduce((n, w) => n + w.count, 0)).toBe(3);
  });
});

describe('inWeek', () => {
  const start = Date.parse('2026-12-07T00:00:00Z');
  it('matches a date inside the week only', () => {
    expect(inWeek('2026-12-10T00:00:00Z', start)).toBe(true);
    expect(inWeek('2026-12-14T00:00:00Z', start)).toBe(false);
    expect(inWeek(null, start)).toBe(false);
    expect(inWeek('garbage', start)).toBe(false);
  });
});

describe('evidenceTens', () => {
  it('rounds a confidence to ten segments and clamps', () => {
    expect(evidenceTens(100)).toBe(10);
    expect(evidenceTens(85)).toBe(9);
    expect(evidenceTens(0)).toBe(0);
    expect(evidenceTens(null)).toBe(0);
    expect(evidenceTens(250)).toBe(10);
    expect(evidenceTens(-5)).toBe(0);
  });
});

describe('daysUntil', () => {
  it('rounds up and goes negative once past', () => {
    const now = new Date('2026-12-07T12:00:00Z');
    expect(daysUntil('2026-12-19T00:00:00Z', now)).toBe(12);
    expect(daysUntil('2026-12-07T13:00:00Z', now)).toBe(1);
    expect(daysUntil('2026-12-05T12:00:00Z', now)).toBe(-2);
  });
});
