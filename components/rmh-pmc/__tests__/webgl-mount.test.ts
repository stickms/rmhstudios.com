// @vitest-environment node
import { describe, expect, it, vi } from 'vitest';
import { mountWebglEffect, pixelRatioFor, webglAvailable, webglSkipReason } from '../motion/webgl/mount';

const media = (reduced: boolean) => (q: string) => ({ matches: q.includes('prefers-reduced-motion') ? reduced : false });
const canvasWith = (gl: unknown) => () => ({ getContext: () => gl });
const goodGl = { getExtension: () => ({ loseContext: vi.fn() }) };

describe('pixelRatioFor', () => {
  it('caps at 1.5 on desktop and uses 1 on phones', () => {
    expect(pixelRatioFor(3, false)).toBe(1.5);
    expect(pixelRatioFor(1.25, false)).toBe(1.25);
    expect(pixelRatioFor(1, false)).toBe(1);
    expect(pixelRatioFor(3, true)).toBe(1);
  });
  it('survives a nonsense ratio', () => {
    expect(pixelRatioFor(Number.NaN, false)).toBe(1);
    expect(pixelRatioFor(0, false)).toBe(1);
  });
});

describe('webglAvailable', () => {
  it('is true when a context can be made, and releases the probe', () => {
    const lose = vi.fn();
    expect(webglAvailable({ createCanvas: canvasWith({ getExtension: () => ({ loseContext: lose }) }) })).toBe(true);
    expect(lose).toHaveBeenCalled();
  });
  it('is false when getContext returns null or throws', () => {
    expect(webglAvailable({ createCanvas: canvasWith(null) })).toBe(false);
    expect(
      webglAvailable({
        createCanvas: () => ({
          getContext: () => {
            throw new Error('blocked');
          },
        }),
      }),
    ).toBe(false);
  });
});

describe('webglSkipReason', () => {
  it('skips under reduced motion before probing WebGL', () => {
    const createCanvas = vi.fn(canvasWith(goodGl));
    expect(webglSkipReason({ matchMedia: media(true), createCanvas })).toBe('reduced-motion');
    expect(createCanvas).not.toHaveBeenCalled();
  });
  it('skips without WebGL', () => {
    expect(webglSkipReason({ matchMedia: media(false), createCanvas: canvasWith(null) })).toBe('no-webgl');
  });
  it('lets an effect run when motion is allowed and WebGL exists', () => {
    expect(webglSkipReason({ matchMedia: media(false), createCanvas: canvasWith(goodGl) })).toBeNull();
  });
  it('skips on the server', () => {
    expect(webglSkipReason()).toBe('server');
  });
});

describe('mountWebglEffect', () => {
  it('reports a fallback and never loads the effect on the server', () => {
    const load = vi.fn();
    const onFallback = vi.fn();
    const handle = mountWebglEffect({ host: {} as HTMLElement, load, params: {}, onFallback });
    expect(onFallback).toHaveBeenCalledWith('server');
    expect(load).not.toHaveBeenCalled();
    expect(() => handle.destroy()).not.toThrow();
  });
});
