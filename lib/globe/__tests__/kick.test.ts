/**
 * The flyover's kick (Sprint 16, feature 09; V-7): `GlobeView.kick(dy)` gives the docked globe the disturbance a page
 * scroll gives (`engine.scroll(dy)`, then wake once), and nothing while the globe is open, off screen, disposed, or the
 * visitor asked for stillness (Globe motion Still, or reduced motion). The view is built without a DOM (jsdom is not
 * installed): `kick` touches only its own fields, the two stillness reads and `requestAnimationFrame`.
 */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { GlobeEngine, placePoints } from '../engine';
import { GlobeView } from '../view';

interface Fields {
  engine: GlobeEngine;
  open: boolean;
  onScreen: boolean;
  disposed: boolean;
  raf: number;
}

function makeView(over: Partial<Fields> = {}): {
  view: GlobeView;
  engine: GlobeEngine;
  scroll: ReturnType<typeof vi.fn>;
} {
  const engine = new GlobeEngine(placePoints(5));
  const scroll = vi.fn(engine.scroll.bind(engine));
  engine.scroll = scroll as unknown as GlobeEngine['scroll'];
  const view = Object.create(GlobeView.prototype) as GlobeView;
  Object.assign(view as unknown as Fields, { engine, open: false, onScreen: true, disposed: false, raf: 0, ...over });
  return { view, engine, scroll };
}

let frames: number;
let motion: string | null;
let reduced: boolean;

beforeEach(() => {
  frames = 0;
  motion = null;
  reduced = false;
  vi.stubGlobal('requestAnimationFrame', () => {
    frames += 1;
    return frames;
  });
  vi.stubGlobal('document', {
    documentElement: { getAttribute: (name: string) => (name === 'data-jelly-motion' ? motion : null) },
  });
  vi.stubGlobal('window', {
    matchMedia: (q: string) => ({ matches: q.includes('prefers-reduced-motion') && reduced }),
  });
});
afterEach(() => vi.unstubAllGlobals());

describe('GlobeView.kick', () => {
  it('turns the docked globe as a scroll does and wakes the loop once', () => {
    const { view, engine, scroll } = makeView();
    expect(engine.w[1]).toBe(0);
    view.kick(20);
    expect(scroll).toHaveBeenCalledWith(20);
    expect(engine.w[1]).toBeGreaterThan(0);
    expect(frames).toBe(1);
    // A second kick while a frame is already pending adds to the spin but does not queue a second frame.
    const spin = engine.w[1]!;
    view.kick(20);
    expect(engine.w[1]).toBeGreaterThan(spin);
    expect(frames).toBe(1);
  });

  it('is ignored while open, off screen or disposed', () => {
    for (const over of [{ open: true }, { onScreen: false }, { disposed: true }]) {
      const { view, scroll } = makeView(over);
      view.kick(200);
      expect(scroll).not.toHaveBeenCalled();
    }
    expect(frames).toBe(0);
  });

  it('is ignored while Globe motion is Still or the device asks for reduced motion', () => {
    motion = 'still';
    const a = makeView();
    a.view.kick(200);
    expect(a.scroll).not.toHaveBeenCalled();
    motion = null;
    reduced = true;
    const b = makeView();
    b.view.kick(200);
    expect(b.scroll).not.toHaveBeenCalled();
    expect(frames).toBe(0);
  });

  it('ignores a zero kick', () => {
    const { view, scroll } = makeView();
    view.kick(0);
    expect(scroll).not.toHaveBeenCalled();
  });
});
