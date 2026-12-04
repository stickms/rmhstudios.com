/**
 * The transition's pure logic (feature 04): linear progress, the curves at the reference's sample points, the two layer
 * fades, reversal from mid-progress (no jump), the mid-scroll wait, and the Web Animations fader.
 */
import { describe, expect, it } from 'vitest';
import { FADE_IN_MS, FADE_OUT_MS, RISE_FROM, TRANSITION_MS } from '../constants';
import { easeInOutCubic, easeOutCubic, fade, rise } from '../curves';
import { flatGeometry } from '../geometry';
import {
  FADE_IN_CURVE,
  FADE_OUT_CURVE,
  SCROLL_QUIET_MS,
  SCROLL_WAIT_MAX_MS,
  createLayerFader,
  createTransition,
  cubicBezier,
  fadeSegment,
  layerOpacity,
  segOpacity,
  transitionCamera,
  type FadeSeg,
  type Fader,
  type TransitionHost,
} from '../transition';
import type { Viewport } from '../types';

const VP: Viewport = { w: 1280, h: 800, dpr: 1, scrollY: 0, coarse: false, rtl: false, phone: false };
const SAMPLES = [0.11, 0.31, 0.5, 0.7, 0.91] as const;

interface Rec {
  played: Array<{ seg: FadeSeg; delayMs: number; durationMs: number; paused: boolean }>;
  started: number;
  held: Array<{ seg: FadeSeg | null; t: number }>;
  cleared: number;
  requests: number;
}

function host(): { h: TransitionHost; rec: Rec; clock: { now: number; scroll: number } } {
  const rec: Rec = { played: [], started: 0, held: [], cleared: 0, requests: 0 };
  const clock = { now: 0, scroll: Number.NEGATIVE_INFINITY };
  const fader: Fader = {
    play: (seg, delayMs, durationMs, paused) => void rec.played.push({ seg, delayMs, durationMs, paused }),
    start: () => void (rec.started += 1),
    hold: (seg, t) => void rec.held.push({ seg, t }),
    clear: () => void (rec.cleared += 1),
  };
  return {
    rec,
    clock,
    h: { now: () => clock.now, request: () => void (rec.requests += 1), lastScroll: () => clock.scroll, fader },
  };
}

describe('timings', () => {
  it("are the reference's: 800 ms, 240 ms in, 320 ms out, nothing rises before 35 %", () => {
    expect(TRANSITION_MS).toBe(800);
    expect(FADE_IN_MS).toBe(240);
    expect(FADE_OUT_MS).toBe(320);
    expect(RISE_FROM * TRANSITION_MS).toBe(280);
    expect(FADE_IN_CURVE).toEqual([0.33, 1, 0.68, 1]);
    expect(FADE_OUT_CURVE).toEqual([0.65, 0, 0.35, 1]);
  });
});

