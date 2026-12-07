/**
 * The WebAssembly ABI of `mjify-core` (features/mjify/core): the exact export list of
 * `engine/wasm/mjify_core.wasm`. Raw exports, no wasm-bindgen, no imports: the module instantiates with `{}`.
 *
 * This file is a CONTRACT (design: docs/superpowers/specs/2026-12-06-mjify-design.md, section 5). The Rust crate
 * implements it and `engine/core.ts` consumes it; `engine/__tests__/core-freshness.test.ts` fails when the binary's exports and
 * {@link CORE_EXPORT_NAMES} differ. Change it only together with the crate, and bump {@link ABI_VERSION}.
 *
 * Conventions
 * - Every pointer is a byte offset into `memory`. Buffers the caller passes in are allocated with `mj_alloc` and
 *   freed with `mj_free` by the caller; the core copies what it keeps. Pointers the core returns
 *   (`*_assignments`, `sim_positions`, `gif_bytes`) point into memory the handle owns: valid until the next call that
 *   takes the same handle, never freed by the caller. `memory.buffer` may be replaced by any call that allocates, so
 *   re-create typed-array views after each call.
 * - A handle is a non-zero pointer; 0 means the constructor refused its input. Every `*_free(0)` is a no-op.
 * - `n` is the grid side (64..=256). Cell index = y * n + x. RGB buffers are n*n*3 bytes, weights n*n bytes,
 *   assignments n*n little-endian u32 (index = target cell, value = source cell).
 * - Booleans are u32 0 / 1. Integer parameters are i32/u32 (JS numbers); floats are f32 unless noted.
 */
export const ABI_VERSION = 1;

/** `algorithm` parameter of {@link MjifyCoreExports.solver_new}. */
export const ALGORITHM_FAST = 0;
export const ALGORITHM_OPTIMAL = 1;

export interface MjifyCoreExports {
  readonly memory: WebAssembly.Memory;

  /** Returns {@link ABI_VERSION}. */
  mj_abi_version(): number;
  /** Allocate `size` bytes, 8-byte aligned. Never returns 0 for size > 0 (aborts on out-of-memory). */
  mj_alloc(size: number): number;
  mj_free(ptr: number, size: number): void;

  // ── Solver (design 7.1 to 7.3) ───────────────────────────────────────────────────────────────────────────────
  /**
   * `src_rgb`, `tgt_rgb`: n*n*3. `weights`: n*n. `proximity`: already scaled for the resolution (0..=50).
   * `algorithm`: ALGORITHM_FAST | ALGORITHM_OPTIMAL. `swaps_per_pixel` (fast only, >= 1). `seed`: PRNG seed.
   * Returns 0 (as every constructor does) for input outside these ranges.
   */
  solver_new(
    n: number,
    src_rgb: number,
    tgt_rgb: number,
    weights: number,
    proximity: number,
    algorithm: number,
    swaps_per_pixel: number,
    seed: number,
  ): number;
  /**
   * Fast: run `budget` generations. Optimal: run `budget` rows; the first call also runs the label initialization
   * (one pass over the whole cost matrix), so `solver_new` itself is cheap. Returns 1 once the solve is complete.
   */
  solver_step(handle: number, budget: number): number;
  /**
   * 0..1. Fast: 1 - max_dist / n of the last generation, which ends just under 1 (about 0.98): a caller that
   * shows a bar sets it to 1 when the solve reports done. Optimal: rows done / (n*n).
   */
  solver_progress(handle: number): number;
  /** Pointer to u32[n*n]. Fast: always a permutation. Optimal: unassigned targets hold 0 until complete. */
  solver_assignments(handle: number): number;
  /** Write the image-so-far (target order, source colors) as RGB into `out_rgb` (n*n*3, caller-allocated). */
  solver_preview(handle: number, out_rgb: number): void;
  /** Sum of the cost function over the current assignment, as f64 (tests and tuning). */
  solver_total_cost(handle: number): number;
  solver_free(handle: number): void;

