/**
 * The engine's states through the lift and the set-down (feature 04; FR-4, FR-5, FR-6, FR-7): the sequence and the
 * announcements for each cause of entering and each cause of leaving, reversal, the route rules (M8), the page-load
 * wait for a moving scroll, and the `seek` debug hook. The engine runs on the synthetic DOM with the real transition.
 */
import { afterEach, describe, expect, it } from 'vitest';
import { emitFlyover, onFlyover } from '../bridge';
import { TRANSITION_MS } from '../constants';
import type { Eligibility } from '../eligibility';
import { startFlyover } from '../engine';
import { flatGeometry } from '../geometry';
import { ANNOUNCE_LINGER_MS } from '../layers';
import type { DrawingFamily, FlyoverHandle, FlyoverState, FrameContext } from '../types';
import { SCROLL_QUIET_MS, SCROLL_WAIT_MAX_MS } from '../transition';
import { createWorld, type FakeElement, type World } from './fake-dom';

let open: FlyoverHandle | null = null;
afterEach(() => {
  open?.stop();
  open = null;
});

interface Setup {
  w: World;
  handle: FlyoverHandle;
  states: FlyoverState[];
  surface: FakeElement;
  tail: FakeElement;
  cams: Array<{ progress: number; rise: number; fade: number }>;
  setResult(r: Eligibility): void;
  original: string;
}

function setup(opts: { resolve?: Eligibility; search?: string } = {}): Setup {
  const w = createWorld();
  const { column, tail } = w.shell();
  column.rect = { x: 260, y: 0, w: 640, h: 1500 };
  const rows = Array.from({ length: 5 }, (_, i) =>
    w.el('article', { class: 'spine-item' }, { x: 260, y: i * 300, w: 640, h: 280 }, [`row ${i}`]),
  );
  const surface = w.el(
    'div',
    { 'data-flyover-surface': 'feed', class: 'spine' },
    { x: 260, y: 0, w: 640, h: 1500 },
    rows,
  );
  column.append(surface);
  w.fakeWin.location.search = opts.search ?? '';
  let result: Eligibility = opts.resolve ?? { on: true, reason: null };
  const cams: Setup['cams'] = [];
  const probeFamily: DrawingFamily = {
    id: 'probe',
    minTier: 1,
    mount: () => undefined,
    frame: (f: FrameContext) => {
      cams.push({ progress: f.cam.progress, rise: f.cam.rise, fade: f.cam.fade });
      return false;
    },
    unmount: () => undefined,
  };
  const original = w.doc.documentElement.outerHTML;
  const handle = startFlyover({
    deps: {
      win: w.win,
      doc: w.doc as unknown as Document,
      probe: w.probe,
      geometry: flatGeometry,
      families: { probe: () => Promise.resolve({ family: probeFamily }) },
      resolve: (_win, _doc, override) =>
        override === 'off'
          ? { on: false, reason: 'page-toggle' }
          : override === 'on'
            ? { on: true, reason: null }
            : result,
    },
  });
  if (!handle) throw new Error('startFlyover returned null');
  open = handle;
  const states: FlyoverState[] = [handle.state()];
  handle.on('state', (s) => states.push(s));
  return { w, handle, states, surface, tail, cams, original, setResult: (r) => (result = r) };
}

/** Run frames of `step` ms for `ms` (after the microtasks family loading needs). */
async function run(w: World, ms: number, step = 16): Promise<void> {
  await Promise.resolve();
  await Promise.resolve();
  for (let t = 0; t < ms; t += step) {
    w.advance(0);
    w.frame(step);
  }
}

const live = (s: Setup): string => s.tail.querySelector('[data-fly-live]')?.textContent ?? '';
const LIFT = TRANSITION_MS + 100;

