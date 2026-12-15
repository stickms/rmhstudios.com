/**
 * TEMPO: the site's one motion speed (owner 2026-12-15: "i want navigation animations and stuff to always play ... lets
 * just make them by default fast and dont change their speed").
 *
 * Every Orbit duration multiplies by `--tempo`, set once on :root in app/globals/tokens-themes.css to this same number.
 * Script-driven motion (a spring or a tween started from JS) reads it here. It is fixed: the site does not read how
 * fast the reader is moving, so a navigation's animation always plays, and always at this speed. Still and reduced
 * motion still turn the motion off.
 */
export const TEMPO = 0.6;

/** The motion speed multiplier, for script-driven motion. Constant; a function so callers stay unchanged. */
export function tempoScale(): number {
  return TEMPO;
}
