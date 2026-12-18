/**
 * The front page's boiling blobs, drawn off the main thread (motion/useBoil.ts, HomePage.tsx).
 *
 * The page's outlines boil: a slow noise phase re-tears each one. Drawn as SVG, each redraw rewrote a path's `d` on the
 * main thread and repainted the clipped paper scan under it there and on the raster threads; with the page's other
 * motion on the compositor, that was most of Home's main-thread time at rest. Here each blob is a canvas this worker
 * owns, drawn with the same shape, colour, paper and stroke, on the same schedule as the page's loop drew them: 20 ticks
 * a second, two of the blobs on screen redrawn each tick, taking turns.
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
}

const scope = self as unknown as { postMessage(m: FromBoil): void; onmessage: ((e: MessageEvent<ToBoil>) => void) | null };

const FPS = 20;
const PER_TICK = 2;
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
    p = fetch(url)
      .then((r) => (r.ok ? r.blob() : Promise.reject(new Error(String(r.status)))))
      .then((b) => createImageBitmap(b))
      .catch(() => null);
    papers.set(url, p);
  }
  return p;
}

function draw(id: number, it: Item) {
  const { canvas, ctx, spec } = it;
  if (!it.ready || !canvas.width || !canvas.height) return;
  const span = 100 + 2 * spec.margin;
  const sx = canvas.width / span;
  const sy = canvas.height / span;
  const toPx = new DOMMatrix([sx, 0, 0, sy, spec.margin * sx, spec.margin * sy]);
  const outline = new Path2D();
  outline.addPath(new Path2D(boilPath(spec.shape, clock)), toPx);

  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.globalAlpha = 1;
  ctx.globalCompositeOperation = 'source-over';
  ctx.clearRect(0, 0, canvas.width, canvas.height);
  if (it.paper && spec.paper) {
    ctx.save();
    ctx.clip(outline);
    ctx.setTransform(toPx);
    ctx.fillStyle = spec.fill;
    ctx.fillRect(-5, -5, 110, 110);
    ctx.globalCompositeOperation = spec.paper.op;
    ctx.drawImage(it.paper, 0, 0, 100, 100);
    ctx.restore();
  } else {
    ctx.fillStyle = spec.fill;
    ctx.fill(outline);
  }
  if (spec.stroke && spec.stroke.px > 0) {
    ctx.lineWidth = spec.stroke.px * it.scale;
    ctx.lineJoin = 'miter';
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
  const due = [...items].filter(([, it]) => it.shown && it.ready);
  for (let i = 0; i < Math.min(PER_TICK, due.length); i++) {
    const [id, it] = due[(turn + i) % due.length]!;
    draw(id, it);
  }
  turn = (turn + PER_TICK) % Math.max(1, due.length);
  timer = setTimeout(tick, 1000 / FPS) as unknown as number;
}

scope.onmessage = (e) => {
  const m = e.data;
  switch (m.type) {
    case 'add': {
      const ctx = m.canvas.getContext('2d');
      if (!ctx) return;
      const it: Item = { canvas: m.canvas, ctx, spec: m.spec, paper: null, scale: 1, ready: !m.spec.paper, told: false, shown: false };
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
