import { readFileSync } from 'node:fs';
import path from 'node:path';
import sharp from 'sharp';
import { beforeAll, describe, expect, it } from 'vitest';
import { CORE_WASM_PATH } from '../../../../scripts/mjify/core-hash.mjs';
import { ALGORITHM_FAST, type MjifyCoreExports } from '../abi';
import {
  APP_DST_FORCE,
  APP_SWAPS_PER_PIXEL,
  GIF_MAX_BYTES,
  GIF_MAX_FRAMES,
  GIF_MIN_FRAMES,
  IDLE_SWAPS_PER_PIXEL,
  PROXIMITY_DEFAULT,
  REFERENCE_SWAPS_PER_PIXEL,
  SIM_SPACE,
  SOLVER_SEED,
} from '../constants';

const SIDE = 128;
const CELLS = SIDE * SIDE;
const ASSETS = path.join(process.cwd(), 'features/mjify/assets');
const TIMEOUT = 120_000;
/** The raw size of one 400 x 400 indexed frame, which is what the core's size guard adds (design 7.6). */
const SIDE_RAW_FRAME = 400 * 400;
const GIF_FRAME_SLACK = 32;

let core: MjifyCoreExports;
let target: Uint8Array;
let weights: Uint8Array;
let sources: Uint8Array[];

