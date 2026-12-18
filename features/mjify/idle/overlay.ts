/**
 * The real takeover engine (spec 8.3): capture the page, solve the assignment in the worker, build a fixed canvas over
 * the captured square and drive the sim and the renderer. The frame loop itself lives in the sim runner; this file
 * only sets its callbacks. A scroll freezes the picture and hands it to the datamosh (spec 8.4), which draws one frame
 * per animation frame in which the document's scroll changed, and nothing otherwise: in its own worker where the
 * browser can draw in one (./mosh.worker.ts), on the page where it cannot.
 */
import {
  IDLE_DST_FORCE,
  IDLE_FADE_IN_MS,
  IDLE_FADE_OUT_MS,
  IDLE_MIX_END,
  IDLE_MIX_START,
  IDLE_MOSH_BLOCK_CSS,
  IDLE_MOSH_DENSITY,
  IDLE_MOSH_MAX_BACKING,
  IDLE_MOSH_RECAPTURE_MS,
  IDLE_MOSH_RECAPTURE_SHIFT,
  IDLE_MOSH_RESIDUAL_GAIN,
  IDLE_PROXIMITY,
  IDLE_RETURN_K,
  IDLE_RETURN_MAX_STEPS,
  IDLE_SIDE,
  IDLE_SOLVE_DEADLINE_MS,
  IDLE_SWAPS_PER_PIXEL,
  IDLE_Z_INDEX,
  SIM_SPACE,
} from '../engine/constants';
import { getMjifyClient } from '../engine/client';
import { getPageCore } from '../engine/core-loader';
import { rgbToRgba, scaleProximity } from '../engine/image';
import { gridPositions, createVoronoiRenderer, webgl2Available } from '../engine/render/voronoi-gl';
import { createSimRunner } from '../engine/sim-runner';
import { resolveTarget } from '../engine/target';
import type { SimRunner, VoronoiRenderer } from '../engine/types';
import { capturePageSquare, OVERLAY_ATTR, type PageCapture } from './capture';
import { MoshCore, type Point, type StillRect } from './mosh-core';
import { createMoshRenderer, type MoshRenderer } from './mosh-gl';
import type { MoshIn, MoshOut } from './mosh-protocol';
import type { IdleEngine, PreparedTakeover } from './types';

function smoothstep(edge0: number, edge1: number, x: number): number {
  const t = Math.min(1, Math.max(0, (x - edge0) / (edge1 - edge0)));
  return t * t * (3 - 2 * t);
}

/** The capture reduced to the grid: the average color each cell starts with. */
function cellColors(capture: HTMLCanvasElement): Uint8Array | null {
  const small = document.createElement('canvas');
  small.width = IDLE_SIDE;
  small.height = IDLE_SIDE;
  const ctx = small.getContext('2d', { willReadFrequently: true });
  if (!ctx) return null;
  ctx.imageSmoothingEnabled = true;
  ctx.imageSmoothingQuality = 'high';
  ctx.drawImage(capture, 0, 0, IDLE_SIDE, IDLE_SIDE);
  const rgba = ctx.getImageData(0, 0, IDLE_SIDE, IDLE_SIDE).data;
  release(small);
  const rgb = new Uint8Array(IDLE_SIDE * IDLE_SIDE * 3);
  for (let i = 0, j = 0; i < rgba.length; i += 4, j += 3) {
    rgb[j] = rgba[i]!;
    rgb[j + 1] = rgba[i + 1]!;
    rgb[j + 2] = rgba[i + 2]!;
  }
  return rgb;
}

/** Safari keeps a canvas's backing store until it is collected, and iOS caps the total: a zero size frees it now. */
function release(canvas: HTMLCanvasElement): void {
  canvas.width = 0;
  canvas.height = 0;
}

/**
 * The document's scroll, held inside its range. Safari reports the rubber band past either end (a negative offset at
 * the top); the page springs back, so it must not wear the mosh away as a scroll would.
 */
function scrollNow(): Point {
  return new ScrollReader().read();
}

/**
 * Reads the document's scroll for each scroll event. The range is measured once and again only when an offset falls
 * outside it (the page grew), so a scroll reads no layout: the offsets alone are ready when the event fires.
 */
