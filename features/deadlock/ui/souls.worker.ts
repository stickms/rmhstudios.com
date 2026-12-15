/**
 * Paints the souls behind today's leader (engine/souls.ts) on the canvas the page handed over, off the main thread.
 * Its own 30 Hz timer runs only between `run: true` and `run: false`; the page sends those as the lead comes on and off
 * screen, the tab is hidden or unfocused, or motion goes Still (ui/useSouls.ts). Typed through a hand-written view of
 * the worker global, as the repo's other workers are (components/explore/nebula/fog.worker.ts).
 */
import { createSoulField, drawSoulField, resizeSoulField, stepSoulField, type SoulField } from '../engine/souls';

export type SoulsMessage =
  | { type: 'init'; canvas: OffscreenCanvas; w: number; h: number; dpr: number; colour: string }
  | { type: 'size'; w: number; h: number; dpr: number }
  | { type: 'run'; on: boolean }
  | { type: 'pointer'; x: number; y: number }
  | { type: 'pointer-out' };

interface WorkerScope {
  addEventListener: (type: 'message', listener: (event: { data: SoulsMessage }) => void) => void;
  setTimeout: (fn: () => void, ms: number) => number;
  clearTimeout: (id: number) => void;
}

const scope = globalThis as unknown as WorkerScope;
const TICK_MS = 1000 / 30;
/** The sprite's own size in device pixels: drawn smaller than this, so it never shows its pixels. */
const SPRITE_PX = 64;

let canvas: OffscreenCanvas | null = null;
let ctx: OffscreenCanvasRenderingContext2D | null = null;
let sprite: OffscreenCanvas | null = null;
let field: SoulField | null = null;
let dpr = 1;
let timer = 0;
let last = 0;
let pointer: { x: number; y: number } | null = null;

/** `#rrggbb` at an alpha, as rgba(); anything else passes through opaque. */
function withAlpha(colour: string, alpha: number): string {
  const m = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(colour);
  if (!m) return colour;
  return `rgba(${parseInt(m[1]!, 16)}, ${parseInt(m[2]!, 16)}, ${parseInt(m[3]!, 16)}, ${alpha})`;
}

/** A soft orb: a pale core, the souls teal, then nothing. Painted once. */
function paintSprite(colour: string): OffscreenCanvas {
  const c = new OffscreenCanvas(SPRITE_PX, SPRITE_PX);
  const g = c.getContext('2d');
  if (g) {
    const half = SPRITE_PX / 2;
    const grad = g.createRadialGradient(half, half, 0, half, half, half);
    grad.addColorStop(0, '#f2fff9');
    grad.addColorStop(0.16, colour);
    grad.addColorStop(0.42, withAlpha(colour, 0.3));
    grad.addColorStop(1, withAlpha(colour, 0));
    g.fillStyle = grad;
    g.fillRect(0, 0, SPRITE_PX, SPRITE_PX);
  }
  return c;
}

function size(w: number, h: number, ratio: number): void {
  if (!canvas || !ctx) return;
  dpr = ratio;
  canvas.width = Math.max(1, Math.round(w * dpr));
  canvas.height = Math.max(1, Math.round(h * dpr));
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.globalCompositeOperation = 'lighter';
  if (field) resizeSoulField(field, w, h);
  else field = createSoulField(w, h, (Math.random() * 2 ** 31) | 0);
}

function tick(): void {
  timer = 0;
  if (!ctx || !field || !sprite) return;
  const now = performance.now();
  // After a pause the motes carry on from where they were, not from where the clock says.
  const dt = Math.min(0.05, (now - last) / 1000);
  last = now;
  stepSoulField(field, dt, pointer);
  drawSoulField(field, ctx, sprite, now / 1000);
  timer = scope.setTimeout(tick, TICK_MS);
}

function run(on: boolean): void {
  if (on && !timer) {
    last = performance.now();
    timer = scope.setTimeout(tick, 0);
  } else if (!on && timer) {
    scope.clearTimeout(timer);
    timer = 0;
  }
}

scope.addEventListener('message', ({ data }) => {
  switch (data.type) {
    case 'init':
      canvas = data.canvas;
      ctx = canvas.getContext('2d');
      sprite = paintSprite(data.colour);
      size(data.w, data.h, data.dpr);
      break;
    case 'size':
      size(data.w, data.h, data.dpr);
      break;
    case 'run':
      run(data.on);
      break;
    case 'pointer':
      pointer = { x: data.x, y: data.y };
      break;
    case 'pointer-out':
      pointer = null;
      break;
  }
});
