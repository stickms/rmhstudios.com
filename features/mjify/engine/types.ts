/**
 * MJify's domain types, worker protocol and module interfaces (design:
 * docs/superpowers/specs/2026-12-06-mjify-design.md, section 5). A CONTRACT file: every engine module implements the
 * interface named for it here, and the UI and the idle takeover use only these. Type-only; no runtime code.
 */

// ── Domain ─────────────────────────────────────────────────────────────────────────────────────────────────────

/** An RGB image, 3 bytes per pixel, row-major, no padding. */
export interface RgbImage {
  width: number;
  height: number;
  data: Uint8Array;
}

/** obamify's CropScale. `x`, `y`: -1 (left/top) .. 0 (center) .. 1 (right/bottom). `scale`: 1 (fit) .. 5 (zoomed in). */
export interface CropScale {
  x: number;
  y: number;
  scale: number;
}

export type Algorithm = 'fast' | 'optimal';

/** What the new-image dialog edits (obamify's GenerationSettings). */
export interface GenerationSettings {
  id: string;
  name: string;
  /** 0..50, as the slider shows it (unscaled). */
  proximity: number;
  algorithm: Algorithm;
  /** Grid side, 64..256. */
  side: number;
  sourceCrop: CropScale;
  targetCrop: CropScale;
  /** null = Marlon Jack with his weights; an image = that image with uniform weights. */
  customTarget: RgbImage | null;
}

/** A finished transformation (obamify's Preset). */
export interface Preset {
  id: string;
  name: string;
  /** Grid side. */
  side: number;
  /** The source cells' colors, RGB, side*side*3. */
  source: Uint8Array;
  /** By target cell, the source cell that lands there. Length side*side. */
  assignments: Uint32Array;
  builtin: boolean;
}

/** A built-in preset's files (engine/presets.ts). */
export interface BuiltinPresetRef {
  id: string;
  name: string;
  /** URL of the 128x128 source PNG. */
  sourceUrl: string;
  /** URL of the assignments, 128*128 little-endian u16. */
  assignmentsUrl: string;
}

// ── Worker protocol (engine/mjify.worker.ts <-> engine/client.ts) ──────────────────────────────────────────────

export interface SolveInput {
  side: number;
  /** RGB side*side*3 (already cropped and resampled). */
  source: Uint8Array;
  target: Uint8Array;
  /** side*side. */
  weights: Uint8Array;
  /** Already scaled for the resolution (image.ts scaleProximity). */
  proximity: number;
  algorithm: Algorithm;
  swapsPerPixel: number;
  /** Stop and return the current permutation after this long (fast algorithm only). */
  deadlineMs?: number;
  /** Post the image-so-far with progress events. */
  preview: boolean;
}

export interface SolveResult {
  assignments: Uint32Array;
  /** Generations (fast) or rows (optimal) run. */
  iterations: number;
  ms: number;
  /** True when deadlineMs ended the solve before it converged. */
  deadlineHit: boolean;
}

export interface GifInput {
  side: number;
  source: Uint8Array;
  assignments: Uint32Array;
  reverse: boolean;
}

export interface DrawInput {
  /** RGB 128*128*3 and 128*128, from target.ts at side 128. */
  target: Uint8Array;
  weights: Uint8Array;
  proximity: number;
}

export type WorkerRequest =
  | { type: 'init'; module: WebAssembly.Module }
  | ({ type: 'solve'; job: number } & SolveInput)
  | ({ type: 'gif'; job: number } & GifInput)
  | ({ type: 'draw-start'; job: number } & DrawInput)
  /** The live painted colors (RGB by source cell) and stroke ids (by source cell) of a drawing session. */
  | { type: 'draw-update'; job: number; colors: Uint8Array; strokeIds: Uint32Array }
  /** Ends any job: a solve, a GIF export or a drawing session. */
  | { type: 'cancel'; job: number };