class ScrollReader {
  private maxX = 0;
  private maxY = 0;

  constructor() {
    this.measure();
  }

  private measure(): void {
    const root = document.scrollingElement ?? document.documentElement;
    this.maxX = Math.max(0, root.scrollWidth - root.clientWidth);
    this.maxY = Math.max(0, root.scrollHeight - root.clientHeight);
  }

  read(): Point {
    const x = window.scrollX;
    const y = window.scrollY;
    if (Math.abs(x) > this.maxX || y > this.maxY) this.measure();
    // A right-to-left page scrolls to negative x, so x is held to the range either way round.
    return {
      x: Math.min(Math.max(x, -this.maxX), this.maxX),
      y: Math.min(Math.max(y, 0), this.maxY),
    };
  }
}

/** Can this browser hand a canvas to a worker? (WebGL2 there is the worker's to confirm.) */
function offscreenSupported(): boolean {
  return (
    typeof Worker !== 'undefined' &&
    typeof OffscreenCanvas !== 'undefined' &&
    typeof HTMLCanvasElement !== 'undefined' &&
    'transferControlToOffscreen' in HTMLCanvasElement.prototype &&
    typeof createImageBitmap === 'function'
  );
}

/**
 * Bitmaps of `sources`, each taken in this task (createImageBitmap copies a canvas before it returns, a WebGL one
 * included), and copied off the main thread where the browser can: no pixel is read back to the page. Null if any
 * cannot be made; those that were are closed.
 */
async function bitmapsOf(sources: HTMLCanvasElement[]): Promise<ImageBitmap[] | null> {
  const made = await Promise.allSettled(sources.map((s) => createImageBitmap(s)));
  const bitmaps = made.flatMap((r) => (r.status === 'fulfilled' ? [r.value] : []));
  if (bitmaps.length === sources.length) return bitmaps;
  for (const b of bitmaps) b.close();
  return null;
}

/** Where a mosh's steps are drawn: in the worker, or on the page where a worker cannot draw. */
interface MoshDriver {
  /** The canvas on the page that shows the mosh. */
  readonly canvas: HTMLCanvasElement;
  /** Called once every block shows the page, or the mosh cannot go on. */
  onSpent: (() => void) | null;
  /** The document's scroll, read in a scroll event: drawn in the next frame. */
  scrollTo(at: Point): void;
  /**
   * The page captured again at scroll `at`; dropped if the mosh has been scrolled elsewhere since. The driver releases
   * the capture's canvas.
   */
  recapture(capture: PageCapture, at: Point): void;
  dispose(): void;
}

/** The fallback: the mosh stepped on the page's own frames, one per frame in which a scroll event arrived. */
class PageDriver implements MoshDriver {
  onSpent: (() => void) | null = null;
  private frame = 0;
  private target: Point | null = null;
  private done = false;

  constructor(
    readonly canvas: HTMLCanvasElement,
    private readonly core: MoshCore,
  ) {}

  scrollTo(at: Point): void {
    if (this.done) return;
    this.target = at;
    // One frame per animation frame, however many scroll events arrive in it; none once the scroll is still.
    if (!this.frame) this.frame = requestAnimationFrame(() => this.run());
  }

  private run(): void {
    this.frame = 0;
    if (this.done || !this.target) return;
    if (!this.core.step(this.target)) this.spend();
  }

  recapture(capture: PageCapture, at: Point): void {
    const t = this.target ?? this.core.at;
    if (!this.done && t.x === at.x && t.y === at.y) {
      if (this.frame) {
        cancelAnimationFrame(this.frame);
        this.run();
      }
      if (!this.done && !this.core.recapture(capture.canvas, capture.still, at)) this.spend();
    }
    release(capture.canvas);
  }

  private spend(): void {
    const notify = this.onSpent;
    this.onSpent = null;
    notify?.();
  }

  dispose(): void {
    if (this.done) return;
    this.done = true;
    this.onSpent = null;
    if (this.frame) cancelAnimationFrame(this.frame);
    this.frame = 0;
    this.core.dispose();
    this.canvas.remove();
    release(this.canvas);
  }
}

/** How long a worker that has not finished ending itself is given before it is terminated. */
const WORKER_END_MS = 2000;

