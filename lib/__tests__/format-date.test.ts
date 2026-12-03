import { describe, expect, it } from 'vitest';
import { formatMediumDate, formatWeekdayDateTime, formatWeekdayTime } from '@/lib/format-date';

// A local-time constructor, so the expectations hold in any time zone.
const d = new Date(2026, 11, 3, 15, 5);

describe('format-date', () => {
  it('prints the shapes the screens used', () => {
    expect(formatMediumDate(d)).toBe('Dec 3, 2026');
    expect(formatWeekdayTime(d)).toBe('Thu 3:05 PM');
    expect(formatWeekdayDateTime(d)).toBe('Thu 3 Dec, 3:05 PM');
    expect(formatWeekdayTime(new Date(2026, 11, 3, 0, 7))).toBe('Thu 12:07 AM');
  });
});
