import { describe, expect, it } from 'vitest';
import { allowance, availability, creditFor, CREDIT_TIERS, monthSeconds, POWER_COOLING_SLA } from '../sla';

describe('the SLA credit schedule', () => {
  it('starts its first tier at the commitment itself and grows worse tier by tier', () => {
    expect(CREDIT_TIERS[0]?.below).toBe(POWER_COOLING_SLA);
    for (let i = 1; i < CREDIT_TIERS.length; i++) {
      expect(CREDIT_TIERS[i]!.below).toBeLessThan(CREDIT_TIERS[i - 1]!.below);
      expect(CREDIT_TIERS[i]!.credit).toBeGreaterThan(CREDIT_TIERS[i - 1]!.credit);
    }
  });

  it('allows 25.92 seconds of downtime in a 30-day month at five nines', () => {
    expect(monthSeconds(30)).toBe(2_592_000);
    expect(allowance(POWER_COOLING_SLA, 30)).toBeCloseTo(25.92, 6);
  });

  it('credits nothing inside the allowance and 10% one second past it', () => {
    expect(creditFor(availability(0))).toBe(0);
    expect(creditFor(availability(25))).toBe(0);
    expect(creditFor(availability(26))).toBe(0.1);
  });

  it('walks down the tiers as downtime grows', () => {
    expect(creditFor(availability(60 * 30))).toBe(0.25); // 99.93%
    expect(creditFor(availability(60 * 60 * 2))).toBe(0.5); // 99.72%
    expect(creditFor(availability(60 * 60 * 4))).toBe(1); // 99.44%
  });

  it('clamps nonsense input instead of crediting it', () => {
    expect(availability(-100)).toBe(1);
    expect(availability(Number.NaN)).toBe(1);
    expect(availability(10 ** 12)).toBe(0);
    expect(availability(100, 0)).toBe(1);
  });

  it('a shorter month allows less downtime for the same availability', () => {
    expect(allowance(POWER_COOLING_SLA, 28)).toBeLessThan(allowance(POWER_COOLING_SLA, 31));
  });
});