/** The mosh in its worker (./mosh.worker.ts): a scroll is one message. */
class WorkerDriver implements MoshDriver {
  onSpent: (() => void) | null = null;
  private done = false;
  private last: Point | null = null;

  constructor(
    /** The placeholder of the worker's canvas: it shows what the worker draws, and cannot be resized here. */
    readonly canvas: HTMLCanvasElement,
    private readonly worker: Worker,
    /** The first frame is drawn: the page may show the canvas. */
    onBegun: () => void,
  ) {
    worker.onmessage = (e: MessageEvent<MoshOut>) => {
      if (this.done) return;
      if (e.data.type === 'begun') {
        if (e.data.ok) onBegun();
        else this.spend();
      } else if (e.data.type === 'spent') this.spend();
    };
    worker.onerror = () => {
      if (!this.done) this.spend();
    };
  }

  /** Hands the worker the takeover's last picture and the page under it; null bitmaps: they could not be made. */
  begin(bitmaps: ImageBitmap[] | null, still: StillRect[], base: Point): void {
    if (this.done || !bitmaps) {
      for (const b of bitmaps ?? []) b.close();
      if (!this.done) this.spend();
      return;
    }
    const [frame, capture] = bitmaps as [ImageBitmap, ImageBitmap];
    const message: MoshIn = { type: 'begin', frame, capture, still, base };
    this.worker.postMessage(message, [frame, capture]);
  }

  scrollTo(at: Point): void {
    if (this.done || (this.last && this.last.x === at.x && this.last.y === at.y)) return;
    this.last = at;
    const message: MoshIn = { type: 'scroll', at };
    this.worker.postMessage(message);
  }

  recapture(capture: PageCapture, at: Point): void {
    if (this.done) {
      release(capture.canvas);
      return;
    }
    // The worker scales it to the frame and reads its luma; the page only copies it.
    void bitmapsOf([capture.canvas]).then((bitmaps) => {
      release(capture.canvas);
      const bitmap = bitmaps?.[0];
      if (!bitmap) return;
      if (this.done) {
        bitmap.close();
        return;
      }
      const message: MoshIn = { type: 'recapture', capture: bitmap, still: capture.still, at };
      this.worker.postMessage(message, [bitmap]);
    });
  }

  private spend(): void {
    const notify = this.onSpent;
    this.onSpent = null;
    notify?.();
  }

  dispose(): void {
    if (this.done) return;
    this.done = true;
    this.onSpent = null;
    const { worker } = this;
    worker.onmessage = null;
    worker.onerror = null;
    // The worker frees its context and closes itself; one that does not is ended anyway.
    const message: MoshIn = { type: 'dispose' };
    worker.postMessage(message);
    window.setTimeout(() => worker.terminate(), WORKER_END_MS);
    this.canvas.remove();
  }
}

/**
 * The datamosh of one takeover, on the page's side: it reads the scroll for each scroll event and hands it to its
 * driver, and captures the page again once the scroll has paused.
 */
class Mosh {
  private quiet: number | null = null;
  private idle: number | null = null;
  private recapture: AbortController | null = null;
  private onSpent: (() => void) | null = null;
  private done = false;
  private readonly scroll = new ScrollReader();
  /** The last scroll read, and the scroll of the capture the mosh holds. */
  private last: Point;

  constructor(
    readonly driver: MoshDriver,
    private readonly sizeCss: number,
    private base: Point,
    /** The device-pixel width of every capture of this takeover. */
    private readonly capturedWidth: number,
  ) {
    this.last = base;
    driver.onSpent = () => this.spend();
  }

  get canvas(): HTMLCanvasElement {
    return this.driver.canvas;
  }

  scrolled(onSpent: () => void): void {
    if (this.done) return;
    this.onSpent = onSpent;
    this.cancelRecapture();
    this.quiet = window.setTimeout(() => this.whenIdle(), IDLE_MOSH_RECAPTURE_MS);
    this.last = this.scroll.read();
    this.driver.scrollTo(this.last);
  }

  private cancelRecapture(): void {
    this.recapture?.abort();
    this.recapture = null;
    if (this.quiet !== null) window.clearTimeout(this.quiet);
    this.quiet = null;
    if (this.idle !== null) window.cancelIdleCallback?.(this.idle);
    this.idle = null;
  }

