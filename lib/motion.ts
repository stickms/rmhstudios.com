/**
 * Steel motion (docs/archive/2026/plans/2026-11-11-steel-design-implementation.md section 11): the durations and curves of M1 to M5
 * and nothing else. M6: nothing else animates (no page entrances, no list staggers, no hover lifts, no springs, no
 * parallax, no skeleton shimmer).
 *
 * | ID | What                        | Duration, curve                  | Here                        |
 * | -- | --------------------------- | -------------------------------- | --------------------------- |
 * | M1 | Hover and press fills       | 90 ms, ease                      | `DURATION.fast`             |
 * | M2 | Tab underline, toggle slide | 140 ms, ease                     | `DURATION.slide`            |
 * | M3 | Chrome activation (`--c`)   | 280 ms, ease                     | `DURATION.chrome`           |
 * | M4 | Globe open and close        | 360 ms, cubic-bezier(.2,0,0,1)   | `DURATION.globe`, `EASE.globe` |
 * | M5 | Overlay in and out          | 160 ms opacity, no slide         | `DURATION.overlay`, `fade` |
 * | M8 | Tab marker glide            | 240 ms, cubic-bezier(.2,0,0,1)   | `DURATION.glide`, `EASE.glide` |
 * | -- | Morph menu (ui/morph-menu.css) | 600 ms clip-path, rows from 400 ms, 80 ms stagger | `DURATION.morph*`, `EASE.inOutPower4`, `EASE.outCubic` |
 *
 * The CSS twins are `--m1` to `--m5` in `app/styles/steel-chrome.css`. M7: `prefers-reduced-motion` turns M3 and M4
 * into instant changes; the site's `<MotionConfig reducedMotion="never">` stays, so a consumer that animates M1, M2
 * or M5 needs no preference branch.
 *
 * A `data-motion="pop"` surface (a menu, popover, tooltip) opens faster than M5: opaque in M1 and unfolding by a 3%
 * `scale` over M5 on the M4 curve, out of its trigger (app/globals/page-motion.css); it closes by the M5 fade. Under
 * Still it appears at once.
 *
 * The full-screen games and apps keep their own motion in `lib/app-motion.ts` (L8).
 */
import type { Transition, Variants } from 'framer-motion';

type Bezier = [number, number, number, number];

/** Durations in **seconds**. */
export const DURATION = {
  /** M1: hover and press fills. */
  fast: 0.09,
  /** M2: tab underline, toggle slide. */
  slide: 0.14,
  /** M3: chrome activation. */
  chrome: 0.28,
  /** M4: globe open and close. */
  globe: 0.36,
  /** M5: overlay in and out. */
  overlay: 0.16,
  /**
   * M8: a tab strip's marker gliding from the old tab to the new one (components/ui/tab-glide.ts). Long enough for
   * the eye to follow a tab or two of travel, short enough that a click never waits on it: with the M4 ease-out
   * curve below, about four fifths of the distance is covered in the first 100 ms and the rest settles.
   */
  glide: 0.24,
  /** Morph menu: the panel growing out of its trigger (clip-path x and radius). Measured on primeasialeather.com, 2026-12-09. */
  morph: 0.6,
  /** Morph menu: the y clip trails x by this. Measured on primeasialeather.com, 2026-12-09. */
  morphLag: 0.04,
  /** Morph menu: rows and headings start arriving this long after open. Measured on primeasialeather.com, 2026-12-09. */
  morphRowsStart: 0.4,
  /** Morph menu: delay between one row step and the next. Measured on primeasialeather.com, 2026-12-09. */
  morphRowStagger: 0.08,
  /** Morph menu: a row's opacity fade in. Measured on primeasialeather.com, 2026-12-09. */
  morphRowFade: 0.5,
  /** Morph menu: a row's 16px rise. Measured on primeasialeather.com, 2026-12-09. */
  morphRowRise: 0.6,
  /** Morph menu: the footer slot's reveal. Measured on primeasialeather.com, 2026-12-09. */
  morphFooter: 0.6,
  /** Morph menu: the footer starts this long after open. Measured on primeasialeather.com, 2026-12-09. */
  morphFooterStart: 0.8,
  /** Morph menu: the close button's scale in. Measured on primeasialeather.com, 2026-12-09. */
  morphClose: 0.4,
  /** Morph menu: the close button starts this long after open. Measured on primeasialeather.com, 2026-12-09. */
  morphCloseStart: 0.2,
  /** Morph menu: the close label fades in from this delay (over morphClose). Measured on primeasialeather.com, 2026-12-09. */
  morphCloseLabelStart: 0.6,
  /** Morph menu: the scrim behind it, in and out. Measured on primeasialeather.com, 2026-12-09. */
  morphBackdrop: 0.4,
  /** Morph menu: the marker gliding to a row. Measured on primeasialeather.com, 2026-12-09. */
  morphMarker: 0.4,
  /** Morph menu: the marker's opacity. Measured on primeasialeather.com, 2026-12-09. */
  morphMarkerFade: 0.3,
  /** Morph menu: every row fading together on close. Measured on primeasialeather.com, 2026-12-09. */
  morphRowsOut: 0.4,
  /** Morph menu: a card's rise and clip reveal. Measured on primeasialeather.com, 2026-12-09. */
  morphCard: 0.4,
  /** Morph menu: cards start this long after their panel opens. Measured on primeasialeather.com, 2026-12-09. */
  morphCardStart: 0.4,
  /** Morph menu: delay between one card and the next. Measured on primeasialeather.com, 2026-12-09. */
  morphCardStagger: 0.04,
  /** Morph menu: a card fading as its panel closes. Measured on primeasialeather.com, 2026-12-09. */
  morphCardOut: 0.3,
} as const;

