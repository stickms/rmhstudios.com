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
  const rgb = new Uint8Array(IDLE_SIDE * IDLE_SIDE * 3);
  for (let i = 0, j = 0; i < rgba.length; i += 4, j += 3) {
    rgb[j] = rgba[i]!;
    rgb[j + 1] = rgba[i + 1]!;
    rgb[j + 2] = rgba[i + 2]!;
  }
  return rgb;
}

/** The capture as luma, one sample every IDLE_MOSH_SAMPLE_CSS CSS pixels. */
function lumaGrid(capture: HTMLCanvasElement, sizeCss: number): LumaGrid | null {
  const n = Math.ceil(sizeCss / IDLE_MOSH_SAMPLE_CSS);
  const small = document.createElement('canvas');
  small.width = n;
  small.height = n;
  const ctx = small.getContext('2d', { willReadFrequently: true });
  if (!ctx) return null;
  ctx.imageSmoothingEnabled = true;
  ctx.imageSmoothingQuality = 'medium';
  // Sample i covers CSS pixels [i * step, (i + 1) * step); a last sample that reaches past the square is part blank.
  const drawn = sizeCss / IDLE_MOSH_SAMPLE_CSS;
  ctx.drawImage(capture, 0, 0, drawn, drawn);
  return lumaOf(ctx.getImageData(0, 0, n, n).data, n);
}

const scrollNow = () => ({ x: window.scrollX, y: window.scrollY });

/** The datamosh of one takeover: the encoder's view of the page and the decoder's frame. */
class Mosh {
  private frame = 0;
  private quiet: number | null = null;
  private recapture: AbortController | null = null;
  /** The document's scroll when `luma` was captured, and the offset from it of the last step, in CSS pixels. */
  private base = scrollNow();
  private offset = { x: 0, y: 0 };
  private onSpent: (() => void) | null = null;
  private done = false;

  constructor(
    readonly canvas: HTMLCanvasElement,
    private readonly gl: MoshRenderer,
    private luma: LumaGrid,
    private readonly blocks: MoshBlocks,
    private readonly sizeCss: number,
    private readonly side: number,
  ) {}

  scrolled(onSpent: () => void): void {
    if (this.done) return;
    this.onSpent = onSpent;
    this.recapture?.abort();
    this.recapture = null;
    if (this.quiet !== null) window.clearTimeout(this.quiet);
    this.quiet = window.setTimeout(() => this.capture(), IDLE_MOSH_RECAPTURE_MS);
    // One frame per animation frame, however many scroll events arrive in it; none once the scroll is still.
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
    const grid = (v: { x: number; y: number }) => ({ x: Math.round(v.x / g), y: Math.round(v.y / g) });
    const modes = classifyBlocks(
      this.blocks,
      this.luma,
      grid(prev),
      this.luma,
      grid(next),
      {
        x: Math.round((next.x - prev.x) / IDLE_MOSH_BLOCK_CSS),
        y: Math.round((next.y - prev.y) / IDLE_MOSH_BLOCK_CSS),
      },
      { skip: IDLE_MOSH_SKIP_LUMA, reset: IDLE_MOSH_RESET_LUMA },
      true,
    );
    // Rounded from the start of the capture, so the frame never drifts from the page by more than half a pixel.
    const shift = {
      x: Math.round(next.x * k) - Math.round(prev.x * k),
      y: Math.round(next.y * k) - Math.round(prev.y * k),
    };
    this.offset = next;
    if (!this.gl.step(modes, this.blocks.side, shift, prev, next)) {
      this.spend();
      return;
    }
    if (!anyAlive(this.blocks)) this.spend();
  }

  /** Once the scroll is still: capture the page again, show what changed beyond the scroll, and start from it. */
  private capture(): void {
    this.quiet = null;
    if (this.done) return;
    const ac = new AbortController();
    this.recapture = ac;
    const at = scrollNow();
    void capturePageSquare(ac.signal).then((c) => {
      if (this.recapture === ac) this.recapture = null;
      if (!c || ac.signal.aborted || this.done || this.frame) return;
      const now = scrollNow();
      if (now.x !== at.x || now.y !== at.y || c.canvas.width !== this.capturedWidth) return;
      this.apply(c, at);
    });
  }

  /** The device-pixel width every capture of this takeover has; set from the first. */
  capturedWidth = 0;

  private apply(c: PageCapture, at: { x: number; y: number }): void {
    const luma = lumaGrid(c.canvas, this.sizeCss);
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
      { skip: IDLE_MOSH_SKIP_LUMA, reset: IDLE_MOSH_RESET_LUMA },
      false,
    );
    if (!this.gl.step(modes, this.blocks.side, { x: 0, y: 0 }, prev, { x: 0, y: 0 }, c.canvas)) {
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
  }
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

  /** Freezes the picture where the morph is and moves it to the mosh's own canvas. Null when that cannot be done. */
  private startMosh(): Mosh | null {
    const { capture, runner, renderer, canvas } = this;
    const sizeCss = capture.rect.size;
    const luma = lumaGrid(capture.canvas, sizeCss);
    if (!luma) return null;
    const side = Math.min(capture.canvas.width, IDLE_MOSH_MAX_BACKING);
    const next = document.createElement('canvas');
    next.setAttribute('aria-hidden', 'true');
    next.setAttribute(OVERLAY_ATTR, '');
    next.style.cssText = canvas.style.cssText;
    next.style.transition = 'none';
    next.style.opacity = getComputedStyle(canvas).opacity;
    const gl = createMoshRenderer(next, {
      side,
      sizeCss,
      blockCss: IDLE_MOSH_BLOCK_CSS,
      gain: IDLE_MOSH_RESIDUAL_GAIN,
    });
    if (!gl) return null;
    runner.stop();
    runner.onFrame = null;
    runner.onSettled = null;
    // Drawn and read in one task, while the context still holds the frame.
    renderer.draw(runner.positions(), this.mix);
    if (!gl.begin(canvas, capture.canvas)) {
      gl.dispose();
      return null;
    }
    canvas.after(next);
    // A fade-in still under way finishes on the new canvas.
    if (next.style.opacity !== '1') {
      void getComputedStyle(next).opacity;
      next.style.transition = `opacity ${IDLE_FADE_IN_MS}ms linear`;
      next.style.opacity = '1';
    }
    canvas.remove();
    const blocks = createMoshBlocks(sizeCss, IDLE_MOSH_BLOCK_CSS, IDLE_MOSH_SAMPLE_CSS, capture.still);
    const mosh = new Mosh(next, gl, luma, blocks, sizeCss, side);
    mosh.capturedWidth = capture.canvas.width;
    return mosh;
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
    this.runner.dispose();
    this.renderer.dispose();
    this.canvas.remove();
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
  return new Takeover(canvas, renderer, runner, capture);
}

export function createIdleEngine(): IdleEngine {
  return { prepare };
}
