import { describe, expect, it } from 'vitest';
import { clockText, closureOn, midsummerEve, nextServiceDay, statusAt } from '../hours';

// Stockholm is UTC+1 in winter, UTC+2 in summer.
const at = (iso: string) => statusAt(new Date(iso));

describe('Rebar hours', () => {
  it('finds midsummer eve and its week', () => {
    expect(midsummerEve(2026)).toEqual({ y: 2026, m: 6, d: 19 });
    expect(midsummerEve(2025)).toEqual({ y: 2025, m: 6, d: 20 });
    expect(closureOn({ y: 2026, m: 6, d: 15 })).toBe('midsummer');
    expect(closureOn({ y: 2026, m: 6, d: 21 })).toBe('midsummer');
    expect(closureOn({ y: 2026, m: 6, d: 22 })).toBeNull();
    expect(closureOn({ y: 2026, m: 7, d: 9 })).toBe('july');
    expect(closureOn({ y: 2026, m: 12, d: 22 })).toBe('winter');
    expect(closureOn({ y: 2027, m: 1, d: 7 })).toBe('winter');
    expect(closureOn({ y: 2027, m: 1, d: 8 })).toBeNull();
  });

  it('walks a Wednesday evening', () => {
    // Wed 11 Nov 2026
    expect(at('2026-11-11T15:00:00Z').kind).toBe('before'); // 16:00
    expect(at('2026-11-11T16:20:00Z')).toMatchObject({ kind: 'doors', seating: 0 }); // 17:20
    expect(at('2026-11-11T17:00:00Z')).toMatchObject({ kind: 'seating', seating: 0, next: 20 * 60 + 45 }); // 18:00
    expect(at('2026-11-11T19:35:00Z')).toMatchObject({ kind: 'doors', seating: 1 }); // 20:35
    expect(at('2026-11-11T20:30:00Z')).toMatchObject({ kind: 'seating', seating: 1, next: null }); // 21:30
    expect(at('2026-11-11T22:40:00Z').kind).toBe('done'); // 23:40
  });

  it('reads Stockholm time, not the device clock', () => {
    // 23:30 UTC on Tuesday 10 Nov is 00:30 Wednesday in Stockholm: before doors, not private dining.
    expect(at('2026-11-10T23:30:00Z').kind).toBe('before');
    // 22:30 UTC Tuesday is 23:30 Tuesday: private dining.
    expect(at('2026-11-10T22:30:00Z').kind).toBe('private');
  });

  it('closes Sunday and Monday and names the next doors', () => {
    const s = at('2026-11-15T12:00:00Z'); // Sunday
    expect(s).toMatchObject({ kind: 'closed', reason: null, next: { y: 2026, m: 11, d: 18 } });
  });

  it('skips closures when looking for the next doors', () => {
    expect(nextServiceDay({ y: 2026, m: 12, d: 22 })).toEqual({ y: 2027, m: 1, d: 8 });
    expect(nextServiceDay({ y: 2026, m: 7, d: 1 })).toEqual({ y: 2026, m: 8, d: 1 });
    expect(at('2026-07-15T17:00:00Z')).toMatchObject({ kind: 'closed', reason: 'july' });
  });

  it('prints clock times with Latin digits', () => {
    expect(clockText(17 * 60 + 15)).toBe('17:15');
    expect(clockText(5)).toBe('00:05');
  });
});
