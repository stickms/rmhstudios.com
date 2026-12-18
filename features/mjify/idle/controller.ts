/**
 * The takeover's state machine (spec 8.1): armed -> prep -> waiting -> morph -> settled -> return -> armed, with a
 * scroll taking morph or settled to mosh (spec 8.4), which leaves by return or by wearing out. It knows
 * nothing about pages or canvases; the engine and the clock are injected so the whole timeline is unit-tested.
 */
import { IDLE_MAX_FAILURES, IDLE_START_AT_MS } from '../engine/constants';
import type { IdleController, IdleEngine, IdleEnv, IdleState, PreparedTakeover } from './types';

export function createIdleController(engine: IdleEngine, env: IdleEnv): IdleController {
  let state: IdleState = 'armed';
  let failures = 0;
  let disposed = false;
  // Bumped by every begin(): an async continuation from an earlier run must not touch a later one.
  let epoch = 0;
  let abort: AbortController | null = null;
  let takeover: PreparedTakeover | null = null;
  let timer: number | null = null;

  const rearm = (notify: boolean) => {
    state = 'armed';
    if (notify) controller.onArmed?.();
  };

  const clearTimer = () => {
    if (timer !== null) env.clearTimeout(timer);
    timer = null;
  };

  const dropTakeover = () => {
    const t = takeover;
    takeover = null;
    t?.dispose();
  };

  // Everything pending is released and the state is armed; the caller decides whether the mount is told.
  const teardown = (notify: boolean) => {
    if (state === 'armed') return;
    if (state === 'prep') abort?.abort();
    clearTimer();
    dropTakeover();
    epoch++;
    rearm(notify);
  };

  const fail = (reason: unknown) => {
    failures++;
    // eslint-disable-next-line no-console -- a declined takeover is routine; one debug line, never an error
    console.debug('idle takeover declined', reason);
    rearm(true);
  };

  const startMorph = (t: PreparedTakeover) => {
    timer = null;
    state = 'morph';
    try {
      t.show(() => {
        if (takeover === t && state === 'morph') state = 'settled';
      });
    } catch (err) {
      dropTakeover();
      epoch++;
      fail(err);
    }
  };

  const controller: IdleController = {
    get state() {
      return state;
    },
    onArmed: null,

    begin(idleSince) {
      if (disposed || state !== 'armed') return;
      if (failures >= IDLE_MAX_FAILURES || !env.preconditionsOk()) {
        controller.onArmed?.();
        return;
      }
      state = 'prep';
      const run = ++epoch;
      const ac = new AbortController();
      abort = ac;
      const stale = () => run !== epoch || ac.signal.aborted;

      let pending: Promise<PreparedTakeover | null>;
      try {
        pending = engine.prepare(ac.signal);
      } catch (err) {
        pending = Promise.reject(err);
      }
      pending.then(
        (t) => {
          if (stale()) {
            t?.dispose();
            return;
          }
          if (!t) {
            fail('prepare returned nothing');
            return;
          }
          takeover = t;
          state = 'waiting';
          const wait = idleSince + IDLE_START_AT_MS - env.now();
          if (wait <= 0) startMorph(t);
          else timer = env.setTimeout(() => startMorph(t), wait);
        },
        (err) => {
          if (!stale()) fail(err);
        },
      );
    },

    scrolled() {
      if (disposed) return;
      if (state !== 'morph' && state !== 'settled' && state !== 'mosh') {
        controller.activity();
        return;
      }
      const t = takeover;
      const run = epoch;
      let ok: boolean;
      try {
        ok =
          !!t &&
          t.scroll(() => {
            // Worn out: every block has given way to the live page.
            if (run !== epoch || takeover !== t || state !== 'mosh') return;
            takeover = null;
            epoch++;
            rearm(true);
          });
      } catch {
        ok = false;
      }
      if (ok) state = 'mosh';
      else controller.activity();
    },

    activity() {
      if (disposed || state === 'return') return;
      if (state === 'morph' || state === 'settled' || state === 'mosh') {
        const t = takeover;
        const run = epoch;
        state = 'return';
        if (!t) return;
        void (async () => {
          try {
            await t.returnHome();
          } catch {
            // returnHome promises not to reject; a page that is clear is all that matters here.
          }
          if (run !== epoch || state !== 'return') return;
          takeover = null;
          epoch++;
          rearm(true);
        })();
        return;
      }
      teardown(true);
    },

    interrupt() {
      if (disposed) return;
      teardown(true);
    },

    dispose() {
      if (disposed) return;
      teardown(false);
      disposed = true;
      controller.onArmed = null;
    },
  };

  return controller;
}
