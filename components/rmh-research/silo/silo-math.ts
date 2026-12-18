/**
 * The silo's arithmetic: where every sheet hangs, how far the reader may tilt, how the room settles. Pure numbers,
 * no three.js and no DOM, so the tests can hold it and the page can read a constant without loading the scene.
 *
 * Lengths are in metres. Heights are measured from the old floor line (y = 0); the floor itself now sits lower
 * (`FLOOR_Y`) so the row under the ring hangs clear of it.
 */
import { clamp } from '@/lib/core/math';

export const TAU = Math.PI * 2;

/** The six sections, and the six sheets of the row under the ring. */
export const SECTIONS = 6;
/** Sheets a section may show: two rows of six. */
export const SECTION_SLOTS = 12;
/** Columns round the wall. The ring takes the even ones. */
export const COLS = 12;
/** The angle between two neighbouring columns. */
export const COL_ANGLE = TAU / COLS;

/** The silo's radius and height. */
export const RADIUS = 4.5;
export const HEIGHT = 110;
/** The reader's eye. The camera never leaves this height: the sheets come down to it. */
export const EYE = 2.6;
/** How far behind the silo's axis the reader stands, and how far in front of it while reading. */
export const BACK = 1.3;
export const READ_FORWARD = 1.75;
/** The resting tilt, looking a little up the shaft. */
export const PITCH = 0.3;
/** The highest the reader may look. */
export const PITCH_MAX = PITCH + 1.25;
/** Where the reader looks on arrival, before the view comes down to the ring. */
export const ARRIVAL_PITCH = 1.2;

/** A sheet's width and height. */
export const SHEET_W = 1.9;
export const SHEET_H = 2.6;
/** The gap between a sheet and the wall. */
export const SHEET_OFF = 0.045;

/** The height between two rows, and between two sections' first rows. */
export const ROW_H = 3;
export const LEVEL_H = 6;
/** The ring's centre line, half a metre above the eye. */
export const RING_Y = EYE + 0.5;
/** The row under the ring. */
export const BELOW_Y = RING_Y - ROW_H;
/**
 * The floor. The row under the ring ends at BELOW_Y - SHEET_H / 2 = -1.2. The tilt clamp stops the bottom of the
 * frame `FLOOR_CLEAR` above the floor, at -2.5 straight ahead. That is lower than the sheets' feet on purpose: the
 * bottom of the frame meets the wall higher to either side, and the two sheets one column off centre have to show
 * whole on a wide window.
 */
export const FLOOR_Y = -3;
export const FLOOR_CLEAR = 0.5;

/**
 * The site's name, painted on the concrete. Its line runs in the gap between the ring and the row above it, over
 * the blank sheet, which is straight ahead on arrival. That gap is the one strip of wall in the arrival view that
 * no sheet ever rests on: the rows are `ROW_H` apart and a sheet is `SHEET_H` tall, and every level lowers the
 * sheets by a whole number of rows, so the same strip is bare at every level and under every column. The wall does
 * not turn when the sheets drift, so the name stays in the middle of the view until the reader turns the room. It
 * is painted `NAME_COPIES` times round the wall, so a turn of the room finds it again.
 */
export const NAME_Y = RING_Y + ROW_H / 2;
/** The painted patch is as tall as the gap; the letters keep clear of its edges (`NAME_FILL`). */
export const NAME_H = ROW_H - SHEET_H;
export const NAME_W = 2.3;
export const NAME_FILL = 0.62;
export const NAME_COPIES = 3;
/** The patch's drawing, in pixels (half of each on a weak device). */
export const NAME_PX_W = 1024;
export const NAME_PX_H = 178;

/**
 * The words painted beside the name (Light, Motion, the account, the studio). They stand in the name's own strip of
 * bare wall, two to each side of it, so they are clear of every sheet at every level for the reason the name is.
 * Each has a patch `DECAL_W` wide; `DECAL_OFFSETS` is each patch's centre, in metres along the wall from the middle
 * of the name, in reading order. Their letters are smaller than the name's (`DECAL_FILL`), so the line does not
 * read as one sentence. A click counts a little above and below the strip (`DECAL_HIT_H`); where a sheet hangs
 * there the sheet has the click.
 */
export const DECAL_W = 1;
export const DECAL_FILL = 0.44;
export const DECAL_OFFSETS: readonly number[] = [-3.05, -1.95, 1.95, 3.05];
export const DECAL_HIT_H = NAME_H + 0.08;
export const DECAL_PX_W = Math.round((NAME_PX_W * DECAL_W) / NAME_W);