  // ── Drawing solver (design 7.5); the grid is always 128 ──────────────────────────────────────────────────────
  /** `tgt_rgb`: 128*128*3. `weights`: 128*128. Starts from the identity assignment on a blank (white) canvas. */
  draw_new(tgt_rgb: number, weights: number, proximity: number, seed: number): number;
  /**
   * One generation. `colors_rgb`: the live painted colors by SOURCE cell (128*128*3). `stroke_ids`: u32[128*128] by
   * SOURCE cell. Returns the number of swaps made.
   */
  draw_step(handle: number, colors_rgb: number, stroke_ids: number): number;
  /** Pointer to u32[128*128]. */
  draw_assignments(handle: number): number;
  draw_free(handle: number): void;

  // ── Physics sim (design 7.4) ─────────────────────────────────────────────────────────────────────────────────
  /** n*n cells at their home positions in a `space` x `space` square, identity assignment, dst_force 0. */
  sim_new(n: number, space: number): number;
  /** Pointer to f32[n*n*2] (x, y per SOURCE cell), in sim-space units. Stable for the handle's life. */
  sim_positions(handle: number): number;
  /**
   * `assignments`: u32[n*n]. Sets each cell's source and destination and zeroes its velocity and acceleration; keeps
   * its position, age, stroke id and dst_force (obamify's `set_assignments`).
   */
  sim_set_assignments(handle: number, assignments: number): void;
  /** Set dst_force on every cell. */
  sim_set_dst_force(handle: number, dst_force: number): void;
  /**
   * obamify's `reset_sim` + `prepare_play`: put every cell at the start of the given direction and zero its age,
   * velocity and acceleration. Call it after `sim_set_assignments`: it records the baseline of `sim_progress`.
   */
  sim_prepare_play(handle: number, reverse: number): void;
  /**
   * Advance `steps` steps (one step = one obamify `update`). Returns the rest metric after the last step:
   * max(largest stored speed, largest distance to destination), in sim units.
   */
  sim_step(handle: number, steps: number): number;
  /**
   * Move every cell the fraction `k` (0..1; 1 snaps) of the way to its SOURCE (home) position and zero its velocity;
   * returns the largest remaining distance.
   */
  sim_return_step(handle: number, k: number): number;
  /** 0..1, clamped: 1 - (mean distance to destination) / (that mean at the last `sim_prepare_play`); 1 when that was 0. */
  sim_progress(handle: number): number;
  /** Drawing mode: zero the cell's age and set its dst_force and stroke id. `index` is a SOURCE cell. */
  sim_paint(handle: number, index: number, dst_force: number, stroke_id: number): void;
  sim_free(handle: number): void;

  // ── GIF export (design 7.6) ──────────────────────────────────────────────────────────────────────────────────
  /** `src_rgb`: n*n*3. `assignments`: u32[n*n]. Builds the sim (400-unit space), palette and header, runs the warm-up. */
  gif_new(n: number, src_rgb: number, assignments: number, reverse: number): number;
  /**
   * Advance, rasterize and encode up to `frames` frames. Returns 1 once the file is complete (trailer written): the
   * frame counter reached GIF_MAX_FRAMES, or a frame did not fit under GIF_MAX_BYTES and the counter is at least
   * GIF_MIN_FRAMES (design 7.6).
   */
  gif_step(handle: number, frames: number): number;
  /** The frame counter (frames attempted; a frame refused for size still counts). */
  gif_frames(handle: number): number;
  /** Pointer to the encoded bytes; complete only after `gif_step` returned 1. */
  gif_bytes(handle: number): number;
  gif_len(handle: number): number;
  gif_free(handle: number): void;
}

/** Every export name, for the ABI test. Keep in the order of the interface. */
export const CORE_EXPORT_NAMES = [
  'memory',
  'mj_abi_version',
  'mj_alloc',
  'mj_free',
  'solver_new',
  'solver_step',
  'solver_progress',
  'solver_assignments',
  'solver_preview',
  'solver_total_cost',
  'solver_free',
  'draw_new',
  'draw_step',
  'draw_assignments',
  'draw_free',
  'sim_new',
  'sim_positions',
  'sim_set_assignments',
  'sim_set_dst_force',
  'sim_prepare_play',
  'sim_step',
  'sim_return_step',
  'sim_progress',
  'sim_paint',
  'sim_free',
  'gif_new',
  'gif_step',
  'gif_frames',
  'gif_bytes',
  'gif_len',
  'gif_free',
] as const satisfies readonly (keyof MjifyCoreExports)[];