/** mulberry32: a small seeded PRNG for the fixtures. */
function mulberry32(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** A diagonal gradient per channel plus noise of up to 60 levels either way. */
function makeSource(seed: number): Uint8Array {
  const random = mulberry32(seed);
  const out = new Uint8Array(CELLS * 3);
  for (let y = 0; y < SIDE; y++) {
    for (let x = 0; x < SIDE; x++) {
      const gradient = [x / (SIDE - 1), y / (SIDE - 1), (x + y) / (2 * (SIDE - 1))];
      for (let c = 0; c < 3; c++) {
        const noise = random() * 2 - 1;
        out[(y * SIDE + x) * 3 + c] = Math.min(255, Math.max(0, Math.round(gradient[c]! * 255 + noise * 60)));
      }
    }
  }
  return out;
}

/** Copy bytes into core memory; the caller frees. */
function put(bytes: Uint8Array): number {
  const ptr = core.mj_alloc(bytes.length);
  new Uint8Array(core.memory.buffer, ptr, bytes.length).set(bytes);
  return ptr;
}

function readU32(ptr: number, count: number): Uint32Array {
  return new Uint32Array(core.memory.buffer, ptr, count).slice();
}

function isPermutation(a: Uint32Array): boolean {
  const seen = new Uint8Array(a.length);
  for (const v of a) {
    if (v >= a.length || seen[v]) return false;
    seen[v] = 1;
  }
  return true;
}

interface Solve {
  assignments: Uint32Array;
  cost: number;
  identityCost: number;
  ms: number;
}

const solveCache = new Map<string, Solve>();

/** Solve source `index` (1-based) with `spp` swaps per pixel, to the end. Cached: the solve is deterministic. */
function solve(index: number, spp: number): Solve {
  const key = `${index}:${spp}`;
  const cached = solveCache.get(key);
  if (cached) return cached;
  const src = put(sources[index - 1]!);
  const tgt = put(target);
  const w = put(weights);
  const handle = core.solver_new(SIDE, src, tgt, w, PROXIMITY_DEFAULT, ALGORITHM_FAST, spp, SOLVER_SEED);
  expect(handle).not.toBe(0);
  const identityCost = core.solver_total_cost(handle);
  const started = performance.now();
  while (!core.solver_step(handle, 1)) {
    // One generation per call: the worker slices the same way.
  }
  const ms = performance.now() - started;
  const result = {
    assignments: readU32(core.solver_assignments(handle), CELLS),
    cost: core.solver_total_cost(handle),
    identityCost,
    ms,
  };
  core.solver_free(handle);
  for (const ptr of [src, tgt, w]) core.mj_free(ptr, ptr === w ? CELLS : CELLS * 3);
  solveCache.set(key, result);
  return result;
}

beforeAll(async () => {
  const { instance } = await WebAssembly.instantiate(readFileSync(CORE_WASM_PATH), {});
  core = instance.exports as unknown as MjifyCoreExports;
  target = new Uint8Array(await sharp(path.join(ASSETS, 'marlonjack-128.png')).removeAlpha().raw().toBuffer());
  weights = new Uint8Array(await sharp(path.join(ASSETS, 'weights-128.png')).extractChannel(0).raw().toBuffer());
  sources = [1, 2, 3, 4, 5].map(makeSource);
  expect(target.length).toBe(CELLS * 3);
  expect(weights.length).toBe(CELLS);
});

describe('fast solver (AC-S1 to AC-S4)', () => {
  it('AC-S1: returns a permutation, identical on two runs', { timeout: TIMEOUT }, () => {
    for (let i = 1; i <= 5; i++) {
      const first = solve(i, APP_SWAPS_PER_PIXEL);
      expect(isPermutation(first.assignments), `fixture ${i}`).toBe(true);
      solveCache.delete(`${i}:${APP_SWAPS_PER_PIXEL}`);
      const second = solve(i, APP_SWAPS_PER_PIXEL);
      expect(new Uint8Array(second.assignments.buffer), `fixture ${i}`).toEqual(
        new Uint8Array(first.assignments.buffer),
      );
    }
  });

  it('AC-S2: lowers the cost by at least 20 percent', { timeout: TIMEOUT }, () => {
    for (let i = 1; i <= 5; i++) {
      const { cost, identityCost } = solve(i, APP_SWAPS_PER_PIXEL);
      expect(cost, `fixture ${i}`).toBeLessThanOrEqual(0.8 * identityCost);
    }
  });

  it('AC-S3: fewer swaps per pixel cost little quality', { timeout: TIMEOUT }, () => {
    const reference = solve(1, REFERENCE_SWAPS_PER_PIXEL).cost;
    expect(solve(1, APP_SWAPS_PER_PIXEL).cost).toBeLessThanOrEqual(1.01 * reference);
    expect(solve(1, IDLE_SWAPS_PER_PIXEL).cost).toBeLessThanOrEqual(1.03 * reference);
  });

  it('AC-S4: a deadline after 20 generations still leaves a permutation', { timeout: TIMEOUT }, () => {
    const src = put(sources[0]!);
    const tgt = put(target);
    const w = put(weights);
    const handle = core.solver_new(
      SIDE,
      src,
      tgt,
      w,
      PROXIMITY_DEFAULT,
      ALGORITHM_FAST,
      APP_SWAPS_PER_PIXEL,
      SOLVER_SEED,
    );
    expect(core.solver_step(handle, 20)).toBe(0);
    expect(isPermutation(readU32(core.solver_assignments(handle), CELLS))).toBe(true);
    expect(core.solver_progress(handle)).toBeGreaterThan(0);
    core.solver_free(handle);
    core.mj_free(src, CELLS * 3);
    core.mj_free(tgt, CELLS * 3);
    core.mj_free(w, CELLS);
  });

  it('a freed handle does not disturb a live one', { timeout: TIMEOUT }, () => {
    const src = put(sources[0]!);
    const tgt = put(target);
    const w = put(weights);
    const make = () =>
      core.solver_new(SIDE, src, tgt, w, PROXIMITY_DEFAULT, ALGORITHM_FAST, IDLE_SWAPS_PER_PIXEL, SOLVER_SEED);
    const doomed = make();
    const live = make();
    for (let i = 0; i < 10; i++) {
      core.solver_step(doomed, 1);
      core.solver_step(live, 1);
    }
    core.solver_free(doomed);
    const reused = make(); // may reuse the freed block
    core.solver_step(reused, 3);
    while (!core.solver_step(live, 1)) {
      // finish the survivor
    }
    const result = readU32(core.solver_assignments(live), CELLS);
    expect(new Uint8Array(result.buffer)).toEqual(new Uint8Array(solve(1, IDLE_SWAPS_PER_PIXEL).assignments.buffer));
    core.solver_free(live);
    core.solver_free(reused);
    core.mj_free(src, CELLS * 3);
    core.mj_free(tgt, CELLS * 3);
    core.mj_free(w, CELLS);
  });
});

/** A fresh sim of `side` cells, assignments set and ready to play; the caller frees both. */
function startSim(side: number, assignments: Uint32Array): { handle: number; free: () => void } {
  const handle = core.sim_new(side, SIM_SPACE);
  expect(handle).not.toBe(0);
  const ptr = put(new Uint8Array(assignments.buffer));
  core.sim_set_assignments(handle, ptr);
  core.sim_set_dst_force(handle, APP_DST_FORCE);
  core.sim_prepare_play(handle, 0);
  return {
    handle,
    free: () => {
      core.sim_free(handle);
      core.mj_free(ptr, assignments.byteLength);
    },
  };
}

/**
 * Milliseconds per sim step in consecutive windows of a morph, each the best of a few runs (the first run also
 * pays for the engine's tier-up and the machine is shared).
 */
function timeSimWindows(side: number, assignments: Uint32Array, windows: number, steps: number): number[] {
  const best = new Array<number>(windows).fill(Infinity);
  for (let run = 0; run < 3; run++) {
    const sim = startSim(side, assignments);
    for (let w = 0; w < windows; w++) {
      const started = performance.now();
      core.sim_step(sim.handle, steps);
      best[w] = Math.min(best[w]!, (performance.now() - started) / steps);
    }
    sim.free();
  }
  return best;
}

const mean = (values: number[]) => values.reduce((sum, v) => sum + v, 0) / values.length;
const describeWindows = (ms: number[]) =>
  `mean ${mean(ms).toFixed(2)} ms, worst window ${Math.max(...ms).toFixed(2)} ms`;

/** The 128 assignment lifted to a 256 grid: each cell becomes a 2x2 block that moves with its source block. */
function liftTo256(a: Uint32Array): Uint32Array {
  const side = SIDE * 2;
  const out = new Uint32Array(side * side);
  for (let t = 0; t < CELLS; t++) {
    const [tx, ty] = [t % SIDE, Math.floor(t / SIDE)];
    const [sx, sy] = [a[t]! % SIDE, Math.floor(a[t]! / SIDE)];
    for (let k = 0; k < 4; k++) {
      const [ox, oy] = [k & 1, k >> 1];
      out[(ty * 2 + oy) * side + tx * 2 + ox] = (sy * 2 + oy) * side + sx * 2 + ox;
    }
  }
  return out;
}

/** The block structure of a GIF89a file, parsed strictly: any unexpected byte throws. */
function parseGif(bytes: Uint8Array) {
  let at = 0;
  const u8 = () => {
    if (at >= bytes.length) throw new Error('GIF ends early');
    return bytes[at++]!;
  };
  const u16 = () => u8() | (u8() << 8);
  /** Reads sub-blocks up to the terminator; returns their concatenated data. */
  const subBlocks = () => {
    const out: number[] = [];
    for (let size = u8(); size > 0; size = u8()) for (let i = 0; i < size; i++) out.push(u8());
    return out;
  };
  const header = String.fromCharCode(...Array.from({ length: 6 }, u8));
  const width = u16();
  const height = u16();
  const packed = u8();
  u8(); // background color index
  u8(); // pixel aspect ratio
  if (packed & 0x80) at += 3 * (1 << ((packed & 7) + 1));
  let images = 0;
  let trailerAt = -1;
  const delays: number[] = [];
  const loops: number[] = [];
  while (trailerAt < 0) {
    const introducer = u8();
    if (introducer === 0x3b) {
      trailerAt = at - 1;
    } else if (introducer === 0x21) {
      const label = u8();
      if (label === 0xf9) {
        const data = subBlocks();
        delays.push(data[1]! | (data[2]! << 8));
      } else if (label === 0xff) {
        const size = u8();
        let id = '';
        for (let i = 0; i < size; i++) id += String.fromCharCode(u8());
        const data = subBlocks();
        if (id === 'NETSCAPE2.0' && data[0] === 1) loops.push(data[1]! | (data[2]! << 8));
      } else {
        subBlocks();
      }
    } else if (introducer === 0x2c) {
      images++;
      at += 8; // left, top, width, height
      const flags = u8();
      if (flags & 0x80) at += 3 * (1 << ((flags & 7) + 1));
      u8(); // LZW minimum code size
      subBlocks();
    } else {
      throw new Error(`unexpected GIF block 0x${introducer.toString(16)} at ${at - 1}`);
    }
  }
  return { header, width, height, images, delays, loops, trailerAt, end: at };
}

describe('sim and GIF through the ABI', () => {
  const timings: Record<string, string> = {};

  it('sim smoke: finite positions and real progress after 600 steps', { timeout: TIMEOUT }, () => {
    const sim = startSim(SIDE, solve(1, APP_SWAPS_PER_PIXEL).assignments);
    expect(core.sim_progress(sim.handle)).toBe(0);
    core.sim_step(sim.handle, 600);
    const positions = new Float32Array(core.memory.buffer, core.sim_positions(sim.handle), CELLS * 2);
    expect(positions.every(Number.isFinite)).toBe(true);
    expect(core.sim_progress(sim.handle)).toBeGreaterThan(0.5);
    sim.free();
  });

  it('times the sim at 128 and 256', { timeout: TIMEOUT }, () => {
    const assignments = solve(1, APP_SWAPS_PER_PIXEL).assignments;
    timings['sim step 128, steps 1-700 (NFR-5 <= 1 ms)'] = describeWindows(timeSimWindows(SIDE, assignments, 14, 50));
    const lifted = liftTo256(assignments);
    expect(isPermutation(lifted)).toBe(true);
    timings['sim step 256, steps 1-300 (NFR-5 <= 4 ms)'] = describeWindows(timeSimWindows(SIDE * 2, lifted, 6, 50));
  });

  it('GIF smoke: a complete, size-capped GIF89a', { timeout: TIMEOUT }, () => {
    const { assignments } = solve(1, APP_SWAPS_PER_PIXEL);
    const src = put(sources[0]!);
    const a = put(new Uint8Array(assignments.buffer));
    const started = performance.now();
    const handle = core.gif_new(SIDE, src, a, 0);
    expect(handle).not.toBe(0);
    while (!core.gif_step(handle, 4)) {
      // the worker encodes in slices of GIF_SLICE_FRAMES
    }
    const ms = performance.now() - started;
    const length = core.gif_len(handle);
    const bytes = new Uint8Array(core.memory.buffer, core.gif_bytes(handle), length).slice();
    const frames = core.gif_frames(handle);
    timings['GIF export, 128 grid'] = `${ms.toFixed(0)} ms, ${frames} frames, ${(length / 1024 / 1024).toFixed(2)} MiB`;
    expect(new TextDecoder().decode(bytes.subarray(0, 6))).toBe('GIF89a');
    expect(bytes[bytes.length - 1]).toBe(0x3b);
    expect(length).toBeLessThanOrEqual(GIF_MAX_BYTES);
    // Every frame, unless the file hit the size cap: then the first frame that no longer fit past the minimum
    // ends it, and that frame (raw size, not encoded) is what the guard measures.
    if (frames !== GIF_MAX_FRAMES) {
      expect(frames).toBeGreaterThanOrEqual(GIF_MIN_FRAMES);
      expect(length + SIDE_RAW_FRAME + GIF_FRAME_SLACK).toBeGreaterThan(GIF_MAX_BYTES);
    }
    const gif = parseGif(bytes);
    expect(gif.header).toBe('GIF89a');
    expect([gif.width, gif.height]).toEqual([400, 400]);
    // The core counts the frame that trips the size guard but writes nothing for it, so a size-capped file has one
    // image fewer than gif_frames; a file that ran to GIF_MAX_FRAMES has exactly gif_frames.
    expect(gif.images).toBe(frames === GIF_MAX_FRAMES ? frames : frames - 1);
    expect(gif.loops).toEqual([0]);
    expect(gif.delays.length).toBe(gif.images);
    expect(gif.delays.every((delay) => delay === 8)).toBe(true);
    expect(gif.trailerAt).toBe(bytes.length - 1);
    expect(gif.end).toBe(bytes.length);
    core.gif_free(handle);
    core.mj_free(src, CELLS * 3);
    core.mj_free(a, CELLS * 4);
  });

  it('prints the NFR timings', () => {
    const rows = {
      [`fast solve 128, ${APP_SWAPS_PER_PIXEL} swaps per pixel (NFR-4 <= 2500 ms)`]: `${solve(1, APP_SWAPS_PER_PIXEL).ms.toFixed(0)} ms`,
      [`fast solve 128, ${IDLE_SWAPS_PER_PIXEL} swaps per pixel (NFR-4 <= 1000 ms)`]: `${solve(1, IDLE_SWAPS_PER_PIXEL).ms.toFixed(0)} ms`,
      [`fast solve 128, ${REFERENCE_SWAPS_PER_PIXEL} swaps per pixel`]: `${solve(1, REFERENCE_SWAPS_PER_PIXEL).ms.toFixed(0)} ms`,
      ...timings,
    };
    // eslint-disable-next-line no-console -- the timing table is this test's report; nothing asserts it
    console.log(`MJify core timings (NFR-4, NFR-5 <= 1 / 4 ms, NFR-7 <= 6000 ms)\n${JSON.stringify(rows, null, 2)}`);
    expect(Object.keys(rows).length).toBeGreaterThan(3);
  });
});