/**
 * The angle round the wall of decal `index` (0 to 3) beside name copy `copy`. Screen right is a falling angle. Under
 * 'rtl' the order mirrors, so the first word is on the right.
 */
export const decalTheta = (index: number, copy: number, rtl: boolean): number => {
  const off = DECAL_OFFSETS[index] ?? 0;
  return Math.PI + (copy * TAU) / NAME_COPIES - (rtl ? -off : off) / RADIUS;
};

/** How far the pointer and the idle sway may move the view, in radians of tilt. The clamp's margin has to cover it. */
export const SWAY_PITCH = 0.05 * 0.5 + 0.004;

/** The turn spring: stiffness and damping, per second squared and per second. */
export const TURN_K = 26;
export const TURN_C = 8.4;

/** A small sheet's drawing, in its own units. */
export const SHEET_PX_W = 560;
export const SHEET_PX_H = 764;

/** `n` modulo `m`, never negative. */
export const mod = (n: number, m: number): number => ((n % m) + m) % m;

/** The angle equal to `a` (a whole number of turns away) that lies nearest `ref`. */
export const nearAngle = (a: number, ref: number): number => a + Math.round((ref - a) / TAU) * TAU;

/** An angle brought into (-PI, PI]. */
export const wrapAngle = (a: number): number => {
  const w = mod(a + Math.PI, TAU) - Math.PI;
  return w === -Math.PI ? Math.PI : w;
};

/** The nearest whole column to a turn, then moved by `columns`. */
export const turnByColumns = (target: number, columns: number): number =>
  Math.round(target / COL_ANGLE) * COL_ANGLE + columns * COL_ANGLE;

export type Slot = {
  /** 0 to 11 round the wall. */
  col: number;
  /** -1 for the row under the ring, 0 for the ring, 1 and up for the stacks. Orders the arrival. */
  row: number;
  /** The height of the sheet's centre at rest. */
  y: number;
};

/** The first row of section `k` (0 to 5). */
export const sectionBaseY = (k: number): number => RING_Y + ROW_H + k * LEVEL_H;

/** The ring: section `k`'s sheet at eye level, on the even columns. */
export const ringSlot = (k: number): Slot => ({ col: mod(k * 2, COLS), row: 0, y: RING_Y });

/**
 * Sheet `i` (0 to 11) of section `k`. Each section is two rows of six, every other column, and the two rows are
 * offset by one column: a checkerboard. The lower row takes the odd columns, so it never sits right over a ring
 * sheet, and the upper row takes the even ones.
 */
export const sectionSlot = (k: number, i: number): Slot => {
  const r = Math.floor(i / SECTIONS);
  return { col: (i % SECTIONS) * 2 + ((r + 1) % 2), row: 1 + k * 2 + r, y: sectionBaseY(k) + r * ROW_H };
};

/** The row under the ring: six sheets on the odd columns. */
export const belowSlot = (i: number): Slot => ({ col: mod(i * 2 + 1, COLS), row: -1, y: BELOW_Y });

/**
 * Where a guest sheet hangs: a sheet for a page that has no sheet of its own on the wall. Each row is a
 * checkerboard, so every second cell of it is bare. The guest takes the bare cell nearest straight ahead in the
 * first row of section `sectionIndex`, or in the row under the ring when that is null. `facing` is the room's turn
 * plus the sheets' drift. No record ever rests in the cell it returns.
 */
export const guestSlot = (sectionIndex: number | null, facing: number): Slot => {
  const col = mod(Math.round(facing / COL_ANGLE / 2) * 2, COLS);
  return sectionIndex === null
    ? { col, row: -1, y: BELOW_Y }
    : { col, row: 1 + sectionIndex * 2, y: sectionBaseY(sectionIndex) };
};

/** The angle round the wall of a column, before the room's drift is added. */
export const colAngle = (col: number): number => Math.PI - col * COL_ANGLE;

/** The turn that puts a sheet at angle `theta` straight ahead, nearest the present turn. */
export const facingTurn = (theta: number, turn: number): number => nearAngle(Math.PI - theta, turn);

/**
 * The camera heights the scroll rests at. Level 0 is the ring; level k (1 to 6) brings section k - 1 down so its
 * first row sits where the ring sat. The camera does not rise: the scene lowers every sheet by `level - EYE`.
 */
export const LEVELS: readonly number[] = [
  EYE,
  ...Array.from({ length: SECTIONS }, (_, k) => sectionBaseY(k) - 0.5),
];

export const levelHeight = (level: number): number => LEVELS[clamp(Math.round(level), 0, SECTIONS)] ?? EYE;

