import { motionStill } from '@/lib/appearance/prefs';
/** True under the site's Still motion setting. Always false on the server. */
export function prefersReducedMotion(): boolean {
  return motionStill();
}

/**
 * Where a pinned scene may pin: a screen with room for the whole scene (and motion allowed: callers check Still).
 * Phones and short windows keep the stacked layout the server rendered.
 */
export const PIN_QUERY = '(min-width: 900px) and (min-height: 640px)';

/** Height of the sticky masthead, so a pinned scene holds still just below it rather than under it. */
export function barOffset(): number {
  if (typeof document === 'undefined') return 0;
  return document.querySelector<HTMLElement>('.el-root .el-bar')?.offsetHeight ?? 0;
}

/** Any size (staged reveals, ornament draws); Still is checked by the caller (`reduced`). */
export const MOTION_QUERY = 'all';
