/**
 * Propped pictures (Sprint 16, feature 11; plan §The plane model, reference F23 and E9). A post's picture (`data-fly="media"`,
 * the root of `FeedMedia`) stands up `MEDIA_TILT_DEG` about its bottom edge like a photograph propped on a desk, with a
 * `MEDIA_DEPTH` frame drawn as hatched walls (`plates.ts`). A portrait picture (at least 1.6 times as tall as wide) also
 * gets a device frame: an inset hairline at 2 % with an 18 % corner radius, on the drawing only, never on the picture.
 *
 * A picture propped by the full angle would rise over the post's text above it, and near the bottom of the screen perspective
 * would grow it past its row; so it stands as far as it can without its top edge rising above what the row holds above it
 * (`propShare`), the full angle where there is room for it. The picture itself is posed, not copied: a video or a GIF in it keeps playing by the site's own media and data-saver
 * rules, and its controls work. At most `MAX_MEDIA` at once, nearest the focus row first. Minimum quality tier 1.
 */
import { MEDIA_DEPTH, MEDIA_TILT_DEG } from '../constants';
import type { DrawingFamily } from '../types';
import { PosedSet, propShare, toRad } from './plates';

/** Propped pictures in the window, in all. */
export const MAX_MEDIA = 6;
export const MEDIA_SELECTOR = "[data-fly='media']";
export const MEDIA_TIER = 1;

/** A picture's stand (rad) and thickness (px) for the camera's rise. */
export function mediaPose(rise: number): { stand: number; depth: number } {
  const r = rise < 0 ? 0 : rise > 1 ? 1 : rise;
  return { stand: toRad(MEDIA_TILT_DEG) * r, depth: MEDIA_DEPTH * r };
}

let set: PosedSet | null = null;

export const family: DrawingFamily = {
  id: 'media',
  minTier: MEDIA_TIER,

  mount(ctx) {
    set = new PosedSet(ctx, { selector: MEDIA_SELECTOR, cap: MAX_MEDIA, device: true, ring: false });
  },

  layout(f) {
    set?.relayout(f);
  },

  frame(f) {
    const s = set;
    if (!s) return false;
    const waiting = s.watch(f);
    s.sync(f, f.vp.rtl, f.vp.w / 2);
    const want = mediaPose(f.cam.rise);
    for (const item of s.items.values()) {
      // Propped as far as the picture can stand without rising over what the row holds above it.
      const k =
        want.depth > 0
          ? propShare(
              (y, z) => f.geometry.project(item.rect.x + item.rect.w / 2, y, z, f.cam, f.vp).y,
              item.rect,
              item.row.pose.lift,
              item.ceiling,
              want.stand,
              want.depth,
            )
          : 0;
      s.pose(f, item, 0, want.stand * k, want.depth * k);
    }
    return waiting;
  },

  unmount() {
    const s = set;
    set = null;
    s?.dispose();
  },
};
