import { describe, expect, it } from 'vitest';
import { SIM_MAX_SECONDS, SIM_MAX_STEPS_PER_FRAME, SIM_REST_EPSILON, SIM_REST_FRAMES, SIM_STEP_MS } from '../constants';
import { createSimRunner } from '../sim-runner';
import type { Core, FrameScheduler, SimFrame } from '../types';

/** A scheduler the test drives by hand. */
function fakeScheduler() {
  let next = 1;
  const pending = new Map<number, (t: number) => void>();
  let cancels = 0;
  const scheduler: FrameScheduler = {
    request(cb) {
      const id = next++;
      pending.set(id, cb);
      return id;
    },
    cancel(id) {
      cancels++;
      pending.delete(id);
    },
  };
  return {
    scheduler,
    get pendingCount() {
      return pending.size;
    },
    get cancels() {
      return cancels;
    },
    /** Deliver the one pending frame at `t`. */
    fire(t: number) {
      const [id, cb] = [...pending.entries()][0] ?? [];
      if (id === undefined || !cb) throw new Error('no pending frame');
      pending.delete(id);
      cb(t);
    },
  };
}

interface Fake {
  core: Core;
  calls: string[];
  stepCounts: number[];
  returnKs: number[];
  /** Rest metric the next sim_step returns. */
  rest: { value: number };
  /** Values sim_return_step returns, in order; the last repeats. */
  returnValues: number[];
  freed: number;
}

function fakeCore(): Fake {
  const fake: Fake = {
    core: null as unknown as Core,
    calls: [],
    stepCounts: [],
    returnKs: [],
    rest: { value: 10 },
    returnValues: [],
    freed: 0,
  };
  let returnIndex = 0;
  const memory = new ArrayBuffer(1 << 16);
  const exports = {
    memory: { buffer: memory },
    sim_new: () => 7,
    sim_positions: () => 64,
    sim_set_assignments: () => fake.calls.push('assign'),
    sim_set_dst_force: () => fake.calls.push('force'),
    sim_prepare_play: (_h: number, reverse: number) => fake.calls.push(`prepare:${reverse}`),
    sim_step: (_h: number, steps: number) => {
      fake.stepCounts.push(steps);
      return fake.rest.value;
    },
    sim_return_step: (_h: number, k: number) => {
      fake.returnKs.push(k);
      const v = fake.returnValues[Math.min(returnIndex, fake.returnValues.length - 1)] ?? 0;
      returnIndex++;
      return v;
    },
    sim_progress: () => 0.5,
    sim_paint: () => fake.calls.push('paint'),
    sim_free: () => {
      fake.freed++;
    },
  };
  fake.core = {
    exports: exports as unknown as Core['exports'],
    copyIn: () => 128,
    alloc: () => 128,
    free: () => undefined,
    u8: (ptr, length) => new Uint8Array(memory, ptr, length),
    u32: (ptr, length) => new Uint32Array(memory, ptr, length),
    f32: (ptr, length) => new Float32Array(memory, ptr, length),
  };
  return fake;
}

/** A frame interval a little over one step, so float rounding never costs a step. */
const FRAME_MS = 17;

function setup(side = 4) {
  const fake = fakeCore();
  const sched = fakeScheduler();
  const runner = createSimRunner(fake.core, side, 1024, sched.scheduler);
  return { fake, sched, runner };
}

