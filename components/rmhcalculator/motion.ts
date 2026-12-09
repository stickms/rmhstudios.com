/**
 * RMH Calculator motion: the one source for the calculator's durations and staggers (spec
 * docs/superpowers/specs/2026-12-09-rmhcalculator-redesign.md section 6.1).
 *
 * Every value is in milliseconds and was taken from a measured reference (components/rmhcalculator/REFERENCES.md):
 * Marble Imaging's ladder (240, 450, 600, 2400 ms on one expo-out curve), AI for Devs' live trace (70 ms fills, 300 ms
 * row wash, 400 ms in and 140 ms out) and The Exponential Edition's drawn graph (the 4 s travelling pulse, the 1.1 s
 * three-dot mark). The CSS twins are the `--calc-t-*` and `--calc-stagger-*` custom properties in
 * `styles/base.css`; `__tests__/motion-tokens.test.ts` fails when the two differ.
 *
 * The shared curve lives in `lib/motion.ts` (`EASE.outExpo`, the site token `--ease-out-expo`); these durations are the
 * calculator's own, so they live beside it, as RMH Cars keeps its own in `components/rmh-cars/motion/`.
 */
import { useEffect, useState } from 'react';
import { EASE } from '@/lib/motion';
import { motionStill } from '@/lib/appearance/prefs';

/** A key's pressed fill and 2px travel, linear. */
export const T_PRESS = 70;
/** The old answer leaving, on `--ease-exit-in`. */
export const T_EXIT = 140;
/** A key's hover edge; the reticle readout's fade. */
export const T_HOVER = 200;
/** Key release, the choice thumb, the sprocket advance, the tape strip opening. */
export const T_ANSWER = 240;
/** The newest tape row's wash and a changed notebook result's wash. */
export const T_WASH = 300;
/** A new answer's lines, a ledger row, a tab's panel, a notebook result landing. */
export const T_LAND = 400;
/** The answer's value wiping in; the registration marks' sweep. */
export const T_WIPE = 450;
/** Axes and the readout's rule on arrival. */
export const T_ARRIVE = 600;
/** The pen drawing a single-run series. */
export const T_DRAW = 2400;
/** The pen drawing a series with breaks, linear across x (a pen that lifts should not take longer in total). */
export const T_DRAW_RUNS = 1600;
/** Answer, exact form and each step, one after the other. */
export const STAGGER_LINE = 120;
/** Keypad rows on arrival. */
export const STAGGER_ROW = 40;
/** Between drawn series. */
export const STAGGER_PEN = 200;
/** The live dot's hard blink. */
export const T_LIVE = 1600;
/** The tape's write head. */
export const T_CARET = 1100;
/** The three-dot working mark's loop (its dots 150 ms apart). */
export const T_DOTS = 1100;
/** The plotting pulse's trip along a guide (two phases, 0 and -2 s). */
export const T_TRAVEL = 4000;

/** Readable aliases the plot reads. */
export const DRAW_MS = T_DRAW;
export const DRAW_RUNS_MS = T_DRAW_RUNS;
export const PEN_STAGGER_MS = STAGGER_PEN;

/**
 * The twins of `styles/base.css`, by custom property. The motion-tokens test walks this map, so a token added here
 * without its CSS twin (or the reverse) fails.
 */
export const CSS_TWINS: Record<string, number> = {
  '--calc-t-press': T_PRESS,
  '--calc-t-exit': T_EXIT,
  '--calc-t-hover': T_HOVER,
  '--calc-t-answer': T_ANSWER,
  '--calc-t-wash': T_WASH,
  '--calc-t-land': T_LAND,
  '--calc-t-wipe': T_WIPE,
  '--calc-t-arrive': T_ARRIVE,
  '--calc-t-draw': T_DRAW,
  '--calc-t-draw-runs': T_DRAW_RUNS,
  '--calc-t-live': T_LIVE,
  '--calc-t-caret': T_CARET,
  '--calc-t-dots': T_DOTS,
  '--calc-t-travel': T_TRAVEL,
  '--calc-stagger-line': STAGGER_LINE,
  '--calc-stagger-row': STAGGER_ROW,
  '--calc-stagger-pen': STAGGER_PEN,
};

/** SMIL `keySplines` for the pen head: the expo-out curve as four numbers. */
export const KEY_SPLINES = EASE.outExpo.join(' ');

const REDUCE = '(prefers-reduced-motion: reduce)';

/**
 * The still path (spec 6.2, 6.7): the Globe motion setting Still (`html[data-jelly-motion='still']`) or the system's
 * reduce-motion setting. The stylesheets gate every animation and transition on the same two, so script that starts
 * motion (the SMIL pen head, the plotting pulses, the keystroke echo, the elapsed clock's rate, a smooth scroll) reads
 * this first.
 */
export function calcStill(): boolean {
  if (typeof window === 'undefined') return true;
  return motionStill() || (typeof window.matchMedia === 'function' && window.matchMedia(REDUCE).matches);
}

/**
 * `calcStill()` as state, updated when the setting or the preference changes. It drives effects and timers only, never
 * markup the server renders, so the first client render agrees with the server (false) and the effect corrects it.
 */
export function useCalcStill(): boolean {
  const [still, setStill] = useState(false);
  useEffect(() => {
    const read = () => setStill(calcStill());
    read();
    const mq = typeof window.matchMedia === 'function' ? window.matchMedia(REDUCE) : null;
    mq?.addEventListener('change', read);
    const obs = typeof MutationObserver === 'undefined' ? null : new MutationObserver(read);
    obs?.observe(document.documentElement, { attributes: true, attributeFilter: ['data-jelly-motion'] });
    return () => {
      mq?.removeEventListener('change', read);
      obs?.disconnect();
    };
  }, []);
  return still;
}
