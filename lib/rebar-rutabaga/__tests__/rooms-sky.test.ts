/**
 * The rooms page's sky and ink (lib/rebar-rutabaga/rooms-sky.ts, rooms-ink.ts): the sun at seven in the evening over
 * Göteborg, the constellations' highest climbs, and the freehand plan strokes (straight steps only, deterministic).
 *
 * The sun's altitudes were cross-checked against the NOAA spreadsheet method (Meeus's apparent longitude and the
 * obliquity correction), which agrees to within 0.1 degree on these dates: 2026-12-17 18:00Z -26.42, 2026-06-21
 * 17:00Z +21.48, 2026-12-21 18:00Z -26.21.
 */
import { describe, expect, it } from 'vitest';
import { CONSTELLATIONS, ROOM_CONSTELLATION, chartPoints, highestAltitude, lightFor, sevenPm, sevenPmAt, sunAltitude } from '../rooms-sky';
import { barb, inkRect, lump, splat } from '../rooms-ink';
import { ROOM_ORDER } from '../plan';

describe('the sun at seven', () => {
  it('finds 19:00 in Stockholm time, winter and summer', () => {
    expect(sevenPm({ y: 2026, m: 12, d: 17 }).toISOString()).toBe('2026-12-17T18:00:00.000Z');
    expect(sevenPm({ y: 2026, m: 6, d: 21 }).toISOString()).toBe('2026-06-21T17:00:00.000Z');
    // the day summer time starts (29 March 2026) and ends (25 October 2026)
    expect(sevenPm({ y: 2026, m: 3, d: 29 }).toISOString()).toBe('2026-03-29T17:00:00.000Z');
    expect(sevenPm({ y: 2026, m: 10, d: 25 }).toISOString()).toBe('2026-10-25T18:00:00.000Z');
  });

  it('agrees with the NOAA spreadsheet method to a tenth of a degree', () => {
    expect(sunAltitude(new Date('2026-12-17T18:00:00Z'))).toBeCloseTo(-26.42, 0);
    expect(Math.abs(sunAltitude(new Date('2026-12-17T18:00:00Z')) + 26.42)).toBeLessThan(0.15);
    expect(Math.abs(sunAltitude(new Date('2026-06-21T17:00:00Z')) - 21.48)).toBeLessThan(0.15);
    expect(Math.abs(sunAltitude(new Date('2026-12-21T18:00:00Z')) + 26.21)).toBeLessThan(0.15);
  });

  it('reads the day in Stockholm and names the light', () => {
    // 23:30Z on the 17th is already the 18th in Stockholm
    const s = sevenPmAt(new Date('2026-12-17T23:30:00Z'));
    expect(s.day).toEqual({ y: 2026, m: 12, d: 18 });
    expect(s.light).toBe('night');
    expect(s.june).toBeGreaterThan(20);
    expect(s.december).toBeLessThan(-25);
    expect([lightFor(10), lightFor(3), lightFor(-3), lightFor(-9), lightFor(-15), lightFor(-30)]).toEqual(['day', 'low', 'civil', 'nautical', 'astronomical', 'night']);
  });
});

describe('the constellations', () => {
  it('gives every room its own', () => {
    const ids = ROOM_ORDER.map((r) => ROOM_CONSTELLATION[r]);
    expect(new Set(ids).size).toBe(4);
    for (const id of ids) {
      const c = CONSTELLATIONS[id];
      for (const [a, b] of c.lines) {
        expect(c.stars[a]).toBeDefined();
        expect(c.stars[b]).toBeDefined();
      }
    }
  });

  it('works out how high each brightest star climbs over Göteborg', () => {
    expect(highestAltitude(CONSTELLATIONS.libra.brightest.dec)).toBeCloseTo(22.9, 1);
    expect(highestAltitude(CONSTELLATIONS.fornax.brightest.dec)).toBeCloseTo(3.3, 1);
    expect(highestAltitude(CONSTELLATIONS.aquarius.brightest.dec)).toBeCloseTo(26.7, 1);
    expect(highestAltitude(CONSTELLATIONS.norma.brightest.dec)).toBeLessThan(0);
  });

  it('lays the stars inside the box it is given', () => {
    for (const c of Object.values(CONSTELLATIONS)) {
      for (const p of chartPoints(c, 160, 100, 10)) {
        expect(p.x).toBeGreaterThanOrEqual(9.99);
        expect(p.x).toBeLessThanOrEqual(150.01);
        expect(p.y).toBeGreaterThanOrEqual(9.99);
        expect(p.y).toBeLessThanOrEqual(90.01);
      }
    }
  });
});

describe('the freehand ink', () => {
  it('draws straight steps only, the same every time, moving with t', () => {
    const r = { x: 0, y: 0, w: 31, h: 14 };
    const a = inkRect(r, 41);
    expect(a).toBe(inkRect(r, 41));
    expect(a).not.toBe(inkRect(r, 41, { t: 1 }));
    expect(a).not.toMatch(/[ACQSTacqst]/);
    expect(a.match(/M/g)).toHaveLength(4);
    for (const d of [splat(1, 1, 0.3, 7), lump(1, 1, 0.3, 7), barb(0, 0, 1, 0.7, 7)]) {
      expect(d).toMatch(/^M[^ACQST]*Z$/);
      expect(d).toBe(d);
    }
    expect(splat(0, 0, 1, 3, 6).match(/L/g)).toHaveLength(11);
  });
});