describe('createSimRunner', () => {
  it('runs one step on the first frame', () => {
    const { fake, sched, runner } = setup();
    const seen: SimFrame[] = [];
    runner.onFrame = (f) => seen.push({ ...f });
    runner.play(false);
    expect(fake.calls).toContain('prepare:0');
    expect(runner.running).toBe(true);
    sched.fire(1000);
    expect(fake.stepCounts).toEqual([1]);
    expect(seen).toEqual([{ rest: 10, progress: 0.5, returning: 0 }]);
  });

  it('runs no steps and calls nothing on a frame shorter than a step', () => {
    const { fake, sched, runner } = setup();
    let frames = 0;
    runner.onFrame = () => frames++;
    runner.play(true);
    sched.fire(0);
    sched.fire(SIM_STEP_MS / 2);
    expect(fake.stepCounts).toEqual([1]);
    expect(frames).toBe(1);
    sched.fire(SIM_STEP_MS * 1.5);
    expect(fake.stepCounts).toEqual([1, 1]);
  });

  it('catches up at most SIM_MAX_STEPS_PER_FRAME', () => {
    const { fake, sched, runner } = setup();
    runner.play(false);
    sched.fire(0);
    sched.fire(SIM_STEP_MS * 3.1);
    sched.fire(SIM_STEP_MS * 3.1 + SIM_STEP_MS * 50);
    expect(fake.stepCounts).toEqual([1, 3, SIM_MAX_STEPS_PER_FRAME]);
    // The leftover was dropped: the next ordinary frame runs one step, not the backlog.
    sched.fire(SIM_STEP_MS * 3.1 + SIM_STEP_MS * 51);
    expect(fake.stepCounts.at(-1)).toBe(1);
  });

  it('stops after SIM_REST_FRAMES quiet frames and calls onSettled once', () => {
    const { fake, sched, runner } = setup();
    let settled = 0;
    runner.onSettled = () => settled++;
    fake.rest.value = SIM_REST_EPSILON / 2;
    runner.play(false);
    let t = 0;
    for (let i = 0; i < SIM_REST_FRAMES - 1; i++) {
      sched.fire(t);
      t += FRAME_MS;
    }
    expect(settled).toBe(0);
    expect(runner.running).toBe(true);
    sched.fire(t);
    expect(settled).toBe(1);
    expect(runner.running).toBe(false);
    expect(sched.pendingCount).toBe(0);
  });

  it('restarts the quiet count when the sim moves again', () => {
    const { fake, sched, runner } = setup();
    let settled = 0;
    runner.onSettled = () => settled++;
    runner.play(false);
    let t = 0;
    const frame = () => {
      sched.fire(t);
      t += FRAME_MS;
    };
    fake.rest.value = 0;
    for (let i = 0; i < SIM_REST_FRAMES - 1; i++) frame();
    fake.rest.value = 5;
    frame();
    fake.rest.value = 0;
    for (let i = 0; i < SIM_REST_FRAMES - 1; i++) frame();
    expect(settled).toBe(0);
    frame();
    expect(settled).toBe(1);
  });

  it('stops at SIM_MAX_SECONDS', () => {
    const { sched, runner } = setup();
    let settled = 0;
    runner.onSettled = () => settled++;
    runner.play(false);
    sched.fire(100);
    sched.fire(100 + SIM_MAX_SECONDS * 1000 - 1);
    expect(settled).toBe(0);
    sched.fire(100 + SIM_MAX_SECONDS * 1000);
    expect(settled).toBe(1);
    expect(runner.running).toBe(false);
  });

  it('keepAlive keeps it running at rest', () => {
    const { fake, sched, runner } = setup();
    let settled = 0;
    runner.onSettled = () => settled++;
    fake.rest.value = 0;
    runner.setKeepAlive(true);
    expect(runner.running).toBe(true);
    let t = 0;
    for (let i = 0; i < SIM_REST_FRAMES * 3; i++) {
      sched.fire(t);
      t += FRAME_MS;
    }
    sched.fire(SIM_MAX_SECONDS * 2000);
    expect(settled).toBe(0);
    expect(runner.running).toBe(true);
    runner.setKeepAlive(false);
    for (let i = 0; i < SIM_REST_FRAMES; i++) {
      sched.fire(SIM_MAX_SECONDS * 2000 + (i + 1) * FRAME_MS);
    }
    expect(settled).toBe(1);
  });

  it('stop() cancels the pending frame', () => {
    const { sched, runner } = setup();
    runner.play(false);
    expect(sched.pendingCount).toBe(1);
    runner.stop();
    expect(sched.pendingCount).toBe(0);
    expect(sched.cancels).toBe(1);
    expect(runner.running).toBe(false);
  });

  it('returnHome eases by k per step and reports the remaining fraction', async () => {
    const { fake, sched, runner } = setup();
    fake.returnValues = [100, 50, 25, 0.1];
    const seen: SimFrame[] = [];
    runner.onFrame = (f) => seen.push({ ...f });
    const done = runner.returnHome(0.22, 30);
    sched.fire(0);
    expect(seen.at(-1)?.returning).toBe(1);
    sched.fire(FRAME_MS);
    expect(seen.at(-1)?.returning).toBe(0.5);
    sched.fire(FRAME_MS * 2);
    expect(seen.at(-1)?.returning).toBe(0.25);
    sched.fire(FRAME_MS * 3);
    await done;
    expect(fake.returnKs).toEqual([0.22, 0.22, 0.22, 0.22, 1]);
    expect(seen.at(-1)?.returning).toBe(0);
    expect(runner.running).toBe(false);
  });

  it('returnHome resolves at maxSteps and reports returning 0 last', async () => {
    const { fake, sched, runner } = setup();
    fake.returnValues = [100];
    const seen: SimFrame[] = [];
    runner.onFrame = (f) => seen.push({ ...f });
    const done = runner.returnHome(0.1, 3);
    for (let i = 0; i < 3; i++) sched.fire(i * FRAME_MS);
    await done;
    expect(fake.returnKs).toEqual([0.1, 0.1, 0.1, 1]);
    expect(seen.at(-1)).toEqual({ rest: 0, progress: 0.5, returning: 0 });
    expect(sched.pendingCount).toBe(0);
  });

  it('a return runs all the steps a late frame owes', () => {
    const { fake, sched, runner } = setup();
    fake.returnValues = [100];
    void runner.returnHome(0.1, 30);
    sched.fire(0);
    expect(fake.returnKs.length).toBe(1);
    // 200 ms is 12 steps of 16.67 ms; play mode would have run SIM_MAX_STEPS_PER_FRAME (4).
    sched.fire(200);
    expect(fake.returnKs.length - 1).toBeGreaterThanOrEqual(12);
    expect(fake.returnKs.length - 1).toBeGreaterThan(SIM_MAX_STEPS_PER_FRAME);
  });

  it('a return of 30 steps finishes within 520 ms of frame time at 6 frames a second', async () => {
    const { fake, sched, runner } = setup();
    fake.returnValues = [100];
    let done = false;
    let frameTime = 0;
    let doneAt = -1;
    const fire = (t: number) => {
      frameTime = t;
      sched.fire(t);
    };
    void runner.returnHome(0.1, 30).then(() => {
      done = true;
      doneAt = frameTime;
    });
    // The first frame runs 1 step and starts the clock. Then, with a step of 16.67 ms and a frame every 166 ms:
    // 166 ms owes 9 steps (10 in all), 332 ms owes 10 more (20), 498 ms owes 10 more (30): done at 498 ms.
    fire(0);
    fire(166);
    fire(332);
    await Promise.resolve();
    expect(done).toBe(false);
    expect(fake.returnKs.length).toBe(20);
    fire(498);
    await Promise.resolve();
    expect(done).toBe(true);
    expect(doneAt - 0).toBeLessThanOrEqual(520);
  });

  it('returnHome cancels a play in flight', () => {
    const { fake, sched, runner } = setup();
    runner.play(false);
    sched.fire(0);
    void runner.returnHome(0.2, 10);
    expect(sched.pendingCount).toBe(1);
    fake.returnValues = [10];
    sched.fire(0);
    expect(fake.stepCounts).toEqual([1]);
    expect(fake.returnKs).toEqual([0.2]);
  });

  it('dispose frees the sim handle exactly once', async () => {
    const { fake, sched, runner } = setup();
    const pending = runner.returnHome(0.2, 10);
    runner.dispose();
    runner.dispose();
    await pending;
    expect(fake.freed).toBe(1);
    expect(sched.pendingCount).toBe(0);
    expect(runner.onFrame).toBeNull();
  });

  it('stop() from onFrame stops the loop', () => {
    const { sched, runner } = setup();
    runner.onFrame = () => runner.stop();
    runner.play(false);
    sched.fire(0);
    expect(sched.pendingCount).toBe(0);
    expect(runner.running).toBe(false);
  });

  it('play() from onFrame leaves exactly one pending frame', () => {
    const { sched, runner } = setup();
    let calls = 0;
    runner.onFrame = () => {
      if (calls++ === 0) runner.play(true);
    };
    runner.play(false);
    sched.fire(0);
    expect(sched.pendingCount).toBe(1);
    expect(runner.running).toBe(true);
  });

  it('dispose() from onFrame during a return leaves no pending frame and frees once', async () => {
    const { fake, sched, runner } = setup();
    fake.returnValues = [100];
    runner.onFrame = () => runner.dispose();
    const done = runner.returnHome(0.2, 10);
    sched.fire(0);
    await done;
    expect(sched.pendingCount).toBe(0);
    expect(fake.freed).toBe(1);
  });

  it('methods are inert after dispose', async () => {
    const { fake, sched, runner } = setup();
    runner.dispose();
    const before = [fake.calls.length, fake.stepCounts.length, fake.returnKs.length, fake.freed];
    runner.setAssignments(new Uint32Array(16));
    runner.setDstForce(1);
    runner.paint(0, 1, 1);
    runner.setKeepAlive(true);
    runner.play(false);
    await runner.returnHome(0.2, 10);
    runner.stop();
    runner.dispose();
    expect(runner.positions().length).toBe(0);
    expect([fake.calls.length, fake.stepCounts.length, fake.returnKs.length, fake.freed]).toEqual(before);
    expect(sched.pendingCount).toBe(0);
  });

  it('positions() returns a fresh view of side*side*2 floats', () => {
    const { runner } = setup(4);
    const view = runner.positions();
    expect(view).toBeInstanceOf(Float32Array);
    expect(view.length).toBe(32);
  });
});
