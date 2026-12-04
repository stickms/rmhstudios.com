/**
 * The flyover's one clock (FR-4; owner O-16-4). Its settle proof for `lib/__tests__/raf-loop-allowlist.test.ts`:
 * "requests no frame at rest", "stops ambient after AMBIENT_IDLE_MS", "stops on hidden, offscreen, globe-open, paused".
 */
import { describe, expect, it } from 'vitest';
import { AMBIENT_HZ, AMBIENT_IDLE_MS, DT_MAX } from '../constants';
import { createScheduler, type FrameInfo, type Gate } from '../scheduler';
import { createWorld } from './fake-dom';

function setup(opts: { keep?: boolean } = {}) {
  const world = createWorld();
  const frames: FrameInfo[] = [];
  const sch = createScheduler({
    win: world.win,
    onFrame: (info) => {
      frames.push(info);
      return opts.keep === true;
    },
  });
  sch.start();
  sch.setGate('active', true);
  /** One 16 ms step: due timers, then the frame callbacks. */
  const step = (ms = 16): void => {
    world.advance(ms);
    world.frame(0);
  };
  const run = (ms: number): void => {
    for (let t = 0; t < ms; t += 16) step();
  };
  return { world, sch, frames, step, run };
}

describe('the scheduler at rest', () => {
  it('requests no frame at rest, and nothing is pending', () => {
    const { world, sch, run } = setup();
    // Opening the active gate asks for one layout frame; once that has run there is nothing.
    expect(sch.pending().channels).toEqual(['layout']);
    run(32);
    world.fakeWin.rafCalls.length = 0;
    expect(sch.pending()).toEqual({ frame: false, timer: false, channels: [] });
    run(2000);
    expect(world.fakeWin.rafCalls).toHaveLength(0);
    expect(world.pendingFrames()).toBe(0);
    expect(world.pendingTimers()).toBe(0);
  });

  it('requests one frame for a burst of requests, then nothing', () => {
    const { world, sch, frames, run } = setup();
    run(32);
    frames.length = 0;
    world.fakeWin.rafCalls.length = 0;
    sch.request('scroll');
    sch.request('scroll');
    sch.request('layout');
    sch.request('pointer');
    expect(world.pendingFrames()).toBe(1);
    run(64);
    expect(frames).toHaveLength(1);
    expect([...(frames[0] as FrameInfo).channels].sort()).toEqual(['layout', 'pointer', 'scroll']);
    expect(world.fakeWin.rafCalls).toHaveLength(1);
    expect(sch.pending().frame).toBe(false);
  });

  it('keeps frames coming only while a family returns true', () => {
    const { world, sch, frames } = setup({ keep: true });
    sch.request('physics');
    for (let i = 0; i < 5; i += 1) world.frame(16);
    expect(frames).toHaveLength(5);
    expect(world.pendingFrames()).toBe(1);
  });

  it('clamps dt to DT_MAX', () => {
    const { world, sch, frames } = setup();
    sch.request('scroll');
    world.frame(16);
    sch.request('scroll');
    world.frame(5000);
    expect((frames[1] as FrameInfo).dt).toBe(DT_MAX);
    expect((frames[0] as FrameInfo).dt).toBe(0);
  });

  it('stamps input from scroll, pointer, key and touch listeners and asks for a frame', () => {
    const { world, sch } = setup();
    world.fakeWin.dispatch('scroll');
    expect(sch.pending().channels).toContain('scroll');
    world.frame(16);
    world.fakeWin.dispatch('pointermove');
    expect(sch.pending().channels).toContain('pointer');
    world.frame(16);
    world.fakeWin.dispatch('keydown');
    world.fakeWin.dispatch('touchstart');
    expect(sch.pending().frame).toBe(true);
    sch.dispose();
    expect(world.fakeWin.listenerCount()).toBe(0);
  });
});

