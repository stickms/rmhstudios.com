import { describe, expect, it } from 'vitest';
import { COURSES } from '../menu';
import { BODY_KM, COUSINS, daylightAt, daylightMinutes, moonAt, seasonAt, seasonEventAt, tonightAt } from '../home-almanac';

describe('the front page almanac', () => {
  it('reads tonight from the house hours', () => {
    // Thu 17 Dec 2026, 16:00 Stockholm: a service night, before the doors.
    expect(tonightAt(new Date('2026-12-17T15:00:00Z'))).toEqual({ kind: 'service', phase: 'before' });
    expect(tonightAt(new Date('2026-12-17T17:00:00Z'))).toEqual({ kind: 'service', phase: 'first' });
    expect(tonightAt(new Date('2026-12-17T19:35:00Z'))).toEqual({ kind: 'service', phase: 'doors-second' });
    // Tue 15 Dec: private dining.
    expect(tonightAt(new Date('2026-12-15T15:00:00Z')).kind).toBe('private');
    // Wed 23 Dec: the winter closure, next doors on Fri 8 Jan.
    expect(tonightAt(new Date('2026-12-23T15:00:00Z'))).toEqual({ kind: 'closed', reason: 'winter', next: { y: 2027, m: 1, d: 8 } });
  });

  it('puts the solstice where the almanacs do', () => {
    // USNO and timeanddate: 21 Dec 2026, 20:50 UTC; 21 Jun 2026, 08:24 UTC.
    const dec = seasonEventAt(2026, 'december-solstice').getTime();
    expect(Math.abs(dec - Date.parse('2026-12-21T20:50:00Z'))).toBeLessThan(60 * 60_000);
    const jun = seasonEventAt(2026, 'june-solstice').getTime();
    expect(Math.abs(jun - Date.parse('2026-06-21T08:24:00Z'))).toBeLessThan(60 * 60_000);
    const s = seasonAt(new Date('2026-12-17T12:00:00Z'));
    expect(s).toMatchObject({ season: 'autumn', next: 'december-solstice', nextDay: { y: 2026, m: 12, d: 21 }, daysToNext: 4 });
    expect(seasonAt(new Date('2026-12-25T12:00:00Z')).season).toBe('winter');
    expect(seasonAt(new Date('2026-07-01T12:00:00Z')).season).toBe('summer');
  });

  it('measures Göteborg daylight within two minutes of timeanddate', () => {
    // timeanddate.com, Göteborg: 17 Dec 2026 6 h 34 min, 21 Dec 2026 6 h 32 min.
    expect(Math.abs(daylightMinutes({ y: 2026, m: 12, d: 17 }) - 394)).toBeLessThanOrEqual(2);
    expect(Math.abs(daylightMinutes({ y: 2026, m: 12, d: 21 }) - 392)).toBeLessThanOrEqual(2);
    expect(daylightMinutes({ y: 2026, m: 6, d: 21 })).toBeGreaterThan(17 * 60);
    expect(daylightAt(new Date('2026-12-17T12:00:00Z')).change).toBeLessThanOrEqual(0);
  });

  it('gives the moon a phase', () => {
    // Full moon 24 Dec 2026 01:28 UTC; new moon 9 Dec 2026 00:52 UTC.
    expect(moonAt(new Date('2026-12-24T01:28:00Z'))).toMatchObject({ phase: 'full' });
    expect(moonAt(new Date('2026-12-24T01:28:00Z')).lit).toBeGreaterThanOrEqual(98);
    expect(moonAt(new Date('2026-12-09T01:00:00Z')).lit).toBeLessThanOrEqual(2);
    expect(moonAt(new Date('2026-12-17T20:00:00Z')).phase).toBe('first-quarter');
  });

  it('pairs each sphere with a body whose ratio is true to half a per cent', () => {
    const mm = Object.fromEntries(COURSES.map((c) => [c.id, c.diameterMm]));
    const bodies = new Set<string>();
    for (const c of COURSES) {
      const k = COUSINS[c.id];
      const spheres = mm[c.id]! / mm[k.against]!;
      const worlds = BODY_KM[k.body] / BODY_KM[k.againstBody];
      expect(Math.abs(worlds / spheres - 1), `${c.id}: ${k.body}/${k.againstBody}`).toBeLessThan(0.005);
      bodies.add(k.body);
    }
    expect(bodies.size).toBe(9);
  });
});
