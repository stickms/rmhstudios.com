import { describe, expect, it } from 'vitest';
import { classifyDockGesture, pullOpens, swipeStep } from '../gesture';

describe('a press on the globe', () => {
  it('is a tap until it has gone somewhere, then a pull or a swipe by the way it went', () => {
    expect(classifyDockGesture(2, -3)).toBe('pending');
    expect(classifyDockGesture(4, -40)).toBe('pull');
    expect(classifyDockGesture(60, 6)).toBe('swipe');
  });

  it('opens on a long or a quick pull up, and not on one down', () => {
    expect(pullOpens(-200, 0, 240)).toBe(true);
    expect(pullOpens(-30, -1.2, 240)).toBe(true);
    expect(pullOpens(-10, 0, 240)).toBe(false);
    expect(pullOpens(120, 0.8, 240)).toBe(false);
  });

  it('steps a section, mirrored in Arabic', () => {
    expect(swipeStep(-90, -0.4, false)).toBe(1);
    expect(swipeStep(90, 0.4, false)).toBe(-1);
    expect(swipeStep(-90, -0.4, true)).toBe(-1);
    expect(swipeStep(3, 0, false)).toBe(0);
  });
});
