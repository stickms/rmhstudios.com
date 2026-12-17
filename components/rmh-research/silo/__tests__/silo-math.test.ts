import { describe, expect, it } from 'vitest';
import {
  BACK,
  BELOW_Y,
  COLS,
  COL_ANGLE,
  EYE,
  FLOOR_CLEAR,
  FLOOR_Y,
  LEVELS,
  NAME_COPIES,
  NAME_FILL,
  NAME_H,
  NAME_W,
  NAME_Y,
  PITCH,
  RADIUS,
  RING_Y,
  ROW_H,
  SECTIONS,
  SECTION_SLOTS,
  SHEET_H,
  SHEET_W,
  STRIP_PX_H,
  STRIP_PX_W,
  STRIP_SHEETS,
  SWAY_PITCH,
  TAU,
  approach,
  arrivalDrop,
  belowSlot,
  colAngle,
  cubicBezier,
  facingTurn,
  fovFor,
  levelHeight,
  levelOf,
  lookRange,
  lowestWallY,
  minPitch,
  mod,
  nearAngle,
  pixelRatioFor,
  readScrollMax,
  ringSlot,
  sectionSlot,
  springStep,
  turnByColumns,
  wrapAngle,
  type Slot,
} from '../silo-math';

const allSlots = (): Slot[] => {
  const out: Slot[] = [];
  for (let k = 0; k < SECTIONS; k++) out.push(ringSlot(k));
  for (let k = 0; k < SECTIONS; k++) for (let i = 0; i < SECTION_SLOTS; i++) out.push(sectionSlot(k, i));
  for (let i = 0; i < SECTIONS; i++) out.push(belowSlot(i));
  return out;
};

describe('where the sheets hang', () => {
  it('gives every sheet its own cell', () => {
    const slots = allSlots();
    expect(slots).toHaveLength(6 + 72 + 6);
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
        const sameCol = p.col === q.col;
        const dy = Math.abs(p.y - q.y);
        if (sameCol) expect(dy).toBeGreaterThanOrEqual(SHEET_H);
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
    expect(heights).toHaveLength(1 + 1 + 12);
    for (let i = 1; i < heights.length; i++) {
      const lower = byRow.get((heights[i - 1] ?? 0).toFixed(3));
      const upper = byRow.get((heights[i] ?? 0).toFixed(3));
      if (!lower || !upper) throw new Error('missing row');
      expect(upper.size).toBe(6);
      for (const col of upper) expect(lower.has(col)).toBe(false);
      expect((heights[i] ?? 0) - (heights[i - 1] ?? 0)).toBeCloseTo(ROW_H, 6);
    }
  });

  it('puts the ring on the even columns and the row under it on the odd ones', () => {
    for (let k = 0; k < SECTIONS; k++) {
      expect(ringSlot(k).col % 2).toBe(0);
      expect(ringSlot(k).y).toBe(RING_Y);
      expect(belowSlot(k).col % 2).toBe(1);
      expect(belowSlot(k).y).toBe(BELOW_Y);
    }
  });

  it('keeps the row under the ring clear of the floor', () => {
    expect(BELOW_Y - SHEET_H / 2).toBeGreaterThan(FLOOR_Y + FLOOR_CLEAR);
  });

  it('drops later rows later on arrival, and from above', () => {
    const low = arrivalDrop(ringSlot(0));
    const high = arrivalDrop(sectionSlot(5, 6));
    expect(high.delay).toBeGreaterThan(low.delay);
    for (const s of allSlots()) {
      expect(arrivalDrop(s).y).toBeGreaterThan(s.y + 40);
      expect(arrivalDrop(s).delay).toBeGreaterThanOrEqual(1);
    }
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

  it('stands over a ring sheet each time it is painted', () => {
    const ringCols = Array.from({ length: SECTIONS }, (_, k) => ringSlot(k).col);
    for (let k = 0; k < NAME_COPIES; k++) expect(ringCols).toContain((k * COLS) / NAME_COPIES);
  });
});

describe('levels', () => {
  it('has the ring and one level per section, rising', () => {
    expect(LEVELS).toHaveLength(SECTIONS + 1);
    expect(LEVELS[0]).toBe(EYE);
    for (let k = 1; k < LEVELS.length; k++) expect((LEVELS[k] ?? 0) - (LEVELS[k - 1] ?? 0)).toBeGreaterThan(0);
  });

  it("brings a section's first row down to where the ring hangs", () => {
    for (let k = 0; k < SECTIONS; k++) {
      const shift = levelHeight(k + 1) - EYE;
      expect(sectionSlot(k, 0).y - shift).toBeCloseTo(RING_Y, 6);
    }
  });

  it('snaps to the nearest level', () => {
    LEVELS.forEach((h, k) => {
      expect(levelOf(h)).toBe(k);
      expect(levelOf(h + 0.4)).toBe(k);
      expect(levelOf(h - 0.4)).toBe(k);
    });
    expect(levelOf(-50)).toBe(0);
    expect(levelOf(500)).toBe(SECTIONS);
  });

  it('clamps a level that is out of range', () => {
    expect(levelHeight(-3)).toBe(LEVELS[0]);
    expect(levelHeight(99)).toBe(LEVELS[SECTIONS]);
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

describe('reading', () => {
  it('does not scroll a short sheet', () => {
    expect(readScrollMax(0)).toBe(0);
    expect(readScrollMax(900)).toBe(0);
  });

  it('scrolls a long sheet by its length less one sheet, and never past the strip', () => {
    const px = 3000;
    expect(readScrollMax(px)).toBeCloseTo(((px + 120) / STRIP_PX_W) * SHEET_W - SHEET_H, 9);
    expect(readScrollMax(1e6)).toBeCloseTo(SHEET_H * (STRIP_SHEETS - 1), 6);
    expect(STRIP_PX_H / STRIP_PX_W).toBeCloseTo((SHEET_H * STRIP_SHEETS) / SHEET_W, 9);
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
