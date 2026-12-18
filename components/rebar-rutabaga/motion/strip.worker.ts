/**
 * The nav strip's boil, drawn off the main thread (Chrome.tsx `Nav`).
 *
 * The strip's two torn edges re-tear about 24 times a second on the full tier. Drawn as SVG paths, each redraw was a
 * main-thread frame, and every main frame restyles every running animation on the page. With every other motion on the
 * compositor that was most of the main thread's work at rest on every page (Menu, Reservations, Visit: about
 * 150 ms a second). This worker owns two canvases and draws the same paths, from the same seeds and on the same clock,
 * into them. A canvas a worker draws reaches the compositor without a main-thread frame (measured in Chromium 158: 0
 * main frames a second, where the same drawing on the main thread took one per redraw).
 *
 * Geometry: each canvas is laid out in the strip's user units (the page scales its frame like the SVG's viewBox), with
 * a margin round the path so the torn edge can bite outward. The page sends the bitmap sizes; the worker maps user
 * units onto them.
 */
import { STRIP_BACK_H, STRIP_FRONT_H, STRIP_MARGIN, STRIP_W, stripBack, stripFront, type FromStrip, type ToStrip } from './strip-geometry';

interface Layer {
  canvas: OffscreenCanvas;
  ctx: OffscreenCanvasRenderingContext2D;
  fill: string;
  h: number;
  path: (s: number) => string;
}

const scope = self as unknown as { postMessage(m: FromStrip): void; onmessage: ((e: MessageEvent<ToStrip>) => void) | null };

/** Redraws a second, as on the main thread. */
const FPS = 24;
let layers: Layer[] = [];
let timer = 0;
let running = false;
/** The boil clock: seconds of running, as the page's loop kept it, so the strip resumes where it paused. */
let clock = 0;
let last = 0;
let told = false;

function draw(s: number) {
  for (const l of layers) {
    const { canvas, ctx } = l;
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    ctx.setTransform(canvas.width / (STRIP_W + 2 * STRIP_MARGIN), 0, 0, canvas.height / (l.h + 2 * STRIP_MARGIN), 0, 0);
    ctx.translate(STRIP_MARGIN, STRIP_MARGIN);
    ctx.fillStyle = l.fill;
    ctx.fill(new Path2D(l.path(s)));
  }
  if (!told) {
    told = true;
    scope.postMessage({ type: 'drawn' });
  }
}

function tick() {
  timer = 0;
  if (!running) return;
  const now = performance.now() / 1000;
  // a long sleep counts as a tenth of a second, as the page's loop did
  clock += last ? Math.min(0.1, now - last) : 0;
  last = now;
  draw(clock);
  timer = setTimeout(tick, 1000 / FPS) as unknown as number;
}

scope.onmessage = (e) => {
  const m = e.data;
  if (m.type === 'init') {
    layers = [
      { canvas: m.back, ctx: m.back.getContext('2d')!, fill: m.backFill, h: STRIP_BACK_H, path: (s) => stripBack(s * 0.17 + 3) },
      { canvas: m.front, ctx: m.front.getContext('2d')!, fill: m.frontFill, h: STRIP_FRONT_H, path: (s) => stripFront(s * 0.22) },
    ];
    return;
  }
  if (m.type === 'size') {
    const [back, front] = layers;
    if (!back || !front) return;
    [back.canvas.width, back.canvas.height] = m.back;
    [front.canvas.width, front.canvas.height] = m.front;
    draw(clock);
    return;
  }
  if (m.type === 'run') {
    if (running) return;
    running = true;
    last = 0;
    tick();
    return;
  }
  running = false;
  if (timer) clearTimeout(timer);
  timer = 0;
};
