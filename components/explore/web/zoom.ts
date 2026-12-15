/**
 * The gate for dragging the hero map's nodes (`DRAG_MEDIA`, `dragAllowed`): wherever the reader has not chosen Still. It needs no width and has no iOS exception, because only a mouse drags. (The sections' zooming camera this
 * file also gated is gone with the Editions look.)
 */
import { motionStill } from '@/lib/appearance/prefs';

/** Where the map's nodes may be dragged (`./stage`): everywhere; Still is checked in `dragAllowed`. */
export const DRAG_MEDIA = 'all';

/** True where the map's nodes may be dragged, given whether `DRAG_MEDIA` matches and the document it would draw in. */
export function dragAllowed(media: boolean, doc: Document): boolean {
  return media && !motionStill(doc);
}
