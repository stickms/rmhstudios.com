/** Pure maths for the roster hover preview (motion/HoverPreview.tsx). */

export const PREVIEW_WIDTH = 260;
export const PREVIEW_HEIGHT = 325; // 4:5
export const PREVIEW_OFFSET = 28;
export const PREVIEW_MARGIN = 8;
export const PREVIEW_GAP = 12;
export const MAX_TILT = 6;

/** Rotation in degrees from horizontal pointer velocity (px per ms), clamped to +-6. */
export function tiltFromVelocity(vx: number): number {
  if (!Number.isFinite(vx)) return 0;
  return Math.max(-MAX_TILT, Math.min(MAX_TILT, vx * 4));
}

/** The hovered row's words, in viewport pixels: the frame must never sit on them. */
export interface AvoidBox {
  /** Far edge of the row's text (its right edge; the frame goes beyond it). */
  right: number;
  top: number;
  bottom: number;
}

/**
 * Top-left of the frame for a pointer at (px, py): to the pointer's right, or its
 * left when the right side would leave the viewport, then clamped inside it.
 * With `avoid`, the frame starts past the row's text; when there is no room
 * there it drops below the row (or above it), so the hovered words stay readable.
 */
export function framePosition(px: number, py: number, vw: number, vh: number, avoid?: AvoidBox): { x: number; y: number } {
  const w = PREVIEW_WIDTH;
  const h = PREVIEW_HEIGHT;
  const maxX = Math.max(PREVIEW_MARGIN, vw - w - PREVIEW_MARGIN);
  const maxY = Math.max(PREVIEW_MARGIN, vh - h - PREVIEW_MARGIN);
  if (avoid) {
    const beside = Math.max(px + PREVIEW_OFFSET, avoid.right + PREVIEW_OFFSET);
    if (beside <= maxX) return { x: beside, y: Math.min(maxY, Math.max(PREVIEW_MARGIN, py - h / 2)) };
    const below = avoid.bottom + PREVIEW_GAP;
    const y = below <= maxY ? below : Math.max(PREVIEW_MARGIN, avoid.top - PREVIEW_GAP - h);
    return { x: Math.min(maxX, Math.max(PREVIEW_MARGIN, px + PREVIEW_OFFSET)), y };
  }
  let x = px + PREVIEW_OFFSET;
  if (x + w > vw - PREVIEW_MARGIN) x = px - PREVIEW_OFFSET - w;
  return {
    x: Math.min(maxX, Math.max(PREVIEW_MARGIN, x)),
    y: Math.min(maxY, Math.max(PREVIEW_MARGIN, py - h / 2)),
  };
}
