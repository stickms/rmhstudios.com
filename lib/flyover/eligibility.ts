/**
 * Eligibility (Sprint 16, 03): whether the flyover runs on this page and, if not, why. `resolveFlyover` is pure and
 * decides in the order of plan §Eligibility; `readEligibilityInput` gathers its input in the browser. 01 calls
 * `resolveFlyover(readEligibilityInput(document, window))` at boot and again on every `setting`, `route` and
 * `toggle-page` event, so the page override below is the one piece of state this module keeps.
 *
 * The order, first match wins (the reason is what the Appearance row and the live region say):
 *   1 the browser lacks 3D transforms ............. unsupported
 *   2 the route is a full-screen game or app ...... app-route
 *   3 the page has no (enabled) surface ........... not-a-surface
 *   4 the OS asks for reduced motion (live) ....... reduced-motion
 *   5 Globe motion is Still (live) ................ still
 *   6 forced colours are active ................... forced-colors
 *   7 the setting is Off (unless this page was forced on with `?flyover=on` or the toggle) ... setting
 *   8 this page was switched off (`?flyover=off`, Shift + ~, the dock button) ................ page-toggle
 *   9 it failed earlier in this tab ............... failed
 * Reduced motion, Still and forced colours come before the setting and cannot be overridden: a page override changes
 * the member's own choice for one page, never what their device asked for.
 */
import { FLYOVER_FAILED_KEY, FLYOVER_KEY } from './constants';
import { surfaceFor } from './surfaces';
import type { FlyoverOffReason, FlyoverSetting } from './types';

export interface EligibilityInput {
  /** `CSS.supports('transform-style: preserve-3d')`. */
  supports3d: boolean;
  /** `html.app-route`: a full-screen game or app (L8). */
  appRoute: boolean;
  /** A `[data-flyover-surface]` is on the page and its route's row is enabled (or `?flyover=on` forces it). */
  surface: boolean;
  /** `prefers-reduced-motion: reduce` (O-16-3). */
  reducedMotion: boolean;
  /** Globe motion is Still (`html[data-jelly-motion='still']`). */
  still: boolean;
  /** `forced-colors: active`. */
  forcedColors: boolean;
  /** The stored setting (O-16-2). */
  setting: FlyoverSetting;
  /** This page view's override: Shift + ~, the dock toggle or `?flyover=on|off`; null when none. */
  pageOverride: FlyoverSetting | null;
  /** It failed earlier in this tab (`sessionStorage`, REF-F08). */
  failed: boolean;
}

export interface Eligibility {
  on: boolean;
  reason: FlyoverOffReason | null;
}

export function resolveFlyover(input: EligibilityInput): Eligibility {
  const off = (reason: FlyoverOffReason): Eligibility => ({ on: false, reason });
  if (!input.supports3d) return off('unsupported');
  if (input.appRoute) return off('app-route');
  if (!input.surface) return off('not-a-surface');
  if (input.reducedMotion) return off('reduced-motion');
  if (input.still) return off('still');
  if (input.forcedColors) return off('forced-colors');
  if (input.setting === 'off' && input.pageOverride !== 'on') return off('setting');
  if (input.pageOverride === 'off') return off('page-toggle');
  if (input.failed) return off('failed');
  return { on: true, reason: null };
}

/** The toggle's choice for this page view (Shift + ~, the dock button); it outranks `?flyover=`. Null when none. */
let toggled: FlyoverSetting | null = null;

/** Set by the engine when the page toggle is pressed; cleared on a new page (a route change) or a full load. */
export function setPageOverride(value: FlyoverSetting | null): void {
  toggled = value;
}

export function getPageOverride(): FlyoverSetting | null {
  return toggled;
}

/** `?flyover=on|off` from a query string; anything else (absent, `1`, `ON`) is no override. */
export function parseFlyoverParam(search: string): FlyoverSetting | null {
  let v: string | null;
  try {
    v = new URLSearchParams(search).get('flyover');
  } catch {
    return null;
  }
  return v === 'on' || v === 'off' ? v : null;
}

function matches(win: Window, query: string): boolean {
  try {
    return typeof win.matchMedia === 'function' && win.matchMedia(query).matches;
  } catch {
    return false;
  }
}

function read(store: () => Storage, key: string): string | null {
  try {
    return store().getItem(key);
  } catch {
    return null;
  }
}

/** Gathers the input in the browser (attributes, media queries, storage, the URL, the surfaces table). */
export function readEligibilityInput(doc: Document, win: Window): EligibilityInput {
  const html = doc.documentElement;
  const urlOverride = parseFlyoverParam(win.location?.search ?? '');
  let supports3d: boolean;
  try {
    const css = (win as Window & { CSS?: { supports(prop: string, value: string): boolean } }).CSS;
    supports3d = css !== undefined && css.supports('transform-style', 'preserve-3d');
  } catch {
    supports3d = false;
  }
  const hasSurface = doc.querySelector('[data-flyover-surface]') !== null;
  const row = surfaceFor(win.location?.pathname ?? '/');
  return {
    supports3d,
    appRoute: html.classList.contains('app-route'),
    // `?flyover=on` is the QA override: it runs the flyover on a marked page whose row is not enabled yet.
    surface: hasSurface && (row?.enabled === true || urlOverride === 'on'),
    reducedMotion: matches(win, '(prefers-reduced-motion: reduce)'),
    still: html.getAttribute('data-jelly-motion') === 'still',
    forcedColors: matches(win, '(forced-colors: active)'),
    setting: read(() => win.localStorage, FLYOVER_KEY) === 'off' ? 'off' : 'on',
    pageOverride: toggled ?? urlOverride,
    failed: read(() => win.sessionStorage, FLYOVER_FAILED_KEY) === '1',
  };
}
