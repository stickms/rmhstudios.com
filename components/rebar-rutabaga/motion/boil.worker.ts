/**
 * The pages' boiling shapes, drawn off the main thread (motion/useBoil.ts: the front page's blobs, the kitchen's rails).
 *
 * The page's outlines boil: a slow noise phase re-tears each one. Drawn as SVG, each redraw rewrote a path's `d` on the
 * main thread and repainted the clipped paper scan under it there and on the raster threads; with the page's other
 * motion on the compositor, that was most of Home's main-thread time at rest. Here each blob is a canvas this worker
 * owns, drawn with the same shape, colour, paper and stroke, on the same schedule as the page's loop drew them: 20 ticks
 * a second, two of the blobs on screen redrawn each tick, taking turns. An item with its own rate (the kitchen's rails,
 * 24 a second) is redrawn on that, and at once when the page changes its bend. House's colour fields morph between two
 * outlines here too (a `morph` shape), at 30 a second, with their paper scan laid as the CSS background was.
 */
import { boilPath, type BoilSpec, type FromBoil, type ToBoil } from './boil-geometry';

interface Item {
  canvas: OffscreenCanvas;
  ctx: OffscreenCanvasRenderingContext2D;
  spec: BoilSpec;
  paper: ImageBitmap | null;
  scale: number;
  ready: boolean;
  told: boolean;
  shown: boolean;
  bend: number;
  /** When this item was last drawn, on the worker's clock (items with their own `fps`). */
  at: number;
  /** The worker's clock when the item arrived. */
  born: number;
}

const scope = self as unknown as { postMessage(m: FromBoil): void; onmessage: ((e: MessageEvent<ToBoil>) => void) | null };

/** The blobs' shared schedule: 20 ticks a second, two of those on screen redrawn each tick. */
const BLOB_FPS = 20;
const PER_TICK = 2;
/** The worker wakes this often, to serve items with their own rate. */
const WAKE_MS = 1000 / 48;
let blobAt = -1;
const items = new Map<number, Item>();
const papers = new Map<string, Promise<ImageBitmap | null>>();
let running = false;
let timer = 0;
let clock = 0;
let last = 0;
let turn = 0;

function loadPaper(url: string): Promise<ImageBitmap | null> {
  let p = papers.get(url);
  if (!p) {
    // A missing scan only drops the paper (the colour still draws), but say why: a worker has no page to report to,
    // and orFallback's lazy reporter import would split this worker's bundle.
    p = fetch(url)
      .then((r) => (r.ok ? r.blob() : Promise.reject(new Error(String(r.status)))))
      .then((b) => createImageBitmap(b))
      .catch((error: unknown) => {
        console.warn(`[rr:boil] paper ${url} failed: ${error instanceof Error ? error.message : String(error)}`);
        return null;
      });
    papers.set(url, p);
  }
  return p;
}

