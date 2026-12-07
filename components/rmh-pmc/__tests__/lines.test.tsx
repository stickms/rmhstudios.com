// @vitest-environment node
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

vi.mock('../motion/gsap', () => ({ gsap: { context: vi.fn() }, ScrollTrigger: {} }));

const { Lines } = await import('../motion/Lines');
const { groupLines } = await import('../motion/lines-math');

describe('groupLines', () => {
  it('starts a new line when a word sits lower', () => {
    expect(groupLines([0, 0, 0, 40, 40, 80])).toEqual([[0, 1, 2], [3, 4], [5]]);
  });
  it('keeps sub-pixel jitter on one line', () => {
    expect(groupLines([0, 1, 2, 1.5, 44])).toEqual([[0, 1, 2, 3], [4]]);
  });
  it('handles empty and single input', () => {
    expect(groupLines([])).toEqual([]);
    expect(groupLines([7])).toEqual([[0]]);
  });
});

describe('Lines', () => {
  it('server-renders the plain text in the chosen element, unhidden', () => {
    const html = renderToString(createElement(Lines, { as: 'h2', className: 't-section', text: 'Six principles. All binding.' }));
    expect(html).toBe('<h2 class="t-section">Six principles. All binding.</h2>');
    expect(html).not.toContain('aria-label');
    expect(html).not.toContain('style=');
  });
  it('renders p and h1', () => {
    expect(renderToString(createElement(Lines, { as: 'p', text: 'x' }))).toBe('<p>x</p>');
    expect(renderToString(createElement(Lines, { as: 'h1', text: 'x' }))).toBe('<h1>x</h1>');
  });
});