/** The level whose height is nearest `h`. */
export const levelOf = (h: number): number => {
  let best = 0;
  let gap = Infinity;
  LEVELS.forEach((v, k) => {
    const d = Math.abs(v - h);
    if (d < gap) {
      gap = d;
      best = k;
    }
  });
  return best;
};

/** The highest the free scroll may go: two metres past the last level. */
export const SCROLL_MAX = (LEVELS[SECTIONS] ?? EYE) + 2;

/** The vertical field of view for a window's shape: wider on a tall window so a whole sheet still fits. */
export const fovFor = (aspect: number): number => (aspect < 0.8 ? 76 : aspect < 1.25 ? 68 : 62);

const rad = (deg: number): number => (deg * Math.PI) / 180;

/** The furthest the reader stands behind the axis to see the ring's neighbours whole. */
export const BACK_MAX = 3.6;

/**
 * How far behind the axis the reader stands for a window's shape. The ring's neighbours hang 60 degrees round the
 * wall; on a wide window the frame's sides cut them off at `BACK`, so the reader steps back until the neighbours'
 * outer edges fit (with a little air), no further than `BACK_MAX`. A tall window cannot show them whole at any
 * distance, so it keeps `BACK`; the two ends blend from 0.8 to 1.25. Pure.
 */
export const backFor = (aspect: number, fov: number = fovFor(aspect)): number => {
  const th = Math.tan(rad(fov) / 2) * aspect;
  const a = 2 * COL_ANGLE;
  const x = RADIUS * Math.sin(a) + (SHEET_W / 2) * Math.cos(a);
  const z = RADIUS * Math.cos(a) - (SHEET_W / 2) * Math.sin(a);
  const need = Math.min(BACK_MAX, Math.max(BACK, x / (0.94 * th) - z));
  const t = clamp((aspect - 0.8) / (1.25 - 0.8), 0, 1);
  return BACK + (need - BACK) * t * t * (3 - 2 * t);
};

/**
 * The lowest point of wall inside the frame for a tilt, standing `BACK` behind the axis. It walks the bottom edge
 * of the frame and follows each ray to the wall. `pitch` is up when positive; `fov` is vertical, in degrees.
 */
export const lowestWallY = (pitch: number, fov: number, aspect: number, back = BACK): number => {
  const tv = Math.tan(rad(fov) / 2);
  const th = tv * aspect;
  const s = Math.sin(pitch);
  const c = Math.cos(pitch);
  // the bottom edge of the frame: y = -1 in the camera's own space, turned up by the tilt
  const dy = -tv * c + s;
  const dz = -tv * s - c;
  let low = Infinity;
  const steps = 16;
  for (let i = 0; i <= steps; i++) {
    const dx = (i / steps) * th;
    // the camera stands at z = back and looks along -z; the wall is the circle of radius RADIUS
    const a = dx * dx + dz * dz;
    const b = 2 * back * dz;
    const k = back * back - RADIUS * RADIUS;
    const disc = b * b - 4 * a * k;
    if (a < 1e-9 || disc < 0) continue;
    const t = (-b + Math.sqrt(disc)) / (2 * a);
    if (t > 0) low = Math.min(low, EYE + dy * t);
  }
  return low;
};

/**
 * The lowest tilt allowed: the one that brings the bottom of the frame to `FLOOR_CLEAR` above the floor, with the
 * sway's share kept back. Found by bisection, because the frame's corners matter on a wide window.
 */
export const minPitch = (fov: number, aspect: number, back = BACK): number => {
  const want = FLOOR_Y + FLOOR_CLEAR;
  let lo = -1.2;
  let hi = PITCH;
  if (lowestWallY(hi, fov, aspect, back) < want) return hi;
  for (let i = 0; i < 40; i++) {
    const mid = (lo + hi) / 2;
    if (lowestWallY(mid, fov, aspect, back) < want) lo = mid;
    else hi = mid;
  }
  return hi;
};

/** Both ends of the tilt the reader may set by dragging, as an offset from the resting tilt. */
export const lookRange = (fov: number, aspect: number, back = BACK): { min: number; max: number } => ({
  min: Math.min(0, minPitch(fov, aspect, back) - PITCH),
  max: PITCH_MAX - PITCH,
});

/** One step of a damped spring. Returns the new place and speed. */
export const springStep = (
  x: number,
  v: number,
  target: number,
  dt: number,
  k = TURN_K,
  c = TURN_C,
): { x: number; v: number } => {
  const nv = v + ((target - x) * k - v * c) * dt;
  return { x: x + nv * dt, v: nv };
};

