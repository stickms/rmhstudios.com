// @vitest-environment node
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import { HERO_OUT_MIN_WIDTH, HERO_OUT_QUERY, STILL_OVERSCAN, stillTravelPercent } from '../motion/hero-scroll-math';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({ t: (_k: string, o?: { defaultValue?: string }) => o?.defaultValue ?? _k }),
}));
vi.mock('../motion/gsap', () => ({ gsap: { context: vi.fn() }, ScrollTrigger: {} }));

const { Still } = await import('../motion/Still');

describe('hero scroll-out math', () => {
  it('only runs from 760px with motion allowed', () => {
    expect(HERO_OUT_MIN_WIDTH).toBe(760);
    expect(HERO_OUT_QUERY).toContain('min-width: 760px');
    expect(HERO_OUT_QUERY).toContain('no-preference');
  });
  it('keeps the still covered at full travel', () => {
    const t = stillTravelPercent();
    expect(t).toBeLessThanOrEqual(6);
    expect(t).toBeCloseTo(5.357, 2);
    // image height = overscan, top offset = -(overscan-1)/2 of the frame; shift = t% of the image height
    const spare = (STILL_OVERSCAN - 1) / 2;
    expect((t / 100) * STILL_OVERSCAN).toBeLessThanOrEqual(spare + 1e-9);
  });
});

describe('Still server HTML', () => {
  it('renders the image plainly, both shapes, with no inline hiding', () => {
    for (const fill of [false, true]) {
      const html = renderToString(createElement(Still, { media: 'pg-home-band', fill }));
      expect(html).toContain('<img');
      expect(html).not.toMatch(/opacity|visibility|display:\s*none/);
    }
  });
});
