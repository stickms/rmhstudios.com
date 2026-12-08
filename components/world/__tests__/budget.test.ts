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

/** A timer-query context: each query's reading comes back `lag` frames after it ended, at `ms` (disjoint where `disjoint` says). */
function timerGl(o: { ms: number; lag?: number; disjoint?: (frame: number) => boolean; never?: boolean }) {
  let frame = 0;
  let made = 0;
  const ended = new Map<object, number>();
  let open: object | null = null;
  const gl = {
    QUERY_RESULT_AVAILABLE: 10,
    QUERY_RESULT: 11,
    getExtension: () => ({ TIME_ELAPSED_EXT: 1, GPU_DISJOINT_EXT: 2 }),
    createQuery: () => {
      made++;
      return {};
    },
    beginQuery: (_t: number, q: object) => {
      open = q;
    },
    endQuery: () => {
      if (open) ended.set(open, frame);
      open = null;
    },
    deleteQuery: (q: object) => ended.delete(q),
    getQueryParameter: (q: object, p: number) => (p === 10 ? !o.never && frame - (ended.get(q) ?? frame) >= (o.lag ?? 1) : o.ms * 1e6),
    getParameter: () => o.disjoint?.(frame) ?? false,
  } as unknown as WebGL2RenderingContext;
  return { gl, next: () => frame++, made: () => made, inFlight: () => ended.size };
}

/**
 * A fence context on a GPU that draws frames one after another, each taking `gpuMs`, a frame's drawing handed over
 * `cpuMs` into it: a fence is reached once the GPU has drawn its frame.
 */
function fenceGl(gpuMs: number) {
  let now = 0;
  let free = 0;
  const gl = {
    SYNC_GPU_COMMANDS_COMPLETE: 1,
    TIMEOUT_EXPIRED: 2,
    ALREADY_SIGNALED: 3,
    CONDITION_SATISFIED: 4,
    WAIT_FAILED: 5,
    getExtension: () => null,
    fenceSync: () => {
      free = Math.max(free, now) + gpuMs;
      return { done: free };
    },
    deleteSync() {},
    clientWaitSync: (f: { done: number }) => (now >= f.done ? 3 : 2),
  } as unknown as WebGL2RenderingContext;
  return { gl, at: (t: number) => (now = t) };
}

/** Frames every `everyMs` (the display, or the GPU holding it back) with `cpuMs` of work each: whether the ratio steps. */
function steps(gpuMs: number, everyMs: number, cpuMs = 4, frames = 300): boolean {
  const { gl, at } = fenceGl(gpuMs);
  const g = new GpuWatch(gl);
  const w = new FrameWatch();
  for (let i = 0; i < frames; i++) {
    const t0 = i * everyMs;
    at(t0);
    const gpu = g.slow(t0);
    at(t0 + cpuMs);
    g.end(t0 + cpuMs);
    if (w.frame(cpuMs, gpu)) return true;
  }
  return false;
}

describe('the GPU watch', () => {
  it('a fence: a device drawing at 50 to 55 fps, its GPU busy right up to the next frame, never steps down', () => {
    expect(steps(18, 18)).toBe(false);
    expect(steps(19.5, 20)).toBe(false);
    expect(steps(5, 1000 / 60)).toBe(false);
    expect(steps(8, 1000 / 120)).toBe(false);
  });
  it('a fence: a GPU taking 30 ms a frame steps down, whether or not the display waits for it', () => {
    expect(steps(30, 30)).toBe(true);
    expect(steps(30, 1000 / 60)).toBe(true);
  });
  it('a fence not reached yet, but younger than SLOW_FRAME_MS, is no verdict and is checked again', () => {
    const { gl, at } = fenceGl(20);
    const g = new GpuWatch(gl);
    expect(g.kind).toBe('fence');
    at(0);
    g.end(0);
    at(10);
    expect(g.slow(10)).toBeNull();
    at(25);
    expect(g.slow(25)).toBe(false);
    expect(g.slow(26)).toBeNull();
  });
  it('keeps at most three fences in flight', () => {
    const { gl, at } = fenceGl(1000);
    const g = new GpuWatch(gl);
    for (let t = 0; t < 10; t++) {
      at(t);
      g.end(t);
    }
    // Ten made, the oldest let go: the three left are each over SLOW_FRAME_MS old at 40 ms, one verdict for all.
    at(40);
    expect(g.slow(40)).toBe(true);
    expect(g.slow(41)).toBeNull();
  });
  it('a timer: over SLOW_FRAME_MS is slow, under is fast, and nothing back yet is no verdict', () => {
    for (const [ms, want] of [
      [SLOW_FRAME_MS + 6, true],
      [8, false],
    ] as const) {
      const t = timerGl({ ms, lag: 2 });
      const g = new GpuWatch(t.gl);
      expect(g.kind).toBe('timer');
      g.begin();
      g.end(0);
      t.next();
      expect(g.slow(0)).toBeNull();
      g.begin();
      g.end(0);
      t.next();
      expect(g.slow(0)).toBe(want);
    }
  });
  it('a timer: a disjoint reading drops every query in flight, no verdict', () => {
    const t = timerGl({ ms: 60, disjoint: (f) => f === 3 });
    const g = new GpuWatch(t.gl);
    for (let i = 0; i < 3; i++) {
      g.begin();
      g.end(0);
      t.next();
    }
    expect(g.slow(0)).toBeNull();
    expect(t.inFlight()).toBe(0);
  });
  it('a timer: whose readings never come back stops beginning queries past eight in flight', () => {
    const t = timerGl({ ms: 5, never: true });
    const g = new GpuWatch(t.gl);
    for (let i = 0; i < 50; i++) {
      expect(g.slow(0)).toBeNull();
      g.begin();
      g.end(0);
      t.next();
    }
    expect(t.made()).toBe(8);
  });
  it("with neither (or no context), the GPU is never slow and the loop's own time decides", () => {
    const none = { getExtension: () => null } as unknown as WebGL2RenderingContext;
    expect(new GpuWatch(none).kind).toBe('none');
    expect(new GpuWatch(none).slow(0)).toBe(false);
    expect(new GpuWatch(null).slow(0)).toBe(false);
  });
  it('FrameWatch: no verdict from the GPU neither counts nor ends a run of slow frames', () => {
    const w = new FrameWatch();
    for (let i = 0; i < SETTLE_FRAMES; i++) w.frame(4, true);
    for (let i = 0; i < SLOW_RUN - 1; i++) {
      expect(w.frame(4, true)).toBe(false);
      expect(w.frame(4, null)).toBe(false);
    }
    expect(w.frame(4, true)).toBe(true);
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