export type WorkerEvent =
  | { type: 'ready' }
  | { type: 'progress'; job: number; value: number; preview: Uint8Array | null }
  | ({ type: 'solved'; job: number } & SolveResult)
  | { type: 'gif-progress'; job: number; frames: number; total: number }
  | { type: 'gif-done'; job: number; bytes: Uint8Array }
  | { type: 'draw-assignments'; job: number; assignments: Uint32Array }
  | { type: 'cancelled'; job: number }
  | { type: 'error'; job: number; message: string };

// ── engine/core.ts ─────────────────────────────────────────────────────────────────────────────────────────────

import type { MjifyCoreExports } from './abi';

/** One instance of the WASM module with memory helpers. */
export interface Core {
  readonly exports: MjifyCoreExports;
  /** Allocate and copy `bytes` in; returns the pointer. The caller frees it with `free(ptr, bytes.byteLength)`. */
  copyIn(bytes: ArrayBufferView): number;
  alloc(size: number): number;
  free(ptr: number, size: number): void;
  /** Fresh views over the current memory buffer (never cache across calls into the core). */
  u8(ptr: number, length: number): Uint8Array;
  u32(ptr: number, length: number): Uint32Array;
  f32(ptr: number, length: number): Float32Array;
}

/**
 * core.ts exports (no DOM, no asset import: Node tests and the worker use it):
 *   instantiateCore(module: WebAssembly.Module): Promise<Core>     a new instance; rejects when mj_abi_version() != ABI_VERSION
 *
 * core-loader.ts exports (browser page thread only; owns the `mjify_core.wasm?url` import):
 *   loadCoreModule(): Promise<WebAssembly.Module>      fetch + compileStreaming (ArrayBuffer fallback), once per page
 *   getPageCore(): Promise<Core>                       the page thread's one shared instance (sim only), created on first call
 */

// ── engine/client.ts ───────────────────────────────────────────────────────────────────────────────────────────

/**
 * A running job. `result` resolves null when the job was cancelled and rejects on a worker error. Inputs are
 * structured-cloned (never transferred: callers keep their buffers); results are fresh buffers the caller owns.
 * Jobs are independent and may overlap. Cancelling a solve whose algorithm is 'optimal' terminates the worker (every
 * other running job resolves null) and the client starts a new worker on its next call.
 */
export interface JobHandle<T> {
  result: Promise<T | null>;
  cancel(): void;
}

export interface DrawSession {
  /** Send the current painted colors and stroke ids (the client copies them). */
  update(colors: Uint8Array, strokeIds: Uint32Array): void;
  stop(): void;
}

export interface MjifyClient {
  solve(input: SolveInput, onProgress?: (value: number, preview: Uint8Array | null) => void): JobHandle<SolveResult>;
  exportGif(input: GifInput, onProgress?: (frames: number, total: number) => void): JobHandle<Uint8Array>;
  startDrawing(input: DrawInput, onAssignments: (assignments: Uint32Array) => void): DrawSession;
  /** Terminate the worker. A later getMjifyClient() starts a new one. */
  dispose(): void;
}

/** client.ts exports: getMjifyClient(): Promise<MjifyClient>   (one worker per page, created on first call) */

// ── engine/sim-runner.ts ───────────────────────────────────────────────────────────────────────────────────────

export interface SimFrame {
  /** The sim's rest metric after this frame's steps (0 = settled). */
  rest: number;
  /** sim_progress: 0 at the start of a play, 1 at its end. */
  progress: number;
  /** While returnHome() runs: the largest remaining distance / the largest at its start (1 -> 0); otherwise 0. */
  returning: number;
}

/**
 * The page-side sim instance and its frame loop. The ONLY requestAnimationFrame user in the feature. The loop runs
 * while a play or a return is in flight, or while keepAlive is set, and stops itself otherwise (design NFR-10).
 */
