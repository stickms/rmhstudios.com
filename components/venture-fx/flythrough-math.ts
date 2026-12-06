/**
 * The page flythrough's arithmetic, kept pure so it can be tested without a DOM.
 *
 * In 3D the sections hang one behind another down the -Z axis, `depth` px apart, zig-zagging left and right of the
 * axis and turned slightly toward it. The camera travels down the axis with scroll and swings across so that it passes
 * square in front of each section in turn.
 */

export interface PlaneOptions {
  /** Distance between sections along Z, px. */
  depth: number;
  /** Sideways offset of alternate sections, px. */
  spread: number;
  /** Turn toward the axis, degrees. */
  turn?: number;
}

export interface Plane {
  x: number;
  y: number;
  z: number;
  /** rotateY, degrees. */
  ry: number;
}

/** Where section `i` hangs. The first is square on the axis; then they alternate sides, inline-start first. */
export function planeAt(i: number, o: PlaneOptions, dir: 1 | -1 = 1): Plane {
  const side = i === 0 ? 0 : i % 2 === 1 ? -1 : 1;
  const turn = o.turn ?? 9;
  return {
    x: side * o.spread * dir,
    y: i === 0 ? 0 : (i % 3) * 14 - 14,
    z: -i * o.depth,
    ry: -side * turn * dir,
  };
}

const smooth01 = (t: number) => {
  const x = t < 0 ? 0 : t > 1 ? 1 : t;
  return x * x * (3 - 2 * x);
};

export interface Camera {
  x: number;
  y: number;
  /** How far down the axis the camera has travelled, px (positive). */
  z: number;
  /** Fractional section index the camera is at. */
  at: number;
}

/**
 * The camera at scroll progress `p` (0..1) through `n` sections: it stands a little in front of section 0 at the start
 * and of section n - 1 at the end, and between two sections it moves along Z linearly while its sideways swing eases,
 * so each section is held square for a moment. Writes into `out`.
 */
export function cameraAt(p: number, n: number, o: PlaneOptions, dir: 1 | -1 = 1, out?: Camera): Camera {
  const cam = out ?? { x: 0, y: 0, z: 0, at: 0 };
  const count = Math.max(1, n);
  const q = Math.min(1, Math.max(0, Number.isFinite(p) ? p : 0));
  const at = q * (count - 1);
  const i = Math.min(count - 1, Math.floor(at));
  const f = at - i;
  const a = planeAt(i, o, dir);
  const b = planeAt(Math.min(count - 1, i + 1), o, dir);
  const s = smooth01((f - 0.15) / 0.7);
  cam.x = a.x + (b.x - a.x) * s;
  cam.y = a.y + (b.y - a.y) * s;
  cam.z = at * o.depth;
  cam.at = at;
  return cam;
}

/**
 * Opacity of a plane `dz` px in front of the camera (negative = still ahead, positive = already passed): full near
 * the camera, fading into the distance over `fog` px, and gone quickly once passed so it never smears across the lens.
 */
export function planeOpacity(dz: number, depth: number, fog = 3.2): number {
  if (dz > 0) return Math.max(0, 1 - dz / (depth * 0.45));
  const ahead = -dz / depth;
  return Math.max(0.12, 1 - Math.max(0, ahead - 1) / fog);
}

/** The index of the section nearest the camera at fractional position `at`. */
export function nearestSection(at: number, n: number): number {
  return Math.min(Math.max(0, n - 1), Math.max(0, Math.round(at)));
}

/** Scroll progress (0..1) that puts the camera in front of section `i` of `n`. */
export function progressFor(i: number, n: number): number {
  return n <= 1 ? 0 : Math.min(1, Math.max(0, i / (n - 1)));
}