describe('entering', () => {
  it('the page-load entrance goes loading, entering, active, and is silent', async () => {
    const s = setup();
    await run(s.w, LIFT);
    expect(s.states).toEqual(['loading', 'entering', 'active']);
    s.w.advance(200);
    expect(live(s)).toBe('');
  });

  it('turning it on (the setting) lifts the page and announces it once it is up', async () => {
    const s = setup({ resolve: { on: false, reason: 'setting' } });
    s.setResult({ on: true, reason: null });
    emitFlyover('setting');
    await run(s.w, LIFT);
    expect(s.states).toEqual(['off', 'loading', 'entering', 'active']);
    s.w.advance(100);
    expect(live(s)).toBe('Flyover on');
  });

  it('the page toggle lifts the page the same way', async () => {
    const s = setup({ resolve: { on: false, reason: 'setting' } });
    emitFlyover('toggle-page');
    await run(s.w, LIFT);
    expect(s.states).toEqual(['off', 'loading', 'entering', 'active']);
  });

  it('is not `active` before 800 ms of frames, and the families see rise 0 for the first 35 % and fade finish by a third', async () => {
    const s = setup();
    await run(s.w, 16 * 12);
    expect(s.handle.state()).toBe('entering');
    await run(s.w, LIFT);
    expect(s.handle.state()).toBe('active');
    const early = s.cams.filter((c) => c.progress > 0 && c.progress < 0.04);
    expect(early.length).toBeGreaterThan(0);
    expect(s.cams.every((c) => c.rise >= 0 && c.rise <= 1 && c.fade >= 0 && c.fade <= 1)).toBe(true);
    // Rise holds at 0 while fade runs, then climbs; both settle at 1.
    const midFade = s.cams.find((c) => c.fade > 0.3 && c.fade < 0.9);
    expect(midFade?.rise).toBe(0);
    const last = s.cams[s.cams.length - 1];
    expect(last).toMatchObject({ progress: 1, rise: 1, fade: 1 });
  });

  it('raises the eased progress on the bridge through the lift and ends at 1', async () => {
    const seen: number[] = [];
    const off = onFlyover('transition', (d) => seen.push(d as number));
    const s = setup();
    await run(s.w, LIFT);
    off();
    expect(seen.length).toBeGreaterThan(5);
    expect(seen[seen.length - 1]).toBe(1);
    expect(seen.some((p) => p > 0 && p < 1)).toBe(true);
    const mid = seen.filter((p) => p > 0 && p < 1);
    expect([...mid].sort((a, b) => a - b)).toEqual(mid);
  });

  it('waits for a moving scroll before the page-load lift, for at most a second', async () => {
    const s = setup();
    await Promise.resolve();
    await Promise.resolve();
    // Scrolling on every frame holds the page flat...
    for (let i = 0; i < 20; i += 1) {
      s.w.fakeWin.dispatch('scroll');
      s.w.frame(16);
    }
    expect(s.cams.every((c) => c.progress === 0)).toBe(true);
    // ...up to the cap, then it lifts regardless.
    for (let t = 20 * 16; t < SCROLL_WAIT_MAX_MS + 100; t += 16) {
      s.w.fakeWin.dispatch('scroll');
      s.w.frame(16);
    }
    expect(s.cams.some((c) => c.progress > 0)).toBe(true);
  });

  it('lifts as soon as the scroll has been quiet for SCROLL_QUIET_MS', async () => {
    const s = setup();
    await Promise.resolve();
    await Promise.resolve();
    s.w.fakeWin.dispatch('scroll');
    s.w.frame(16);
    s.w.frame(16);
    expect(s.cams.every((c) => c.progress === 0)).toBe(true);
    for (let t = 0; t < SCROLL_QUIET_MS + 64; t += 16) s.w.frame(16);
    expect(s.cams.some((c) => c.progress > 0)).toBe(true);
  });

  it("the reader's own switch does not wait for the scroll", async () => {
    const s = setup({ resolve: { on: false, reason: 'setting' } });
    s.setResult({ on: true, reason: null });
    s.w.fakeWin.dispatch('scroll');
    emitFlyover('setting');
    await run(s.w, 200);
    expect(s.cams.some((c) => c.progress > 0)).toBe(true);
  });
});

describe('leaving', () => {
  it('turning it off sets the page down over 800 ms, then goes off and announces', async () => {
    const s = setup();
    await run(s.w, LIFT);
    s.states.length = 0;
    emitFlyover('toggle-page');
    expect(s.handle.state()).toBe('leaving');
    await run(s.w, 16 * 20);
    expect(s.handle.state()).toBe('leaving');
    expect(s.w.doc.querySelector('[data-fly-layer]')).not.toBeNull();
    await run(s.w, LIFT);
    expect(s.states).toEqual(['leaving', 'off']);
    expect(s.handle.reason()).toBe('page-toggle');
    s.w.advance(100);
    expect(live(s)).toBe('Flat page for this page');
    expect(s.w.doc.querySelector('[data-fly-layer]')).toBeNull();
    s.w.advance(ANNOUNCE_LINGER_MS);
    expect(s.w.doc.documentElement.outerHTML).toBe(s.original);
  });

  it('the setting turned off sets down with reason `setting`', async () => {
    const s = setup();
    await run(s.w, LIFT);
    s.setResult({ on: false, reason: 'setting' });
    emitFlyover('setting');
    expect(s.handle.state()).toBe('leaving');
    await run(s.w, LIFT);
    expect(s.handle.state()).toBe('off');
    expect(s.handle.reason()).toBe('setting');
  });

  it.each(['reduced-motion', 'still', 'forced-colors', 'unsupported'] as const)(
    '%s ends it at once, with no leaving state and no frame of set-down',
    async (reason) => {
      const s = setup();
      await run(s.w, LIFT);
      s.states.length = 0;
      s.setResult({ on: false, reason });
      emitFlyover('setting');
      expect(s.states).toEqual([reason === 'unsupported' ? 'unsupported' : 'off']);
      expect(s.w.doc.querySelector('[data-fly-layer]')).toBeNull();
    },
  );

  it('reduced motion and Still never reach entering', async () => {
    for (const reason of ['reduced-motion', 'still'] as const) {
      const s = setup({ resolve: { on: false, reason } });
      await run(s.w, LIFT);
      expect(s.states).toEqual(['off']);
      s.handle.stop();
      open = null;
    }
  });

  it('leaves the reader where they were: no scroll write, the same rows', async () => {
    const s = setup();
    s.w.fakeWin.scrollY = 640;
    await run(s.w, LIFT);
    emitFlyover('toggle-page');
    await run(s.w, LIFT);
    expect(s.w.fakeWin.scrollY).toBe(640);
    s.w.advance(ANNOUNCE_LINGER_MS);
    expect(s.w.doc.documentElement.outerHTML).toBe(s.original);
  });
});