describe('the camera at the reference sample points (analysis 2.4)', () => {
  it('feeds easeInOutCubic to the pose and rise / fade of the linear progress', () => {
    for (const t of SAMPLES) {
      const cam = transitionCamera(flatGeometry, VP, t);
      expect(cam.progress).toBeCloseTo(easeInOutCubic(t), 12);
      expect(cam.rise).toBeCloseTo(rise(t), 12);
      expect(cam.fade).toBeCloseTo(fade(t), 12);
    }
  });

  it('has the known values at the five stills', () => {
    const progress = SAMPLES.map((t) => transitionCamera(flatGeometry, VP, t).progress);
    expect(progress[0]).toBeCloseTo(4 * 0.11 ** 3, 12);
    expect(progress[1]).toBeCloseTo(4 * 0.31 ** 3, 12);
    expect(progress[2]).toBeCloseTo(0.5, 12);
    expect(progress[3]).toBeCloseTo(1 - (-2 * 0.7 + 2) ** 3 / 2, 12);
    expect(progress[4]).toBeCloseTo(1 - (-2 * 0.91 + 2) ** 3 / 2, 12);
    // Nothing rises at 0.11 or 0.31 (before 0.35); it is rising at 0.5, 0.7 and 0.91.
    const rises = SAMPLES.map((t) => transitionCamera(flatGeometry, VP, t).rise);
    expect(rises[0]).toBe(0);
    expect(rises[1]).toBe(0);
    expect(rises[2]).toBeCloseTo(easeOutCubic((0.5 - 0.35) / 0.65), 12);
    expect(rises[2]).toBeGreaterThan(0);
    expect(rises[3]).toBeGreaterThan(rises[2] ?? 1);
    expect(rises[4]).toBeGreaterThan(rises[3] ?? 1);
    // The chrome hand-over is done in the first third.
    const fades = SAMPLES.map((t) => transitionCamera(flatGeometry, VP, t).fade);
    expect(fades[0]).toBeCloseTo(0.33, 2);
    expect(fades[1]).toBeCloseTo(0.93, 12);
    expect(fades.slice(2)).toEqual([1, 1, 1]);
  });

  it('is the flat page at 0 and the settled flyover at 1', () => {
    expect(transitionCamera(flatGeometry, VP, 0)).toMatchObject({ progress: 0, rise: 0, fade: 0 });
    expect(transitionCamera(flatGeometry, VP, 1)).toMatchObject({ progress: 1, rise: 1, fade: 1 });
  });
});

describe('cubicBezier', () => {
  it('is 0 at 0 and 1 at 1, monotonic for the two fades', () => {
    for (const c of [FADE_IN_CURVE, FADE_OUT_CURVE]) {
      expect(cubicBezier(c, 0)).toBe(0);
      expect(cubicBezier(c, 1)).toBe(1);
      let last = 0;
      for (let x = 0.01; x <= 1; x += 0.01) {
        const y = cubicBezier(c, x);
        expect(y).toBeGreaterThanOrEqual(last - 1e-9);
        last = y;
      }
    }
  });

  it('matches known CSS values: linear (0,0,1,1) is identity; ease-out (.33,1,.68,1) leads, (.65,0,.35,1) is symmetric', () => {
    expect(cubicBezier([0, 0, 1, 1], 0.37)).toBeCloseTo(0.37, 5);
    expect(cubicBezier(FADE_IN_CURVE, 0.25)).toBeGreaterThan(0.5);
    expect(cubicBezier(FADE_OUT_CURVE, 0.5)).toBeCloseTo(0.5, 5);
    expect(cubicBezier(FADE_OUT_CURVE, 0.2)).toBeLessThan(0.2);
  });
});

describe('the layer fades', () => {
  it('fade in over the first 240 ms of the lift, out over the last 320 ms of the set-down', () => {
    expect(layerOpacity(0, 'lift')).toBe(0);
    expect(layerOpacity(FADE_IN_MS / TRANSITION_MS, 'lift')).toBe(1);
    expect(layerOpacity(1, 'lift')).toBe(1);
    expect(layerOpacity(0.15, 'lift')).toBeGreaterThan(0.5);
    expect(layerOpacity(1, 'down')).toBe(1);
    expect(layerOpacity(FADE_OUT_MS / TRANSITION_MS, 'down')).toBe(1);
    expect(layerOpacity(0.2, 'down')).toBeCloseTo(0.5, 5);
    expect(layerOpacity(0, 'down')).toBe(0);
  });

  it('a lift fade is monotonic up and a set-down fade monotonic down', () => {
    let last = 0;
    for (let t = 0; t <= 1; t += 0.01) {
      const o = layerOpacity(t, 'lift');
      expect(o).toBeGreaterThanOrEqual(last - 1e-9);
      last = o;
    }
    last = 0;
    for (let t = 0; t <= 1; t += 0.01) {
      const o = layerOpacity(t, 'down');
      expect(o).toBeGreaterThanOrEqual(last - 1e-9);
      last = o;
    }
  });

  it('reversed mid-way, the new ramp starts at the current opacity (no jump) and ends on target', () => {
    // Lifting at t = 0.1 (opacity partial), reversed to a set-down.
    const cur = layerOpacity(0.1, 'lift');
    expect(cur).toBeGreaterThan(0);
    expect(cur).toBeLessThan(1);
    const down = fadeSegment('down', 0.1, cur);
    expect(segOpacity(down, 0.1)).toBeCloseTo(cur, 9);
    expect(segOpacity(down, 0)).toBe(0);
    let last = cur;
    for (let t = 0.1; t >= 0; t -= 0.005) {
      const o = segOpacity(down, t);
      expect(o).toBeLessThanOrEqual(last + 1e-9);
      last = o;
    }
    // Set down to t = 0.2 (half faded), reversed to a lift: climbs back from there to 1.
    const half = layerOpacity(0.2, 'down');
    const up = fadeSegment('lift', 0.2, half);
    expect(segOpacity(up, 0.2)).toBeCloseTo(half, 9);
    expect(segOpacity(up, 1)).toBe(1);
    expect(fadeSegment('lift', 0.2, 1)).toBeNull();
  });
});

