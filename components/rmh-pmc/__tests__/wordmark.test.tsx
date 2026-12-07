// @vitest-environment node
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import { glyphOffset, wordmarkLayout } from '../motion/wordmark-math';

vi.mock('../motion/gsap', () => ({ gsap: { context: vi.fn(), timeline: vi.fn() }, ScrollTrigger: {} }));

describe('wordmarkLayout', () => {
  it('spans edge to edge and leaves a gap for the space', () => {
    const g = wordmarkLayout('RMH PMC', 1000);
    expect(g).toHaveLength(6);
    expect(g[0]!.x).toBe(0);
    const last = g[5]!;
    expect(last.x + last.width).toBeCloseTo(1000, 5);
    const h = g[2]!;
    expect(g[3]!.x - (h.x + h.width)).toBeGreaterThan(0);
  });
});

describe('glyphOffset', () => {
  it('runs left to right, mirrored in RTL', () => {
    expect(glyphOffset(0, 6, false)).toBe(0);
    expect(glyphOffset(5, 6, false)).toBeGreaterThan(glyphOffset(1, 6, false));
    expect(glyphOffset(5, 6, true)).toBe(0);
  });
});

describe('Wordmark', () => {
  it('server-renders every glyph, aria-hidden, nothing hidden', async () => {
    const { Wordmark } = await import('../motion/Wordmark');
    const html = renderToString(createElement(Wordmark));
    expect(html).toContain('aria-hidden="true"');
    expect(html.match(/wordmark-glyph/g)).toHaveLength(6);
    expect(html).not.toContain('style=');
  });
});
