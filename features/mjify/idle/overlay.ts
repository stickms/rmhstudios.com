/**
 * The real takeover engine (spec 8.3): capture the page, solve the assignment in the worker, build a fixed canvas over
 * the captured square and drive the sim and the renderer. The frame loop itself lives in the sim runner; this file
 * only sets its callbacks. A scroll freezes the picture and hands it to the datamosh (spec 8.4), which draws one frame
 * per animation frame in which the document's scroll changed, and nothing otherwise.
 */
import {
  IDLE_DST_FORCE,
  IDLE_FADE_IN_MS,
  IDLE_FADE_OUT_MS,
  IDLE_MIX_END,
  IDLE_MIX_START,
  IDLE_MOSH_BLOCK_CSS,
  IDLE_MOSH_MAX_BACKING,
  IDLE_MOSH_RECAPTURE_MS,
  IDLE_MOSH_RECAPTURE_SHIFT,
  IDLE_MOSH_RESET_LUMA,
  IDLE_MOSH_RESIDUAL_GAIN,
  IDLE_MOSH_SAMPLE_CSS,
  IDLE_MOSH_SKIP_LUMA,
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
import { createMoshRenderer, type MoshRenderer } from './mosh-gl';
import {
  anyAlive,
  classifyBlocks,
  createMoshBlocks,
  type LumaGrid,
  lumaOf,
  type MoshBlocks,
  setStill,
} from './mosh-plan';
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

/** The capture as luma, one sample every IDLE_MOSH_SAMPLE_CSS CSS pixels, drawn through `scratch` (reused). */
function lumaGrid(capture: HTMLCanvasElement, sizeCss: number, scratch: HTMLCanvasElement): LumaGrid | null {
  const n = Math.ceil(sizeCss / IDLE_MOSH_SAMPLE_CSS);
  if (scratch.width !== n) scratch.width = n;
  if (scratch.height !== n) scratch.height = n;
  const ctx = scratch.getContext('2d', { willReadFrequently: true });
  if (!ctx) return null;
  ctx.clearRect(0, 0, n, n);
  ctx.imageSmoothingEnabled = true;
  ctx.imageSmoothingQuality = 'medium';
  // Sample i covers CSS pixels [i * step, (i + 1) * step); a last sample that reaches past the square is part blank.
  const drawn = sizeCss / IDLE_MOSH_SAMPLE_CSS;
  ctx.drawImage(capture, 0, 0, drawn, drawn);
  return lumaOf(ctx.getImageData(0, 0, n, n).data, n);
}

/** Safari keeps a canvas's backing store until it is collected, and iOS caps the total: a zero size frees it now. */
function release(canvas: HTMLCanvasElement): void {
  canvas.width = 0;
  canvas.height = 0;
}

interface Point {
  x: number;
  y: number;
}

/**
 * The document's scroll, held inside its range. Safari reports the rubber band past either end (a negative offset at
 * the top); the page springs back, so it must not wear the mosh away as a scroll would.
 */
function scrollNow(): Point {
  const root = document.scrollingElement ?? document.documentElement;
  const maxX = Math.max(0, root.scrollWidth - root.clientWidth);
  const maxY = Math.max(0, root.scrollHeight - root.clientHeight);
  // A right-to-left page scrolls to negative x, so x is held to the range either way round.
  return {
    x: Math.min(Math.max(window.scrollX, -maxX), maxX),
    y: Math.min(Math.max(window.scrollY, 0), maxY),
  };
}

/** The datamosh of one takeover: the encoder's view of the page and the decoder's frame. */
class Mosh {
  private frame = 0;
  private quiet: number | null = null;
  private recapture: AbortController | null = null;
  /** The offset of the last step from `base`, the document's scroll when `luma` was captured, in CSS pixels. */
  private offset: Point = { x: 0, y: 0 };
  private onSpent: (() => void) | null = null;
  private done = false;
  private readonly thresholds = { skip: IDLE_MOSH_SKIP_LUMA, reset: IDLE_MOSH_RESET_LUMA };

  constructor(
    readonly canvas: HTMLCanvasElement,
    private readonly gl: MoshRenderer,
    private luma: LumaGrid,
    private readonly lumaScratch: HTMLCanvasElement,
    private readonly blocks: MoshBlocks,
    private readonly sizeCss: number,
    private readonly side: number,
    private base: Point,
    /** The device-pixel width of every capture of this takeover. */
    private readonly capturedWidth: number,
  ) {}

  scrolled(onSpent: () => void): void {
    if (this.done) return;
    this.onSpent = onSpent;
    this.recapture?.abort();
    this.recapture = null;
    if (this.quiet !== null) window.clearTimeout(this.quiet);
    this.quiet = window.setTimeout(() => this.capture(), IDLE_MOSH_RECAPTURE_MS);
    // One frame per animation frame, however many scroll events arrive in it (a 120 Hz screen sends one per frame,
    // a mouse wheel bursts); none once the scroll is still.
    if (!this.frame) this.frame = requestAnimationFrame(() => this.step());
  }

  private step(): void {
    this.frame = 0;
    if (this.done) return;
    const now = scrollNow();
    const next = { x: now.x - this.base.x, y: now.y - this.base.y };
    const prev = this.offset;
    if (next.x === prev.x && next.y === prev.y) return;
    const g = IDLE_MOSH_SAMPLE_CSS;
    const k = this.side / this.sizeCss;
    // Rounded from the capture's offset, not per step, so neither the samples nor the frame drift from the page by
    // more than half a step, at any pixel ratio and with fractional scroll offsets.
    const modes = classifyBlocks(
      this.blocks,
      this.luma,
      { x: Math.round(prev.x / g), y: Math.round(prev.y / g) },
      this.luma,
      { x: Math.round(next.x / g), y: Math.round(next.y / g) },
      {
        x: Math.round((next.x - prev.x) / IDLE_MOSH_BLOCK_CSS),
        y: Math.round((next.y - prev.y) / IDLE_MOSH_BLOCK_CSS),
      },
      this.thresholds,
      true,
    );
    const shift = {
      x: Math.round(next.x * k) - Math.round(prev.x * k),
      y: Math.round(next.y * k) - Math.round(prev.y * k),
    };
    this.offset = next;
    if (!this.gl.step(modes, shift, prev, next)) {
      this.spend();
      return;
    }
    if (!anyAlive(this.blocks)) this.spend();
  }

  /** Once the scroll is still: capture the page again, show what changed beyond the scroll, and start from it. */
  private capture(): void {
    this.quiet = null;
    if (this.done) return;
    // A capture costs as much main-thread time as the first one (spec 8.2); on a phone that is battery. While the
    // view has moved less than this share of the square, the one held still covers most of what is on screen.
    const reach = IDLE_MOSH_RECAPTURE_SHIFT * this.sizeCss;
    if (Math.abs(this.offset.x) < reach && Math.abs(this.offset.y) < reach) return;
    const ac = new AbortController();
    this.recapture = ac;
    const at = scrollNow();
    void capturePageSquare(ac.signal).then((c) => {
      if (this.recapture === ac) this.recapture = null;
      if (!c) return;
      const now = scrollNow();
      const fresh =
        !ac.signal.aborted &&
        !this.done &&
        !this.frame &&
        now.x === at.x &&
        now.y === at.y &&
        c.canvas.width === this.capturedWidth;
      if (fresh) this.apply(c, at);
      release(c.canvas);
    });
  }

  private apply(c: PageCapture, at: Point): void {
    const luma = lumaGrid(c.canvas, this.sizeCss, this.lumaScratch);
    if (!luma || luma.side !== this.luma.side) return;
    const g = IDLE_MOSH_SAMPLE_CSS;
    const prev = { x: at.x - this.base.x, y: at.y - this.base.y };
    const modes = classifyBlocks(
      this.blocks,
      this.luma,
      { x: Math.round(prev.x / g), y: Math.round(prev.y / g) },
      luma,
      { x: 0, y: 0 },
      { x: 0, y: 0 },
      this.thresholds,
      false,
    );
    if (!this.gl.step(modes, { x: 0, y: 0 }, prev, { x: 0, y: 0 }, c.canvas)) {
      this.spend();
      return;
    }
    this.luma = luma;
    this.base = at;
    this.offset = { x: 0, y: 0 };
    setStill(this.blocks, IDLE_MOSH_BLOCK_CSS, c.still);
    if (!anyAlive(this.blocks)) this.spend();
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
    if (this.frame) cancelAnimationFrame(this.frame);
    this.frame = 0;
    if (this.quiet !== null) window.clearTimeout(this.quiet);
    this.quiet = null;
    this.recapture?.abort();
    this.recapture = null;
    this.gl.dispose();
    this.canvas.remove();
    release(this.lumaScratch);
  }
}

/** What the mosh is built from before it is needed: its canvas, and its renderer with the shaders compiled. */
interface MoshParts {
  canvas: HTMLCanvasElement;
  gl: MoshRenderer;
  side: number;
}

function prepareMosh(capture: PageCapture): MoshParts | null {
  const sizeCss = capture.rect.size;
  const side = Math.min(capture.canvas.width, IDLE_MOSH_MAX_BACKING);
  const canvas = document.createElement('canvas');
  canvas.setAttribute('aria-hidden', 'true');
  canvas.setAttribute(OVERLAY_ATTR, '');
  const gl = createMoshRenderer(canvas, {
    side,
    sizeCss,
    blockCss: IDLE_MOSH_BLOCK_CSS,
    blocks: Math.ceil(sizeCss / IDLE_MOSH_BLOCK_CSS),
    gain: IDLE_MOSH_RESIDUAL_GAIN,
  });
  if (!gl) {
    release(canvas);
    return null;
  }
  return { canvas, gl, side };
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
   * Freezes the picture where the morph is and moves it to the mosh's own canvas. Null, with the morph left running,
   * when that cannot be done.
   */
  private startMosh(): Mosh | null {
    const { capture, runner, renderer, canvas, moshParts: parts } = this;
    if (!parts) return null;
    this.moshParts = null;
    const sizeCss = capture.rect.size;
    const capturedWidth = capture.canvas.width;
    const lumaScratch = document.createElement('canvas');
    const luma = lumaGrid(capture.canvas, sizeCss, lumaScratch);
    const blocks = createMoshBlocks(sizeCss, IDLE_MOSH_BLOCK_CSS, IDLE_MOSH_SAMPLE_CSS, capture.still);
    const next = parts.canvas;
    next.style.cssText = canvas.style.cssText;
    next.style.transition = 'none';
    next.style.opacity = getComputedStyle(canvas).opacity;
    // Drawn at the mosh's own size and read in the same task, while the context still holds the frame: the copy is
    // then one to one, and no browser has to move a 2304-pixel picture between contexts. The sim stops only once that
    // worked; otherwise the morph is drawn back at its size in this task, so no blank frame is ever shown.
    renderer.resize(parts.side);
    renderer.draw(runner.positions(), this.mix);
    if (!luma || !parts.gl.begin(canvas, capture.canvas)) {
      renderer.resize(capturedWidth);
      renderer.draw(runner.positions(), this.mix);
      parts.gl.dispose();
      release(next);
      release(lumaScratch);
      return null;
    }
    runner.stop();
    runner.onFrame = null;
    runner.onSettled = null;
    canvas.after(next);
    // A fade-in still under way finishes on the new canvas.
    if (next.style.opacity !== '1') {
      void getComputedStyle(next).opacity;
      next.style.transition = `opacity ${IDLE_FADE_IN_MS}ms linear`;
      next.style.opacity = '1';
    }
    canvas.remove();
    // The cells and their renderer are done: free them now rather than at the end of the takeover.
    runner.dispose();
    renderer.dispose();
    release(canvas);
    // Everything the mosh needs of the capture is on the GPU or in `luma` now.
    release(capture.canvas);
    return new Mosh(next, parts.gl, luma, lumaScratch, blocks, sizeCss, parts.side, this.capturedAt, capturedWidth);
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
      // A moshed picture has no cells to send home: it fades.
      mosh.canvas.style.transition = `opacity ${IDLE_FADE_OUT_MS}ms linear`;
      mosh.canvas.style.opacity = '0';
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
    if (this.moshParts) {
      this.moshParts.gl.dispose();
      release(this.moshParts.canvas);
      this.moshParts = null;
    }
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
  return new Takeover(canvas, renderer, runner, capture, capturedAt, prepareMosh(capture));
}

export function createIdleEngine(): IdleEngine {
  return { prepare };
}