export interface SimRunner {
  readonly side: number;
  readonly space: number;
  /** A fresh view of the positions (x, y per source cell). Valid until the next call into the runner. */
  positions(): Float32Array;
  setAssignments(assignments: Uint32Array): void;
  setDstForce(dstForce: number): void;
  /** prepare_play, then start the loop. */
  play(reverse: boolean): void;
  /** Ease every cell to its source position (sim_return_step per frame step) and resolve when there (or at maxSteps). */
  returnHome(k: number, maxSteps: number): Promise<void>;
  /** Drawing mode: sim_paint. */
  paint(index: number, dstForce: number, strokeId: number): void;
  /** Drawing mode: keep the loop running at rest. */
  setKeepAlive(on: boolean): void;
  /** Called after every frame in which the sim advanced at least one step (and after the last frame of a return). */
  onFrame: ((frame: SimFrame) => void) | null;
  /** Called when the loop stops by itself (settled or timed out). */
  onSettled: (() => void) | null;
  readonly running: boolean;
  /** Stop the loop now (cells stay where they are). */
  stop(): void;
  /** Stop, free the sim, drop the callbacks. */
  dispose(): void;
}

/** The clock and frame scheduler the runner uses; tests inject a fake. Defaults to the window's. */
export interface FrameScheduler {
  request(callback: (timeMs: number) => void): number;
  cancel(id: number): void;
}

/** sim-runner.ts exports: createSimRunner(core: Core, side: number, space: number, scheduler?: FrameScheduler): SimRunner */

// ── engine/draw.ts (drawing mode's brush; pure) ────────────────────────────────────────────────────────────────

/** The page-side state of a drawing session. All arrays are by SOURCE cell, DRAW_SIDE * DRAW_SIDE long. */
export interface DrawState {
  /** Painted colors, RGB floats 0..1 (3 per cell); blended in float, as obamify does. */
  colors: Float32Array;
  strokeIds: Uint32Array;
  /** Strokes started so far; a new press increments it and paints with the new value. */
  strokeCount: number;
}

/**
 * draw.ts exports:
 *   createDrawState(): DrawState                                   every cell DRAW_BLANK, stroke id 0
 *   brushSegment(state: DrawState, positions: Float32Array, from: { x: number; y: number } | null,
 *                to: { x: number; y: number }, color: number, strokeId: number): number[]
 *       obamify's `draw`: for every cell whose position is within reach of the segment from..to (a point when from is
 *       null; sim units), blend its color toward `color` (0xRRGGBB) and set its stroke id. Returns the cells touched.
 *       The caller calls SimRunner.paint(index, strokeForce(strokeId), strokeId) for each.
 *   strokeForce(strokeId: number): number                          DRAW_FORCE_BASE + sqrt(strokeId * DRAW_FORCE_PER_STROKE)
 *   drawColorsRgb(state: DrawState): Uint8Array                    RGB bytes for the solver (floor(c * 256) clamped to 255)
 *   drawColorsRgba(state: DrawState): Uint8Array                   RGBA bytes for the renderer
 */

// ── engine/render/voronoi-gl.ts ────────────────────────────────────────────────────────────────────────────────

export interface RendererOptions {
  /** true: each cell draws its fragment of the texture, blended to its color by `mix` (the takeover). */
  textured: boolean;
  /** true: the canvas is transparent where no cell reaches (the takeover); false: black (the app). */
  transparent: boolean;
}

export interface VoronoiRenderer {
  /** Define the cells: grid side, sim space, and RGBA colors by source cell (side*side*4). */
  setCells(side: number, space: number, colors: Uint8Array): void;
  /** Replace the colors (same length as the last setCells). */
  setColors(colors: Uint8Array): void;
  /** Textured mode: the image whose fragments the cells carry (top-left origin, covering the whole sim space). */
  setTexture(source: TexImageSource): void;
  /** Set the backing-store side in device pixels. */
  resize(backingSide: number): void;
  /** Draw one frame. `positions`: x, y per source cell in sim units. `mix`: 0 = texture, 1 = cell color (textured mode). */
  draw(positions: Float32Array, mix?: number): void;
  /** Delete every GL object and lose the context. */
  dispose(): void;
}

/**
 * voronoi-gl.ts exports:
 *   createVoronoiRenderer(canvas: HTMLCanvasElement, options: RendererOptions): VoronoiRenderer | null   (null: no WebGL2)
 *   gridPositions(side: number, space: number): Float32Array     every cell at its home position
 *   webgl2Available(): boolean                                   cheap, memoized, creates no lasting context
 */