/** CSS `ease` is `cubic-bezier(.25, .1, .25, 1)`. */
const EASE_CSS: Bezier = [0.25, 0.1, 0.25, 1];

export const EASE = {
  /** `ease`: every tween except the globe's. */
  standard: EASE_CSS,
  /** M4: the globe. */
  globe: [0.2, 0, 0, 1] as Bezier,
  /** M8: the tab glide. The globe's ease-out: a fast start where the eye already is, a soft landing, no overshoot. */
  glide: [0.2, 0, 0, 1] as Bezier,
  /**
   * `--ease-out-expo` in app/globals/tokens-themes.css: leaves fast and creeps to rest. RMH Calculator's one curve
   * (its SMIL pen head reads it as `keySplines`; components/rmhcalculator/motion.ts, pinned by motion-tokens.test.ts).
   */
  outExpo: [0.16, 1, 0.3, 1] as Bezier,
  /** Morph menu: the panel's clip-path growth and the second panel's circle. Measured on primeasialeather.com, 2026-12-09. */
  inOutPower4: [0.86, 0, 0.07, 1] as Bezier,
  /** Morph menu: rows, footer, cards, marker and the close button. Measured on primeasialeather.com, 2026-12-09. */
  outCubic: [0.215, 0.61, 0.355, 1] as Bezier,
} as const;

/** M5: an overlay enters and leaves by opacity alone, in 160 ms. */
export const transition: Transition = {
  duration: DURATION.overlay,
  ease: EASE.standard,
};

/** M5: the exit is the same 160 ms. */
export const exitTransition: Transition = transition;

/** M5: opacity cross-fade. For dialogs, menus, popovers, scrims and panels. No scale, no slide. */
export const fade: Variants = {
  initial: {
    opacity: 0,
  },
  animate: {
    opacity: 1,
    transition,
  },
  exit: {
    opacity: 0,
    transition: exitTransition,
  },
};

/**
 * ── The pre-Steel runtime, deleted with it (plan 15.3, phase 6) ──────────────────────────────────────────────────
 * Not Steel tokens: the view-transition, swap-reveal and pop-presence code that is still wired reads these two.
 */

/** `ease` as a CSS timing function, for the WAAPI `easing` of the old page-swap code. */
export const SMOOTH_EASE_CSS = 'cubic-bezier(0.3, 0, 0.15, 1)';

/**
 * How long a `data-motion="pop"` surface stays mounted on close, in **milliseconds**: the M5 160 ms. The mirror of
 * `--motion-collapse` in `app/globals/page-motion.css` §7.1, which `hooks/usePopPresence.ts` counts before it lets
 * React remove a hand-rolled menu. If one moves, move the other (`lib/__tests__/motion-pop-spring.test.ts`).
 */
export const POP_COLLAPSE_MS = 160;