  /** A capture is a long task: it waits for the browser to be idle as well as for the pause. */
  private whenIdle(): void {
    this.quiet = null;
    if (this.done) return;
    if (typeof window.requestIdleCallback === 'function') {
      this.idle = window.requestIdleCallback(
        () => {
          this.idle = null;
          this.capture();
        },
        { timeout: IDLE_MOSH_RECAPTURE_MS },
      );
    } else this.capture();
  }

  /** Once the scroll is still: capture the page again, show what changed beyond the scroll, and start from it. */
  private capture(): void {
    if (this.done) return;
    // A capture costs as much main-thread time as the first one (spec 8.2); on a phone that is battery. While the
    // view has moved less than this share of the square, the one held still covers most of what is on screen.
    const reach = IDLE_MOSH_RECAPTURE_SHIFT * this.sizeCss;
    if (Math.abs(this.last.x - this.base.x) < reach && Math.abs(this.last.y - this.base.y) < reach) return;
    const ac = new AbortController();
    this.recapture = ac;
    const at = this.last;
    void capturePageSquare(ac.signal).then((c) => {
      if (this.recapture === ac) this.recapture = null;
      if (!c) return;
      const now = this.scroll.read();
      const fresh =
        !ac.signal.aborted && !this.done && now.x === at.x && now.y === at.y && c.canvas.width === this.capturedWidth;
      if (fresh) {
        this.base = at;
        this.driver.recapture(c, at);
      } else release(c.canvas);
    });
  }

  private spend(): void {
    const notify = this.onSpent;
    this.dispose();
    notify?.();
  }

  dispose(): void {
    if (this.done) return;
    this.done = true;
    this.onSpent = null;
    this.cancelRecapture();
    this.driver.dispose();
  }
}

const MOSH_OPTIONS = { blockCss: IDLE_MOSH_BLOCK_CSS, gain: IDLE_MOSH_RESIDUAL_GAIN };

/** What the mosh is built from before it is needed: its canvas, and its renderer with the shaders compiled. */
type MoshParts =
  | { kind: 'page'; canvas: HTMLCanvasElement; gl: MoshRenderer; side: number }
  | { kind: 'worker'; canvas: HTMLCanvasElement; worker: Worker; side: number };

/** How long the worker is given to load and compile its shaders before the page draws the mosh itself. */
const WORKER_INIT_MS = 5000;

function moshCanvas(): HTMLCanvasElement {
  const canvas = document.createElement('canvas');
  canvas.setAttribute('aria-hidden', 'true');
  canvas.setAttribute(OVERLAY_ATTR, '');
  return canvas;
}

function disposeParts(parts: MoshParts | null): void {
  if (!parts) return;
  if (parts.kind === 'page') {
    parts.gl.dispose();
    release(parts.canvas);
    return;
  }
  const message: MoshIn = { type: 'dispose' };
  parts.worker.postMessage(message);
  const { worker } = parts;
  window.setTimeout(() => worker.terminate(), WORKER_END_MS);
}

/** Starts the mosh's worker with its canvas; null once it says it cannot draw, fails to load, or is too slow. */
function startMoshWorker(side: number, sizeCss: number): Promise<MoshParts | null> {
  const canvas = moshCanvas();
  let worker: Worker | null = null;
  try {
    const offscreen = canvas.transferControlToOffscreen();
    worker = new Worker(new URL('./mosh.worker.ts', import.meta.url), { type: 'module', name: 'mjify-mosh' });
    const message: MoshIn = {
      type: 'init',
      canvas: offscreen,
      side,
      sizeCss,
      blocks: Math.ceil(sizeCss / IDLE_MOSH_BLOCK_CSS),
      ...MOSH_OPTIONS,
    };
    worker.postMessage(message, [offscreen]);
  } catch {
    worker?.terminate();
    return Promise.resolve(null);
  }
  const w = worker;
  return new Promise((resolve) => {
    const finish = (ok: boolean) => {
      w.removeEventListener('message', onMessage);
      w.removeEventListener('error', onError);
      window.clearTimeout(timer);
      if (ok) resolve({ kind: 'worker', canvas, worker: w, side });
      else {
        w.terminate();
        resolve(null);
      }
    };
    const onMessage = (e: MessageEvent<MoshOut>) => {
      if (e.data.type === 'init') finish(e.data.ok);
    };
    const onError = () => finish(false);
    const timer = window.setTimeout(() => finish(false), WORKER_INIT_MS);
    w.addEventListener('message', onMessage);
    w.addEventListener('error', onError);
  });
}

