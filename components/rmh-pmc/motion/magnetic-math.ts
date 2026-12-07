export const MAGNET_RANGE = 90;
export const MAGNET_MAX_X = 10;
export const MAGNET_MAX_Y = 8;
/** The label travels this much further than the box (1.4x in total). */
export const MAGNET_LABEL_EXTRA = 0.4;

export interface MagnetBox {
  left: number;
  top: number;
  width: number;
  height: number;
}

/** Distance from a point to a box; 0 inside it. */
export function distanceToBox(box: MagnetBox, px: number, py: number): number {
  const dx = Math.max(box.left - px, 0, px - (box.left + box.width));
  const dy = Math.max(box.top - py, 0, py - (box.top + box.height));
  return Math.hypot(dx, dy);
}

/**
 * Translation toward the pointer for a box at rest: null when the pointer is
 * further than `range` from the box, else an offset of up to `maxX` / `maxY`
 * that grows with how far the pointer is from the box centre.
 */
export function magneticOffset(
  box: MagnetBox,
  px: number,
  py: number,
  range = MAGNET_RANGE,
  maxX = MAGNET_MAX_X,
  maxY = MAGNET_MAX_Y,
): { x: number; y: number } | null {
  if (distanceToBox(box, px, py) > range) return null;
  const cx = box.left + box.width / 2;
  const cy = box.top + box.height / 2;
  const nx = (px - cx) / (box.width / 2 + range);
  const ny = (py - cy) / (box.height / 2 + range);
  const clamp = (n: number) => Math.max(-1, Math.min(1, n));
  return { x: clamp(nx) * maxX, y: clamp(ny) * maxY };
}
