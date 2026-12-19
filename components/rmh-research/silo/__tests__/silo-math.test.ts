import { describe, expect, it, vi } from 'vitest';
import { fontSpecs } from '../silo-draw';
import {
  PLACE_BACK_SLOTS,
  PLACE_CHOICES_MAX,
  PLACE_REST_S,
  PLACE_ROWS,
  PLACE_ROWS_LITE,
  backSlot,
  placeCapacity,
  placeDrop,
  placeRestAt,
  placeSlot,
  rowAt,
  rowHeight,
  rowOfIndex,
  titleSlot,
  BACK,
  BACK_MAX,
  BELOW_Y,
  COLS,
  COL_ANGLE,
  DECAL_FILL,
  DECAL_HIT_H,
  DECAL_OFFSETS,
  DECAL_W,
  EYE,
  FLOOR_CLEAR,
  FLOOR_Y,
  HOLD_EDGE,
  HOLD_LIFT,
  NAME_COPIES,
  NAME_FILL,
  NAME_H,
  NAME_W,
  NAME_Y,
  PITCH,
  RADIUS,
  RING_Y,
  ROW_H,
  SHEET_H,
  dwell,
  SHEET_MATRIX_SCALE,
  SHEET_W,
  SWAY_PITCH,
  TAU,
  approach,
  backFor,
  colAngle,
  cubicBezier,
  decalTheta,
  facingTurn,
  fovFor,
  guestSlot,
  holdDistance,
  holdPhase,
  holdPose,
  lookRange,
  lowestWallY,
  mat4Multiply,
  minPitch,
  mod,
  nearAngle,
  pixelRatioFor,
  sheetMatrix,
  sheetMatrix3d,
  springStep,
  turnByColumns,
  wrapAngle,
  type Rect,
  type Slot,
} from '../silo-math';

/** Every cell a place can hang a sheet in: the title sheet, the content of a full place, and the way back. */
const allSlots = (): Slot[] => {
  const out: Slot[] = [titleSlot()];
  for (let i = 0; i < placeCapacity(PLACE_ROWS); i++) out.push(placeSlot(i)!);
  for (let i = 0; i < PLACE_BACK_SLOTS; i++) out.push(backSlot(i)!);
  return out;
};
/** The heights the view comes to: row 0 is the eye. */
const LEVELS = Array.from({ length: PLACE_ROWS }, (_, r) => rowHeight(r));

describe('where the sheets hang', () => {
  it('gives every sheet its own cell', () => {
    const slots = allSlots();
    expect(slots).toHaveLength(1 + placeCapacity(PLACE_ROWS) + PLACE_BACK_SLOTS);
    const cells = new Set(slots.map((s) => `${s.col}:${s.y.toFixed(3)}`));
    expect(cells.size).toBe(slots.length);
    for (const s of slots) {
      expect(s.col).toBeGreaterThanOrEqual(0);
      expect(s.col).toBeLessThan(COLS);
    }
  });

  it('never lets two sheets touch', () => {
    const slots = allSlots();
    // the chord between two neighbouring columns is wider than a sheet, and rows are taller than one
    expect(2 * RADIUS * Math.sin(COL_ANGLE / 2)).toBeGreaterThan(SHEET_W);
    expect(ROW_H).toBeGreaterThan(SHEET_H);
    for (let a = 0; a < slots.length; a++) {
      for (let b = a + 1; b < slots.length; b++) {
        const p = slots[a];
        const q = slots[b];
        if (!p || !q) throw new Error('missing slot');
        if (p.col === q.col) expect(Math.abs(p.y - q.y)).toBeGreaterThanOrEqual(SHEET_H);
      }
    }
  });

  it('stacks in a checkerboard: a row never sits right over the row beneath it', () => {
    const byRow = new Map<string, Set<number>>();
    for (const s of allSlots()) {
      const key = s.y.toFixed(3);
      const set = byRow.get(key) ?? new Set<number>();
      set.add(s.col);
      byRow.set(key, set);
    }
    const heights = [...byRow.keys()].map(Number).sort((a, b) => a - b);
    // the way back, the eye row and the rows above it
    expect(heights).toHaveLength(1 + PLACE_ROWS);
    for (let i = 1; i < heights.length; i++) {
      const lower = byRow.get((heights[i - 1] ?? 0).toFixed(3));
      const upper = byRow.get((heights[i] ?? 0).toFixed(3));
      if (!lower || !upper) throw new Error('missing row');
      for (const col of upper) expect(lower.has(col)).toBe(false);
      expect((heights[i] ?? 0) - (heights[i - 1] ?? 0)).toBeCloseTo(ROW_H, 6);
    }
  });

  it('puts the eye row on the even columns and the row under it on the odd ones', () => {
    expect(titleSlot().y).toBe(RING_Y);
    expect(titleSlot().col).toBe(0);
    // the order no longer runs along the eye row (it runs outward from the title sheet), so the row is read by its cells
    const eye = Array.from({ length: placeCapacity() }, (_, i) => placeSlot(i)!).filter((s) => s.row === 0);
    expect(eye.map((s) => s.col).sort((a, b) => a - b)).toEqual([2, 4, 6, 8, 10]);
    for (const s of eye) expect(s.y).toBe(RING_Y);
    for (let i = 0; i < PLACE_BACK_SLOTS; i++) {
      expect(backSlot(i)!.col % 2).toBe(1);
      expect(backSlot(i)!.y).toBe(BELOW_Y);
    }
  });

  it('keeps the row under the eye clear of the floor', () => {
    expect(BELOW_Y - SHEET_H / 2).toBeGreaterThan(FLOOR_Y + FLOOR_CLEAR);
  });
});

