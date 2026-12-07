import { describe, expect, it } from 'vitest';
import { fareBreakdown } from '@/lib/rideshare/geo';
import { RIDE_CLASSES } from '@/lib/rideshare/classes';
import { METER_DEFAULT, METER_LIMITS, SEGMENTS, meterDigits, meterReading } from '../meter';

const classIds = Object.keys(RIDE_CLASSES);

describe('the tariff meter equals the app', () => {
  it('matches fareBreakdown for every class over the whole slider grid', () => {
    expect(classIds.length).toBe(7);
    for (const id of classIds) {
      for (let km = METER_LIMITS.km[0]; km <= METER_LIMITS.km[1]; km++) {
        for (let min = METER_LIMITS.minutes[0]; min <= METER_LIMITS.minutes[1]; min += 3) {
          const r = meterReading(km, min, id);
          const app = fareBreakdown(km * 1000, min * 60, id);
          expect(r.totalCents).toBe(app.totalCents);
          expect(r.breakdown).toEqual(app);
        }
      }
    }
  });

  it('flags the minimum only when it set the total', () => {
    const short = meterReading(1, 1, 'RMH_BIKE');
    expect(short.minimumApplied).toBe(true);
    expect(short.totalCents).toBe(400);
    const typical = meterReading(METER_DEFAULT.km, METER_DEFAULT.minutes, 'RMH_X');
    expect(typical.minimumApplied).toBe(false);
    expect(typical.totalCents).toBe(250 + 960 + 396);
  });

  it('the receipt lines add up to the total (before the class)', () => {
    const r = meterReading(8, 18, 'RMH_X');
    expect(r.flagCents + r.distanceCents + r.timeCents).toBe(r.subtotalCents);
    expect(Math.round(r.subtotalCents * r.multiplier)).toBe(r.totalCents);
  });
});

describe('the seven-segment display', () => {
  it('lights the right segments', () => {
    expect(SEGMENTS['8']).toHaveLength(7);
    expect(SEGMENTS['1']).toBe('bc');
  });
  it('blanks leading zeros but keeps the dollars digit', () => {
    expect(meterDigits(1606)).toEqual([null, null, '1', '6', '0', '6']);
    expect(meterDigits(400)).toEqual([null, null, '4', '0', '0'].length === 5 ? [null, null, null, '4', '0', '0'] : []);
    expect(meterDigits(5)).toEqual([null, null, null, '0', '0', '5']);
  });
  it('holds the dearest fare on the grid', () => {
    const max = Math.max(...classIds.map((id) => meterReading(40, 90, id).totalCents));
    expect(max).toBeLessThan(10 ** 6);
  });
});