/** The mosh's canvas and renderer, in a worker where the browser can draw in one, on the page otherwise. */
async function prepareMosh(capture: PageCapture): Promise<MoshParts | null> {
  const sizeCss = capture.rect.size;
  const side = Math.min(capture.canvas.width, Math.round(sizeCss * IDLE_MOSH_DENSITY), IDLE_MOSH_MAX_BACKING);
  if (offscreenSupported()) {
    const parts = await startMoshWorker(side, sizeCss);
    if (parts) return parts;
  }
  const canvas = moshCanvas();
  const gl = createMoshRenderer(canvas, {
    side,
    sizeCss,
    blocks: Math.ceil(sizeCss / IDLE_MOSH_BLOCK_CSS),
    ...MOSH_OPTIONS,
  });
  if (!gl) {
    release(canvas);
    return null;
  }
  return { kind: 'page', canvas, gl, side };
}

class Takeover implements PreparedTakeover {
  private mix = 0;
  private disposed = false;
  private shown = false;
  private returning = false;
  private fadeTimer: number | null = null;
  private fadeDone: (() => void) | null = null;
  private mosh: Mosh | null = null;

  constructor(
    private readonly canvas: HTMLCanvasElement,
    private readonly renderer: VoronoiRenderer,
    private readonly runner: SimRunner,
    private readonly capture: PageCapture,
    /** The document's scroll when the page was captured. */
    private readonly capturedAt: Point,
    /** Null where the mosh cannot run: a scroll then returns the page, as any input does. */
    private moshParts: MoshParts | null,
  ) {}

  scroll(onSpent: () => void): boolean {
    if (this.disposed || !this.shown || this.returning) return false;
    if (!this.mosh) {
      this.mosh = this.startMosh();
      if (!this.mosh) return false;
    }
    this.mosh.scrolled(() => {
      this.dispose();
      onSpent();
    });
    return true;
  }

  /**
   * Freezes the picture where the morph is and hands it to the mosh. Null, with the morph left running, when that
   * cannot be done.
   */
  private startMosh(): Mosh | null {
    const { capture, runner, renderer, canvas, moshParts: parts } = this;
    if (!parts) return null;
    this.moshParts = null;
    const sizeCss = capture.rect.size;
    const capturedWidth = capture.canvas.width;
    // Drawn at the mosh's own size and read in the same task, while the context still holds the frame: the copy is
    // then one to one, and no browser has to move a 2304-pixel picture between contexts. The sim stops only once that
    // worked; otherwise the morph is drawn back at its size in this task, so no blank frame is ever shown.
    renderer.resize(parts.side);
    renderer.draw(runner.positions(), this.mix);
    const restore = () => {
      renderer.resize(capturedWidth);
      renderer.draw(runner.positions(), this.mix);
      disposeParts(parts);
      return null;
    };
    let driver: MoshDriver;
    if (parts.kind === 'page') {
      const core = MoshCore.start(
        parts.gl,
        canvas,
        capture.canvas,
        capture.still,
        this.capturedAt,
        sizeCss,
        parts.side,
      );
      if (!core) return restore();
      driver = new PageDriver(parts.canvas, core);
      this.swapTo(parts.canvas, false);
      // Everything the mosh needs of the capture is on the GPU or in its luma now.
      release(capture.canvas);
    } else {
      // Copied in this task, while the context holds the frame (and before the capture is released, below).
      const bitmaps = bitmapsOf([canvas, capture.canvas]);
      // Frozen: the canvas keeps its last frame on screen until the worker's first is ready to take its place.
      runner.stop();
      runner.onFrame = null;
      runner.onSettled = null;
      const worker = new WorkerDriver(parts.canvas, parts.worker, () => this.swapTo(parts.canvas, true));
      void bitmaps.then((b) => {
        release(capture.canvas);
        worker.begin(b, capture.still, this.capturedAt);
      });
      driver = worker;
    }
    return new Mosh(driver, sizeCss, this.capturedAt, capturedWidth);
  }

