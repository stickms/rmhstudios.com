/**
 * The encoder half of the datamosh (spec 8.4), pure so it runs in Node. A codec decides per macroblock how to build
 * the next frame from the last one: keep it (skip), move it along a motion vector and add the difference (inter), or
 * send it fresh (intra). Here the decisions are made on the true page, before and after a scroll, and applied by
 * mosh-gl.ts to the wrong picture, the MJified frame: so the face holds where the page does not change, is dragged
 * along where it does a little, and gives way to the live page where it has changed enough.
 */

export const MOSH_SKIP = 0;
export const MOSH_MOVE = 1;
export const MOSH_INTRA = 2;
/** Carried along the scroll with no change drawn: the page under the block is beyond what the encoder has seen. */
export const MOSH_DRAG = 3;

/** A luma picture of the capture, one sample every `step` CSS pixels, `side` samples a side. */
export interface LumaGrid {
  side: number;
  data: Uint8Array;
}

export interface MoshBlocks {
  /** Blocks a side. */
  side: number;
  /** Samples a block side. */
  samples: number;
  /** Damage (summed mean luma change) since the block last reset. Mutated by `classifyBlocks`. */
  damage: Float32Array;
  /** 1 where the block still shows something other than the live page (approximate). Mutated. */
  alive: Uint8Array;
  /** 1 where the block lies wholly inside a layer that stays put when the page scrolls. */
  still: Uint8Array;
  /** Per block, the multiplier of the reset threshold (jitter.min to jitter.min + jitter.span). */
  jitter: Float32Array;
  /** The last step's modes, reused every step so a scroll allocates nothing. */
  modes: Uint8Array;
  /** Working copy of `alive`. */
  nextAlive: Uint8Array;
}

export interface MoshThresholds {
  /** Mean luma change under which a block keeps what it shows, for a step of `skipFull` CSS pixels or more. */
  skip: number;
  /** Below `skipFull` CSS pixels the skip threshold scales with the step, so a fast screen's small steps count. */
  skipFull: number;
  reset: number;
  /** Damage per CSS pixel of the step for a block dragged beyond what the encoder has seen. */
  drag: number;
}

/** Rec. 601 luma of an RGBA buffer. */
export function lumaOf(rgba: Uint8ClampedArray | Uint8Array, side: number): LumaGrid {
  const data = new Uint8Array(side * side);
  for (let i = 0, j = 0; j < data.length; i += 4, j++) {
    data[j] = (rgba[i]! * 77 + rgba[i + 1]! * 150 + rgba[i + 2]! * 29) >> 8;
  }
  return { side, data };
}

/** A fixed hash in [0, 1) of a block index, so the same block always resets at the same damage. */
function hash01(n: number): number {
  let h = Math.imul(n ^ 0x9e3779b9, 0x85ebca6b);
  h ^= h >>> 13;
  h = Math.imul(h, 0xc2b2ae35);
  h ^= h >>> 16;
  return (h >>> 0) / 4294967296;
}

/**
 * Blocks for a square of `sizeCss` CSS pixels. `stillRects` are in CSS pixels relative to the square's corner.
 */
export function createMoshBlocks(
  sizeCss: number,
  blockCss: number,
  sampleCss: number,
  stillRects: readonly { left: number; top: number; width: number; height: number }[],
  jitter: { min: number; span: number } = { min: 0.6, span: 0.8 },
): MoshBlocks {
  const side = Math.ceil(sizeCss / blockCss);
  const blocks: MoshBlocks = {
    side,
    samples: Math.max(1, Math.round(blockCss / sampleCss)),
    damage: new Float32Array(side * side),
    alive: new Uint8Array(side * side).fill(1),
    still: new Uint8Array(side * side),
    jitter: new Float32Array(side * side),
    modes: new Uint8Array(side * side),
    nextAlive: new Uint8Array(side * side),
  };
  for (let i = 0; i < side * side; i++) blocks.jitter[i] = jitter.min + jitter.span * hash01(i);
  setStill(blocks, blockCss, stillRects);
  return blocks;
}

