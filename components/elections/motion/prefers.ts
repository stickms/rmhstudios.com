/** True when the visitor asked for reduced motion. Always false on the server. */
export function prefersReducedMotion(): boolean {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return false;
  return window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}

/**
 * Where a pinned scene may pin: a screen with room for the whole scene, and motion allowed.
 * Phones and short windows keep the stacked layout the server rendered.
 */
export const PIN_QUERY = '(min-width: 900px) and (min-height: 640px) and (prefers-reduced-motion: no-preference)';

/** Height of the sticky masthead, so a pinned scene holds still just below it rather than under it. */
export function barOffset(): number {
  if (typeof document === 'undefined') return 0;
  return document.querySelector<HTMLElement>('.el-root .el-bar')?.offsetHeight ?? 0;
}

/** Motion allowed at any size (staged reveals, ornament draws). */
export const MOTION_QUERY = '(prefers-reduced-motion: no-preference)';