function draw(id: number, it: Item) {
  const { canvas, ctx, spec } = it;
  if (!it.ready || !canvas.width || !canvas.height) return;
  const [vw, vh] = spec.view ?? [100, 100];
  const sx = canvas.width / (vw + 2 * spec.margin);
  const sy = canvas.height / (vh + 2 * spec.margin);
  const [vx0, vy0] = spec.origin ?? [0, 0];
  const toPx = new DOMMatrix([sx, 0, 0, sy, (spec.margin - vx0) * sx, (spec.margin - vy0) * sy]);
  const outline = new Path2D();
  // a morph runs on its own clock from when the worker took it over (its `start` carries the CSS animation's place)
  const at = spec.shape.kind === 'morph' ? clock - it.born : clock;
  outline.addPath(new Path2D(boilPath(spec.shape, at, it.bend)), toPx);
  it.at = clock;

  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.globalAlpha = 1;
  ctx.globalCompositeOperation = 'source-over';
  ctx.clearRect(0, 0, canvas.width, canvas.height);
  for (const u of spec.under ?? []) {
    const p = new Path2D();
    p.addPath(new Path2D(u.d), toPx);
    ctx.globalAlpha = u.alpha;
    ctx.fillStyle = u.fill;
    ctx.fill(p);
  }
  ctx.globalAlpha = 1;
  if (it.paper && spec.paper?.fit === 'cover') {
    // A CSS background cut by a clip-path: the colour and the scan fill the box only (not the margin), the scan sized
    // to cover it and centred, as `background-size: cover; background-position: center` lays it.
    const bw = vw * sx;
    const bh = vh * sy;
    const ox = spec.margin * sx;
    const oy = spec.margin * sy;
    const k = Math.max(bw / it.paper.width, bh / it.paper.height);
    const iw = it.paper.width * k;
    const ih = it.paper.height * k;
    ctx.save();
    ctx.clip(outline);
    ctx.beginPath();
    ctx.rect(ox, oy, bw, bh);
    ctx.clip();
    ctx.fillStyle = spec.fill;
    ctx.fillRect(ox, oy, bw, bh);
    ctx.globalCompositeOperation = spec.paper.op;
    ctx.drawImage(it.paper, ox + (bw - iw) / 2, oy + (bh - ih) / 2, iw, ih);
    ctx.restore();
  } else if (it.paper && spec.paper) {
    ctx.save();
    ctx.clip(outline);
    ctx.setTransform(toPx);
    ctx.fillStyle = spec.fill;
    ctx.fillRect(-5, -5, 110, 110);
    ctx.globalCompositeOperation = spec.paper.op;
    ctx.drawImage(it.paper, 0, 0, 100, 100);
    ctx.restore();
  } else if (spec.fill !== 'none') {
    ctx.fillStyle = spec.fill;
    ctx.fill(outline);
  }
  if (spec.stroke && spec.stroke.px > 0) {
    ctx.lineWidth = spec.stroke.px * (spec.stroke.user ? sx : it.scale);
    ctx.lineJoin = 'miter';
    ctx.lineCap = spec.stroke.cap ?? 'butt';
    ctx.strokeStyle = spec.stroke.color;
    ctx.stroke(outline);
  }
  for (const e of spec.extras ?? []) {
    const p = new Path2D();
    p.addPath(new Path2D(e.d), toPx);
    ctx.globalAlpha = e.alpha;
    ctx.fillStyle = e.fill;
    ctx.fill(p);
  }
  ctx.globalAlpha = 1;
  if (!it.told) {
    it.told = true;
    scope.postMessage({ type: 'drawn', id });
  }
}

function tick() {
  timer = 0;
  if (!running) return;
  const now = performance.now() / 1000;
  clock += last ? Math.min(0.1, now - last) : 0;
  last = now;
  for (const [id, it] of items) if (it.spec.fps && it.shown && it.ready && clock - it.at >= 1 / it.spec.fps - 0.004) draw(id, it);
  if (blobAt < 0 || clock - blobAt >= 1 / BLOB_FPS - 0.004 || clock < blobAt) {
    blobAt = clock;
    const due = [...items].filter(([, it]) => !it.spec.fps && it.shown && it.ready);
    for (let i = 0; i < Math.min(PER_TICK, due.length); i++) {
      const [id, it] = due[(turn + i) % due.length]!;
      draw(id, it);
    }
    turn = (turn + PER_TICK) % Math.max(1, due.length);
  }
  timer = setTimeout(tick, WAKE_MS) as unknown as number;
}

scope.onmessage = (e) => {
  const m = e.data;
  switch (m.type) {
    case 'add': {
      const ctx = m.canvas.getContext('2d');
      if (!ctx) return;
      const it: Item = { canvas: m.canvas, ctx, spec: m.spec, paper: null, scale: 1, ready: !m.spec.paper, told: false, shown: false, bend: 0, at: -1, born: clock };
      items.set(m.id, it);
      if (m.spec.paper) {
        void loadPaper(m.spec.paper.url).then((bmp) => {
          if (items.get(m.id) !== it) return;
          it.paper = bmp;
          it.ready = true;
          draw(m.id, it);
        });
      }
      return;
    }
    case 'remove':
      items.delete(m.id);
      return;
    case 'size': {
      const it = items.get(m.id);
      if (!it) return;
      it.canvas.width = m.w;
      it.canvas.height = m.h;
      it.scale = m.scale;
      draw(m.id, it);
      return;
    }
    case 'paint': {
      const it = items.get(m.id);
      if (!it) return;
      it.spec = { ...it.spec, fill: m.fill, stroke: it.spec.stroke && m.stroke ? { ...it.spec.stroke, color: m.stroke } : it.spec.stroke };
      draw(m.id, it);
      return;
    }
    case 'spec': {
      const it = items.get(m.id);
      if (!it) return;
      it.spec = m.spec;
      draw(m.id, it);
      return;
    }
    case 'param': {
      const it = items.get(m.id);
      if (!it) return;
      it.bend = m.bend;
      draw(m.id, it);
      return;
    }
    case 'show': {
      const it = items.get(m.id);
      if (it) it.shown = m.on;
      return;
    }
    case 'run':
      if (running) return;
      running = true;
      last = 0;
      tick();
      return;
    case 'stop':
      running = false;
      if (timer) clearTimeout(timer);
      timer = 0;
  }
};