describe('interruptions (review)', () => {
  it.each(['reduced-motion', 'still'] as const)('%s mid-lift and mid set-down ends it at once', async (reason) => {
    for (const leg of ['lift', 'down'] as const) {
      const s = setup();
      if (leg === 'down') {
        await run(s.w, LIFT);
        s.setResult({ on: false, reason: 'setting' });
        emitFlyover('setting');
      }
      await run(s.w, 16 * 20);
      expect(s.handle.state()).toBe(leg === 'lift' ? 'entering' : 'leaving');
      s.states.length = 0;
      s.setResult({ on: false, reason });
      emitFlyover('setting');
      expect(s.states).toEqual(['off']);
      expect(s.handle.reason()).toBe(reason);
      expect(s.w.doc.querySelector('[data-fly-layer]')).toBeNull();
      expect(s.w.pendingFrames()).toBe(0);
      s.handle.stop();
      open = null;
    }
  });

  it('a pause mid-lift (the globe opening) settles the lift, goes paused, and resumes active with no jump', async () => {
    const s = setup();
    await run(s.w, 16 * 20);
    expect(s.handle.state()).toBe('entering');
    s.states.length = 0;
    emitFlyover('globe', true);
    expect(s.states).toEqual(['paused']);
    expect(s.w.pendingFrames()).toBe(0);
    s.cams.length = 0;
    emitFlyover('globe', false);
    await run(s.w, 64);
    expect(s.states).toEqual(['paused', 'active']);
    expect(s.cams.every((c) => c.progress === 1 && c.rise === 1 && c.fade === 1)).toBe(true);
  });

  it('nothing is pending at rest after a lift and after a set-down', async () => {
    const s = setup();
    await run(s.w, LIFT + 200);
    expect(s.handle.state()).toBe('active');
    s.w.advance(30_000);
    await run(s.w, 16);
    s.w.advance(30_000);
    expect(s.w.pendingFrames()).toBe(0);
    emitFlyover('toggle-page');
    await run(s.w, LIFT);
    expect(s.handle.state()).toBe('off');
    s.w.advance(ANNOUNCE_LINGER_MS);
    expect(s.w.pendingFrames()).toBe(0);
    expect(s.w.pendingTimers()).toBe(0);
  });
});

describe('reversal', () => {
  it('a toggle mid-lift reverses from the current progress and takes only that long to set down', async () => {
    const s = setup();
    await run(s.w, 16 * 25); // 400 ms: t about 0.5
    expect(s.handle.state()).toBe('entering');
    const at = s.cams[s.cams.length - 1]?.progress ?? 0;
    expect(at).toBeGreaterThan(0.2);
    emitFlyover('toggle-page');
    expect(s.handle.state()).toBe('leaving');
    await run(s.w, 16);
    const after = s.cams[s.cams.length - 1]?.progress ?? 1;
    expect(after).toBeLessThanOrEqual(at); // never jumps forward or restarts from 0 or 1
    expect(after).toBeGreaterThan(at - 0.2);
    await run(s.w, 16 * 24); // 384 ms: past the 400 ms the page needs from t = 0.5
    expect(s.handle.state()).toBe('off');
  });

  it('a toggle mid-set-down lifts again from the current progress', async () => {
    const s = setup();
    await run(s.w, LIFT);
    emitFlyover('toggle-page');
    await run(s.w, 16 * 25);
    expect(s.handle.state()).toBe('leaving');
    const at = s.cams[s.cams.length - 1]?.progress ?? 0;
    expect(at).toBeLessThan(0.9);
    emitFlyover('toggle-page');
    expect(s.handle.state()).toBe('entering');
    await run(s.w, 16);
    const after = s.cams[s.cams.length - 1]?.progress ?? 0;
    expect(after).toBeGreaterThanOrEqual(at);
    await run(s.w, LIFT);
    expect(s.handle.state()).toBe('active');
    expect(s.cams[s.cams.length - 1]?.progress).toBe(1);
  });
});

