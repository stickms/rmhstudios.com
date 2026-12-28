import { describe, expect, it } from 'vitest';
import { WHEEL_SEGMENTS } from '@/lib/wheel/wheel';
import { prizeAt, prizesOf, restAngle, spokePath, SPOKES, stopAngle, stopAt, stopSpeed } from '../wheel-motion';

const prizes = prizesOf(
  WHEEL_SEGMENTS.map((s) => s.reward),
  WHEEL_SEGMENTS.map((s) => s.weight),
);

describe('the coin wheel', () => {
  it('has a spoke for each chance in a hundred', () => {
    expect(prizes.reduce((n, p) => n + p.chance, 0)).toBe(SPOKES);
    for (const p of prizes) expect(spokePath(p, 250).split('M').length - 1).toBe(p.chance);
  });

  it('stops on the prize the server gave, from any speed and either way round', () => {
    prizes.forEach((prize, i) => {
      for (const day of ['2026-12-27', '2026-12-28', '2027-02-01']) {
        for (const speed of [260, 760, 1400, -500, -1400]) {
          const stop = stopAt(123.4, speed, restAngle(prize, day));
          expect(prizeAt(prizes, stopAngle(stop, stop.seconds))).toBe(i);
          expect(Math.sign(stop.by)).toBe(Math.sign(speed));
        }
      }
    });
  });

  it('brakes from the speed it had, only ever slowing', () => {
    const stop = stopAt(40, 760, 200);
    expect(stopAngle(stop, 0)).toBe(40);
    expect(stopSpeed(stop, 0)).toBeCloseTo(760);
    let last = Infinity;
    for (let t = 0; t <= stop.seconds; t += 0.05) {
      const speed = stopSpeed(stop, t);
      expect(speed).toBeLessThanOrEqual(last);
      last = speed;
    }
    expect(stopSpeed(stop, stop.seconds)).toBe(0);
  });
});
