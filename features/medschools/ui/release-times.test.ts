import { describe, expect, it } from 'vitest';
import { instantOfMinute, shownWindow, windowText, zoneShortName } from './release-times';

/** ICU puts thin and narrow no-break spaces in times; compare the words. */
const plain = (s: string) => s.replace(/\s/g, ' ');

const DEC = new Date('2026-12-04T17:00:00Z');
const JUL = new Date('2026-07-04T17:00:00Z');

describe('shownWindow', () => {
  it('rounds outward to five minutes and the peak to the nearest five', () => {
    expect(shownWindow({ start: 842, end: 877, peak: 861 })).toEqual({
      start: 840,
      length: 40,
      peak: 860,
      around: false,
    });
  });

  it('calls a narrow window one time', () => {
    expect(shownWindow({ start: 840, end: 851, peak: 846 }).around).toBe(true);
  });

  it('keeps a window across midnight whole', () => {
    expect(shownWindow({ start: 1420, end: 15, peak: 1438 })).toEqual({
      start: 1420,
      length: 35,
      peak: 0,
      around: false,
    });
  });
});

describe('the reader’s clock', () => {
  it('puts a school-clock minute on today’s instant, through daylight saving', () => {
    expect(instantOfMinute(14 * 60, 'America/New_York', DEC).toISOString()).toBe('2026-12-04T19:00:00.000Z');
    expect(instantOfMinute(14 * 60, 'America/New_York', JUL).toISOString()).toBe('2026-07-04T18:00:00.000Z');
    // Arizona keeps standard time all year.
    expect(instantOfMinute(9 * 60, 'America/Phoenix', JUL).toISOString()).toBe('2026-07-04T16:00:00.000Z');
  });

  it('shows an Eastern window in Pacific time, and on the school’s clock without a reader zone', () => {
    const w = { start: 840, end: 878, peak: 861 };
    const pacific = windowText(w, 'America/New_York', DEC, 'en-US', 'America/Los_Angeles');
    expect(plain(pacific.main)).toBe('11:00 – 11:40 AM');
    expect(plain(pacific.peak)).toBe('11:20 AM');
    expect(plain(windowText(w, 'America/New_York', DEC, 'en-US', 'America/New_York').main)).toBe('2:00 – 2:40 PM');
  });

  it('prints a window across midnight without dates', () => {
    const t = windowText({ start: 1420, end: 20, peak: 1435 }, 'America/New_York', DEC, 'en-US', 'America/New_York');
    expect(plain(t.main)).toBe('11:40 PM – 12:20 AM');
  });

  it('names the zone shortly', () => {
    expect(zoneShortName(DEC, 'en-US', 'America/Los_Angeles')).toBe('PST');
  });
});