describe('route rules (M8)', () => {
  it('a navigation between surfaces keeps the scene: no new lift, no state change', async () => {
    const s = setup();
    await run(s.w, LIFT);
    s.states.length = 0;
    s.cams.length = 0;
    emitFlyover('route');
    await run(s.w, 200);
    expect(s.states).toEqual([]);
    expect(s.handle.state()).toBe('active');
    expect(s.cams.every((c) => c.progress === 1)).toBe(true);
  });

  it('a navigation to a page that is not a surface drops the scene at once, with no set-down', async () => {
    const s = setup();
    await run(s.w, LIFT);
    s.states.length = 0;
    s.cams.length = 0;
    s.surface.remove();
    emitFlyover('route');
    s.w.frame(16);
    expect(s.states).toEqual(['off']);
    expect(s.handle.reason()).toBe('not-a-surface');
    expect(s.w.doc.querySelector('[data-fly-layer]')).toBeNull();
    expect(s.cams.every((c) => c.progress === 1)).toBe(true);
  });

  it('a navigation to a non-surface mid-lift drops it at once too', async () => {
    const s = setup();
    await run(s.w, 16 * 20);
    expect(s.handle.state()).toBe('entering');
    s.surface.remove();
    emitFlyover('route');
    s.w.frame(16);
    expect(s.handle.state()).toBe('off');
  });

  it('arriving on a surface after the entrance has passed settles with no lift', async () => {
    const s = setup({ resolve: { on: false, reason: 'not-a-surface' } });
    await run(s.w, 100);
    s.setResult({ on: true, reason: null });
    emitFlyover('route');
    s.w.advance(150);
    await run(s.w, 200);
    expect(s.handle.state()).toBe('active');
    expect(s.states).toEqual(['off', 'loading', 'active']);
  });
});

describe('the seek debug hook (FR-7)', () => {
  type Hook = { seek(t: number | null, dir?: 'lift' | 'down'): void; state: string };
  const hookOf = (s: Setup): Hook => (s.w.fakeWin as unknown as Record<string, Hook>)['__flyover'] as Hook;

  it('holds the lift at t, and the families see that progress, rise and fade', async () => {
    const s = setup({ search: '?flyover=on&flyover-debug' });
    await run(s.w, 32);
    hookOf(s).seek(0.5);
    s.cams.length = 0;
    await run(s.w, 400);
    expect(hookOf(s).state).toBe('entering');
    const last = s.cams[s.cams.length - 1];
    expect(last?.progress).toBeCloseTo(0.5, 5); // easeInOutCubic(0.5)
    expect(last?.fade).toBe(1);
    expect(last?.rise).toBeCloseTo(1 - Math.pow(1 - (0.5 - 0.35) / 0.65, 3), 5);
    const frames = s.cams.length;
    await run(s.w, 200);
    expect(s.cams.length).toBeLessThanOrEqual(frames + 1); // held: no frames keep coming
  });

  it('seek(1) is the settled flyover, seek(0) the flat page, and seek(null) lifts on from the hold', async () => {
    const s = setup({ search: '?flyover=on&flyover-debug' });
    await run(s.w, 32);
    hookOf(s).seek(0);
    await run(s.w, 64);
    expect(s.cams[s.cams.length - 1]?.progress).toBe(0);
    hookOf(s).seek(null);
    await run(s.w, LIFT);
    expect(hookOf(s).state).toBe('active');
    hookOf(s).seek(0.3);
    await run(s.w, 32);
    hookOf(s).seek(1);
    await run(s.w, 32);
    expect(hookOf(s).state).toBe('active');
    expect(s.cams[s.cams.length - 1]?.progress).toBe(1);
  });

  it('seeks the set-down too', async () => {
    const s = setup({ search: '?flyover=on&flyover-debug' });
    await run(s.w, LIFT);
    hookOf(s).seek(0.5, 'down');
    await run(s.w, 64);
    expect(hookOf(s).state).toBe('leaving');
    expect(s.cams[s.cams.length - 1]?.progress).toBeCloseTo(0.5, 5);
  });

  it('is absent without ?flyover-debug', async () => {
    const s = setup();
    await run(s.w, 64);
    expect((s.w.fakeWin as unknown as Record<string, unknown>)['__flyover']).toBeUndefined();
  });
});