/** Marks the blocks that lie wholly inside one of `rects` (CSS pixels from the square's corner) as still. */
export function setStill(
  blocks: MoshBlocks,
  blockCss: number,
  rects: readonly { left: number; top: number; width: number; height: number }[],
): void {
  blocks.still.fill(0);
  for (const r of rects) {
    const x0 = Math.ceil(r.left / blockCss);
    const y0 = Math.ceil(r.top / blockCss);
    const x1 = Math.floor((r.left + r.width) / blockCss);
    const y1 = Math.floor((r.top + r.height) / blockCss);
    for (let by = Math.max(0, y0); by < Math.min(blocks.side, y1); by++) {
      for (let bx = Math.max(0, x0); bx < Math.min(blocks.side, x1); bx++) blocks.still[by * blocks.side + bx] = 1;
    }
  }
}

/**
 * One step of the encoder. `before` seen at sample offset `beforeOff` is what each block showed of the page; `after`
 * at `afterOff` is what it shows now. `move` is the scroll of this step in whole blocks (only used to carry `alive`),
 * `distance` its length in CSS pixels (0 for a recapture, which moves nothing). Returns the mode of every block, row by
 * row (`blocks.modes`, overwritten by the next step). A block that reads outside either picture is beyond what the
 * encoder has seen: it is dragged along, wearing `thresholds.drag` of damage per CSS pixel, until it resets.
 */
export function classifyBlocks(
  blocks: MoshBlocks,
  before: LumaGrid,
  beforeOff: { x: number; y: number },
  after: LumaGrid,
  afterOff: { x: number; y: number },
  move: { x: number; y: number },
  distance: number,
  thresholds: MoshThresholds,
  useStill: boolean,
): Uint8Array {
  const { side, samples, damage, alive, still, jitter, modes, nextAlive } = blocks;
  nextAlive.fill(0);
  const count = samples * samples;
  const skip = distance > 0 ? thresholds.skip * Math.min(1, distance / thresholds.skipFull) : thresholds.skip;
  const carried = (b: number, bx: number, by: number) => {
    const fx = bx + move.x;
    const fy = by + move.y;
    // A carried block may bring the picture in from its neighbor, or keep its own while the step is under a block.
    const from = fx >= 0 && fy >= 0 && fx < side && fy < side ? alive[fy * side + fx]! : 0;
    return alive[b]! | from;
  };
  for (let by = 0; by < side; by++) {
    for (let bx = 0; bx < side; bx++) {
      const b = by * side + bx;
      if (useStill && still[b]) {
        modes[b] = MOSH_SKIP;
        nextAlive[b] = alive[b]!;
        continue;
      }
      const sx = bx * samples;
      const sy = by * samples;
      const known =
        inside(sx + beforeOff.x, sy + beforeOff.y, samples, before.side) &&
        inside(sx + afterOff.x, sy + afterOff.y, samples, after.side);
      if (!known) {
        damage[b]! += distance * thresholds.drag;
        if (damage[b]! >= thresholds.reset * jitter[b]!) {
          modes[b] = MOSH_INTRA;
          damage[b] = 0;
          continue;
        }
        modes[b] = MOSH_DRAG;
        nextAlive[b] = carried(b, bx, by);
        continue;
      }
      let sum = 0;
      for (let y = 0; y < samples; y++) {
        const rb = (sy + y + beforeOff.y) * before.side + sx + beforeOff.x;
        const ra = (sy + y + afterOff.y) * after.side + sx + afterOff.x;
        for (let x = 0; x < samples; x++) sum += Math.abs(after.data[ra + x]! - before.data[rb + x]!);
      }
      const change = sum / count;
      if (change < skip) {
        modes[b] = MOSH_SKIP;
        nextAlive[b] = alive[b]!;
        continue;
      }
      damage[b]! += change;
      if (damage[b]! >= thresholds.reset * jitter[b]!) {
        modes[b] = MOSH_INTRA;
        damage[b] = 0;
        continue;
      }
      modes[b] = MOSH_MOVE;
      nextAlive[b] = carried(b, bx, by);
    }
  }
  alive.set(nextAlive);
  return modes;
}

function inside(x: number, y: number, n: number, side: number): boolean {
  return x >= 0 && y >= 0 && x + n <= side && y + n <= side;
}

/** Whether any block still shows something of the takeover. */
export function anyAlive(blocks: MoshBlocks): boolean {
  return blocks.alive.includes(1);
}
