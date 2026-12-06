// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { FrameWatch, holdFor, lowerRatio, pixelRatio, SETTLE_FRAMES, SLOW_FRAME_MS, SLOW_RUN, tallOf } from '../budget';

describe('the pixel ratio', () => {
  it('caps a phone at 2 (an iPhone 13 is 3), a mouse at 1.75, and never goes under 1', () => {
    expect(pixelRatio(3, true)).toBe(2);
    expect(pixelRatio(2.625, true)).toBe(2);
    expect(pixelRatio(2, false)).toBe(1.75);
    expect(pixelRatio(1, true)).toBe(1);
    expect(pixelRatio(0, true)).toBe(1);
  });
  it('steps down by a quarter when frames run long, to 1 and no lower', () => {
    expect(lowerRatio(2)).toBe(1.75);
    expect(lowerRatio(1.1)).toBe(1);
    expect(lowerRatio(1)).toBeNull();
  });
  it('steps down only after a run of slow frames, and counts again after each step', () => {
    const w = new FrameWatch();
    for (let i = 0; i < SETTLE_FRAMES; i++) expect(w.frame(100)).toBe(false);
    for (let i = 0; i < SLOW_RUN - 1; i++) expect(w.frame(SLOW_FRAME_MS + 5)).toBe(false);
    expect(w.frame(16)).toBe(false);
    for (let i = 0; i < SLOW_RUN - 1; i++) expect(w.frame(40)).toBe(false);
    expect(w.frame(40)).toBe(true);
    // After a step, the frames while the new buffer settles in are not counted.
    for (let i = 0; i < SETTLE_FRAMES + SLOW_RUN - 1; i++) expect(w.frame(40)).toBe(false);
    expect(w.frame(40)).toBe(true);
  });
  it('counts the work in a frame, not the time between frames: a loop held at 30 Hz with light frames never steps', () => {
    const w = new FrameWatch();
    for (let i = 0; i < 300; i++) expect(w.frame(6)).toBe(false);
  });
});

describe('textures and the window of posts', () => {
  it('a touch screen holds a tighter window of posts and builds in shorter slices', () => {
    const phone = holdFor(true);
    const desk = holdFor(false);
    expect(phone.cap).toBeLessThan(desk.cap);
    expect(phone.behind).toBeLessThan(desk.behind);
    expect(phone.slice).toBeLessThan(desk.slice);
    expect(desk).toEqual({ cap: 600, behind: 4, slice: 8 });
  });
});

describe('portrait framing', () => {
  it('a phone upright is all tall, a tablet upright about a quarter, a landscape window none', () => {
    expect(tallOf(794 / 390)).toBe(1);
    expect(tallOf(865 / 412)).toBe(1);
    expect(tallOf(974 / 768)).toBeGreaterThan(0.2);
    expect(tallOf(974 / 768)).toBeLessThan(0.35);
    expect(tallOf(718 / 848)).toBe(0);
    expect(tallOf(750 / 1104)).toBe(0);
  });
});