describe('the controller', () => {
  it('lifts on an 800 ms linear clock from its first frame and finishes at 1', () => {
    const { h, rec, clock } = host();
    const tr = createTransition(h);
    tr.playLift();
    expect(tr.phase()).toBe('lift');
    expect(rec.played).toHaveLength(1);
    expect(rec.played[0]).toMatchObject({ delayMs: 0, durationMs: FADE_IN_MS, paused: true });
    clock.now = 1000;
    expect(tr.step(1000)).toEqual({ active: true, done: null });
    expect(rec.started).toBe(1);
    expect(tr.t(1000)).toBe(0);
    for (const ms of [88, 248, 400, 560, 728]) expect(tr.t(1000 + ms)).toBeCloseTo(ms / 800, 12);
    expect(tr.step(1000 + 799)).toEqual({ active: true, done: null });
    expect(tr.step(1000 + 800)).toEqual({ active: false, done: 'lift' });
    expect(tr.phase()).toBe('idle');
    expect(tr.t()).toBe(1);
    expect(rec.cleared).toBeGreaterThan(0); // the layers return to their own opacity
  });

  it('the first frame is t = 0 however late it arrives (the clock starts when the page does)', () => {
    const { h } = host();
    const tr = createTransition(h);
    tr.playLift();
    tr.step(5000);
    expect(tr.t(5000)).toBe(0);
  });

  it('sets down from 1 to 0, holding the fade until the last 320 ms', () => {
    const { h, rec } = host();
    const tr = createTransition(h);
    tr.playSetDown();
    expect(tr.phase()).toBe('down');
    expect(tr.dir()).toBe(-1);
    expect(rec.played[0]).toMatchObject({ durationMs: FADE_OUT_MS, delayMs: TRANSITION_MS - FADE_OUT_MS });
    tr.step(0);
    expect(tr.t(400)).toBeCloseTo(0.5, 12);
    expect(tr.step(799).done).toBeNull();
    expect(tr.step(800)).toEqual({ active: false, done: 'down' });
    expect(tr.phase()).toBe('idle');
  });

  it('reverses a lift mid-way from the current progress and opacity, never from 0', () => {
    const { h, rec, clock } = host();
    const tr = createTransition(h);
    tr.playLift();
    clock.now = 0;
    tr.step(0);
    clock.now = 320; // t = 0.4
    tr.reverse();
    expect(tr.phase()).toBe('down');
    expect(tr.dir()).toBe(-1);
    expect(tr.t(320)).toBeCloseTo(0.4, 12);
    expect(tr.t(420)).toBeCloseTo(0.275, 12);
    expect(rec.played[rec.played.length - 1]).toMatchObject({ paused: false });
    expect(tr.step(320 + 319).done).toBeNull();
    expect(tr.step(320 + 320)).toEqual({ active: false, done: 'down' });
  });

  it('reverses a set-down mid-way back into a lift', () => {
    const { h, clock } = host();
    const tr = createTransition(h);
    tr.playSetDown();
    clock.now = 0;
    tr.step(0);
    clock.now = 240; // t = 0.7
    tr.reverse();
    expect(tr.phase()).toBe('lift');
    expect(tr.dir()).toBe(1);
    expect(tr.t(240)).toBeCloseTo(0.7, 12);
    expect(tr.t(400)).toBeCloseTo(0.9, 12);
    expect(tr.step(240 + 240)).toEqual({ active: false, done: 'lift' });
  });

  it('reversing twice is stable', () => {
    const { h, clock } = host();
    const tr = createTransition(h);
    tr.playLift();
    tr.step(0);
    clock.now = 200;
    tr.reverse();
    clock.now = 300;
    tr.reverse();
    expect(tr.phase()).toBe('lift');
    expect(tr.t(300)).toBeCloseTo(0.25 - 0.125, 12);
  });

  it('playSetDown on a lift in flight is a reversal', () => {
    const { h, clock } = host();
    const tr = createTransition(h);
    tr.playLift();
    tr.step(0);
    clock.now = 400;
    tr.playSetDown();
    expect(tr.phase()).toBe('down');
    expect(tr.t(400)).toBeCloseTo(0.5, 12);
  });

  it('asks the scheduler for frames and never draws on its own', () => {
    const { h, rec } = host();
    const tr = createTransition(h);
    tr.playLift();
    tr.reverse();
    expect(rec.requests).toBeGreaterThanOrEqual(2);
  });

  describe('the page-load wait for a moving scroll', () => {
    it('holds at 0 while the last scroll is under SCROLL_QUIET_MS old', () => {
      const { h, clock, rec } = host();
      const tr = createTransition(h);
      clock.now = 100;
      tr.playLift({ waitForScroll: true });
      expect(tr.phase()).toBe('wait');
      clock.scroll = 90;
      expect(tr.step(100)).toEqual({ active: true, done: null });
      expect(tr.step(90 + SCROLL_QUIET_MS - 1)).toEqual({ active: true, done: null });
      expect(tr.t(240)).toBe(0);
      expect(rec.started).toBe(0);
      expect(tr.phase()).toBe('wait');
      tr.step(90 + SCROLL_QUIET_MS);
      expect(tr.phase()).toBe('lift');
      expect(rec.started).toBe(1);
      expect(tr.t(90 + SCROLL_QUIET_MS)).toBe(0);
      expect(tr.t(90 + SCROLL_QUIET_MS + 400)).toBeCloseTo(0.5, 12);
    });

    it('keeps waiting while the scroll keeps moving, then goes after SCROLL_WAIT_MAX_MS regardless', () => {
      const { h, clock } = host();
      const tr = createTransition(h);
      clock.now = 0;
      tr.playLift({ waitForScroll: true });
      for (let t = 0; t < SCROLL_WAIT_MAX_MS; t += 16) {
        clock.scroll = t;
        tr.step(t);
        expect(tr.phase()).toBe('wait');
      }
      clock.scroll = SCROLL_WAIT_MAX_MS;
      tr.step(SCROLL_WAIT_MAX_MS);
      expect(tr.phase()).toBe('lift');
    });

    it('goes at once with no recent scroll, and the switch itself never waits', () => {
      const { h, clock } = host();
      const tr = createTransition(h);
      clock.now = 500;
      tr.playLift({ waitForScroll: true });
      tr.step(500);
      expect(tr.phase()).toBe('lift');
      const other = createTransition(host().h);
      other.playLift();
      expect(other.phase()).toBe('lift');
    });

    it('a set-down while waiting finishes at once (the page never moved)', () => {
      const { h, clock } = host();
      const tr = createTransition(h);
      tr.playLift({ waitForScroll: true });
      clock.scroll = 0;
      tr.playSetDown();
      expect(tr.phase()).toBe('down');
      expect(tr.step(0)).toMatchObject({ done: 'down' });
    });
  });

  describe('seek', () => {
    it('holds the lift at t and freezes the layer fade at that point', () => {
      const { h, rec } = host();
      const tr = createTransition(h);
      tr.seek(0.31);
      expect(tr.phase()).toBe('held');
      expect(tr.t()).toBe(0.31);
      expect(tr.step(1234)).toEqual({ active: false, done: null });
      expect(tr.camera(flatGeometry, VP).progress).toBeCloseTo(easeInOutCubic(0.31), 12);
      const held = rec.held[rec.held.length - 1];
      expect(held?.t).toBe(0.31);
      expect(segOpacity(held?.seg ?? null, 0.31)).toBeCloseTo(layerOpacity(0.31, 'lift'), 12);
    });

    it('holds a set-down frame, seeks 1 as the settled page, and null lifts on from the hold', () => {
      const { h, clock } = host();
      const tr = createTransition(h);
      tr.seek(0.12, 'down');
      expect(tr.dir()).toBe(-1);
      expect(tr.t()).toBe(0.12);
      tr.seek(1);
      expect(tr.phase()).toBe('idle');
      tr.seek(0.4);
      tr.seek(null);
      expect(tr.phase()).toBe('lift');
      clock.now = 0;
      tr.step(0);
      expect(tr.t(160)).toBeCloseTo(0.6, 12);
    });
  });
});

