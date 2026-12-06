import { describe, expect, it, vi } from 'vitest';
import { redrawCanvasNow, registerCanvasRedraw } from './canvas-redraw';

// The registry is keyed by identity and never touches the canvas, so a plain object stands in for one.
const fakeCanvas = () => ({}) as HTMLCanvasElement;

describe('canvas redraw registry', () => {
  it('register then redraw calls it once', () => {
    const c = fakeCanvas();
    const fn = vi.fn();
    registerCanvasRedraw(c, fn);
    redrawCanvasNow(c);
    expect(fn).toHaveBeenCalledTimes(1);
  });

  it('the release function stops it', () => {
    const c = fakeCanvas();
    const fn = vi.fn();
    registerCanvasRedraw(c, fn)();
    redrawCanvasNow(c);
    expect(fn).not.toHaveBeenCalled();
  });

  it('releasing a stale registration does not remove a newer one', () => {
    const c = fakeCanvas();
    const older = vi.fn();
    const newer = vi.fn();
    const releaseOlder = registerCanvasRedraw(c, older);
    registerCanvasRedraw(c, newer);
    releaseOlder();
    redrawCanvasNow(c);
    expect(newer).toHaveBeenCalledTimes(1);
    expect(older).not.toHaveBeenCalled();
  });

  it('an unregistered canvas is a no-op', () => {
    expect(() => redrawCanvasNow(fakeCanvas())).not.toThrow();
  });
});
