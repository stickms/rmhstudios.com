/**
 * Glide (Sprint 16, 19, FR-1): the reference's curve and times, trackpad detection at its threshold, the exclusions
 * (modifiers, nested scrollers, overlays, a coarse pointer, an inactive flyover), the stop conditions, "scroll to top",
 * hash links left to the browser, and that the native inputs (keyboard, scrollbar, touch, find, programmatic scrolls) are never taken.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, it, vi } from 'vitest';
import { GLIDE_ANCHOR_S, GLIDE_TRACKPAD_S, GLIDE_WHEEL_S, TRACKPAD_EVENTS_PER_S } from '../constants';
import {
  anchorCurve,
  attachGlide,
  createGlide,
  createTrackpadDetector,
  EXTERNAL_PX,
  externalScroll,
  isNotch,
  SCROLL_TOP_EVENT,
  LINE_PX,
  nestedScroller,
  positionAt,
  TOP_MAX_S,
  TOP_MIN_S,
  topSeconds,
  TRACKPAD_GAP_MS,
  TRACKPAD_WINDOW,
  wheelBelongsElsewhere,
  wheelCurve,
  wheelPixels,
  wheelSeconds,
  type GlideEnv,
  type ScrollNode,
  type WheelLike,
} from '../glide';

// ── A synthetic page ────────────────────────────────────────────────────────────────────────────────────────────────

interface Node extends ScrollNode {
  overflowY: string;
  overlay?: boolean;
  parentElement: Node | null;
}
const node = (over: Partial<Node> = {}, parent: Node | null = null): Node => ({
  parentElement: parent,
  tagName: 'DIV',
  scrollHeight: 100,
  clientHeight: 100,
  overflowY: 'visible',
  closest(selector: string): unknown {
    for (let n: Node | null = this as unknown as Node; n; n = n.parentElement)
      if (n.overlay && selector.includes('dialog')) return n;
    return null;
  },
  ...over,
});
const root = node({ tagName: 'HTML' });
const body = node({ tagName: 'BODY' }, root);
const view = { getComputedStyle: (el: { overflowY: string }) => ({ overflowY: el.overflowY }) };

interface Fake {
  env: GlideEnv;
  state: { now: number; y: number; max: number; h: number; active: boolean; fine: boolean; locked: boolean };
  writes: number[];
  requests: number;
}
function fake(): Fake {
  const state = { now: 1000, y: 500, max: 5000, h: 800, active: true, fine: true, locked: false };
  const f: Fake = {
    state,
    writes: [],
    requests: 0,
    env: {
      now: () => state.now,
      scrollY: () => state.y,
      maxScroll: () => state.max,
      viewportH: () => state.h,
      active: () => state.active,
      fine: () => state.fine,
      locked: () => state.locked,
      scrollTo: (y) => {
        f.writes.push(y);
        state.y = y;
      },
      request: () => {
        f.requests += 1;
      },
      view: view as never,
    },
  };
  return f;
}
const wheel = (over: Partial<WheelLike> = {}): WheelLike => ({
  deltaX: 0,
  deltaY: 100,
  deltaMode: 0,
  // A notch, as Chromium and WebKit report it: one whole tick.
  wheelDeltaY: -120,
  ctrlKey: false,
  metaKey: false,
  altKey: false,
  shiftKey: false,
  defaultPrevented: false,
  target: node({}, body),
  ...over,
});
// ── Curves and times ────────────────────────────────────────────────────────────────────────────────────────────────

describe('the curves and the times', () => {
  it("is the reference's wheel curve, min(1, 1.001 − 2^(−10t))", () => {
    expect(wheelCurve(0)).toBeCloseTo(0.001, 6);
    expect(wheelCurve(0.1)).toBeCloseTo(1.001 - 0.5, 6);
    expect(wheelCurve(0.5)).toBeCloseTo(1.001 - 2 ** -5, 6);
    // It reaches 1 and stays there (the min), and a time outside 0..1 is clamped.
    expect(wheelCurve(1)).toBe(1);
    expect(wheelCurve(3)).toBe(1);
    expect(wheelCurve(-2)).toBeCloseTo(0.001, 6);
    // Fast start, long tail: monotonic, and most of the way there early.
    let prev = -1;
    for (let t = 0; t <= 1; t += 0.05) {
      const v = wheelCurve(t);
      expect(v).toBeGreaterThanOrEqual(prev);
      prev = v;
    }
    expect(wheelCurve(0.3)).toBeGreaterThan(0.85);
  });

  it('is ease-in-out cubic for in-page links and the top', () => {
    expect(anchorCurve(0)).toBe(0);
    expect(anchorCurve(0.5)).toBeCloseTo(0.5, 10);
    expect(anchorCurve(1)).toBe(1);
    expect(anchorCurve(0.25)).toBeCloseTo(4 * 0.25 ** 3, 10);
    expect(anchorCurve(0.75) + anchorCurve(0.25)).toBeCloseTo(1, 10);
    expect(anchorCurve(2)).toBe(1);
  });

  it('takes 0.75 s for a wheel, 0.1 s for a fast stream, 1.2 s for the in-page curve', () => {
    expect(wheelSeconds(false)).toBe(GLIDE_WHEEL_S);
    expect(wheelSeconds(true)).toBe(GLIDE_TRACKPAD_S);
    expect([GLIDE_WHEEL_S, GLIDE_TRACKPAD_S, GLIDE_ANCHOR_S]).toEqual([0.75, 0.1, 1.2]);
  });

  it('glides to the top in clamp(scrollY / 8000, 1.2, 3) seconds', () => {
    expect(topSeconds(0)).toBe(TOP_MIN_S);
    expect(topSeconds(9600)).toBe(1.2);
    expect(topSeconds(16000)).toBe(2);
    expect(topSeconds(24000)).toBe(TOP_MAX_S);
    expect(topSeconds(1e6)).toBe(3);
  });

  it('reads a wheel in pixels, lines or pages', () => {
    expect(wheelPixels(100, 0, 800)).toBe(100);
    expect(wheelPixels(3, 1, 800)).toBe(3 * LINE_PX);
    expect(wheelPixels(1, 2, 800)).toBe(800);
  });
});

// ── Trackpad detection ──────────────────────────────────────────────────────────────────────────────────────────────

describe('trackpad detection', () => {
  const burst = (gapMs: number, n = TRACKPAD_WINDOW, start = 0): boolean => {
    const d = createTrackpadDetector();
    let last = false;
    for (let i = 0; i < n; i += 1) last = d.note(start + i * gapMs);
    return last;
  };

  it('takes ten events at exactly 50 a second for a trackpad, and slower for a wheel', () => {
    // Nine gaps of 20 ms span 180 ms: 9 / 0.18 s = 50 a second, the threshold.
    expect(TRACKPAD_EVENTS_PER_S).toBe(50);
    expect(burst(20)).toBe(true);
    expect(burst(16)).toBe(true);
    expect(burst(21)).toBe(false);
    expect(burst(100)).toBe(false);
  });

  it('decides nothing before ten events, and a pause starts the count again', () => {
    expect(burst(10, TRACKPAD_WINDOW - 1)).toBe(false);
    const d = createTrackpadDetector();
    for (let i = 0; i < 12; i += 1) d.note(i * 10);
    expect(d.trackpad).toBe(true);
    d.note(12 * 10 + TRACKPAD_GAP_MS + 1);
    expect(d.trackpad).toBe(false);
  });

  it('looks across the last ten events only: a slow start does not hold a fast stream back', () => {
    const d = createTrackpadDetector();
    for (let i = 0; i < 4; i += 1) d.note(i * 200);
    let t = 600;
    let last = false;
    for (let i = 0; i < 14; i += 1) {
      t += 10;
      last = d.note(t);
    }
    expect(last).toBe(true);
  });
});

// ── Exclusions ──────────────────────────────────────────────────────────────────────────────────────────────────────

describe('what a glide leaves to the browser', () => {
  it('finds a scrollable ancestor below the document, and only a real one', () => {
    const code = node({ overflowY: 'auto', scrollHeight: 400, clientHeight: 100 }, body);
    const inCode = node({}, code);
    expect(nestedScroller(inCode, view as never)).toBe(code);
    // overflow with nothing to scroll is not a scroller.
    const idle = node({ overflowY: 'auto', scrollHeight: 100, clientHeight: 100 }, body);
    expect(nestedScroller(node({}, idle), view as never)).toBeNull();
    // `overflow: scroll` and `overlay` count; `hidden` does not.
    for (const overflowY of ['scroll', 'overlay']) {
      const s = node({ overflowY, scrollHeight: 400 }, body);
      expect(nestedScroller(node({}, s), view as never)).toBe(s);
    }
    const hidden = node({ overflowY: 'hidden', scrollHeight: 400 }, body);
    expect(nestedScroller(node({}, hidden), view as never)).toBeNull();
    // The document's own scroller is the page's: the walk stops at the body.
    const html = node({ tagName: 'HTML', overflowY: 'auto', scrollHeight: 9000 });
    expect(
      nestedScroller(node({}, node({ tagName: 'BODY', overflowY: 'auto', scrollHeight: 9000 }, html)), view as never),
    ).toBeNull();
  });

  it('treats a target that is not an element (a synthetic event on the document) as nothing to scroll', () => {
    const throwing = {
      getComputedStyle: () => {
        throw new TypeError('not an element');
      },
    };
    expect(nestedScroller(node({ tagName: undefined as never }, null), throwing as never)).toBeNull();
  });

  it('leaves dialogs and menus alone', () => {
    const dialog = node({ overlay: true }, body);
    expect(wheelBelongsElsewhere(node({}, dialog), view as never)).toBe(true);
    expect(wheelBelongsElsewhere(node({}, body), view as never)).toBe(false);
  });

  it('takes a plain wheel and gives every other back', () => {
    const f = fake();
    const g = createGlide(f.env);
    for (const mod of ['ctrlKey', 'metaKey', 'altKey', 'shiftKey'] as const) {
      expect(g.wheel(wheel({ [mod]: true })), mod).toBe(false);
    }
    // Horizontal, nothing to scroll, already handled.
    expect(g.wheel(wheel({ deltaX: 300, deltaY: 100 }))).toBe(false);
    expect(g.wheel(wheel({ deltaY: 0 }))).toBe(false);
    expect(g.wheel(wheel({ defaultPrevented: true }))).toBe(false);
    // A nested scroller and a dialog.
    const code = node({ overflowY: 'auto', scrollHeight: 400 }, body);
    expect(g.wheel(wheel({ target: node({}, code) }))).toBe(false);
    expect(g.wheel(wheel({ target: node({ overlay: true }, body) }))).toBe(false);
    expect(g.gliding).toBe(false);
    expect(f.requests).toBe(0);
    expect(g.wheel(wheel())).toBe(true);
    expect(g.gliding).toBe(true);
  });

  it('does nothing with a coarse pointer, an inactive flyover or a locked page', () => {
    for (const [key, value] of [
      ['fine', false],
      ['active', false],
      ['locked', true],
    ] as const) {
      const f = fake();
      f.state[key] = value;
      const g = createGlide(f.env);
      expect(g.wheel(wheel()), key).toBe(false);
      expect(g.toTop(), key).toBe(false);
      expect(f.requests).toBe(0);
    }
  });

  it('leaves the browser its overscroll at the top going up and at the end going down', () => {
    const f = fake();
    f.state.y = 0;
    expect(createGlide(f.env).wheel(wheel({ deltaY: -100 }))).toBe(false);
    f.state.y = f.state.max;
    expect(createGlide(f.env).wheel(wheel({ deltaY: 100 }))).toBe(false);
  });
});

// ── The glide itself ────────────────────────────────────────────────────────────────────────────────────────────────

describe('a wheel glide', () => {
  it('eases from where it is to one notch further in 0.75 s and then asks for nothing', () => {
    const f = fake();
    const g = createGlide(f.env);
    g.wheel(wheel());
    expect(g.target).toBe(600);
    // The first frame is at the start: the curve's first sliver.
    expect(g.step(1000, 500)).toBe(true);
    expect(f.writes[0]).toBeCloseTo(500 + 100 * 0.001, 3);
    // Part way: the curve's value.
    g.step(1000 + 75, f.state.y);
    expect(f.writes[1]).toBeCloseTo(500 + 100 * wheelCurve(0.1), 3);
    // Past the end: it writes the target once, and a frame later nothing is wanted.
    expect(g.step(1000 + 750, f.state.y)).toBe(false);
    expect(f.writes.at(-1)).toBe(600);
    expect(g.gliding).toBe(false);
    expect(g.step(1000 + 800, 600)).toBe(false);
    expect(f.writes.length).toBe(3);
  });

  it('adds notches to the target, so a spin carries further, and a reversal comes back', () => {
    const f = fake();
    const g = createGlide(f.env);
    g.wheel(wheel());
    f.state.now = 1100;
    g.wheel(wheel());
    f.state.now = 1200;
    g.wheel(wheel());
    expect(g.target).toBe(800);
    f.state.now = 1250;
    g.wheel(wheel({ deltaY: -100 }));
    expect(g.target).toBe(700);
  });

  it('clamps the target to the document', () => {
    const f = fake();
    f.state.y = 4950;
    const g = createGlide(f.env);
    g.wheel(wheel({ deltaY: 400 }));
    expect(g.target).toBe(5000);
    const t = fake();
    t.state.y = 30;
    const up = createGlide(t.env);
    up.wheel(wheel({ deltaY: -400 }));
    expect(up.target).toBe(0);
  });

  it('keeps up with a fast stream of notches (a free-spinning wheel): it glides in 0.1 s', () => {
    const f = fake();
    const g = createGlide(f.env);
    for (let i = 0; i < 12; i += 1) {
      f.state.now = 1000 + i * 16;
      g.wheel(wheel({ deltaY: 6 }));
    }
    expect(g.trackpad).toBe(true);
    const now = f.state.now;
    expect(g.step(now + 100, f.state.y)).toBe(false);
    expect(f.writes.at(-1)).toBeCloseTo(500 + 12 * 6, 6);
  });

  it('retargets from the glide, not the page: no jump when a notch arrives mid-glide', () => {
    const f = fake();
    const g = createGlide(f.env);
    g.wheel(wheel());
    g.step(1000, 500);
    g.step(1100, f.state.y);
    const here = f.state.y;
    f.state.now = 1100;
    g.wheel(wheel());
    g.step(1100, here);
    expect(f.writes.at(-1)).toBeCloseTo(here + (700 - here) * 0.001, 2);
  });

  it('positions a run by its curve', () => {
    const run = { from: 0, to: 1000, start: 0, dur: 1.2, curve: 'anchor' as const };
    expect(positionAt(run, 600)).toBeCloseTo(500, 6);
    expect(positionAt(run, 5000)).toBe(1000);
    expect(positionAt({ ...run, curve: 'wheel' }, 120)).toBeCloseTo(1000 * wheelCurve(0.1), 6);
  });
});

// ── Stop conditions ─────────────────────────────────────────────────────────────────────────────────────────────────

describe('a glide ends the moment the reader does anything else', () => {
  it('stops where it stands', () => {
    const f = fake();
    const g = createGlide(f.env);
    g.wheel(wheel());
    g.step(1000, 500);
    g.stop();
    expect(g.gliding).toBe(false);
    const n = f.writes.length;
    expect(g.step(1100, f.state.y)).toBe(false);
    expect(f.writes.length).toBe(n);
  });

  it('stops when the flyover stops being active (a dialog, the globe, a hidden tab) or the page is locked', () => {
    for (const key of ['active', 'locked'] as const) {
      const f = fake();
      const g = createGlide(f.env);
      g.wheel(wheel());
      g.step(1000, 500);
      f.state[key] = key === 'locked';
      const n = f.writes.length;
      expect(g.step(1100, f.state.y)).toBe(false);
      expect(g.gliding).toBe(false);
      expect(f.writes.length).toBe(n);
    }
  });

  it('stops when something else scrolled the page, and not for a write past the end', () => {
    expect(externalScroll(1000, 1000, 5000)).toBe(false);
    expect(externalScroll(1000 + EXTERNAL_PX, 1000, 5000)).toBe(false);
    expect(externalScroll(1000 + EXTERNAL_PX + 1, 1000, 5000)).toBe(true);
    expect(externalScroll(5000, 5200, 5000)).toBe(false);
    expect(externalScroll(4000, 5200, 5000)).toBe(true);
    const f = fake();
    const g = createGlide(f.env);
    g.wheel(wheel());
    g.step(1000, 500);
    g.step(1075, f.state.y);
    const n = f.writes.length;
    // A touch drag, the scrollbar or scrollIntoView moved the page by 300 px between frames.
    expect(g.step(1150, f.state.y + 300)).toBe(false);
    expect(g.gliding).toBe(false);
    expect(f.writes.length).toBe(n);
  });
});

// ── Native inputs are never taken ───────────────────────────────────────────────────────────────────────────────────

describe('native scrolling stays native', () => {
  it('takes no keyboard, scrollbar, touch, find or programmatic scroll: none reaches the controller, none writes', () => {
    // Those inputs fire no `wheel` event; the controller has no entry for them, and an idle glide never writes.
    const f = fake();
    const g = createGlide(f.env);
    expect(g.step(2000, 500)).toBe(false);
    expect(g.step(3000, 1500)).toBe(false);
    expect(f.writes).toEqual([]);
    expect(f.requests).toBe(0);
  });
});

// ── The top ──────────────────────────────────────────────────────────────────────────────────────────

describe('the top', () => {
  it('glides to the top for clamp(scrollY / 8000, 1.2, 3) seconds, easing in and out', () => {
    const f = fake();
    f.state.y = 16000;
    f.state.max = 20000;
    const g = createGlide(f.env);
    expect(g.toTop()).toBe(true);
    g.step(1000, 16000);
    g.step(1000 + 1000, f.state.y);
    expect(f.writes.at(-1)).toBeCloseTo(16000 * (1 - anchorCurve(0.5)), 3);
    expect(g.step(1000 + 2000, f.state.y)).toBe(false);
    expect(f.writes.at(-1)).toBe(0);
    // Already at the top: nothing to do, the native path answers.
    f.state.y = 0;
    expect(createGlide(f.env).toTop()).toBe(false);
  });
});

// ── Only notches glide ──────────────────────────────────────────────────────────────────────────────────────────────

describe('a trackpad is native', () => {
  it('tells a notch from a pixel-precise event', () => {
    // Firefox: lines and pages are a wheel's.
    expect(isNotch(1, 3, undefined)).toBe(true);
    expect(isNotch(2, 1, undefined)).toBe(true);
    // Chromium and WebKit: whole ticks of 120 are a notch...
    expect(isNotch(0, 100, -120)).toBe(true);
    expect(isNotch(0, -200, 240)).toBe(true);
    // ...a trackpad reports −3 × deltaY (even when that is a whole tick), a synthetic or unknown event nothing.
    expect(isNotch(0, 4, -12)).toBe(false);
    expect(isNotch(0, 40, -120)).toBe(false);
    expect(isNotch(0, 8, 0)).toBe(false);
    expect(isNotch(0, 8, undefined)).toBe(false);
    expect(isNotch(0, 8, Number.NaN)).toBe(false);
  });

  it('leaves every event of a trackpad gesture to the browser, and takes notches again after a pause', () => {
    const f = fake();
    const g = createGlide(f.env);
    f.state.now = 1000;
    expect(g.wheel(wheel({ deltaY: 4, wheelDeltaY: -12 }))).toBe(false);
    expect(g.precise).toBe(true);
    // Inside the same gesture an event that looks like a notch (momentum can report a whole tick) stays native.
    f.state.now = 1016;
    expect(g.wheel(wheel({ deltaY: 100, wheelDeltaY: -120 }))).toBe(false);
    expect(f.requests).toBe(0);
    expect(f.writes).toEqual([]);
    // A pause ends the gesture: a notch glides.
    f.state.now = 1016 + TRACKPAD_GAP_MS + 1;
    expect(g.wheel(wheel())).toBe(true);
    expect(g.precise).toBe(false);
  });

  it('ends a glide where it stands when a trackpad takes over (no jump, no doubled delta)', () => {
    const f = fake();
    const g = createGlide(f.env);
    f.state.now = 1000;
    expect(g.wheel(wheel())).toBe(true);
    g.step(1100, f.state.y);
    const at = f.writes.at(-1);
    f.state.now = 1120;
    expect(g.wheel(wheel({ deltaY: 3, wheelDeltaY: -9 }))).toBe(false);
    expect(g.gliding).toBe(false);
    expect(g.step(1140, f.state.y)).toBe(false);
    expect(f.writes.at(-1)).toBe(at);
  });

  it('reads the mode before any delta (Firefox reports lines only to a page that asks for the mode first)', () => {
    const f = fake();
    const g = createGlide(f.env);
    const read: string[] = [];
    const e = wheel({ deltaMode: 1, deltaY: 3, wheelDeltaY: undefined });
    const spy = new Proxy(e, {
      get(target, key: string) {
        read.push(key);
        return target[key as keyof WheelLike];
      },
    });
    expect(g.wheel(spy)).toBe(true);
    const first = read.findIndex((k) => k === 'deltaMode' || k === 'deltaX' || k === 'deltaY');
    expect(read[first]).toBe('deltaMode');
    // Three lines of 40 px.
    expect(g.target).toBe(500 + 120);
  });
});

// ── 15's click-to-scroll ────────────────────────────────────────────────────────────────────────────────────────────

describe('glide.to (the share 15 reads)', () => {
  it('glides to a document y with the in-page curve while enabled, and answers false otherwise', () => {
    const f = fake();
    const g = createGlide(f.env);
    expect(g.enabled).toBe(true);
    f.state.now = 1000;
    expect(g.to(2500)).toBe(true);
    g.step(1000 + 600, f.state.y);
    expect(f.writes.at(-1)).toBeCloseTo(500 + 2000 * anchorCurve(0.5), 3);
    expect(g.step(1000 + 1200, f.state.y)).toBe(false);
    expect(f.writes.at(-1)).toBe(2500);
    // Where it already is, past the end, or not enabled: nothing.
    expect(g.to(2500)).toBe(false);
    f.state.active = false;
    expect(g.enabled).toBe(false);
    expect(g.to(100)).toBe(false);
  });
});

// ── The page wiring ─────────────────────────────────────────────────────────────────────────────────────────────────

describe('attachGlide', () => {
  type L = (e: unknown) => void;
  function page(fine = true, state: 'active' | 'paused' = 'active') {
    const listeners = new Map<string, Array<{ fn: L; opts: unknown }>>();
    const docListeners = new Map<string, L[]>();
    const writes: Array<{ top: number; behavior: string | undefined }> = [];
    const win = {
      innerHeight: 800,
      scrollX: 0,
      scrollY: 500,
      performance: { now: () => 1000 },
      matchMedia: () => ({ matches: fine }),
      scrollTo: (o: { top: number; behavior?: string }) => {
        writes.push({ top: o.top, behavior: o.behavior });
        win.scrollY = o.top;
      },
      addEventListener: (t: string, fn: L, opts: unknown) => {
        listeners.set(t, [...(listeners.get(t) ?? []), { fn, opts }]);
      },
      removeEventListener: (t: string, fn: L) => {
        listeners.set(
          t,
          (listeners.get(t) ?? []).filter((l) => l.fn !== fn),
        );
      },
      getComputedStyle: () => ({ overflowY: 'visible', scrollMarginTop: '0px', scrollPaddingTop: '0px' }),
    };
    const doc = {
      documentElement: { scrollHeight: 6000 },
      body: { hasAttribute: () => false },
      getElementById: () => null,
      getElementsByName: () => [],
      addEventListener: (t: string, fn: L) => {
        docListeners.set(t, [...(docListeners.get(t) ?? []), fn]);
      },
      removeEventListener: (t: string, fn: L) => {
        docListeners.set(
          t,
          (docListeners.get(t) ?? []).filter((x) => x !== fn),
        );
      },
    };
    let st: string = state;
    const stateFns: Array<() => void> = [];
    const requests: number[] = [];
    const handle = attachGlide({
      win: win as never,
      doc: doc as never,
      request: () => requests.push(1),
      state: () => st as never,
      onState: (fn) => {
        stateFns.push(fn);
        return () => stateFns.splice(stateFns.indexOf(fn), 1);
      },
    });
    const count = (): number =>
      [...listeners.values()].reduce((a, l) => a + l.length, 0) +
      [...docListeners.values()].reduce((a, l) => a + l.length, 0);
    return {
      win,
      listeners,
      docListeners,
      writes,
      handle,
      requests,
      count,
      setState: (s: string) => ((st = s), stateFns.forEach((f) => f())),
    };
  }
  const wheelEvent = (over: Record<string, unknown> = {}) => ({
    ...wheel(),
    preventDefault: vi.fn(),
    ...over,
  });

  it('attaches a non-passive wheel listener and removes everything on detach', () => {
    const p = page();
    const wheelL = p.listeners.get('wheel') ?? [];
    expect(wheelL).toHaveLength(1);
    expect(wheelL[0]?.opts).toMatchObject({ passive: false });
    expect(p.count()).toBeGreaterThan(1);
    p.handle.detach();
    expect(p.count()).toBe(0);
  });

  it('prevents the default only for a wheel it took, and writes instantly (the page smooth-scrolls by default)', () => {
    const p = page();
    const take = wheelEvent();
    p.listeners.get('wheel')?.[0]?.fn(take);
    expect(take.preventDefault).toHaveBeenCalledTimes(1);
    expect(p.requests.length).toBeGreaterThan(0);
    expect(p.handle.frame(1000, 500)).toBe(true);
    expect(p.writes[0]?.behavior).toBe('instant');
    const zoom = wheelEvent({ ctrlKey: true });
    p.listeners.get('wheel')?.[0]?.fn(zoom);
    expect(zoom.preventDefault).not.toHaveBeenCalled();
    p.handle.detach();
  });

  it('does nothing on a coarse pointer', () => {
    const p = page(false);
    const e = wheelEvent();
    p.listeners.get('wheel')?.[0]?.fn(e);
    expect(e.preventDefault).not.toHaveBeenCalled();
    p.handle.detach();
  });

  it('stops on a press, a key, a touch, a focus change and when the flyover pauses', () => {
    for (const how of ['pointerdown', 'keydown', 'touchstart', 'focusin', 'state'] as const) {
      const p = page();
      p.listeners.get('wheel')?.[0]?.fn(wheelEvent());
      expect(p.handle.glide.gliding, how).toBe(true);
      if (how === 'focusin') for (const fn of p.docListeners.get('focusin') ?? []) fn({});
      else if (how === 'state') p.setState('paused');
      else for (const l of p.listeners.get(how) ?? []) l.fn({});
      expect(p.handle.glide.gliding, how).toBe(false);
      p.handle.detach();
    }
  });

  it('holds the non-passive wheel listener only while active on a fine pointer', () => {
    const wheelCount = (p: ReturnType<typeof page>): number => p.listeners.get('wheel')?.length ?? 0;
    const paused = page(true, 'paused');
    expect(wheelCount(paused)).toBe(0);
    paused.setState('active');
    expect(wheelCount(paused)).toBe(1);
    expect(paused.listeners.get('wheel')?.[0]?.opts).toMatchObject({ passive: false });
    paused.setState('leaving');
    expect(wheelCount(paused)).toBe(0);
    paused.handle.detach();
    const coarse = page(false, 'active');
    expect(wheelCount(coarse)).toBe(0);
    coarse.handle.detach();
  });

  it('does not glide while the flyover is not active', () => {
    const p = page(true, 'paused');
    const e = wheelEvent();
    p.listeners.get('wheel')?.[0]?.fn(e);
    expect(e.preventDefault).not.toHaveBeenCalled();
    p.handle.detach();
  });

  it('leaves in-page hash links to the browser: no click listener at all', () => {
    const p = page();
    expect(p.docListeners.get('click') ?? []).toHaveLength(0);
    expect(p.listeners.get('click') ?? []).toHaveLength(0);
    p.handle.detach();
  });

  it('takes "Back to top" by cancelling its event while active, and not after detach', () => {
    const p = page();
    const top = p.listeners.get(SCROLL_TOP_EVENT)?.[0];
    expect(top).toBeDefined();
    const e = { preventDefault: vi.fn() };
    top?.fn(e);
    expect(e.preventDefault).toHaveBeenCalled();
    expect(p.handle.glide.gliding).toBe(true);
    p.handle.detach();
    expect(p.listeners.get(SCROLL_TOP_EVENT) ?? []).toHaveLength(0);
    // Paused: the event is left alone and the page scrolls natively.
    const q = page(true, 'paused');
    const e2 = { preventDefault: vi.fn() };
    q.listeners.get(SCROLL_TOP_EVENT)?.[0]?.fn(e2);
    expect(e2.preventDefault).not.toHaveBeenCalled();
    q.handle.detach();
  });

  it('names the same event back-to-top.tsx raises (lib never imports components, so the literal is held here)', () => {
    const src = readFileSync(join(process.cwd(), 'components/ui/back-to-top.tsx'), 'utf8');
    expect(src).toContain(`export const SCROLL_TOP_EVENT = '${SCROLL_TOP_EVENT}';`);
    expect(src).toMatch(/dispatchEvent\(new Event\(SCROLL_TOP_EVENT, \{ cancelable: true \}\)\)/);
  });
});
