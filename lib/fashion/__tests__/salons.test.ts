import { describe, expect, it } from 'vitest';
import { isSalonId, opensOnDate, salonClock, salonStatus, SALON_HOURS, SALON_IDS } from '../salons';

// 2026-12-07 is a Monday.
const mon = new Date('2026-12-07T12:00:00Z');

describe('salons', () => {
  it('allow-lists exactly the three ids', () => {
    expect(SALON_IDS.every(isSalonId)).toBe(true);
    expect(isSalonId('versailles')).toBe(false);
    expect(isSalonId(['galerie'])).toBe(false);
    expect(isSalonId(undefined)).toBe(false);
  });

  it('reads each salon wall clock in its own zone', () => {
    expect(salonClock('galerie', mon)).toEqual({ day: 1, minutes: 13 * 60 });
    expect(salonClock('orangerie', mon)).toEqual({ day: 1, minutes: 12 * 60 });
  });

  it('is open inside the hours on an open day, and says when it closes', () => {
    const s = salonStatus('orangerie', mon);
    expect(s).toMatchObject({ open: true, closesAt: 20 });
  });

  it('is closed on a closing day and names the next opening', () => {
    const s = salonStatus('galerie', mon); // Monday: shut
    expect(s).toMatchObject({ open: false, opensDay: 2, opensAt: 10, daysAhead: 1 });
  });

  it('after closing, the next opening is tomorrow; before opening it is today', () => {
    const late = salonStatus('orangerie', new Date('2026-12-07T21:00:00Z'));
    expect(late).toMatchObject({ open: false, opensDay: 2, daysAhead: 1 });
    const early = salonStatus('orangerie', new Date('2026-12-08T07:00:00Z'));
    expect(early).toMatchObject({ open: false, opensDay: 2, daysAhead: 0, opensAt: 9 });
  });

  it('wraps over the weekend for a Wednesday-to-Sunday salon', () => {
    const s = salonStatus('trianon', new Date('2026-12-07T12:00:00Z'));
    expect(s).toMatchObject({ open: false, opensDay: 3, daysAhead: 2, opensAt: 11 });
  });

  it('checks a date against the open days, and rejects malformed input', () => {
    expect(opensOnDate('galerie', '2026-12-08')).toBe(true); // Tuesday
    expect(opensOnDate('galerie', '2026-12-07')).toBe(false); // Monday
    expect(opensOnDate('trianon', '2026-12-13')).toBe(true); // Sunday
    expect(opensOnDate('galerie', '')).toBe(false);
    expect(opensOnDate('galerie', '2026-13-45')).toBe(false);
  });

  it('keeps opening before closing for every salon', () => {
    for (const id of SALON_IDS) expect(SALON_HOURS[id].open).toBeLessThan(SALON_HOURS[id].close);
  });
});
