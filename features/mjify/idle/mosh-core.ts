/**
 * One takeover's datamosh, wherever it runs (spec 8.4): the encoder's view of the page (./mosh-plan.ts) and the
 * decoder's frame (./mosh-gl.ts), stepped to each scroll position it is given. The page drives it from its own frames
 * where the browser cannot draw in a worker (./overlay.ts); everywhere else ./mosh.worker.ts does, so a scroll costs
 * the page one message. Nothing here touches the document.
 */
import {
  IDLE_MOSH_BLOCK_CSS,
  IDLE_MOSH_DRAG_LUMA_PER_CSS,
  IDLE_MOSH_JITTER_MIN,
  IDLE_MOSH_JITTER_SPAN,
  IDLE_MOSH_RESET_LUMA,
  IDLE_MOSH_SAMPLE_CSS,
  IDLE_MOSH_SKIP_FULL_CSS,
  IDLE_MOSH_SKIP_LUMA,
} from '../engine/constants';
import type { MoshRenderer } from './mosh-gl';
import {
  anyAlive,
  classifyBlocks,
  createMoshBlocks,
  type LumaGrid,
  lumaOf,
  type MoshBlocks,
  type MoshThresholds,
  setStill,
} from './mosh-plan';
import { context2d, type MoshCanvas, type MoshSource, releaseCanvas, scratchCanvas } from './mosh-surface';

export interface Point {
  x: number;
  y: number;
}

export interface StillRect {
  left: number;
  top: number;
  width: number;
  height: number;
}

/** The capture as luma, one sample every IDLE_MOSH_SAMPLE_CSS CSS pixels, drawn through `scratch` (reused). */
export function lumaGrid(capture: MoshSource, sizeCss: number, scratch: MoshCanvas): LumaGrid | null {
  const n = Math.ceil(sizeCss / IDLE_MOSH_SAMPLE_CSS);
  if (scratch.width !== n) scratch.width = n;
  if (scratch.height !== n) scratch.height = n;
  const ctx = context2d(scratch, true);
  if (!ctx) return null;
  ctx.clearRect(0, 0, n, n);
  ctx.imageSmoothingEnabled = true;
  ctx.imageSmoothingQuality = 'medium';
  // Sample i covers CSS pixels [i * step, (i + 1) * step); a last sample that reaches past the square is part blank.
  const drawn = sizeCss / IDLE_MOSH_SAMPLE_CSS;
  ctx.drawImage(capture, 0, 0, drawn, drawn);
  return lumaOf(ctx.getImageData(0, 0, n, n).data, n);
}

const THRESHOLDS: MoshThresholds = {
  skip: IDLE_MOSH_SKIP_LUMA,
  skipFull: IDLE_MOSH_SKIP_FULL_CSS,
  reset: IDLE_MOSH_RESET_LUMA,
  drag: IDLE_MOSH_DRAG_LUMA_PER_CSS,
};

export class MoshCore {
  /** The offset of the last step from `base`, the document's scroll when `luma` was captured, in CSS pixels. */
  private offset: Point = { x: 0, y: 0 };
  private done = false;

  private constructor(
    private readonly gl: MoshRenderer,
    private luma: LumaGrid,
    private readonly lumaScratch: MoshCanvas,
    private readonly blocks: MoshBlocks,
    private readonly sizeCss: number,
    private readonly side: number,
    private base: Point,
  ) {}

  /**
   * Starts from `frame`, the takeover's last picture, over `capture`, the page at scroll `base`. Null when it cannot
   * (the renderer is then the caller's to dispose).
   */
  static start(
    gl: MoshRenderer,
    frame: MoshSource,
    capture: MoshSource,
    still: readonly StillRect[],
    base: Point,
    sizeCss: number,
    side: number,
  ): MoshCore | null {
    const lumaScratch = scratchCanvas();
    const luma = lumaGrid(capture, sizeCss, lumaScratch);
    if (!luma || !gl.begin(frame, capture)) {
      releaseCanvas(lumaScratch);
      return null;
    }
    const blocks = createMoshBlocks(sizeCss, IDLE_MOSH_BLOCK_CSS, IDLE_MOSH_SAMPLE_CSS, still, {
      min: IDLE_MOSH_JITTER_MIN,
      span: IDLE_MOSH_JITTER_SPAN,
    });
    return new MoshCore(gl, luma, lumaScratch, blocks, sizeCss, side, base);
  }

  /** The document's scroll the last step drew. */
  get at(): Point {
    return { x: this.base.x + this.offset.x, y: this.base.y + this.offset.y };
  }

  /** One frame, to the document's scroll `now`. False once spent: every block shows the page, or the GPU is gone. */
  step(now: Point): boolean {
    if (this.done) return false;
    const next = { x: now.x - this.base.x, y: now.y - this.base.y };
    const prev = this.offset;
    if (next.x === prev.x && next.y === prev.y) return true;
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
      Math.hypot(next.x - prev.x, next.y - prev.y),
      THRESHOLDS,
      true,
    );
    const shift = {
      x: Math.round(next.x * k) - Math.round(prev.x * k),
      y: Math.round(next.y * k) - Math.round(prev.y * k),
    };
    this.offset = next;
    return this.gl.step(modes, shift, prev, next) && anyAlive(this.blocks);
  }

  /**
   * The page captured again at scroll `at`, where the last step left it: what changed beyond the scroll is drawn, and
   * later steps start from it. False once spent.
   */
  recapture(capture: MoshSource, still: readonly StillRect[], at: Point): boolean {
    if (this.done) return false;
    const luma = lumaGrid(capture, this.sizeCss, this.lumaScratch);
    if (!luma || luma.side !== this.luma.side) return true;
    const g = IDLE_MOSH_SAMPLE_CSS;
    const prev = { x: at.x - this.base.x, y: at.y - this.base.y };
    const modes = classifyBlocks(
      this.blocks,
      this.luma,
      { x: Math.round(prev.x / g), y: Math.round(prev.y / g) },
      luma,
      { x: 0, y: 0 },
      { x: 0, y: 0 },
      0,
      THRESHOLDS,
      false,
    );
    if (!this.gl.step(modes, { x: 0, y: 0 }, prev, { x: 0, y: 0 }, capture)) return false;
    this.luma = luma;
    this.base = at;
    this.offset = { x: 0, y: 0 };
    setStill(this.blocks, IDLE_MOSH_BLOCK_CSS, still);
    return anyAlive(this.blocks);
  }

  dispose(): void {
    if (this.done) return;
    this.done = true;
    this.gl.dispose();
    releaseCanvas(this.lumaScratch);
  }
}
