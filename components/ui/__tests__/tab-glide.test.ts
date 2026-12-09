// @vitest-environment node
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  canGlide,
  currentGeometry,
  forgetStrips,
  glide,
  holdAt,
  noteStripLeft,
  noteStripScroll,
  recallStrip,
  rememberStrip,
  sliceTransforms,
  stopGlide,
  stripKey,
} from '../tab-glide';

// No DOM library in this suite: the glide touches only dataset, style, children, animate and getClientRects, so a
// small stand-in covers it.
let still = false;
const doc = {
  documentElement: { getAttribute: (name: string) => (name === 'data-jelly-motion' && still ? 'still' : null) },
  defaultView: null,
};
interface FakeEl {
  dataset: Record<string, string>;
  style: Record<string, string>;
  children: FakeEl[];
  firstElementChild: FakeEl | null;
  ownerDocument: typeof doc;
  animate?: unknown;
  getClientRects: () => unknown[];
  hasAttribute: (name: string) => boolean;
}
function el(children: FakeEl[] = []): FakeEl {
  const self: FakeEl = {
    dataset: {},
    style: {},
    children,
    firstElementChild: children[0] ?? null,
    ownerDocument: doc,
    getClientRects: () => [],
    hasAttribute: (name) => name === 'data-tab-gliding' && 'tabGliding' in self.dataset,
  };
  return self;
}
function strip() {
  const ind = el([el(), el(), el()]);
  const nav = el([ind]);
  return { nav: nav as unknown as HTMLElement, ind: ind as unknown as HTMLElement };
}

const A = { x: 0, y: 0, w: 80, h: 44 };
const B = { x: 120, y: 0, w: 100, h: 44 };

afterEach(() => {
  still = false;
  forgetStrips();
  vi.useRealTimers();
});

describe('tab glide: the still and unmeasured fallbacks', () => {
  it('never glides under Still: the active tab keeps its own marker', () => {
    const { ind } = strip();
    ind.animate = vi.fn() as never;
    ind.getClientRects = () => [{}] as never;
    expect(canGlide(ind)).toBe(true);
    still = true;
    expect(canGlide(ind)).toBe(false);
  });

  it('never glides without the Web Animations API or where the stylesheet hides the indicator', () => {
    const { ind } = strip();
    // No element.animate: a browser without WAAPI keeps the per-tab marker.
    expect(canGlide(ind)).toBe(false);
    ind.animate = vi.fn() as never;
    // display: none (home's head draws its own droplet) leaves no client rects.
    ind.getClientRects = () => [] as never;
    expect(canGlide(ind)).toBe(false);
    expect(canGlide(null)).toBe(false);
  });

  it('marks the strip only while a glide runs, and stopGlide hands the marker straight back', () => {
    const { nav, ind } = strip();
    ind.dataset.tabIndicatorShape = 'drop';
    const anim = { cancel: vi.fn(), finished: new Promise(() => undefined), effect: null };
    for (const slice of Array.from(ind.children) as HTMLElement[]) slice.animate = vi.fn(() => anim) as never;
    holdAt(nav, ind, A);
    expect(nav.hasAttribute('data-tab-gliding')).toBe(true);
    expect(glide(nav, ind, A, B)).toBe(true);
    expect(nav.hasAttribute('data-tab-gliding')).toBe(true);
    // The slices rest on the destination; the animation brings them in from the origin.
    expect((ind.children[1] as HTMLElement).style.transform).toBe(sliceTransforms(B, 22, null).mid);
    stopGlide(nav, ind);
    expect(anim.cancel).toHaveBeenCalled();
    expect(nav.hasAttribute('data-tab-gliding')).toBe(false);
    // No distance, no glide: the tab's own marker simply switches.
    expect(glide(nav, ind, B, B)).toBe(false);
    expect(nav.hasAttribute('data-tab-gliding')).toBe(false);
  });
});

describe('tab glide: geometry', () => {
  it('starts a second glide from where the eye is: the eased point of the running one', () => {
    const { nav, ind } = strip();
    ind.dataset.tabIndicatorShape = 'drop';
    const anim = {
      cancel: vi.fn(),
      finished: new Promise(() => undefined),
      effect: { getComputedTiming: () => ({ progress: 0.5 }) },
    };
    for (const slice of Array.from(ind.children) as HTMLElement[]) slice.animate = vi.fn(() => anim) as never;
    expect(currentGeometry(ind)).toBeUndefined();
    glide(nav, ind, A, B);
    expect(currentGeometry(ind)).toEqual({ x: 60, y: 0, w: 90, h: 44 });
  });

  it('slices a droplet into caps that only move and a middle that scales, and the rule into its bottom 2px', () => {
    expect(sliceTransforms(B, 22, null)).toEqual({
      start: 'translate(120px, 0px)',
      mid: 'translate(141px, 0px) scaleX(0.58)',
      end: 'translate(198px, 0px)',
    });
    expect(sliceTransforms(B, 0, { thickness: 2, overhang: 1 }).mid).toBe('translate(120px, 43px) scaleX(1)');
    // A game's inset underline (TF2 HUD): 2px inside the tab's box.
    expect(sliceTransforms(B, 0, { thickness: 2, overhang: 0 }).mid).toBe('translate(120px, 42px) scaleX(1)');
  });

  it('recalls a route strip that just left, moved by its own scroll, and only for another tab', () => {
    vi.useFakeTimers();
    const key = stripKey('Profile', ['posts', 'likes']);
    rememberStrip(key, 'posts', A, 0);
    expect(recallStrip(key, 'likes')).toBeUndefined(); // still mounted
    noteStripScroll(key, 30);
    noteStripLeft(key);
    expect(recallStrip(key, 'posts')).toBeUndefined();
    expect(recallStrip(key, 'likes')).toEqual({ ...A, x: -30 });
    vi.advanceTimersByTime(5000);
    expect(recallStrip(key, 'likes')).toBeUndefined();
  });
});