  /**
   * Puts the mosh's canvas where the morph's is and frees the morph. A worker's first frame reaches its canvas a
   * frame or two after it says it drew it, so the morph's canvas stays under it until then (`settle`).
   */
  private swapTo(next: HTMLCanvasElement, settle: boolean): void {
    if (this.disposed || this.returning) return;
    const { canvas, runner, renderer } = this;
    runner.stop();
    runner.onFrame = null;
    runner.onSettled = null;
    next.style.cssText = canvas.style.cssText;
    next.style.transition = 'none';
    next.style.opacity = getComputedStyle(canvas).opacity;
    canvas.after(next);
    // A fade-in still under way finishes on the new canvas.
    if (next.style.opacity !== '1') {
      void getComputedStyle(next).opacity;
      next.style.transition = `opacity ${IDLE_FADE_IN_MS}ms linear`;
      next.style.opacity = '1';
    }
    const free = () => {
      canvas.remove();
      // The cells and their renderer are done: free them now rather than at the end of the takeover.
      runner.dispose();
      renderer.dispose();
      release(canvas);
    };
    if (!settle) {
      free();
      return;
    }
    requestAnimationFrame(() =>
      requestAnimationFrame(() => {
        if (!this.disposed) free();
      }),
    );
  }

  show(onSettled: () => void): void {
    if (this.disposed || this.shown) return;
    this.shown = true;
    const { runner, renderer } = this;
    // The canvas may have been appended in this same task: flush its opacity 0 so the transition always runs.
    void getComputedStyle(this.canvas).opacity;
    this.canvas.style.opacity = '1';
    // The frame object is reused by the runner: read synchronously, keep nothing.
    runner.onFrame = (f) => {
      this.mix = smoothstep(IDLE_MIX_START, IDLE_MIX_END, f.progress);
      renderer.draw(runner.positions(), this.mix);
    };
    runner.onSettled = onSettled;
    runner.play(false);
  }

  async returnHome(): Promise<void> {
    if (this.disposed) return;
    this.returning = true;
    const mosh = this.mosh;
    if (mosh) {
      // A moshed picture has no cells to send home: it fades, with the frozen morph if the worker's first frame has
      // not taken its place yet.
      for (const c of [mosh.canvas, this.canvas]) {
        c.style.transition = `opacity ${IDLE_FADE_OUT_MS}ms linear`;
        c.style.opacity = '0';
      }
      await new Promise<void>((resolve) => {
        this.fadeDone = resolve;
        this.fadeTimer = window.setTimeout(resolve, IDLE_FADE_OUT_MS);
      });
      this.dispose();
      return;
    }
    try {
      const { runner, renderer } = this;
      // The blend runs down with the cells, so the last frame before the fade is the capture again.
      const m0 = this.mix;
      runner.onSettled = null;
      runner.onFrame = (f) => renderer.draw(runner.positions(), m0 * f.returning);
      await runner.returnHome(IDLE_RETURN_K, IDLE_RETURN_MAX_STEPS);
      if (this.disposed) return;
      this.canvas.style.transition = `opacity ${IDLE_FADE_OUT_MS}ms linear`;
      this.canvas.style.opacity = '0';
      await new Promise<void>((resolve) => {
        this.fadeDone = resolve;
        this.fadeTimer = window.setTimeout(resolve, IDLE_FADE_OUT_MS);
      });
    } catch {
      // Whatever went wrong, the page is cleared below.
    }
    this.dispose();
  }

  dispose(): void {
    if (this.disposed) return;
    this.disposed = true;
    if (this.fadeTimer !== null) window.clearTimeout(this.fadeTimer);
    this.fadeTimer = null;
    this.mosh?.dispose();
    this.mosh = null;
    disposeParts(this.moshParts);
    this.moshParts = null;
    this.runner.dispose();
    this.renderer.dispose();
    this.canvas.remove();
    release(this.canvas);
    release(this.capture.canvas);
    // A returnHome waiting on the fade must not hang when the takeover is torn down under it.
    const done = this.fadeDone;
    this.fadeDone = null;
    done?.();
  }
}

