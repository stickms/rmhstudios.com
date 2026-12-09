import { describe, expect, it } from 'vitest';
import { readingAt, STORE_DEPTH_M, HALL_TEMP_C, STORE_TEMP_C } from '../../../components/rebar-rutabaga/CellarPage';
import { SWING, swingStep, targetAngle } from '../../../components/rebar-rutabaga/HousePage';
import { candlesFor, clampGuests, DINING, depositSek, DEPOSIT_SEK, placesFor, shopCandles, totalSek } from '../dining';
import { fanAngles, PRODUCERS, producerPoint } from '../producers';
import { ROOM_ORDER, ROOMS, SHEET, viewFor, metresPerPx, bulbs } from '../plan';

describe('cellar reading', () => {
  it('runs from the hall to the store and clamps', () => {
    expect(readingAt(0)).toEqual({ depth: 0, temp: HALL_TEMP_C });
    expect(readingAt(1)).toEqual({ depth: STORE_DEPTH_M, temp: STORE_TEMP_C });
    expect(readingAt(-4)).toEqual(readingAt(0));
    expect(readingAt(9)).toEqual(readingAt(1));
  });
});

describe('house swing', () => {
  it('clamps the target angle and settles', () => {
    expect(targetAngle(1e6)).toBe(-SWING.maxDeg);
    expect(targetAngle(-1e6)).toBe(SWING.maxDeg);
    let s = { a: 5, w: 0 };
    for (let i = 0; i < 600; i++) s = swingStep(s.a, s.w, 0, 1 / 60);
    expect(Math.abs(s.a)).toBeLessThan(0.01);
    expect(Math.abs(s.w)).toBeLessThan(0.01);
  });
});

describe('private dining', () => {
  it('clamps guests to each mode and prices them', () => {
    expect(clampGuests('patterns', 1)).toBe(DINING.patterns.min);
    expect(clampGuests('hall', 99)).toBe(DINING.hall.max);
    expect(depositSek(10)).toBe(10 * DEPOSIT_SEK);
    expect(totalSek(2)).toBe(2 * totalSek(1));
    expect(shopCandles(7)).toBe(4);
  });
  it('lays one place per guest', () => {
    for (const mode of ['patterns', 'hall'] as const) {
      for (const n of [DINING[mode].min, DINING[mode].max]) {
        expect(placesFor(mode, n)).toHaveLength(n);
        expect(candlesFor(mode, n).length).toBeGreaterThan(0);
      }
    }
  });
});

describe('producers', () => {
  it('places points inside the map and keeps labels apart', () => {
    const kmMax = Math.max(...PRODUCERS.map((p) => p.km));
    for (const p of PRODUCERS) {
      const { x, y } = producerPoint(p, kmMax, 100);
      expect(Math.hypot(x, y)).toBeLessThanOrEqual(100.01);
    }
    const a = fanAngles(PRODUCERS.filter((p) => p.km < 20));
    const v = Object.values(a).sort((x, y) => x - y);
    for (let i = 1; i < v.length; i++) expect(v[i]! - v[i - 1]!).toBeGreaterThanOrEqual(29.9);
  });
});

describe('plan', () => {
  it('keeps every room on the sheet and frames them', () => {
    for (const id of ROOM_ORDER) {
      const r = ROOMS[id];
      expect(r.x).toBeGreaterThanOrEqual(SHEET.x);
      expect(r.x + r.w).toBeLessThanOrEqual(SHEET.x + SHEET.w);
      expect(r.y + r.h).toBeLessThanOrEqual(SHEET.y + SHEET.h);
      expect(viewFor(id).w).toBeLessThan(viewFor(null).w);
    }
    expect(metresPerPx(viewFor(null), 1000)).toBeGreaterThan(0);
    expect(bulbs()).toHaveLength(24);
  });
});
