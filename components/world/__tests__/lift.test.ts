/**
 * The tapped tile's lift (components/world/lift.ts): up over LIFT_FOR s, held there while a post is open, and back to
 * exactly nothing once it has settled, from wherever it had got to.
 */
import { describe, expect, it } from 'vitest';
import { Lift, LIFT_FOR } from '../lift';

describe('Lift', () => {
  it('rises, holds, settles back to exactly 0 and lets the tile go', () => {
    const lift = new Lift<string>();
    expect(lift.share(0)).toBe(0);
    lift.raise('tile', 10);
    expect(lift.share(10)).toBe(0);
    expect(lift.moving(10 + LIFT_FOR / 2)).toBe(true);
    expect(lift.share(10 + LIFT_FOR / 2)).toBeGreaterThan(0.5);
    expect(lift.share(10 + LIFT_FOR)).toBe(1);
    expect(lift.moving(20)).toBe(false);
    expect(lift.landed(20)).toBe(false);
    lift.lower(20);
    expect(lift.share(20)).toBe(1);
    expect(lift.moving(20 + LIFT_FOR / 2)).toBe(true);
    expect(lift.share(20 + LIFT_FOR)).toBe(0);
    expect(lift.landed(20 + LIFT_FOR)).toBe(true);
    lift.clear();
    expect(lift.item).toBe(null);
    expect(lift.share(30)).toBe(0);
  });

  it('a lift cut short settles back from where it got to, with no jump', () => {
    const lift = new Lift<string>();
    lift.raise('tile', 0);
    const at = lift.share(LIFT_FOR / 4);
    lift.lower(LIFT_FOR / 4);
    expect(lift.share(LIFT_FOR / 4)).toBeCloseTo(at, 10);
    expect(lift.share(LIFT_FOR / 4 + LIFT_FOR)).toBe(0);
    // Lowering twice does not start it over.
    lift.lower(LIFT_FOR / 2);
    expect(lift.landed(LIFT_FOR / 4 + LIFT_FOR)).toBe(true);
  });
});
