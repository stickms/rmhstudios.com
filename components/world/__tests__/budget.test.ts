// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { FrameWatch, GpuWatch, holdFor, lowerRatio, pixelRatio, SETTLE_FRAMES, SLOW_FRAME_MS, SLOW_RUN, tallOf } from '../budget';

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
  it('a run of frames the GPU lagged on steps down too, however light their work (what the engine passes: engine.test.ts)', () => {
    const w = new FrameWatch();
    for (let i = 0; i < SETTLE_FRAMES + SLOW_RUN - 1; i++) expect(w.frame(4, true)).toBe(false);
    expect(w.frame(4, true)).toBe(true);
  });
});

/** A WebGL 2 context with what `GpuWatch` asks of it: timer queries whose results come back as `results` says, or fences. */
function fakeGl(kind: 'timer' | 'fence', results: { ms?: number; disjoint?: boolean; ready?: boolean; fence?: 'late' | 'done' } = {}) {
  const ext = { TIME_ELAPSED_EXT: 1, GPU_DISJOINT_EXT: 2 };
  return {
    QUERY_RESULT_AVAILABLE: 10,
    QUERY_RESULT: 11,
    SYNC_GPU_COMMANDS_COMPLETE: 20,
    TIMEOUT_EXPIRED: 21,
    ALREADY_SIGNALED: 22,
    getExtension: () => (kind === 'timer' ? ext : null),
    createQuery: () => ({}),
    beginQuery() {},
    endQuery() {},
    deleteQuery() {},
    getQueryParameter: (_q: unknown, p: number) => (p === 10 ? results.ready !== false : (results.ms ?? 5) * 1e6),
    getParameter: () => results.disjoint === true,
    ...(kind === 'fence' ? { fenceSync: () => ({}), deleteSync() {}, clientWaitSync: () => (results.fence === 'late' ? 21 : 22) } : {}),
  } as unknown as WebGL2RenderingContext;
}

describe('the GPU watch', () => {
  const run = (g: GpuWatch, n: number) => {
    let slow = false;
    for (let i = 0; i < n; i++) {
      slow = g.slow() || slow;
      g.begin();
      g.end();
    }
    return g.slow() || slow;
  };
  it('times the drawing on the GPU where it can: over SLOW_FRAME_MS is slow, a disjoint reading is not counted', () => {
    expect(new GpuWatch(fakeGl('timer')).kind).toBe('timer');
    expect(run(new GpuWatch(fakeGl('timer', { ms: SLOW_FRAME_MS + 6 })), 3)).toBe(true);
    expect(run(new GpuWatch(fakeGl('timer', { ms: 8 })), 3)).toBe(false);
    expect(run(new GpuWatch(fakeGl('timer', { ms: 60, disjoint: true })), 3)).toBe(false);
  });
  it('a GPU so far behind that its timings have not come back for frames is slow', () => {
    expect(run(new GpuWatch(fakeGl('timer', { ready: false })), 2)).toBe(false);
    expect(run(new GpuWatch(fakeGl('timer', { ready: false })), 6)).toBe(true);
  });
  it('without timers, a fence the GPU has not reached by the next frame is slow; one it has is not', () => {
    expect(new GpuWatch(fakeGl('fence')).kind).toBe('fence');
    expect(run(new GpuWatch(fakeGl('fence', { fence: 'late' })), 2)).toBe(true);
    expect(run(new GpuWatch(fakeGl('fence', { fence: 'done' })), 2)).toBe(false);
  });
  it('with neither (or no context), nothing is slow', () => {
    const none = { getExtension: () => null } as unknown as WebGL2RenderingContext;
    expect(new GpuWatch(none).kind).toBe('none');
    expect(run(new GpuWatch(none), 3)).toBe(false);
    expect(run(new GpuWatch(null), 3)).toBe(false);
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