/** The share of a gap closed in `dt` seconds at `rate` per second. */
export const approach = (dt: number, rate: number): number => 1 - Math.exp(-dt * rate);

/** The height of the view at a distance, for a vertical field of view in degrees. */
export const viewHeightAt = (distance: number, fov: number): number => 2 * distance * Math.tan(rad(fov) / 2);

/** How high a sheet starts on arrival, and how long it waits, by its place. */
export const arrivalDrop = (slot: Slot): { y: number; delay: number } => ({
  y: slot.y + 42 + ((slot.col * 5) % 7) * 3,
  delay: 1 + Math.max(0, slot.row) * 0.55 + ((slot.col * 7) % 12) * 0.09,
});

/** The same for a section whose sheets were replaced: a shorter fall, one after another. */
export const refillDrop = (slot: Slot, i: number): { y: number; delay: number } => ({
  y: slot.y + 30 + ((i * 5) % 7) * 2,
  delay: 0.5 + i * 0.14,
});

/** A cubic bezier easing through (0,0), (x1,y1), (x2,y2), (1,1), as CSS writes it. */
export const cubicBezier = (x1: number, y1: number, x2: number, y2: number): ((x: number) => number) => {
  const curve = (a: number, b: number, t: number) => 3 * a * (1 - t) * (1 - t) * t + 3 * b * (1 - t) * t * t + t * t * t;
  return (x) => {
    if (x <= 0) return 0;
    if (x >= 1) return 1;
    let lo = 0;
    let hi = 1;
    for (let i = 0; i < 24; i++) {
      const mid = (lo + hi) / 2;
      if (curve(x1, x2, mid) < x) lo = mid;
      else hi = mid;
    }
    return curve(y1, y2, (lo + hi) / 2);
  };
};

/**
 * The drawing buffer's pixel ratio: the device's, capped (1 on a weak device, 2 otherwise) and capped again so the
 * buffer stays near `maxPixels`.
 */
export const pixelRatioFor = (width: number, height: number, device: number, lite: boolean, maxPixels = 2.5e6): number => {
  const cap = lite ? 1 : 2;
  const byArea = Math.sqrt(maxPixels / Math.max(1, width * height));
  return Math.max(0.5, Math.min(device || 1, cap, byArea));
};

/* ---------- a sheet held at the reader ---------- */

/** A rectangle in CSS pixels from the top left of the frame. The same shape as `SiloRect` in silo-types.ts. */
export type Rect = { x: number; y: number; width: number; height: number };

/**
 * A travelling sheet's progress runs from 0 on the wall to 1 held. It is lifting until `HOLD_LIFT`, turning until
 * it is edge-on at `HOLD_EDGE`, and arriving after that.
 */
export const HOLD_LIFT = 0.16;
export const HOLD_EDGE = 0.5;

export const holdPhase = (p: number): 'room' | 'leaving' | 'turning' | 'arriving' | 'held' =>
  p <= 0 ? 'room' : p < HOLD_LIFT ? 'leaving' : p < HOLD_EDGE ? 'turning' : p < 1 ? 'arriving' : 'held';

/**
 * How far in front of the camera a sheet `SHEET_W` wide stands when it is `rectWidthPx` wide on a frame
 * `viewportWidthPx` wide. Both widths are CSS pixels; only their ratio matters, so the device's pixel ratio does
 * not come into it. `fov` is vertical, in degrees.
 */
export const holdDistance = (rectWidthPx: number, viewportWidthPx: number, fov: number, aspect: number): number =>
  (SHEET_W * viewportWidthPx) / (Math.max(1, rectWidthPx) * 2 * Math.tan(rad(fov) / 2) * aspect);

/**
 * The held pose in the camera's own space (x right, y up, looking along -z): the sheet's centre, its distance and
 * its size in metres. The sheet faces the camera square and covers `rect` exactly. A rectangle taller than the
 * frame makes a sheet longer than the view, which is right: the page is that long.
 */
export const holdPose = (
  rect: Rect,
  viewport: { width: number; height: number },
  fov: number,
): { x: number; y: number; distance: number; width: number; height: number } => {
  const aspect = viewport.width / viewport.height;
  const distance = holdDistance(rect.width, viewport.width, fov, aspect);
  const perPx = SHEET_W / Math.max(1, rect.width);
  return {
    x: (rect.x + rect.width / 2 - viewport.width / 2) * perPx,
    y: (viewport.height / 2 - rect.y - rect.height / 2) * perPx,
    distance,
    width: SHEET_W,
    height: rect.height * perPx,
  };
};

