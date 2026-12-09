// @vitest-environment node
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  canGlide,
  currentGeometry,
  forgetStrips,
  glide,
  glideEase,
  holdAt,
  holdGlide,
  isGliding,
  noteStripGlide,
  noteStripLeft,
  noteStripScroll,
  recallStrip,
  releaseGlide,
  rememberStrip,
  retarget,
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
  vi.restoreAllMocks();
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
  it('starts a second glide from where the eye is: the eased point of the running one, by the clock', () => {
    const { nav, ind } = strip();
    ind.dataset.tabIndicatorShape = 'drop';
    // The animation's own timing is not read: under a long task it lags the compositor.
    const anim = { cancel: vi.fn(), finished: new Promise(() => undefined), effect: null };
    for (const slice of Array.from(ind.children) as HTMLElement[]) slice.animate = vi.fn(() => anim) as never;
    const clock = vi.spyOn(performance, 'now').mockReturnValue(1000);
    expect(currentGeometry(ind)).toBeUndefined();
    glide(nav, ind, A, B);
    expect(currentGeometry(ind)).toEqual(A);
    clock.mockReturnValue(1120); // half of 240 ms
    const e = glideEase(0.5);
    expect(currentGeometry(ind)).toEqual({ x: 120 * e, y: 0, w: 80 + 20 * e, h: 44 });
    clock.mockReturnValue(2000);
    expect(currentGeometry(ind)).toEqual(B);
    clock.mockRestore();
  });

  it('eases on the M8 curve: a fast start and a soft landing', () => {
    expect(glideEase(0)).toBe(0);
    expect(glideEase(1)).toBe(1);
    expect(glideEase(0.25)).toBeGreaterThan(0.5);
    expect(glideEase(0.9)).toBeGreaterThan(0.99);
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

describe('tab glide: leading the selection', () => {
  /** Slices whose animations finish when `land()` is called, at a progress the test sets. */
  function animated(nav: HTMLElement, ind: HTMLElement) {
    ind.dataset.tabIndicatorShape = 'drop';
    const lands: Array<() => void> = [];
    const made: Array<{ startTime: number | null; cancel: ReturnType<typeof vi.fn> }> = [];
    for (const slice of Array.from(ind.children) as HTMLElement[]) {
      slice.animate = vi.fn(() => {
        let land!: () => void;
        const finished = new Promise<void>((resolve) => (land = resolve));
        lands.push(land);
        const anim = {
          startTime: null as number | null,
          cancel: vi.fn(),
          finished,
          effect: null,
        };
        made.push(anim);
        return anim;
      }) as never;
    }
    const clock = vi.spyOn(performance, 'now').mockReturnValue(1000);
    return {
      made,
      setTime: (ms: number) => clock.mockReturnValue(ms),
      land: async () => {
        for (const l of lands) l();
        await Promise.resolve();
        await Promise.resolve();
      },
      nav,
    };
  }

  it('a held glide keeps the marker when it lands, until the selection is released', async () => {
    const { nav, ind } = strip();
    const run = animated(nav, ind);
    expect(glide(nav, ind, A, B, { held: true })).toBe(true);
    await run.land();
    // Landed before the commit: the indicator still owns the marker, resting on B.
    expect(nav.hasAttribute('data-tab-gliding')).toBe(true);
    expect(isGliding(ind)).toBe(true);
    expect(currentGeometry(ind)).toEqual(B);
    releaseGlide(nav, ind);
    expect(nav.hasAttribute('data-tab-gliding')).toBe(false);
    expect(isGliding(ind)).toBe(false);
  });

  it('a commit holds a running glide instead of stopping it, and release hands back only once it lands', async () => {
    const { nav, ind } = strip();
    const run = animated(nav, ind);
    glide(nav, ind, A, B);
    holdGlide(ind);
    expect(run.made.every((a) => a.cancel.mock.calls.length === 0)).toBe(true);
    releaseGlide(nav, ind);
    // Still running: release only lets it hand back when it lands.
    expect(nav.hasAttribute('data-tab-gliding')).toBe(true);
    await run.land();
    expect(nav.hasAttribute('data-tab-gliding')).toBe(false);
  });

  it('retargets from where the eye is, on the frame clock, keeping the hold; the same target changes nothing', () => {
    const { nav, ind } = strip();
    const run = animated(nav, ind);
    const C = { x: 300, y: 0, w: 60, h: 44 };
    glide(nav, ind, A, B, { held: true });
    run.setTime(1120);
    expect(retarget(nav, ind, B)).toBe(true);
    expect(run.made).toHaveLength(3); // no new animation for the same destination
    expect(retarget(nav, ind, C)).toBe(true);
    expect(run.made).toHaveLength(6);
    // The old glide was replaced, the new one starts at the frame's time (no step back on the compositor).
    expect(run.made.slice(0, 3).every((a) => a.cancel.mock.calls.length === 1)).toBe(true);
    expect(run.made.slice(3).every((a) => a.startTime === 1120)).toBe(true);
    const mid = (ind.children[1] as HTMLElement).animate as unknown as ReturnType<typeof vi.fn>;
    const keyframes = mid.mock.calls[1][0] as Array<{ transform: string }>;
    const e = glideEase(0.5);
    expect(keyframes[0].transform).toBe(sliceTransforms({ x: 120 * e, y: 0, w: 80 + 20 * e, h: 44 }, 22, null).mid);
    // The hold survives the retarget.
    expect(isGliding(ind)).toBe(true);
    expect(retarget(strip().nav, strip().ind, C)).toBe(false);
  });

  it('a strip that leaves mid-glide hands its successor the point the eye is on', () => {
    vi.useFakeTimers();
    const key = stripKey('Profile', ['posts', 'likes']);
    rememberStrip(key, 'posts', { ...A, x: A.x + 10 }, 0, { dx: 10, dy: 0 });
    noteStripGlide(key, { x: 60, y: 0, w: 90, h: 44 });
    noteStripLeft(key);
    expect(recallStrip(key, 'likes')).toEqual({ x: 70, y: 0, w: 90, h: 44 });
  });
});
