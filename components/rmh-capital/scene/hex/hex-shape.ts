/**
 * The firm's mark as numbers, shared by the still (SVG) and the 3D scene: a hexagon ring and a centre dot in a
 * 0..100 box. No three here.
 */

/** The ring: the outer hexagon, then the inner one as a hole (even-odd). */
export const HEX_RING_PATH = 'M50 4 90 27v46L50 96 10 73V27Zm0 20L27.5 37v26L50 76l22.5-13V37Z';

export const HEX_OUTER: readonly (readonly [number, number])[] = [
  [50, 4],
  [90, 27],
  [90, 73],
  [50, 96],
  [10, 73],
  [10, 27],
];
export const HEX_INNER: readonly (readonly [number, number])[] = [
  [50, 24],
  [27.5, 37],
  [27.5, 63],
  [50, 76],
  [72.5, 63],
  [72.5, 37],
];

/** The centre dot's radius in the same box. */
export const HEX_DOT_R = 10;

/** A point of the 0..100 box in centred world units (y up), scaled by `k`. */
export function hexToWorld([x, y]: readonly [number, number], k: number): [number, number] {
  return [(x - 50) * k, (50 - y) * k];
}

/** Degrees to radians. */
export const deg = (d: number) => (d * Math.PI) / 180;

/** The most the pointer tilts the mark, in each axis. */
export const HEX_TILT_DEG = 10;

/**
 * The mark's rotation at `time` seconds with the eased pointer: a slow idle sway about y (18 degrees either side,
 * every 16 seconds) plus a tilt toward the pointer of at most 10 degrees in each axis.
 */
export function hexRotation(time: number, pointer: { x: number; y: number }): { x: number; y: number } {
  const idle = deg(18) * Math.sin((time * 2 * Math.PI) / 16);
  const px = Math.max(-1, Math.min(1, pointer.x));
  const py = Math.max(-1, Math.min(1, pointer.y));
  return { x: -py * deg(HEX_TILT_DEG), y: idle + px * deg(HEX_TILT_DEG) };
}
