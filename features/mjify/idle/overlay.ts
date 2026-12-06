/**
 * The real takeover engine (spec 8.3): capture the page, solve the assignment in the worker, build a fixed canvas over
 * the captured square and drive the sim and the renderer. The frame loop itself lives in the sim runner; this file
 * only sets its callbacks.
 */
import {
  IDLE_DST_FORCE,
  IDLE_FADE_IN_MS,
  IDLE_FADE_OUT_MS,
  IDLE_MIX_END,
  IDLE_MIX_START,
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
import { capturePageSquare } from './capture';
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

class Takeover implements PreparedTakeover {
  private mix = 0;
  private disposed = false;
  private shown = false;
  private fadeTimer: number | null = null;
  private fadeDone: (() => void) | null = null;

  constructor(
    private readonly canvas: HTMLCanvasElement,
    private readonly renderer: VoronoiRenderer,
    private readonly runner: SimRunner,
  ) {}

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
  return new Takeover(canvas, renderer, runner);
}

export function createIdleEngine(): IdleEngine {
  return { prepare };
}