/** The product `a * b` of two 4 x 4 matrices, each sixteen numbers column by column as three.js and CSS keep them. */
export const mat4Multiply = (a: ArrayLike<number>, b: ArrayLike<number>): number[] => {
  const out = new Array<number>(16).fill(0);
  for (let c = 0; c < 4; c++) {
    for (let r = 0; r < 4; r++) {
      let v = 0;
      for (let k = 0; k < 4; k++) v += (a[k * 4 + r] ?? 0) * (b[c * 4 + k] ?? 0);
      out[c * 4 + r] = v;
    }
  }
  return out;
};

/**
 * The CSS matrix that draws an element as a sheet in the room, through the scene's own camera.
 *
 * `model` places a unit sheet in the world: the square from -0.5 to 0.5 in x and y, facing +z, so it carries the
 * sheet's size as its scale. `viewProjection` is the camera's projection times its view. `rect` is the element's
 * box when it has no transform, and `viewport` is the frame the camera draws into (the canvas's CSS box); both are
 * CSS pixels from the frame's top left. The device's pixel ratio does not come into it: the camera's picture is
 * the same at any buffer size.
 *
 * The matrix is for `transform-origin: 0 0`, the box's top left corner. It takes a point of the element, in
 * pixels from that corner, to where the camera sees the same point of the sheet, again in pixels from that corner,
 * and CSS does the perspective division. The element is flat, so depth is left alone (the third row and column are
 * the identity's): nothing is clipped or reordered by depth. It is scaled so its last number is 1, which makes it
 * the identity when the sheet stands at the held pose for `rect`.
 */
export const sheetMatrix = (
  viewProjection: ArrayLike<number>,
  model: ArrayLike<number>,
  rect: Rect,
  viewport: { width: number; height: number },
): number[] => {
  const m = mat4Multiply(viewProjection, model);
  const col = (c: number, k: number): number => m[c * 4 + k] ?? 0;
  // the element's x, its y (down) and its corner, each as a point of clip space
  const along = [0, 1, 2, 3].map((k) => col(0, k) / rect.width);
  const down = [0, 1, 2, 3].map((k) => -col(1, k) / rect.height);
  const corner = [0, 1, 2, 3].map((k) => col(3, k) - col(0, k) / 2 + col(1, k) / 2);
  // clip space to pixels from the element's corner, kept homogeneous
  const toPx = (v: number[]): [number, number, number] => {
    const w = v[3] ?? 0;
    return [(((v[0] ?? 0) + w) * viewport.width) / 2 - rect.x * w, ((w - (v[1] ?? 0)) * viewport.height) / 2 - rect.y * w, w];
  };
  const a = toPx(along);
  const b = toPx(down);
  const t = toPx(corner);
  const k = Math.abs(t[2]) > 1e-12 ? 1 / t[2] : 1;
  return [a[0] * k, a[1] * k, 0, a[2] * k, b[0] * k, b[1] * k, 0, b[2] * k, 0, 0, 1, 0, t[0] * k, t[1] * k, 0, 1];
};

/**
 * `sheetMatrix` as the value of a CSS `transform`. Every number is multiplied by `SHEET_MATRIX_SCALE`, which leaves
 * the picture as it was (the matrix is homogeneous) and keeps the two perspective terms, about 0.0004 a pixel,
 * whole: Chromium reads a CSS number to six decimal places, which on a sheet 5,000 pixels long moved its far end
 * by 5 pixels (measured 2026-12-17). Scaled, the far end is within 0.01 of a pixel.
 */
export const SHEET_MATRIX_SCALE = 10000;
export const sheetMatrix3d = (
  viewProjection: ArrayLike<number>,
  model: ArrayLike<number>,
  rect: Rect,
  viewport: { width: number; height: number },
): string =>
  `matrix3d(${sheetMatrix(viewProjection, model, rect, viewport)
    .map((v) => String(Math.abs(v) < 1e-12 ? 0 : Number((v * SHEET_MATRIX_SCALE).toPrecision(12))))
    .join(',')})`;

/**
 * Rest before reacting: `to(item)` starts a timer and `fire(item)` runs only if nothing else (another item, or `to(null)`)
 * came within `ms`. The room uses it so a pointer passing over sheets loads no page ahead, and one that rests on a
 * sheet loads that sheet's page once.
 */
export function dwell<T>(ms: number, fire: (item: T) => void): { to(item: T | null): void; cancel(): void } {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const cancel = () => {
    if (timer !== undefined) clearTimeout(timer);
    timer = undefined;
  };
  return {
    to(item) {
      cancel();
      if (item === null) return;
      timer = setTimeout(() => {
        timer = undefined;
        fire(item);
      }, ms);
    },
    cancel,
  };
}