describe('ambient motion (O-16-4)', () => {
  const ambient = () => {
    const s = setup();
    s.run(32); // the layout frame the active gate asks for
    s.frames.length = 0;
    s.world.fakeWin.rafCalls.length = 0;
    s.sch.setAmbient({ wanted: true, tierAllows: true, hz: AMBIENT_HZ.fine });
    s.sch.noteInput();
    return s;
  };

  it('does not run unless a family wants it, the tier allows it and every gate holds', () => {
    const none = setup();
    none.run(32);
    none.sch.noteInput();
    expect(none.sch.pending()).toMatchObject({ frame: false, timer: false });

    const tier = ambient();
    tier.sch.setAmbient({ tierAllows: false });
    expect(tier.world.pendingFrames() + tier.world.pendingTimers()).toBe(0);

    for (const gate of ['active', 'visible', 'onScreen', 'globeClosed'] as Gate[]) {
      const g = ambient();
      g.sch.setGate(gate, false);
      expect(g.world.pendingFrames() + g.world.pendingTimers(), gate).toBe(0);
    }
    const open = ambient();
    expect(open.world.pendingFrames() + open.world.pendingTimers()).toBeGreaterThan(0);
  });

  it('ticks at AMBIENT_HZ, not once per frame', () => {
    const { world, frames, run, sch } = ambient();
    sch.setAmbientIdleMs(60_000);
    sch.noteInput();
    run(1000);
    expect(frames.length).toBeGreaterThanOrEqual(AMBIENT_HZ.fine - 3);
    expect(frames.length).toBeLessThanOrEqual(AMBIENT_HZ.fine + 3);
    // One frame request per tick: never more than that, and the ambient clock moves.
    expect(world.fakeWin.rafCalls.length).toBe(frames.length);
    expect((frames.at(-1) as FrameInfo).time).toBeGreaterThan(0.5);
    expect(frames.every((f) => f.ambient)).toBe(true);
  });

  it('a request between ambient ticks is served in the next frame, not after the tick', () => {
    const { world, frames, step, sch } = ambient();
    sch.setAmbientIdleMs(60_000);
    sch.setAmbient({ hz: AMBIENT_HZ.coarse });
    sch.noteInput();
    for (let i = 0; i < 6 && world.pendingTimers() === 0; i += 1) step();
    expect(world.pendingTimers()).toBe(1);
    const before = frames.length;
    sch.request('scroll');
    expect(world.pendingTimers()).toBe(0);
    expect(world.pendingFrames()).toBe(1);
    step();
    expect(frames.length).toBe(before + 1);
    expect((frames.at(-1) as FrameInfo).channels.has('scroll')).toBe(true);
  });

  it.each([
    ['hidden', 'visible'],
    ['offscreen', 'onScreen'],
    ['globe-open', 'globeClosed'],
    ['paused', 'active'],
  ] as Array<[string, Gate]>)('stops within one tick on %s and resumes when it ends', (_reason, gate) => {
    const { world, frames, run, sch } = ambient();
    sch.setAmbientIdleMs(60_000);
    sch.noteInput();
    run(300);
    const before = frames.length;
    expect(before).toBeGreaterThan(0);
    sch.setGate(gate, false);
    expect(world.pendingFrames()).toBe(0);
    expect(world.pendingTimers()).toBe(0);
    run(500);
    expect(frames.length).toBe(before);
    sch.setGate(gate, true);
    expect(world.pendingFrames()).toBeGreaterThan(0);
    run(300);
    expect(frames.length).toBeGreaterThan(before);
  });

  it('stops ambient after AMBIENT_IDLE_MS without input: it eases out over one second, then nothing is pending', () => {
    const { world, frames, run, sch } = ambient();
    run(AMBIENT_IDLE_MS - 500);
    const busy = frames.length;
    expect(busy).toBeGreaterThan(300);
    expect(sch.ambientLevel()).toBe(1);

    run(1000); // crosses the timeout: easing
    expect(sch.ambientLevel()).toBeLessThan(1);
    expect(sch.ambientLevel()).toBeGreaterThan(0);
    run(1200);
    expect(sch.ambientLevel()).toBe(0);
    expect(world.pendingFrames()).toBe(0);
    expect(world.pendingTimers()).toBe(0);
    const settled = frames.length;
    run(3000);
    expect(frames.length).toBe(settled);

    // Input wakes it.
    world.fakeWin.dispatch('pointermove');
    expect(world.pendingFrames()).toBeGreaterThan(0);
    run(200);
    expect(sch.ambientLevel()).toBe(1);
  });

  it('freezes the ambient clock while it is off', () => {
    const { frames, run, sch } = ambient();
    sch.setAmbientIdleMs(500);
    sch.noteInput();
    run(4000);
    const last = (frames.at(-1) as FrameInfo).time;
    sch.request('scroll');
    run(200);
    const after = frames.at(-1) as FrameInfo;
    expect(after.time).toBe(last);
    expect(after.ambient).toBe(false);
  });
});