describe('the fader', () => {
  interface FakeAnim {
    keyframes: unknown;
    options: { duration: number; delay: number; easing: string; fill: string };
    paused: boolean;
    cancelled: boolean;
    currentTime: number;
    pause(): void;
    play(): void;
    cancel(): void;
  }
  function target(): { el: Element; anims: FakeAnim[] } {
    const anims: FakeAnim[] = [];
    const el = {
      animate(keyframes: unknown, options: FakeAnim['options']): FakeAnim {
        const a: FakeAnim = {
          keyframes,
          options,
          paused: false,
          cancelled: false,
          currentTime: 0,
          pause() {
            a.paused = true;
          },
          play() {
            a.paused = false;
          },
          cancel() {
            a.cancelled = true;
          },
        };
        anims.push(a);
        return a;
      },
    } as unknown as Element;
    return { el, anims };
  }

  it('animates opacity with the reference curve on every layer, paused until started, no @keyframes', () => {
    const a = target();
    const b = target();
    const fader = createLayerFader(() => [a.el, b.el]);
    const seg = fadeSegment('lift', 0, 0);
    if (!seg) throw new Error('no segment');
    fader.play(seg, 0, FADE_IN_MS, true);
    for (const t of [a, b]) {
      expect(t.anims).toHaveLength(1);
      expect(t.anims[0]?.keyframes).toEqual([{ opacity: 0 }, { opacity: 1 }]);
      expect(t.anims[0]?.options).toMatchObject({
        duration: FADE_IN_MS,
        easing: 'cubic-bezier(0.33,1,0.68,1)',
        fill: 'both',
      });
      expect(t.anims[0]?.paused).toBe(true);
    }
    fader.start();
    expect(a.anims[0]?.paused).toBe(false);
    fader.clear();
    expect(a.anims[0]?.cancelled).toBe(true);
  });

  it('delays the set-down fade and holds a seek at the right point in the ramp', () => {
    const a = target();
    const fader = createLayerFader(() => [a.el]);
    const down = fadeSegment('down', 1, 1);
    if (!down) throw new Error('no segment');
    fader.play(down, TRANSITION_MS - FADE_OUT_MS, FADE_OUT_MS, false);
    expect(a.anims[0]?.options).toMatchObject({ delay: 480, duration: 320, easing: 'cubic-bezier(0.65,0,0.35,1)' });
    fader.hold(down, 0.2);
    const held = a.anims[1];
    expect(held?.paused).toBe(true);
    expect(a.anims[0]?.cancelled).toBe(true);
    expect(held?.currentTime).toBeCloseTo(0.5 * FADE_OUT_MS, 9);
  });

  it('shows the layers unfaded where Element.animate does not exist', () => {
    const fader = createLayerFader(() => [{} as Element]);
    const seg = fadeSegment('lift', 0, 0);
    if (!seg) throw new Error('no segment');
    expect(() => {
      fader.play(seg, 0, 240, true);
      fader.start();
      fader.hold(seg, 0.1);
      fader.clear();
    }).not.toThrow();
  });
});
