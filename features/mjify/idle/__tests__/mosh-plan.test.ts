import { describe, expect, it } from 'vitest';
import {
  anyAlive,
  classifyBlocks,
  createMoshBlocks,
  type LumaGrid,
  MOSH_DRAG,
  MOSH_INTRA,
  MOSH_MOVE,
  MOSH_SKIP,
} from '../mosh-plan';

// A 64 CSS px square, blocks of 16 at a sample every 2: 4 x 4 blocks of 8 x 8 samples on a 32-sample grid.
const SIZE = 64;
const BLOCK = 16;
const SAMPLE = 2;
const T = { skip: 1.5, skipFull: 8, reset: 40, drag: 1 };

function grid(fill: (x: number, y: number) => number, side = 32): LumaGrid {
  const data = new Uint8Array(side * side);
  for (let y = 0; y < side; y++) for (let x = 0; x < side; x++) data[y * side + x] = fill(x, y);
  return { side, data };
}

const at = (modes: Uint8Array, bx: number, by: number) => modes[by * 4 + bx];

describe('mosh plan', () => {
  it('keeps every block where the page does not change', () => {
    const blocks = createMoshBlocks(SIZE, BLOCK, SAMPLE, []);
    const flat = grid(() => 200, 40);
    const modes = classifyBlocks(blocks, flat, { x: 0, y: 0 }, flat, { x: 0, y: 4 }, { x: 0, y: 1 }, 8, T, true);
    expect([...modes].every((m) => m === MOSH_SKIP)).toBe(true);
    expect(anyAlive(blocks)).toBe(true);
  });

  it('drags blocks that read outside the capture until the distance wears them out', () => {
    const blocks = createMoshBlocks(SIZE, BLOCK, SAMPLE, []);
    const flat = grid(() => 200);
    // Scrolled 8 samples (16 CSS px) down: the last row of blocks reads past the 32-sample capture.
    const modes = classifyBlocks(blocks, flat, { x: 0, y: 0 }, flat, { x: 0, y: 8 }, { x: 0, y: 1 }, 16, T, true);
    for (let bx = 0; bx < 4; bx++) {
      expect(at(modes, bx, 0)).toBe(MOSH_SKIP);
      // 16 of damage against 40 times at least 0.6.
      expect(at(modes, bx, 3)).toBe(MOSH_DRAG);
    }
    // Another 48 CSS px brings each to 64, past 40 times at most 1.4.
    const later = classifyBlocks(blocks, flat, { x: 0, y: 8 }, flat, { x: 0, y: 32 }, { x: 0, y: 3 }, 48, T, true);
    for (let bx = 0; bx < 4; bx++) expect(at(later, bx, 3)).toBe(MOSH_INTRA);
  });

  it('scales the skip threshold down for a short step', () => {
    // Every sample changes by 1 luma: under the full threshold, over the one for a 2 CSS px step.
    const a = grid(() => 100, 40);
    const b = grid(() => 101, 40);
    const long = classifyBlocks(
      createMoshBlocks(SIZE, BLOCK, SAMPLE, []),
      a,
      { x: 0, y: 0 },
      b,
      { x: 0, y: 4 },
      { x: 0, y: 0 },
      8,
      T,
      true,
    );
    const short = classifyBlocks(
      createMoshBlocks(SIZE, BLOCK, SAMPLE, []),
      a,
      { x: 0, y: 0 },
      b,
      { x: 0, y: 1 },
      { x: 0, y: 0 },
      2,
      T,
      true,
    );
    expect(at(long, 0, 0)).toBe(MOSH_SKIP);
    expect(at(short, 0, 0)).toBe(MOSH_MOVE);
  });

  it('carries a block that changes a little and resets it once its damage passes the threshold', () => {
    const blocks = createMoshBlocks(SIZE, BLOCK, SAMPLE, []);
    // A vertical gradient: each sample of scroll changes every sample by 4 luma.
    const ramp = grid((_, y) => y * 4, 64);
    let off = 0;
    const seen: number[] = [];
    for (let i = 0; i < 30 && !seen.includes(MOSH_INTRA); i++) {
      const modes = classifyBlocks(
        blocks,
        ramp,
        { x: 0, y: off },
        ramp,
        { x: 0, y: off + 1 },
        { x: 0, y: 0 },
        2,
        T,
        true,
      );
      seen.push(at(modes, 0, 0)!);
      off++;
    }
    expect(seen[0]).toBe(MOSH_MOVE);
    expect(seen.at(-1)).toBe(MOSH_INTRA);
    // Damage 4 per step against a threshold of 40 times 0.6 to 1.4.
    expect(seen.length).toBeGreaterThanOrEqual(6);
    expect(seen.length).toBeLessThanOrEqual(15);
  });

  it('holds still blocks whatever the page does under them', () => {
    const blocks = createMoshBlocks(SIZE, BLOCK, SAMPLE, [{ left: 0, top: 0, width: 64, height: 20 }]);
    const noise = grid((x, y) => ((x * 37 + y * 91) % 251) & 255, 64);
    const modes = classifyBlocks(blocks, noise, { x: 0, y: 0 }, noise, { x: 0, y: 3 }, { x: 0, y: 0 }, 6, T, true);
    for (let bx = 0; bx < 4; bx++) {
      expect(at(modes, bx, 0)).toBe(MOSH_SKIP);
      expect(at(modes, bx, 1)).not.toBe(MOSH_SKIP);
    }
  });

  it('is spent once every block has reset', () => {
    const blocks = createMoshBlocks(SIZE, BLOCK, SAMPLE, []);
    const flat = grid(() => 0);
    classifyBlocks(blocks, flat, { x: 0, y: 0 }, flat, { x: 0, y: 40 }, { x: 0, y: 5 }, 80, T, true);
    expect(anyAlive(blocks)).toBe(false);
  });
});