async function prepare(signal: AbortSignal): Promise<PreparedTakeover | null> {
  if (signal.aborted || !webgl2Available()) return null;

  const [client, core, target] = await Promise.all([
    getMjifyClient(),
    getPageCore(),
    resolveTarget({ side: IDLE_SIDE, targetCrop: { x: 0, y: 0, scale: 1 }, customTarget: null }),
  ]);
  if (signal.aborted) return null;

  const capture = await capturePageSquare(signal);
  if (!capture || signal.aborted) return null;
  // Any scroll from here on would have aborted the preparation (FR-I5), so this is where the capture was taken.
  const capturedAt = scrollNow();

  // The mosh's worker loads and compiles its shaders while the assignment is solved.
  const moshReady = prepareMosh(capture);
  let handed = false;
  try {
    const takeover = await build(signal, client, core, target, capture, capturedAt, moshReady);
    handed = !!takeover;
    return takeover;
  } finally {
    if (!handed) void moshReady.then(disposeParts);
  }
}

async function build(
  signal: AbortSignal,
  client: Awaited<ReturnType<typeof getMjifyClient>>,
  core: Awaited<ReturnType<typeof getPageCore>>,
  target: Awaited<ReturnType<typeof resolveTarget>>,
  capture: PageCapture,
  capturedAt: Point,
  moshReady: Promise<MoshParts | null>,
): Promise<PreparedTakeover | null> {
  const source = cellColors(capture.canvas);
  if (!source) return null;

  const job = client.solve({
    side: IDLE_SIDE,
    source,
    target: target.target,
    weights: target.weights,
    proximity: scaleProximity(IDLE_PROXIMITY, IDLE_SIDE),
    algorithm: 'fast',
    swapsPerPixel: IDLE_SWAPS_PER_PIXEL,
    deadlineMs: IDLE_SOLVE_DEADLINE_MS,
    preview: false,
  });
  const onAbort = () => job.cancel();
  signal.addEventListener('abort', onAbort);
  let solved;
  try {
    solved = await job.result;
  } finally {
    signal.removeEventListener('abort', onAbort);
  }
  if (!solved || signal.aborted) return null;
  // Settled by now in all but a slow worker's case; an aborted preparation's parts are freed by `prepare`.
  const parts = await moshReady;
  if (signal.aborted) return null;

  // Built last, so a declined or aborted preparation never touches the document.
  const { rect } = capture;
  const canvas = document.createElement('canvas');
  canvas.setAttribute('aria-hidden', 'true');
  canvas.setAttribute(OVERLAY_ATTR, '');
  const style = canvas.style;
  style.position = 'fixed';
  style.left = `${rect.left}px`;
  style.top = `${rect.top}px`;
  style.width = `${rect.size}px`;
  style.height = `${rect.size}px`;
  style.zIndex = IDLE_Z_INDEX;
  style.pointerEvents = 'none';
  style.opacity = '0';
  style.transition = `opacity ${IDLE_FADE_IN_MS}ms linear`;
  document.body.appendChild(canvas);

  let renderer: VoronoiRenderer | null = null;
  let runner: SimRunner | null = null;
  try {
    renderer = createVoronoiRenderer(canvas, { textured: true, transparent: true });
    if (!renderer) {
      canvas.remove();
      return null;
    }
    renderer.resize(capture.canvas.width);
    renderer.setCells(IDLE_SIDE, SIM_SPACE, rgbToRgba(source));
    renderer.setTexture(capture.canvas);
    runner = createSimRunner(core, IDLE_SIDE, SIM_SPACE);
    runner.setAssignments(solved.assignments);
    runner.setDstForce(IDLE_DST_FORCE);
    renderer.draw(gridPositions(IDLE_SIDE, SIM_SPACE), 0);
  } catch (err) {
    runner?.dispose();
    renderer?.dispose();
    canvas.remove();
    throw err;
  }
  return new Takeover(canvas, renderer, runner, capture, capturedAt, parts);
}

export function createIdleEngine(): IdleEngine {
  return { prepare };
}
