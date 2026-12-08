import { describe, expect, it } from 'vitest';
import { tileGauge } from '@/lib/elections/map-model';
import { normalizeNytPage } from '@/lib/elections/nyt';
import { housePage, senatePage } from '@/lib/elections/__tests__/fixtures';
import { minutesOfET, clock24 } from '../site/MareyChart';

describe('tileGauge', () => {
  const sen = normalizeNytPage(senatePage, 'senate').races;
  const house = normalizeNytPage(housePage, 'house').races;

  it('is null for a state with no race', () => {
    expect(tileGauge([], 'senate')).toBeNull();
  });

  it('gives a single race a lead gauge with a party code and 0 to 5 pending dots', () => {
    for (const race of sen) {
      const g = tileGauge([race], 'senate');
      expect(g?.kind).toBe('lead');
      expect(['D', 'R', 'I', 'T']).toContain(g?.party);
      expect(g!.pending).toBeGreaterThanOrEqual(0);
      expect(g!.pending).toBeLessThanOrEqual(5);
      expect(g!.pts).toBeGreaterThanOrEqual(0);
    }
  });

  it('stacks a House delegation and never counts more called seats than the state has', () => {
    const byState = new Map<string, typeof house>();
    for (const r of house) byState.set(r.state, [...(byState.get(r.state) ?? []), r]);
    for (const rs of byState.values()) {
      const g = tileGauge(rs, 'house');
      if (rs.length > 1) {
        expect(g?.kind).toBe('stack');
        expect(g!.d + g!.r + g!.o).toBeLessThanOrEqual(g!.total);
      }
    }
  });
});

describe('Marey chart clock', () => {
  it('reads the feed time strings as Eastern minutes', () => {
    expect(minutesOfET('7 p.m.')).toBe(19 * 60);
    expect(minutesOfET('7:30 p.m.')).toBe(19 * 60 + 30);
    expect(minutesOfET('12 a.m.')).toBe(0);
    expect(minutesOfET('12 p.m.')).toBe(12 * 60);
    expect(minutesOfET('soon')).toBeNull();
  });
  it('prints 24-hour clock faces and wraps past midnight', () => {
    expect(clock24(19 * 60 + 5)).toBe('19:05');
    expect(clock24(25 * 60)).toBe('01:00');
  });
});