// ── engine/image.ts (pure functions marked [pure] also run in Node) ────────────────────────────────────────────

/**
 * image.ts exports:
 *   decodeImage(blob: Blob): Promise<RgbImage>            decode, scale down to fit MAX_SOURCE_SIDE (obamify's
 *                                                         ensure_reasonable_size: only when a side exceeds it, scale =
 *                                                         min(512/w, 512/h), rounded), alpha dropped (RGB as stored)
 *   loadImageUrl(url: string): Promise<RgbImage>          a bundled asset, through an Image element (never fetch: a small
 *                                                         asset is inlined as a data: URL, which connect-src blocks); no scaling
 *   cropRect(width, height, crop: CropScale): { x0: number; y0: number; size: number }      [pure] obamify's CropScale::apply, in f32 (Math.fround)
 *   resampleLanczos3(image: RgbImage, x0, y0, size, side): Uint8Array                       [pure] the square (x0, y0, size) resampled to side x side
 *   applyCrop(image: RgbImage, crop: CropScale, side: number): Uint8Array                   [pure] cropRect + resampleLanczos3 (a copy when size == side)
 *   overlapPreview(a: Uint8Array, b: Uint8Array, side: number): Uint8Array                  [pure] obamify's blend_rgb_images, k = 0.5
 *   rgbToRgba(rgb: Uint8Array): Uint8Array                                                  [pure] alpha 255
 *   defaultPresetName(fileName: string): string                                             [pure] extension stripped when its dot is not first; "" -> "untitled"; cut to NAME_MAX_CHARS
 *   nextVersionName(name: string): string                                                   [pure] "x" -> "x v2" -> "x v3" ("x vbar" -> "x vbar v2")
 *   gifFileName(name: string, reverse: boolean): string                                     [pure] prefix + name with [^A-Za-z0-9 _.-] -> "_" + ".gif"
 *   scaleProximity(proximity: number, side: number): number                                 [pure] trunc(p / (side / 128))
 *   encodeAssignments(a: Uint32Array): Uint8Array                                           [pure] little-endian u16
 *   decodeAssignments(bytes: Uint8Array): Uint32Array                                       [pure]
 *   isPermutation(a: Uint32Array): boolean                                                  [pure]
 */

// ── engine/target.ts ───────────────────────────────────────────────────────────────────────────────────────────

export interface ResolvedTarget {
  /** RGB side*side*3. */
  target: Uint8Array;
  /** side*side. */
  weights: Uint8Array;
}

/**
 * target.ts exports:
 *   loadDefaultTarget(): Promise<{ image: RgbImage; weights: RgbImage }>   Marlon Jack and his weight map (128x128; weights' red channel); cached
 *       resolveTarget crops and resamples both with the same targetCrop; a custom target gets uniform weights of 255
 *   resolveTarget(settings: Pick<GenerationSettings, 'side' | 'targetCrop' | 'customTarget'>): Promise<ResolvedTarget>
 *   targetPreviewImage(settings: Pick<GenerationSettings, 'customTarget'>): Promise<RgbImage>   the uncropped target for the dialog
 */

// ── engine/presets.ts and engine/storage.ts ────────────────────────────────────────────────────────────────────

/**
 * presets.ts exports:
 *   BUILTIN_PRESETS: readonly BuiltinPresetRef[]
 *   loadBuiltinPreset(ref: BuiltinPresetRef): Promise<Preset>
 *
 * storage.ts exports (never throw; storage that is unavailable reads as empty and writes resolve false):
 *   listUserPresets(): Promise<Preset[]>             oldest first
 *   saveUserPreset(preset: Preset): Promise<boolean>
 *   deleteUserPreset(id: string): Promise<boolean>
 *   hasMjifiedOnce(): boolean ; markMjifiedOnce(): void
 *   readIdlePref(): 'on' | 'off' | null ; writeIdlePref(value: 'on' | 'off'): void
 */
