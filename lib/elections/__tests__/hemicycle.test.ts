import { describe, expect, it } from 'vitest';
import { dealSeats, hemicycleRows, hemicycleSeats } from '../hemicycle';

describe('hemicycleSeats', () => {
  it('lays out exactly the chamber size', () => {
    for (const n of [1, 2, 7, 50, 100, 435, 538]) expect(hemicycleSeats(n)).toHaveLength(n);
    expect(hemicycleSeats(0)).toEqual([]);
    expect(hemicycleSeats(-4)).toEqual([]);
  });

  it('picks sensible row counts', () => {
    expect(hemicycleRows(100)).toBe(5);
    expect(hemicycleRows(435)).toBe(10);
    expect(hemicycleRows(538)).toBe(11);
  });

  it('keeps every seat inside the viewBox and above the floor line', () => {
    for (const s of hemicycleSeats(435)) {
      expect(s.x - s.r).toBeGreaterThanOrEqual(0);
      expect(s.x + s.r).toBeLessThanOrEqual(200);
      expect(s.y + s.r).toBeLessThanOrEqual(104);
      expect(s.y - s.r).toBeGreaterThanOrEqual(0);
    }
  });

  it('is sorted left to right by angle', () => {
    const seats = hemicycleSeats(100);
    for (let i = 1; i < seats.length; i++) expect(seats[i]!.a).toBeGreaterThanOrEqual(seats[i - 1]!.a);
    expect(seats[0]!.x).toBeLessThan(100);
    expect(seats[seats.length - 1]!.x).toBeGreaterThan(100);
  });
});

describe('dealSeats', () => {
  it('deals Democrats from the left, Republicans from the right, open seats between', () => {
    const seats = dealSeats(10, { DEM: 3, OTH: 1, GOP: 4 });
    expect(seats).toEqual(['DEM', 'DEM', 'DEM', 'OTH', null, null, 'GOP', 'GOP', 'GOP', 'GOP']);
  });

  it('never deals more seats than the chamber holds', () => {
    expect(dealSeats(5, { DEM: 4, GOP: 4 })).toEqual(['DEM', 'DEM', 'DEM', 'DEM', 'GOP']);
    expect(dealSeats(3, { DEM: -2 })).toEqual([null, null, null]);
  });
});
