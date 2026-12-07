import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { IRON_MAX_C, IRON_MIN_C, IRON_STOPS, ironCss, ironFraction, ironRgb } from '../iron';

describe('iron palette', () => {
  it('hits each stop exactly and clamps outside the range', () => {
    IRON_STOPS.forEach((s, i) => {
      const c = IRON_MIN_C + ((IRON_MAX_C - IRON_MIN_C) * i) / (IRON_STOPS.length - 1);
      expect(ironRgb(c).map(Math.round)).toEqual([...s]);
    });
    expect(ironRgb(-50)).toEqual([...IRON_STOPS[0]!]);
    expect(ironRgb(500)).toEqual([...IRON_STOPS[IRON_STOPS.length - 1]!]);
  });

  it('gets lighter as it gets hotter', () => {
    const lum = (c: number) => {
      const [r, g, b] = ironRgb(c);
      return 0.2126 * r + 0.7152 * g + 0.0722 * b;
    };
    for (let c = IRON_MIN_C; c < IRON_MAX_C; c += 1) expect(lum(c + 1)).toBeGreaterThan(lum(c));
    expect(ironCss(30)).toMatch(/^rgb\(\d+ \d+ \d+\)$/);
    expect(ironFraction(IRON_MIN_C)).toBe(0);
    expect(ironFraction(IRON_MAX_C)).toBe(1);
  });

  it('the shader mirrors the stops and range of the CPU palette', () => {
    const src = readFileSync(
      new URL('../../../components/rmh-datacenter/cooling/thermal-effect.ts', import.meta.url),
      'utf8',
    );
    expect(src).toContain("from '@/lib/datacenter/iron'");
    expect(src).toContain('IRON_STOPS');
    expect(src).toContain('IRON_MIN_C');
  });
});