describe('the name on the wall', () => {
  it('is painted where no sheet rests, at the ring and at every level', () => {
    // the letters' share of the patch, and the most a leaning sheet's corner rides up or down (0.03 rad)
    const top = NAME_Y + (NAME_H * NAME_FILL) / 2;
    const foot = NAME_Y - (NAME_H * NAME_FILL) / 2;
    const lean = (SHEET_W / 2) * 0.03;
    for (const level of LEVELS) {
      for (const s of allSlots()) {
        const y = s.y - (level - EYE);
        const clear = y - SHEET_H / 2 - lean > top || y + SHEET_H / 2 + lean < foot;
        expect(clear, `level ${level}, column ${s.col}, row ${s.row}`).toBe(true);
      }
    }
  });

  it('is in the frame on arrival, on a wide window and a tall one', () => {
    for (const aspect of [1280 / 800, 390 / 844]) {
      const half = ((fovFor(aspect) / 2) * Math.PI) / 180;
      const far = BACK + RADIUS;
      expect(NAME_Y + NAME_H / 2).toBeLessThan(EYE + far * Math.tan(PITCH + half));
      expect(NAME_Y - NAME_H / 2).toBeGreaterThan(EYE + far * Math.tan(PITCH - half));
      // its ends, round the wall from straight ahead, inside the frame's sides
      const a = NAME_W / 2 / RADIUS;
      const side = Math.atan2(RADIUS * Math.sin(a), BACK + RADIUS * Math.cos(a));
      expect(Math.tan(side)).toBeLessThan(Math.tan(half) * aspect);
    }
  });

  it("shows the ring's neighbours whole on a wide window, and keeps the old stance on a tall one", () => {
    for (const aspect of [1280 / 800, 1440 / 900, 1920 / 1080, 2560 / 1080]) {
      const fov = fovFor(aspect);
      const back = backFor(aspect, fov);
      expect(back).toBeGreaterThanOrEqual(BACK);
      expect(back).toBeLessThanOrEqual(BACK_MAX);
      const a = 2 * COL_ANGLE;
      const x = RADIUS * Math.sin(a) + (SHEET_W / 2) * Math.cos(a);
      const z = RADIUS * Math.cos(a) - (SHEET_W / 2) * Math.sin(a);
      expect(x / (z + back)).toBeLessThan(Math.tan((fov / 2) * (Math.PI / 180)) * aspect);
    }
    expect(backFor(390 / 844)).toBe(BACK);
  });

  it('stands over a ring sheet each time it is painted', () => {
    const ringCols = [titleSlot(), ...Array.from({ length: placeCapacity() }, (_, i) => placeSlot(i)!).filter((s) => s.row === 0)].map((s) => s.col);
    for (let k = 0; k < NAME_COPIES; k++) expect(ringCols).toContain((k * COLS) / NAME_COPIES);
  });
});

describe('rows', () => {
  it('has the eye row and a row of the place above it per step, rising', () => {
    expect(rowHeight(0)).toBe(EYE);
    for (let r = 1; r < 8; r++) expect(rowHeight(r) - rowHeight(r - 1)).toBeCloseTo(ROW_H, 9);
    expect(rowHeight(-3)).toBe(EYE);
  });

  it('brings row r of a place down to where the eye row hangs', () => {
    for (let r = 0; r < PLACE_ROWS; r++) expect(RING_Y + r * ROW_H - (rowHeight(r) - EYE)).toBeCloseTo(RING_Y, 9);
  });

  it('snaps to the nearest row, clamped to the rows there are', () => {
    for (let r = 0; r < PLACE_ROWS; r++) {
      expect(rowAt(rowHeight(r), PLACE_ROWS - 1)).toBe(r);
      expect(rowAt(rowHeight(r) + 0.4, PLACE_ROWS - 1)).toBe(r);
    }
    expect(rowAt(-50, 7)).toBe(0);
    expect(rowAt(500, 7)).toBe(7);
  });

  it('knows the row of a sheet by its index', () => {
    for (let i = 0; i < placeCapacity(PLACE_ROWS); i++) expect(rowOfIndex(i)).toBe(placeSlot(i)!.row);
  });
});

