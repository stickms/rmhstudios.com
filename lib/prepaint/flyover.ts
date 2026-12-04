import type { PrepaintCtx } from './types';

/**
 * Stamps `html[data-flyover='off']` when the flyover is off before the first paint: the member's setting is Off
 * (`rmh-flyover`, which holds the setting only and is absent for On), the device asks for reduced motion, or Globe
 * motion is Still (`html[data-jelly-motion]`, which the theme step stamped just before this). The attribute is
 * present only when off; `lib/appearance/prefs.ts` (`flyoverOffBeforePaint`, `applyFlyover`) keeps it in step live.
 * Runs after account-seed (which may write the key) and theme (which stamps the jelly level). Keep it under 300 B.
 */
export function flyoverStep({ html, win }: PrepaintCtx): void {
  let off =
    html.getAttribute('data-jelly-motion') === 'still' ||
    (win.matchMedia && win.matchMedia('(prefers-reduced-motion: reduce)').matches);
  try {
    off = off || localStorage.getItem('rmh-flyover') === 'off';
  } catch {
    /* storage blocked: the other two signals stand */
  }
  if (off) html.setAttribute('data-flyover', 'off');
}
