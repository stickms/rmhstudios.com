/**
 * Where Explore's sections may zoom (`ExploreSections`): a wide window with motion on (`ZOOM_MEDIA`), not iOS WebKit,
 * and not Globe motion Still. The stylesheet holds the same gate (explore-sections.css); the loader (`./ref`) and the
 * stage (`./stage`) read it here. Every input is known before first paint (the media query, and the pre-paint script's
 * `html.ios-webkit` and `html[data-jelly-motion]`), so the page lays out for the zoom, or not, from the start.
 *
 * The same file holds the gate for dragging the hero map's nodes (`DRAG_MEDIA`, `dragAllowed`), which needs no width
 * and has no iOS exception, because only a mouse drags.
 */
import { motionStill } from '@/lib/appearance/prefs';

export const ZOOM_MEDIA = '(min-width: 1024px) and (prefers-reduced-motion: no-preference)';

/** Where the map's nodes may be dragged (`./stage`): wherever the reader has not asked for less motion. */
export const DRAG_MEDIA = '(prefers-reduced-motion: no-preference)';

/** True where the map's nodes may be dragged, given whether `DRAG_MEDIA` matches and the document it would draw in. */
export function dragAllowed(media: boolean, doc: Document): boolean {
  return media && !motionStill(doc);
}

/** True where the sections' camera may move, given whether `ZOOM_MEDIA` matches and the document it would draw in. */
export function zoomAllowed(media: boolean, doc: Document): boolean {
  return media && !doc.documentElement.classList.contains('ios-webkit') && !motionStill(doc);
}