describe('the tilt clamp', () => {
  const shapes = [0.3, 0.46, 0.56, 0.75, 0.8, 1, 1.25, 1.6, 1.78, 2.4, 3.5, 5];

  it('keeps the floor out of the frame at every window shape, sway included', () => {
    for (const aspect of shapes) {
      const fov = fovFor(aspect);
      const lowest = minPitch(fov, aspect);
      expect(lowestWallY(lowest, fov, aspect)).toBeGreaterThanOrEqual(FLOOR_Y + FLOOR_CLEAR - 1e-6);
      // the pointer and the idle sway may add a little tilt on top of the clamp
      expect(lowestWallY(lowest - SWAY_PITCH, fov, aspect)).toBeGreaterThan(FLOOR_Y + 0.1);
    }
  });

  it('still lets the reader see the whole row under the ring', () => {
    for (const aspect of shapes) {
      const fov = fovFor(aspect);
      const lowest = minPitch(fov, aspect);
      // straight ahead, the bottom of the frame meets the wall under the lowest sheet's foot
      const ahead = EYE + (RADIUS + BACK) * Math.tan(lowest - (fov * Math.PI) / 360);
      expect(ahead).toBeLessThan(BELOW_Y - SHEET_H / 2);
    }
  });

  it('shows the two sheets beside the centre whole on a wide window', () => {
    for (const aspect of [1.25, 1.6, 1.78, 2.4]) {
      const fov = fovFor(aspect);
      const p = minPitch(fov, aspect);
      // the outer foot of a sheet one column off centre, seen from the reader's place
      const a = COL_ANGLE + SHEET_W / 2 / RADIUS;
      const dx = RADIUS * Math.sin(a);
      const dy = BELOW_Y - SHEET_H / 2 - EYE;
      const dz = -RADIUS * Math.cos(a) - BACK;
      const cy = dy * Math.cos(p) + dz * Math.sin(p);
      const cz = -dy * Math.sin(p) + dz * Math.cos(p);
      const tv = Math.tan((fov * Math.PI) / 360);
      expect(cy / -cz / tv).toBeGreaterThan(-1);
      expect(Math.abs(dx / -cz / (tv * aspect))).toBeLessThan(1);
    }
  });

  it('sees less wall as the view tilts up', () => {
    expect(lowestWallY(0.3, 62, 1.6)).toBeGreaterThan(lowestWallY(0, 62, 1.6));
  });

  it('gives a range that holds the resting tilt', () => {
    for (const aspect of shapes) {
      const r = lookRange(fovFor(aspect), aspect);
      expect(r.min).toBeLessThanOrEqual(0);
      expect(r.max).toBeGreaterThan(0);
      expect(PITCH + r.min).toBeCloseTo(Math.min(PITCH, minPitch(fovFor(aspect), aspect)), 9);
    }
  });
});

describe('turning', () => {
  it('wraps and finds the nearest equal angle', () => {
    expect(mod(-1, 12)).toBe(11);
    expect(wrapAngle(TAU + 0.1)).toBeCloseTo(0.1, 9);
    expect(wrapAngle(-Math.PI)).toBeCloseTo(Math.PI, 9);
    expect(nearAngle(0.1, 3 * TAU)).toBeCloseTo(3 * TAU + 0.1, 9);
    expect(Math.abs(nearAngle(5, 0.2) - 0.2)).toBeLessThanOrEqual(Math.PI);
  });

  it('faces a column by the short way round', () => {
    for (let col = 0; col < COLS; col++) {
      for (const turn of [0, 2.9, -7, 40]) {
        const t = facingTurn(colAngle(col), turn);
        expect(Math.abs(t - turn)).toBeLessThanOrEqual(Math.PI + 1e-9);
        expect(wrapAngle(t - col * COL_ANGLE)).toBeCloseTo(0, 9);
      }
    }
  });

  it('turns by whole columns', () => {
    expect(turnByColumns(0.1, 1)).toBeCloseTo(COL_ANGLE, 9);
    expect(turnByColumns(COL_ANGLE * 3.4, -2)).toBeCloseTo(COL_ANGLE, 9);
  });

  it('settles the spring on its target', () => {
    let s = { x: 0, v: 0 };
    for (let i = 0; i < 600; i++) s = springStep(s.x, s.v, 1, 1 / 60);
    expect(s.x).toBeCloseTo(1, 4);
    expect(Math.abs(s.v)).toBeLessThan(1e-4);
  });

  it('closes the whole gap in one step when the step is long', () => {
    expect(approach(0, 3)).toBe(0);
    expect(approach(100, 3)).toBeCloseTo(1, 9);
  });
});

/* ---------- a small camera, written apart from the code under test ---------- */

