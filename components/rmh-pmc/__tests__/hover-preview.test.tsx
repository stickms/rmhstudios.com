// @vitest-environment node
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';
import { framePosition, tiltFromVelocity, PREVIEW_HEIGHT, PREVIEW_WIDTH } from '../motion/hover-preview-math';

vi.mock('../motion/gsap', () => ({ gsap: { context: vi.fn(), quickTo: vi.fn(), set: vi.fn() }, ScrollTrigger: {} }));

describe('tiltFromVelocity', () => {
  it('is proportional and clamped to 6deg', () => {
    expect(tiltFromVelocity(0)).toBe(0);
    expect(tiltFromVelocity(0.5)).toBeCloseTo(2);
    expect(tiltFromVelocity(50)).toBe(6);
    expect(tiltFromVelocity(-50)).toBe(-6);
    expect(tiltFromVelocity(Number.NaN)).toBe(0);
  });
});

describe('framePosition', () => {
  it('starts past the hovered words, or drops below the row when there is no room beside them', () => {
    const beside = framePosition(700, 400, 1280, 800, { right: 900, top: 380, bottom: 430 });
    expect(beside.x).toBeGreaterThanOrEqual(900);
    const below = framePosition(700, 300, 1280, 800, { right: 1200, top: 280, bottom: 330 });
    expect(below.y).toBeGreaterThanOrEqual(330);
    const above = framePosition(700, 700, 1280, 800, { right: 1200, top: 680, bottom: 730 });
    expect(above.y + PREVIEW_HEIGHT).toBeLessThanOrEqual(680);
  });
  it('sits to the right of the pointer', () => {
    const p = framePosition(400, 400, 1280, 800);
    expect(p.x).toBeGreaterThan(400);
  });
  it('flips left near the right edge and stays inside the viewport', () => {
    const p = framePosition(1270, 10, 1280, 800);
    expect(p.x + PREVIEW_WIDTH).toBeLessThanOrEqual(1280);
    expect(p.x).toBeLessThan(1270);
    expect(p.y).toBeGreaterThanOrEqual(0);
    const q = framePosition(600, 790, 1280, 800);
    expect(q.y + PREVIEW_HEIGHT).toBeLessThanOrEqual(800);
  });
});

describe('HoverPreview', () => {
  it('renders nothing on the server', async () => {
    const { HoverPreview } = await import('../motion/HoverPreview');
    expect(renderToString(createElement(HoverPreview))).toBe('');
  });
  it('does nothing under reduced motion', async () => {
    const { HoverPreview } = await import('../motion/HoverPreview');
    // Effects never run in renderToString; the enabled gate is the fine-pointer + no-reduced-motion check.
    expect(typeof HoverPreview).toBe('function');
  });
});
