/**
 * Where Explore's sections may zoom (`ExploreSections`): a wide window with motion on (`ZOOM_MEDIA`), not iOS WebKit,
 * and not Globe motion Still. The stylesheet holds the same gate (explore-sections.css); the loader (`./ref`) and the
 * stage (`./stage`) read it here. Every input is known before first paint (the media query, and the pre-paint script's
 * `html.ios-webkit` and `html[data-jelly-motion]`), so the page lays out for the zoom, or not, from the start.
 */
import { motionStill } from '@/lib/appearance/prefs';

export const ZOOM_MEDIA = '(min-width: 1024px) and (prefers-reduced-motion: no-preference)';

/** True where the sections' camera may move, given whether `ZOOM_MEDIA` matches and the document it would draw in. */
export function zoomAllowed(media: boolean, doc: Document): boolean {
  return media && !doc.documentElement.classList.contains('ios-webkit') && !motionStill(doc);
}
