import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { IDLE_MAX_FAILURES, IDLE_PREP_AT_MS, IDLE_START_AT_MS } from '../../engine/constants';
import { createIdleController } from '../controller';
import type { IdleEngine, IdleEnv, PreparedTakeover } from '../types';

interface Deferred<T> {
  promise: Promise<T>;
  resolve(v: T): void;
  reject(e: unknown): void;
}
function deferred<T>(): Deferred<T> {
  let resolve!: (v: T) => void;
  let reject!: (e: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

function fakeTakeover(canMosh = true) {
  const home = deferred<void>();
  let settle: () => void = () => {};
  let spend: () => void = () => {};
  const t = {
    show: vi.fn((onSettled: () => void) => {
      settle = onSettled;
    }),
    scroll: vi.fn((onSpent: () => void) => {
      spend = onSpent;
      return canMosh;
    }),
    returnHome: vi.fn(() => home.promise),
    dispose: vi.fn(),
  };
  return { t: t as PreparedTakeover & typeof t, home, settle: () => settle(), spend: () => spend() };
}

function setup(preconditionsOk = true) {
  const prepares: Deferred<PreparedTakeover | null>[] = [];
  const signals: AbortSignal[] = [];
  const engine: IdleEngine = {
    prepare: vi.fn((signal: AbortSignal) => {
      const d = deferred<PreparedTakeover | null>();
      prepares.push(d);
      signals.push(signal);
      return d.promise;
    }),
  };
  const env: IdleEnv = {
    now: () => Date.now(),
    setTimeout: (fn, ms) => setTimeout(fn, ms) as unknown as number,
    clearTimeout: (id) => clearTimeout(id),
    preconditionsOk: vi.fn(() => preconditionsOk),
  };
  const c = createIdleController(engine, env);
  const onArmed = vi.fn();
  c.onArmed = onArmed;
  return { c, engine, env, prepares, signals, onArmed };
}

const flush = () => vi.advanceTimersByTimeAsync(0);

/** Idle since t=0; the preparation lead passes and the mount calls begin. */
async function toPrep(s: ReturnType<typeof setup>) {
  await vi.advanceTimersByTimeAsync(IDLE_PREP_AT_MS);
  s.c.begin(0);
}

describe('idle controller', () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.setSystemTime(0);
    vi.spyOn(console, 'debug').mockImplementation(() => {});
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  it('declines when preconditions fail', () => {
    const s = setup(false);
    s.c.begin(0);
    expect(s.c.state).toBe('armed');
    expect(s.onArmed).toHaveBeenCalledTimes(1);
    expect(s.engine.prepare).not.toHaveBeenCalled();
  });

  it('prep to waiting to morph at 10 s', async () => {
    const s = setup();
    await toPrep(s);
    expect(s.c.state).toBe('prep');
    const f = fakeTakeover();
    s.prepares[0].resolve(f.t);
    await flush();
    expect(s.c.state).toBe('waiting');
    await vi.advanceTimersByTimeAsync(IDLE_START_AT_MS - IDLE_PREP_AT_MS - 1);
    expect(f.t.show).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(1);
    expect(s.c.state).toBe('morph');
    expect(f.t.show).toHaveBeenCalledTimes(1);
  });

  it('morph starts immediately when prepare finishes after 10 s', async () => {
    const s = setup();
    await toPrep(s);
    await vi.advanceTimersByTimeAsync(IDLE_START_AT_MS - IDLE_PREP_AT_MS + 500);
    const f = fakeTakeover();
    s.prepares[0].resolve(f.t);
    await flush();
    expect(s.c.state).toBe('morph');
    expect(f.t.show).toHaveBeenCalledTimes(1);
  });

  it('settled after onSettled', async () => {
    const s = setup();
    await toPrep(s);
    const f = fakeTakeover();
    s.prepares[0].resolve(f.t);
    await vi.advanceTimersByTimeAsync(IDLE_START_AT_MS);
    expect(s.c.state).toBe('morph');
    f.settle();
    expect(s.c.state).toBe('settled');
  });

  it('activity during prep aborts', async () => {
    const s = setup();
    await toPrep(s);
    s.c.activity();
    expect(s.signals[0].aborted).toBe(true);
    expect(s.c.state).toBe('armed');
    expect(s.onArmed).toHaveBeenCalledTimes(1);
    // The late result is released, never shown, and is not a failure.
    const f = fakeTakeover();
    s.prepares[0].resolve(f.t);
    await vi.advanceTimersByTimeAsync(IDLE_START_AT_MS);
    expect(f.t.dispose).toHaveBeenCalledTimes(1);
    expect(f.t.show).not.toHaveBeenCalled();
    expect(s.onArmed).toHaveBeenCalledTimes(1);
  });

  it('activity while waiting disposes', async () => {
    const s = setup();
    await toPrep(s);
    const f = fakeTakeover();
    s.prepares[0].resolve(f.t);
    await flush();
    s.c.activity();
    expect(f.t.dispose).toHaveBeenCalledTimes(1);
    expect(s.c.state).toBe('armed');
    expect(s.onArmed).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(IDLE_START_AT_MS);
    expect(f.t.show).not.toHaveBeenCalled();
  });

  it('activity during morph returns home then re-arms', async () => {
    const s = setup();
    await toPrep(s);
    const f = fakeTakeover();
    s.prepares[0].resolve(f.t);
    await vi.advanceTimersByTimeAsync(IDLE_START_AT_MS);
    s.c.activity();
    expect(s.c.state).toBe('return');
    expect(f.t.returnHome).toHaveBeenCalledTimes(1);
    expect(s.onArmed).not.toHaveBeenCalled();
    f.home.resolve();
    await flush();
    expect(s.c.state).toBe('armed');
    expect(s.onArmed).toHaveBeenCalledTimes(1);
  });

  it('a scroll during prep is activity', async () => {
    const s = setup();
    await toPrep(s);
    s.c.scrolled();
    expect(s.signals[0].aborted).toBe(true);
    expect(s.c.state).toBe('armed');
  });

  it('a scroll on screen moshes, and later input returns the page', async () => {
    const s = setup();
    await toPrep(s);
    const f = fakeTakeover();
    s.prepares[0].resolve(f.t);
    await vi.advanceTimersByTimeAsync(IDLE_START_AT_MS);
    s.c.scrolled();
    s.c.scrolled();
    expect(s.c.state).toBe('mosh');
    expect(f.t.scroll).toHaveBeenCalledTimes(2);
    expect(f.t.returnHome).not.toHaveBeenCalled();
    // A late onSettled from the stopped morph changes nothing.
    f.settle();
    expect(s.c.state).toBe('mosh');
    s.c.activity();
    expect(s.c.state).toBe('return');
    expect(f.t.returnHome).toHaveBeenCalledTimes(1);
    f.home.resolve();
    await flush();
    expect(s.c.state).toBe('armed');
    expect(s.onArmed).toHaveBeenCalledTimes(1);
  });

  it('a worn-out mosh re-arms', async () => {
    const s = setup();
    await toPrep(s);
    const f = fakeTakeover();
    s.prepares[0].resolve(f.t);
    await vi.advanceTimersByTimeAsync(IDLE_START_AT_MS);
    f.settle();
    s.c.scrolled();
    f.spend();
    expect(s.c.state).toBe('armed');
    expect(s.onArmed).toHaveBeenCalledTimes(1);
    // The next input finds nothing to return.
    s.c.activity();
    expect(f.t.returnHome).not.toHaveBeenCalled();
  });

  it('a takeover that cannot mosh returns the page on a scroll', async () => {
    const s = setup();
    await toPrep(s);
    const f = fakeTakeover(false);
    s.prepares[0].resolve(f.t);
    await vi.advanceTimersByTimeAsync(IDLE_START_AT_MS);
    s.c.scrolled();
    expect(s.c.state).toBe('return');
    expect(f.t.returnHome).toHaveBeenCalledTimes(1);
  });

  it('activity during return is ignored', async () => {
    const s = setup();
    await toPrep(s);
    const f = fakeTakeover();
    s.prepares[0].resolve(f.t);
    await vi.advanceTimersByTimeAsync(IDLE_START_AT_MS);
    f.settle();
    s.c.activity();
    s.c.activity();
    expect(s.c.state).toBe('return');
    expect(f.t.returnHome).toHaveBeenCalledTimes(1);
    expect(f.t.dispose).not.toHaveBeenCalled();
  });

  it('interrupt during morph disposes without animation', async () => {
    const s = setup();
    await toPrep(s);
    const f = fakeTakeover();
    s.prepares[0].resolve(f.t);
    await vi.advanceTimersByTimeAsync(IDLE_START_AT_MS);
    s.c.interrupt();
    expect(f.t.dispose).toHaveBeenCalledTimes(1);
    expect(f.t.returnHome).not.toHaveBeenCalled();
    expect(s.c.state).toBe('armed');
    expect(s.onArmed).toHaveBeenCalledTimes(1);
  });

  it('interrupt during return does not re-arm twice', async () => {
    const s = setup();
    await toPrep(s);
    const f = fakeTakeover();
    s.prepares[0].resolve(f.t);
    await vi.advanceTimersByTimeAsync(IDLE_START_AT_MS);
    s.c.activity();
    s.c.interrupt();
    expect(f.t.dispose).toHaveBeenCalledTimes(1);
    expect(s.onArmed).toHaveBeenCalledTimes(1);
    f.home.resolve();
    await flush();
    expect(s.onArmed).toHaveBeenCalledTimes(1);
    expect(s.c.state).toBe('armed');
  });

  it('a null prepare counts a failure', async () => {
    const s = setup();
    await toPrep(s);
    s.prepares[0].resolve(null);
    await flush();
    expect(s.c.state).toBe('armed');
    expect(s.onArmed).toHaveBeenCalledTimes(1);
    // eslint-disable-next-line no-console -- asserting the one debug line
    expect(console.debug).toHaveBeenCalledTimes(1);
  });

  it('a rejected prepare counts a failure', async () => {
    const s = setup();
    await toPrep(s);
    s.prepares[0].reject(new Error('boom'));
    await flush();
    expect(s.c.state).toBe('armed');
    expect(s.onArmed).toHaveBeenCalledTimes(1);
    // eslint-disable-next-line no-console -- asserting the one debug line
    expect(console.debug).toHaveBeenCalledTimes(1);
  });

  it('a show() that throws counts as a failure and leaves nothing behind', async () => {
    const s = setup();
    const takeovers: ReturnType<typeof fakeTakeover>[] = [];
    // Past the start time, so every prepared takeover morphs the moment it arrives.
    await vi.advanceTimersByTimeAsync(IDLE_START_AT_MS);
    for (let i = 0; i < IDLE_MAX_FAILURES; i++) {
      const f = fakeTakeover();
      f.t.show.mockImplementation(() => {
        throw new Error('show failed');
      });
      takeovers.push(f);
      s.onArmed.mockClear();
      s.c.begin(0);
      s.prepares[i].resolve(f.t);
      await flush();
      expect(s.c.state).toBe('armed');
      expect(f.t.dispose).toHaveBeenCalledTimes(1);
      expect(s.onArmed).toHaveBeenCalledTimes(1);
    }
    // eslint-disable-next-line no-console -- asserting the debug line per failure
    expect(console.debug).toHaveBeenCalledTimes(IDLE_MAX_FAILURES);
    s.c.begin(0);
    expect(s.engine.prepare).toHaveBeenCalledTimes(IDLE_MAX_FAILURES);
    expect(s.c.state).toBe('armed');
  });

  it('stops trying after IDLE_MAX_FAILURES', async () => {
    const s = setup();
    for (let i = 0; i < IDLE_MAX_FAILURES; i++) {
      s.c.begin(0);
      s.prepares[i].resolve(null);
      await flush();
    }
    expect(s.engine.prepare).toHaveBeenCalledTimes(IDLE_MAX_FAILURES);
    s.onArmed.mockClear();
    s.c.begin(0);
    expect(s.engine.prepare).toHaveBeenCalledTimes(IDLE_MAX_FAILURES);
    expect(s.c.state).toBe('armed');
    expect(s.onArmed).toHaveBeenCalledTimes(1);
  });

  it('an aborted prepare is not a failure', async () => {
    const s = setup();
    for (let i = 0; i < IDLE_MAX_FAILURES + 1; i++) {
      s.c.begin(0);
      s.c.activity();
      s.prepares[i].resolve(null);
      await flush();
    }
    s.c.begin(0);
    expect(s.engine.prepare).toHaveBeenCalledTimes(IDLE_MAX_FAILURES + 2);
    // eslint-disable-next-line no-console -- asserting the one debug line
    expect(console.debug).not.toHaveBeenCalled();
  });

  it('dispose makes everything a no-op', async () => {
    const s = setup();
    await toPrep(s);
    const f = fakeTakeover();
    s.prepares[0].resolve(f.t);
    await flush();
    s.c.dispose();
    expect(f.t.dispose).toHaveBeenCalledTimes(1);
    expect(s.onArmed).not.toHaveBeenCalled();
    s.c.begin(0);
    s.c.activity();
    s.c.interrupt();
    s.c.dispose();
    await vi.advanceTimersByTimeAsync(IDLE_START_AT_MS);
    expect(s.engine.prepare).toHaveBeenCalledTimes(1);
    expect(f.t.show).not.toHaveBeenCalled();
    expect(f.t.dispose).toHaveBeenCalledTimes(1);
    expect(s.onArmed).not.toHaveBeenCalled();
  });
});
