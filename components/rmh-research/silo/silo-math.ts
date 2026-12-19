/**
 * The silo's arithmetic: where every sheet hangs, how far the reader may tilt, how the room settles. Pure numbers,
 * no three.js and no DOM, so the tests can hold it and the page can read a constant without loading the scene.
 *
 * Lengths are in metres. Heights are measured from the old floor line (y = 0); the floor itself now sits lower
 * (`FLOOR_Y`) so the row under the ring hangs clear of it.
 */
import { clamp } from '@/lib/core/math';

export const TAU = Math.PI * 2;

/** Sheets in a full row of a place, and the cells of the row under the eye. */
export const SECTIONS = 6;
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

/** The height between two rows. */
export const ROW_H = 3;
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
/** The nearest an inner word may stand to the middle of the name on a tall window (the wide window's own). */
export const DECAL_INNER_MIN = 1.95;
export const DECAL_HIT_H = NAME_H + 0.08;
export const DECAL_PX_W = Math.round((NAME_PX_W * DECAL_W) / NAME_W);

/**
 * The angle round the wall of decal `index` (0 to 3) beside name copy `copy`. Screen right is a falling angle. Under
 * 'rtl' the order mirrors, so the first word is on the right.
 */
export const decalTheta = (index: number, copy: number, rtl: boolean, offsets: readonly number[] = DECAL_OFFSETS): number => {
  const off = offsets[index] ?? 0;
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

/**
 * Where a guest sheet hangs: a sheet for a page that has no sheet of its own on the wall. Every row is a checkerboard,
 * so every second cell of it is bare. The guest takes the bare cell nearest straight ahead (`facing` is the room's
 * turn plus the sheets' drift) in the row `row` of the place, or in the row under the eye when `below` is set. No
 * sheet of a place ever rests in the cell it returns: the eye row uses the even columns, row r of a place the columns
 * of parity r, and the way back the odd ones.
 */
export const guestSlot = (row: number, below: boolean, facing: number, tall = false): Slot => {
  // a tall window hangs every row on the even columns (`placeSlot`), so a guest takes an odd one
  const used = below ? 1 : row <= 0 || tall ? 0 : row % 2;
  const bare = 1 - used;
  let col = mod(Math.round(facing / COL_ANGLE), COLS);
  if (col % 2 !== bare) col = mod(col + 1, COLS);
  return below ? { col, row: -1, y: BELOW_Y } : { col, row, y: RING_Y + row * ROW_H };
};

// ── places: one list on the wall at a time ─────────────────────────────────

/**
 * Rows of a place on a desktop, counting the eye row; and on a phone or a `lite` scene. They are the same: a list the
 * flat document holds is a list the wall hangs, so no sheet is ever unreachable. The phone keeps its cost down in the
 * size of the drawings (a quarter of the desktop's pixels far up the wall, half near the eye), not in the sheet count.
 */
export const PLACE_ROWS = 8;
export const PLACE_ROWS_LITE = PLACE_ROWS;
/** Choice sheets (sorts, filters) a place hangs, first in its order. */
export const PLACE_CHOICES_MAX = 5;
/** Places on the way back from a place (`Place.back`), and the cells of the row under the eye. */
export const PLACE_BACK_MAX = 3;
export const PLACE_BACK_SLOTS = 6;

/** How many sheets a place of `rows` rows holds: five in the eye row (column 0 is the title sheet), six in every other. */
export const placeCapacity = (rows: number = PLACE_ROWS): number => 5 + 6 * (Math.max(1, Math.floor(rows)) - 1);

/** The column that mirrors `col` for a right-to-left reader. Column 0, straight ahead, stays. */
export const mirrorCol = (col: number): number => mod(-col, COLS);

/** The title sheet: the eye row, straight ahead. It is the blank sheet and never mirrors. */
export const titleSlot = (): Slot => ({ col: 0, row: 0, y: RING_Y });

/** A cell of a place's lattice: a column round the wall and a row of the place (0 is the eye row). */
type Cell = { col: number; row: number };

const orders = new Map<string, readonly Cell[]>();

/**
 * Every cell a place of `rows` rows can hang a sheet in, nearest the title sheet first (owner's critique, 2026-12-19:
 * a list of up to five is in one view, and the choices, which come first, hang together beside the title).
 *
 * Wide window. The eye row takes the even columns 2 to 10 and row r the columns of parity r (the checkerboard, so no
 * sheet sits right over another and the strip of wall between rows stays bare for the name). The order is by distance
 * from the title sheet, a row counting `ROW_WEIGHT` of a 60 degree step: the eye row's two neighbours, the two sheets
 * above them at 30 degrees, the sheet above the title, then outward. Sides alternate, the reader's right first.
 *
 * Tall window (a phone). A frame about 40 degrees wide shows one column, so the place stacks upward from the title:
 * column 0 in rows 1 to 7, then the columns 60 degrees either side, row by row. Every row takes all six even columns
 * there, so a column has a sheet in every row.
 */
const ROW_WEIGHT = 0.95;
const cellsOf = (rows: number, tall: boolean): readonly Cell[] => {
  const key = `${rows}:${tall ? 1 : 0}`;
  let cells = orders.get(key);
  if (cells) return cells;
  const all: Cell[] = [];
  for (let c = 2; c <= COLS - 2; c += 2) all.push({ col: c, row: 0 });
  for (let r = 1; r < rows; r++) for (let c = tall ? 0 : r % 2; c < COLS; c += 2) all.push({ col: c, row: r });
  const away = (c: number): number => Math.min(c, COLS - c);
  const dist = (k: Cell): number =>
    tall ? away(k.col) * 10 + k.row : Math.hypot(away(k.col) / 2, ROW_WEIGHT * k.row) - (k.col === 0 ? 0.3 : 0);
  // the reader's right is the rising columns (a sheet's angle falls as its column rises)
  const side = (c: number): number => (c > 0 && c < COLS / 2 ? 0 : c === 0 || c === COLS / 2 ? 0.5 : 1);
  cells = all.sort((a, b) => dist(a) - dist(b) || side(a.col) - side(b.col) || a.row - b.row || a.col - b.col);
  orders.set(key, cells);
  return cells;
};

/**
 * Content sheet `i` of a place, in reading order (nearest the title first, `cellsOf`), or null past
 * `placeCapacity(rows)`. Under `rtl` every column mirrors (`mirrorCol`), so the first sheet is the first one at the
 * reader's right.
 */
export const placeSlot = (i: number, opts: { rtl?: boolean; rows?: number; tall?: boolean } = {}): Slot | null => {
  const rows = opts.rows ?? PLACE_ROWS;
  if (!Number.isInteger(i) || i < 0 || i >= placeCapacity(rows)) return null;
  const cell = cellsOf(rows, !!opts.tall)[i];
  if (!cell) return null;
  return { col: opts.rtl ? mirrorCol(cell.col) : cell.col, row: cell.row, y: RING_Y + cell.row * ROW_H };
};

/**
 * The row under the eye, seen by looking down: the way back first (`Place.back[0]` at column 1, `[1]` at 11, `[2]`
 * at 3), then the sheets held lately in the cells that are left. Index 0 to 5.
 */
const BACK_COLS: readonly number[] = [1, 11, 3, 5, 7, 9];
export const backSlot = (i: number, rtl = false): Slot | null => {
  const col = Number.isInteger(i) ? BACK_COLS[i] : undefined;
  return col === undefined ? null : { col: rtl ? mirrorCol(col) : col, row: -1, y: BELOW_Y };
};

/** Every sheet of a place has come to rest within this many seconds of the arrival (`placeDrop`). */
export const PLACE_REST_S = 1.4;
/** A sheet is at rest when it is this close, in metres, to its slot (the scene's own threshold). */
export const PLACE_REST_EPS = 0.004;

/**
 * How content sheet `i` of a new place arrives. `y` is where it starts when the place is entered from above
 * (`dir` +1); for `dir` -1 the scene starts it as far below its slot instead (`2 * slot.y - y`). It waits `delay`
 * seconds, then closes the gap by `1 - exp(-rate * dt)` a frame, with a `rate` chosen so that the gap is under
 * `PLACE_REST_EPS` by `PLACE_REST_S` at the latest: the whole place has landed in 1.4 s, however many sheets.
 */
export const placeDrop = (slot: Slot, i: number): { y: number; delay: number; rate: number } => {
  const gap = 14 + ((i * 5) % 7) * 2;
  const delay = 0.03 + ((i * 7) % 12) * 0.025;
  const rate = Math.log(gap / PLACE_REST_EPS) / (PLACE_REST_S - delay - 0.05);
  return { y: slot.y + gap, delay, rate };
};

/** When a sheet dropped by `placeDrop` is within `PLACE_REST_EPS` of its slot, in seconds after the place was hung. */
export const placeRestAt = (drop: { y: number; delay: number; rate: number }, slot: Slot): number =>
  drop.delay + Math.log(Math.abs(drop.y - slot.y) / PLACE_REST_EPS) / drop.rate;

/** The angle round the wall of a column, before the room's drift is added. */
export const colAngle = (col: number): number => Math.PI - col * COL_ANGLE;

/** The turn that puts a sheet at angle `theta` straight ahead, nearest the present turn. */
export const facingTurn = (theta: number, turn: number): number => nearAngle(Math.PI - theta, turn);

/** The row of a place whose centre is at the eye is the camera height `rowHeight(row)`: the camera never rises, every sheet is lowered by `h - EYE`. */
export const rowHeight = (row: number): number => EYE + Math.max(0, Math.round(row)) * ROW_H;

/** The row nearest a camera height, within `0..maxRow`. */
export const rowAt = (h: number, maxRow: number): number => clamp(Math.round((h - EYE) / ROW_H), 0, Math.max(0, maxRow));

/** The row of content sheet `i` (0 is the eye row). */
export const rowOfIndex = (i: number, opts: { rows?: number; tall?: boolean } = {}): number => placeSlot(i, opts)?.row ?? 0;

/** A travel between places, in seconds. */
export const TRAVEL_S = 0.9;
/** The sheets of the leaving place kept for a travel: the near ones only. */
export const LEAVING_MAX = 18;
/** The sprung detent: a pull this far (metres) past either end of a place, in one gesture, goes to the next place. */
export const DETENT = 1.5;
/** How far the wall actually leans while the detent is pulled (a share of the pull). */
export const DETENT_LEAN = 0.4;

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
 * Where the four decals stand for a window's shape. On a wide window they stand at `DECAL_OFFSETS`. A tall window sees
 * only so much wall along the strip (about two metres each way at 390 x 844), which cuts the inner words through
 * their middle: on a window that tall every word stands outside the frame altogether, never half in it. Pure; `aspect` is width over height, `fov` vertical degrees, `back` how far behind the axis the reader stands.
 */
export const decalOffsetsFor = (aspect: number, fov: number = fovFor(aspect), back: number = backFor(aspect, fov)): readonly number[] => {
  if (aspect >= 0.8) return DECAL_OFFSETS;
  const th = Math.tan(rad(fov) / 2) * aspect;
  // the wall angle whose point sits on the frame's side edge: R sin(p) = th (R cos(p) + back)
  const p = Math.atan(th) + Math.asin(clamp((th * back) / (RADIUS * Math.hypot(1, th)), -1, 1));
  const edge = p * RADIUS;
  // The name's own letters run out to 1.15 m each way and the patch is 1 m wide, so between the name and the frame's side
  // (2 m at 390 x 844) there is no room for a word: all four stand just outside the frame, whole when the room turns.
  const inner = Math.max(DECAL_INNER_MIN, edge + DECAL_W / 2 + 0.15);
  const outer = inner + DECAL_W + 0.1;
  return [-outer, -inner, inner, outer];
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
  // the top edge of the frame stops short of the opening, whatever the field of view
  max: Math.min(PITCH_MAX, Math.PI / 2 - rad(fov) / 2 - 0.04) - PITCH,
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