type M4 = number[];
const rad = (deg: number): number => (deg * Math.PI) / 180;
/** The projection three.js builds for a perspective camera, column by column. */
const perspective = (fov: number, aspect: number, near = 0.05, far = 140): M4 => {
  const f = 1 / Math.tan(rad(fov) / 2);
  return [f / aspect, 0, 0, 0, 0, f, 0, 0, 0, 0, -(far + near) / (far - near), -1, 0, 0, (-2 * far * near) / (far - near), 0];
};
const translate = (x: number, y: number, z: number): M4 => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, x, y, z, 1];
const scale = (x: number, y: number): M4 => [x, 0, 0, 0, 0, y, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
const rotY = (a: number): M4 => [Math.cos(a), 0, -Math.sin(a), 0, 0, 1, 0, 0, Math.sin(a), 0, Math.cos(a), 0, 0, 0, 0, 1];
const rotX = (a: number): M4 => [1, 0, 0, 0, 0, Math.cos(a), Math.sin(a), 0, 0, -Math.sin(a), Math.cos(a), 0, 0, 0, 0, 1];
const chain = (...ms: M4[]): M4 => ms.reduce((a, b) => mat4Multiply(a, b));
/** A camera standing at `at`, turned by `yaw` and tilted by `pitch`: its place in the world, and the view that undoes it. */
const cameraAt = (at: [number, number, number], yaw: number, pitch: number): { world: M4; view: M4 } => ({
  world: chain(translate(...at), rotY(yaw), rotX(pitch)),
  view: chain(rotX(-pitch), rotY(-yaw), translate(-at[0], -at[1], -at[2])),
});
/** Where the camera sees a point of the unit sheet (`u`, `v` from -0.5 to 0.5), in pixels from the frame's top left. */
const seen = (vp: M4, model: M4, u: number, v: number, view: { width: number; height: number }): [number, number] => {
  const m = mat4Multiply(vp, model);
  const at = (k: number): number => m[k]! * u + m[4 + k]! * v + m[12 + k]!;
  return [((at(0) / at(3) + 1) / 2) * view.width, ((1 - at(1) / at(3)) / 2) * view.height];
};
/** Where CSS puts a point of an element under a matrix, with `transform-origin: 0 0`, from the frame's top left. */
const cssPoint = (m: number[], x: number, y: number, rect: Rect): [number, number] => {
  const w = m[3]! * x + m[7]! * y + m[15]!;
  return [rect.x + (m[0]! * x + m[4]! * y + m[12]!) / w, rect.y + (m[1]! * x + m[5]! * y + m[13]!) / w];
};
const CORNERS: [number, number][] = [
  [-0.5, 0.5],
  [0.5, 0.5],
  [-0.5, -0.5],
  [0.5, -0.5],
];
const IDENTITY = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
/** Windows and hold rectangles as the microsite makes them: a desk, a phone, a page scrolled far down. */
const CASES: { name: string; view: { width: number; height: number }; rect: Rect }[] = [
  { name: 'a desk', view: { width: 1280, height: 800 }, rect: { x: 260, y: 64, width: 760, height: 1900 } },
  { name: 'a phone', view: { width: 390, height: 844 }, rect: { x: 0, y: 56, width: 390, height: 3200 } },
  { name: 'a scrolled page', view: { width: 1280, height: 800 }, rect: { x: 260, y: -3141.5, width: 760, height: 5296.25 } },
  { name: 'a short page off centre', view: { width: 1024, height: 768 }, rect: { x: 40.5, y: 120, width: 600, height: 300 } },
];

describe('the words beside the name', () => {
  const ends = (index: number, copy: number, rtl = false): [number, number] => {
    const at = decalTheta(index, copy, rtl);
    return [at - DECAL_W / 2 / RADIUS, at + DECAL_W / 2 / RADIUS];
  };

  it('stand in the name\'s strip, so no sheet rests on them at any level', () => {
    const top = NAME_Y + (NAME_H * DECAL_FILL) / 2;
    const foot = NAME_Y - (NAME_H * DECAL_FILL) / 2;
    const lean = (SHEET_W / 2) * 0.03;
    for (const level of LEVELS) {
      for (const s of allSlots()) {
        const y = s.y - (level - EYE);
        expect(y - SHEET_H / 2 - lean > top || y + SHEET_H / 2 + lean < foot, `level ${level}, column ${s.col}, row ${s.row}`).toBe(true);
      }
    }
    // a guest sheet hangs in a row too
    for (const [row, below] of [[0, false], [1, false], [3, false], [0, true]] as const) {
      for (const level of LEVELS) {
        const y = guestSlot(row, below, 0).y - (level - EYE);
        expect(y - SHEET_H / 2 - lean > top || y + SHEET_H / 2 + lean < foot).toBe(true);
      }
    }
  });

  it('keep clear of the name and of one another, all the way round the wall', () => {
    const patches: [number, number][] = [];
    for (let copy = 0; copy < NAME_COPIES; copy++) {
      const mid = Math.PI + (copy * TAU) / NAME_COPIES;
      patches.push([mid - NAME_W / 2 / RADIUS, mid + NAME_W / 2 / RADIUS]);
      for (let i = 0; i < DECAL_OFFSETS.length; i++) patches.push(ends(i, copy));
    }
    for (const [i, a] of patches.entries()) {
      for (const b of patches.slice(i + 1)) {
        // the gap between two arcs, the short way round
        const apart = Math.abs(wrapAngle((a[0] + a[1]) / 2 - (b[0] + b[1]) / 2)) - (a[1] - a[0]) / 2 - (b[1] - b[0]) / 2;
        expect(apart).toBeGreaterThan(0.02);
      }
    }
  });

  it('read in order from the left, and from the right under rtl', () => {
    // seen from inside the room a falling angle is further right
    const ltr = DECAL_OFFSETS.map((_, i) => decalTheta(i, 0, false));
    const rtl = DECAL_OFFSETS.map((_, i) => decalTheta(i, 0, true));
    for (let i = 1; i < ltr.length; i++) {
      expect(ltr[i]!).toBeLessThan(ltr[i - 1]!);
      expect(rtl[i]!).toBeGreaterThan(rtl[i - 1]!);
    }
    expect(rtl.map((a) => a - Math.PI)).toEqual(ltr.map((a) => Math.PI - a));
  });

  // the view on arrival, once it has come down to the ring: turn 0, the resting tilt, standing BACK behind the axis
  const view = { width: 1280, height: 800 };
  const vp = mat4Multiply(perspective(fovFor(1280 / 800), 1280 / 800), cameraAt([0, EYE, BACK], 0, PITCH).view);
  const onWall = (theta: number, y: number): [number, number] => seen(vp, translate(RADIUS * Math.sin(theta), y, RADIUS * Math.cos(theta)), 0, 0, view);

  it('are all in the frame beside the name on a 1280 by 800 window', () => {
    for (let i = 0; i < DECAL_OFFSETS.length; i++) {
      for (const theta of ends(i, 0)) {
        for (const y of [NAME_Y - NAME_H / 2, NAME_Y + NAME_H / 2]) {
          const [x, py] = onWall(theta, y);
          expect(x).toBeGreaterThan(0);
          expect(x).toBeLessThan(view.width);
          expect(py).toBeGreaterThan(0);
          expect(py).toBeLessThan(view.height);
        }
      }
    }
  });

  it('give a pointer 44 pixels each way on a 1280 by 800 window', () => {
    // The rows above and below the strip hang on alternate columns at every level, so at any point of a word a
    // sheet can take the click on one side only: the other side's margin is always the word's.
    for (const level of LEVELS) {
      const cols = (above: boolean): number[] =>
        allSlots()
          .filter((s) => Math.abs(s.y - (level - EYE) - (NAME_Y + (above ? ROW_H / 2 : -ROW_H / 2))) < 0.01)
          .map((s) => s.col);
      for (const c of cols(true)) expect(cols(false)).not.toContain(c);
    }
    const margin = (DECAL_HIT_H - NAME_H) / 2;
    for (let i = 0; i < DECAL_OFFSETS.length; i++) {
      const at = decalTheta(i, 0, false);
      const [a, b] = ends(i, 0);
      const high = onWall(at, NAME_Y + NAME_H / 2 + margin);
      const low = onWall(at, NAME_Y - NAME_H / 2);
      expect(Math.hypot(high[0] - low[0], high[1] - low[1])).toBeGreaterThanOrEqual(44);
      const left = onWall(b, NAME_Y);
      const right = onWall(a, NAME_Y);
      expect(Math.hypot(left[0] - right[0], left[1] - right[1])).toBeGreaterThanOrEqual(44);
    }
  });
});

describe('a guest sheet', () => {
  it('hangs in a cell no sheet of a place ever has', () => {
    const taken = new Set(allSlots().map((s) => `${s.col}:${s.row}`));
    for (const [row, below] of [[0, false], [1, false], [2, false], [5, false], [0, true]] as const) {
      for (let facing = -7; facing < 7; facing += 0.137) {
        const g = guestSlot(row, below, facing);
        expect(taken.has(`${g.col}:${g.row}`), `row ${row}, below ${below}, facing ${facing}`).toBe(false);
        expect(g.col).toBeGreaterThanOrEqual(0);
        expect(g.col).toBeLessThan(COLS);
      }
    }
  });

  it('hangs in its row, or the row under the eye, within two columns of straight ahead', () => {
    expect(guestSlot(0, true, 0).y).toBe(BELOW_Y);
    for (let r = 0; r < PLACE_ROWS; r++) expect(guestSlot(r, false, 0).y).toBe(RING_Y + r * ROW_H);
    for (let facing = -7; facing < 7; facing += 0.137) {
      const g = guestSlot(2, false, facing);
      // facing a column means a turn of `col * COL_ANGLE`
      expect(Math.abs(wrapAngle(g.col * COL_ANGLE - facing))).toBeLessThanOrEqual(2 * COL_ANGLE + 1e-9);
    }
  });
});

describe('a sheet held at the reader', () => {
  it('names the stretches of a trip', () => {
    expect(holdPhase(0)).toBe('room');
    expect(holdPhase(HOLD_LIFT / 2)).toBe('leaving');
    expect(holdPhase((HOLD_LIFT + HOLD_EDGE) / 2)).toBe('turning');
    expect(holdPhase(HOLD_EDGE)).toBe('arriving');
    expect(holdPhase(0.99)).toBe('arriving');
    expect(holdPhase(1)).toBe('held');
  });

  it('stands at the distance where a sheet is as wide as its rectangle', () => {
    for (const { view, rect } of CASES) {
      const aspect = view.width / view.height;
      const fov = fovFor(aspect);
      const d = holdDistance(rect.width, view.width, fov, aspect);
      // the frame's width at that distance, and the sheet's share of it
      const across = 2 * d * Math.tan(rad(fov) / 2) * aspect;
      expect(SHEET_W / across).toBeCloseTo(rect.width / view.width, 12);
      // CSS pixels in, so a denser screen changes nothing: twice the pixels both ways is the same distance
      expect(holdDistance(rect.width * 2, view.width * 2, fov, aspect)).toBeCloseTo(d, 12);
      // far enough that the sheet clears the camera's near plane while it turns
      expect(d).toBeGreaterThan(0.9);
    }
  });

  it('lands on its rectangle to a hundredth of a pixel, wherever the camera looks', () => {
    for (const { name, view, rect } of CASES) {
      const fov = fovFor(view.width / view.height);
      const pose = holdPose(rect, view, fov);
      for (const cam of [cameraAt([0, 0, 0], 0, 0), cameraAt([0.7, EYE, -1.1], 2.2, PITCH), cameraAt([-1.3, EYE, 0], -0.9, -0.41)]) {
        const vp = mat4Multiply(perspective(fov, view.width / view.height), cam.view);
        const model = chain(cam.world, translate(pose.x, pose.y, -pose.distance), scale(pose.width, pose.height));
        const got = CORNERS.map(([u, v]) => seen(vp, model, u, v, view));
        const want = [
          [rect.x, rect.y],
          [rect.x + rect.width, rect.y],
          [rect.x, rect.y + rect.height],
          [rect.x + rect.width, rect.y + rect.height],
        ];
        got.forEach((p, i) => {
          expect(Math.abs(p[0] - want[i]![0]!), name).toBeLessThan(0.01);
          expect(Math.abs(p[1] - want[i]![1]!), name).toBeLessThan(0.01);
        });
      }
    }
  });

  it('gives the identity at the held pose', () => {
    for (const { name, view, rect } of CASES) {
      const fov = fovFor(view.width / view.height);
      const pose = holdPose(rect, view, fov);
      const cam = cameraAt([0.7, EYE, -1.1], 2.2, PITCH);
      const vp = mat4Multiply(perspective(fov, view.width / view.height), cam.view);
      const model = chain(cam.world, translate(pose.x, pose.y, -pose.distance), scale(pose.width, pose.height));
      const m = sheetMatrix(vp, model, rect, view);
      m.forEach((v, i) => {
        // the two perspective terms are per pixel: over the sheet's whole length they move a point by less than a hundredth of a pixel
        const slack = i === 3 || i === 7 ? 1e-9 : i === 12 || i === 13 ? 1e-6 : 1e-9;
        expect(Math.abs(v - IDENTITY[i]!), `${name}, entry ${i}`).toBeLessThan(slack);
      });
    }
  });

  it('puts the element\'s corners where the camera sees the sheet\'s, at any pose on the way', () => {
    for (const { name, view, rect } of CASES) {
      const aspect = view.width / view.height;
      const fov = fovFor(aspect);
      const cam = cameraAt([0.4, EYE, 1.1], -0.6, 0.21);
      const vp = mat4Multiply(perspective(fov, aspect), cam.view);
      const tall = (SHEET_W * rect.height) / rect.width;
      // edge-on is a turn of a quarter; these are poses from just past it to nearly square
      for (const turn of [1.55, 1.2, 0.785, 0.3, -0.4, 0.02]) {
        for (const depth of [5.2, 3.3, 1.9]) {
          const model = chain(cam.world, translate(0.3, -0.2 - tall / 3, -depth), rotY(turn), rotX(0.05), scale(SHEET_W, tall));
          const m = sheetMatrix(vp, model, rect, view);
          expect(m[15]).toBe(1);
          expect([m[2], m[6], m[8], m[9], m[10], m[11], m[14]]).toEqual([0, 0, 0, 0, 1, 0, 0]);
          const el: [number, number][] = [
            [0, 0],
            [rect.width, 0],
            [0, rect.height],
            [rect.width, rect.height],
          ];
          CORNERS.forEach(([u, v], i) => {
            const want = seen(vp, model, u, v, view);
            const got = cssPoint(m, el[i]![0], el[i]![1], rect);
            // scaled to the size of the picture: a corner far off screen is held as closely as one in sight
            const size = Math.max(1, Math.abs(want[0]), Math.abs(want[1]));
            expect(Math.abs(got[0] - want[0]) / size, `${name}, turn ${turn}, depth ${depth}`).toBeLessThan(1e-9);
            expect(Math.abs(got[1] - want[1]) / size, `${name}, turn ${turn}, depth ${depth}`).toBeLessThan(1e-9);
          });
          // and a point in the middle of the page, which the corners alone would not pin under perspective
          const mid = cssPoint(m, rect.width * 0.25, rect.height * 0.6, rect);
          const midWant = seen(vp, model, -0.25, -0.1, view);
          expect(Math.abs(mid[0] - midWant[0])).toBeLessThan(1e-6);
          expect(Math.abs(mid[1] - midWant[1])).toBeLessThan(1e-6);
        }
      }
    }
  });

  it('writes the same matrix for CSS, scaled so the browser keeps its small terms', () => {
    const { view, rect } = CASES[2]!;
    const aspect = view.width / view.height;
    const cam = cameraAt([0, EYE, BACK], 0.3, PITCH);
    const vp = mat4Multiply(perspective(fovFor(aspect), aspect), cam.view);
    const model = chain(cam.world, translate(0.2, -3, -2.4), rotY(0.9), rotX(0.1), scale(SHEET_W, (SHEET_W * rect.height) / rect.width));
    const text = sheetMatrix3d(vp, model, rect, view);
    expect(text).toMatch(/^matrix3d\((-?[\d.]+(e-?\d+)?,){15}-?[\d.]+(e-?\d+)?\)$/);
    const got = text.slice(9, -1).split(',').map(Number);
    const want = sheetMatrix(vp, model, rect, view);
    expect(got[15]).toBe(SHEET_MATRIX_SCALE);
    // twelve figures are written
    got.forEach((v, i) => expect(Math.abs(v / SHEET_MATRIX_SCALE - want[i]!)).toBeLessThanOrEqual(Math.abs(want[i]!) * 1e-11));
    // the far corner of a 5,296 pixel sheet, with every number cut as Chromium cuts it
    const cut = got.map((v) => Math.round(v * 1e6) / 1e6);
    const far = cssPoint(cut, rect.width, rect.height, rect);
    const exact = cssPoint(want, rect.width, rect.height, rect);
    expect(Math.hypot(far[0] - exact[0], far[1] - exact[1])).toBeLessThan(0.01);
  });
});

describe('helpers', () => {
  it('eases like the CSS curve', () => {
    const ease = cubicBezier(0.25, 0.1, 0.25, 1);
    expect(ease(0)).toBe(0);
    expect(ease(1)).toBe(1);
    expect(ease(0.5)).toBeCloseTo(0.8024, 2);
    const line = cubicBezier(0.3, 0.3, 0.6, 0.6);
    expect(line(0.4)).toBeCloseTo(0.4, 3);
  });

  it('caps the pixel ratio', () => {
    expect(pixelRatioFor(390, 844, 3, true)).toBe(1);
    expect(pixelRatioFor(390, 844, 3, false)).toBe(2);
    expect(pixelRatioFor(1280, 800, 1, false)).toBe(1);
    const pr = pixelRatioFor(2560, 1440, 2, false);
    expect(2560 * 1440 * pr * pr).toBeLessThanOrEqual(2.5e6 + 1);
  });
});

describe('the faces a wall sheet is set in', () => {
  it('asks for three weights of the book face and two of the typed hand, and for no hand when none is given', () => {
    expect(fontSpecs('Literata, serif', 'IBM Plex Mono, monospace')).toEqual([
      '400 40px Literata, serif',
      '520 40px Literata, serif',
      '620 40px Literata, serif',
      '400 40px IBM Plex Mono, monospace',
      '600 40px IBM Plex Mono, monospace',
    ]);
    expect(fontSpecs('Literata, serif')).toHaveLength(3);
  });
});

describe('resting on a sheet before its page is loaded ahead', () => {
  it('sends nothing while the pointer passes over ten sheets in a second, and one load once it rests', () => {
    vi.useFakeTimers();
    const fired: string[] = [];
    const rest = dwell<string>(120, (id) => fired.push(id));
    for (let i = 0; i < 10; i++) {
      rest.to(`sheet-${i}`);
      vi.advanceTimersByTime(100);
    }
    expect(fired).toEqual([]);
    vi.advanceTimersByTime(120);
    expect(fired).toEqual(['sheet-9']);
    vi.advanceTimersByTime(1000);
    expect(fired).toEqual(['sheet-9']);
    vi.useRealTimers();
  });

  it('sends nothing when the pointer leaves first, and nothing after a cancel', () => {
    vi.useFakeTimers();
    const fired: string[] = [];
    const rest = dwell<string>(120, (id) => fired.push(id));
    rest.to('a');
    vi.advanceTimersByTime(119);
    rest.to(null);
    vi.advanceTimersByTime(500);
    rest.to('b');
    rest.cancel();
    vi.advanceTimersByTime(500);
    expect(fired).toEqual([]);
    vi.useRealTimers();
  });
});

describe('places', () => {
  const rows = [PLACE_ROWS, PLACE_ROWS_LITE, 1, 2, 3];
  const cell = (s: { col: number; row: number }) => `${s.col}:${s.row}`;
  const everything = (rows: number, rtl: boolean) => {
    const cells = [titleSlot(), ...Array.from({ length: placeCapacity(rows) }, (_, i) => placeSlot(i, { rows, rtl })!), ...Array.from({ length: PLACE_BACK_SLOTS }, (_, i) => backSlot(i, rtl)!)];
    return cells;
  };

  it('has the plan’s sizes', () => {
    expect(PLACE_ROWS).toBe(8);
    expect(PLACE_ROWS_LITE).toBe(PLACE_ROWS);
    expect(PLACE_CHOICES_MAX).toBe(5);
    expect(placeCapacity(PLACE_ROWS)).toBe(47);
    expect(placeCapacity(PLACE_ROWS_LITE)).toBe(47);
    for (const r of rows) expect(placeCapacity(r)).toBe(5 + 6 * (r - 1));
  });

  it('gives sheets in reading order: outward from the title sheet, the reader’s right first, sides alternating', () => {
    // the neighbours at 60 degrees, the two above them at 30, the sheet over the title, then the two above those
    expect(Array.from({ length: 8 }, (_, i) => placeSlot(i)!).map((s) => [s.col, s.row])).toEqual([
      [2, 0],
      [10, 0],
      [1, 1],
      [11, 1],
      [0, 2],
      [3, 1],
      [9, 1],
      [4, 0],
    ]);
    expect(placeSlot(0)).toEqual({ col: 2, row: 0, y: RING_Y });
    expect(placeSlot(2)).toEqual({ col: 1, row: 1, y: RING_Y + ROW_H });
    // every cell of the checkerboard is used once
    const all = Array.from({ length: placeCapacity() }, (_, i) => placeSlot(i)!);
    for (const s of all) expect(s.col % 2).toBe(s.row === 0 ? 0 : s.row % 2);
  });

  it('stacks a tall window’s place over the title sheet: column 0 in every row first, then the columns beside it', () => {
    const tall = Array.from({ length: placeCapacity() }, (_, i) => placeSlot(i, { tall: true })!);
    expect(tall.slice(0, 7).map((s) => [s.col, s.row])).toEqual([1, 2, 3, 4, 5, 6, 7].map((r) => [0, r]));
    expect(tall.slice(7, 11).map((s) => [s.col, s.row])).toEqual([
      [2, 0],
      [10, 0],
      [2, 1],
      [10, 1],
    ]);
    // the first sheet is the one right over the title sheet, a whole row up
    expect(tall[0]!.y - titleSlot().y).toBeCloseTo(ROW_H, 9);
    expect(new Set(tall.map((s) => `${s.col}/${s.row}`)).size).toBe(placeCapacity());
    // the name's strip stays bare under the tall lattice as well
    const top = NAME_Y + (NAME_H * NAME_FILL) / 2;
    const foot = NAME_Y - (NAME_H * NAME_FILL) / 2;
    for (let row = 0; row < PLACE_ROWS; row++) {
      for (const s of tall) {
        const y = s.y - row * ROW_H;
        expect(y - SHEET_H / 2 > top || y + SHEET_H / 2 < foot).toBe(true);
      }
    }
    // a guest in a tall window takes a column no sheet uses
    for (let row = 0; row < 4; row++) expect(guestSlot(row, false, 0, true).col % 2).toBe(1);
  });

  it('has no slot past the capacity, or at a bad index', () => {
    expect(placeSlot(47)).toBeNull();
    expect(placeSlot(46)).not.toBeNull();
    expect(placeSlot(47, { rows: PLACE_ROWS_LITE })).toBeNull();
    expect(placeSlot(23, { rows: PLACE_ROWS_LITE })).not.toBeNull();
    expect(placeSlot(23, { rows: 4 })).toBeNull();
    expect(placeSlot(-1)).toBeNull();
    expect(placeSlot(1.5)).toBeNull();
    expect(backSlot(6)).toBeNull();
  });

  for (const rtl of [false, true]) {
    for (const r of rows) {
      it(`shares no cell between the title, ${placeCapacity(r)} sheets and the way back (rtl ${rtl}, ${r} rows)`, () => {
        const cells = everything(r, rtl).map(cell);
        expect(new Set(cells).size).toBe(cells.length);
      });
    }
  }

  it('keeps every sheet clear of the painted name at every row the view rests at', () => {
    const top = NAME_Y + (NAME_H * NAME_FILL) / 2;
    const foot = NAME_Y - (NAME_H * NAME_FILL) / 2;
    const lean = (SHEET_W / 2) * 0.03;
    for (const rtl of [false, true]) {
      for (let row = 0; row < PLACE_ROWS; row++) {
        const shift = row * ROW_H;
        for (const s of everything(PLACE_ROWS, rtl)) {
          const y = s.y - shift;
          expect(y - SHEET_H / 2 - lean > top || y + SHEET_H / 2 + lean < foot, `view row ${row}, column ${s.col}, row ${s.row}`).toBe(true);
        }
      }
    }
  });

  it('mirrors every column under RTL, keeps the title ahead, and keeps rows and heights', () => {
    expect(titleSlot().col).toBe(0);
    for (let i = 0; i < placeCapacity(); i++) {
      const a = placeSlot(i)!;
      const b = placeSlot(i, { rtl: true })!;
      expect(b.col).toBe((COLS - a.col) % COLS);
      expect(b.row).toBe(a.row);
      expect(b.y).toBe(a.y);
    }
    expect(placeSlot(0, { rtl: true })!.col).toBe(10);
    expect(backSlot(0)!.col).toBe(1);
    expect(backSlot(1)!.col).toBe(11);
    expect(backSlot(2)!.col).toBe(3);
    expect(backSlot(0, true)!.col).toBe(11);
    expect(backSlot(0)!.y).toBe(BELOW_Y);
  });

  it('lands every sheet within 1.4 s, from above and with a staggered start', () => {
    for (let i = 0; i < placeCapacity(); i++) {
      const slot = placeSlot(i)!;
      const drop = placeDrop(slot, i);
      expect(drop.y, String(i)).toBeGreaterThan(slot.y + 10);
      expect(drop.delay).toBeGreaterThanOrEqual(0);
      expect(drop.rate).toBeGreaterThan(0);
      expect(placeRestAt(drop, slot), String(i)).toBeLessThanOrEqual(PLACE_REST_S);
    }
    expect(PLACE_REST_S).toBe(1.4);
  });
});
