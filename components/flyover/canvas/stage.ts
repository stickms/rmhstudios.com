/**
 * The flyover's canvas stage (docs/flyover.md "Canvas"). It draws the flyover's 3D decoration: the graph behind every
 * page that the reader flies through as they scroll (the sky) with its leader lines from the section index to the
 * panels, the constellations a gate flies through, and the starbursts on Explore's map, which turn in depth. Text is
 * never drawn here: posts, titles and labels stay HTML.
 *
 * Every frame is scroll-linked (R5: nothing moves at rest). One passive scroll listener schedules at most one
 * animation frame, and that frame redraws only the canvases an IntersectionObserver reports on screen. Each frame reads
 * the canvas's rect and writes nothing to the DOM, so it causes no layout. Each backing store is clamped to a DPR of 2
 * and reallocated only when its box changes size. Inks come from CSS (`color` on the canvas and its parent), so Day,
 * Night and every theme draw in their own ink. They are re-read when the root's attributes change.
 */
import { clamp, clamp01 } from '@/lib/core/math';
import { mulberry32 } from '@/lib/core/rng';

type Kind = 'gate' | 'dust' | 'sky';

interface Entry {
  canvas: HTMLCanvasElement;
  ctx: CanvasRenderingContext2D;
  kind: Kind;
  ink: string;
  lit: string;
  /** Mirrors a gate's field, so neighbouring gates differ. */
  flip: number;
  hubs: Hub[];
  active: string | null;
  cleanup: () => void;
}

interface Hub {
  id: string;
  x: number;
  y: number;
}

const entries = new Map<HTMLCanvasElement, Entry>();
/**
 * Dynamic resolution. The stage starts at full resolution and watches the gaps between the frames it draws while the
 * reader scrolls. If two of any twenty miss a 60 Hz frame (a stutter a reader sees), every backing store steps down by a
 * quarter, never below half the CSS pixel. A GPU keeps it sharp; a software compositor, where each frame's upload of a canvas is the cost, gets
 * a softer constellation instead of a stutter.
 */
let quality = 1;
let last = 0;
/** The loop runs every frame while the page scrolls, and stops this long after the last scroll event. */
const LINGER = 150;
let until = 0;
const gaps: number[] = [];
const visible = new Set<Entry>();
let frame = 0;
let gates = 0;
let io: IntersectionObserver | undefined;
let ro: ResizeObserver | undefined;
let mo: MutationObserver | undefined;

function hash(s: string): number {
  let h = 2166136261;
  for (let i = 0; i < s.length; i++) h = Math.imul(h ^ s.charCodeAt(i), 16777619);
  return h >>> 0;
}

function flying(): boolean {
  const html = document.documentElement;
  return (
    html.dataset.flyover !== 'off' &&
    html.dataset.flyoverPage !== 'off' &&
    !matchMedia('(prefers-reduced-motion: reduce)').matches
  );
}

/** How far the reader is through the box: 0 when its top meets the bottom of the screen, 1 when its bottom leaves the top. */
function progress(r: DOMRect): number {
  const vh = innerHeight;
  return clamp01((vh - r.top) / (vh + r.height));
}

/** Matches the backing store to the box (DPR clamped to 2); false when the box has no size (a hidden gate). */
function fit(e: Entry, r: DOMRect): boolean {
  if (r.width < 1 || r.height < 1) return false;
  const dpr = Math.max(Math.min(devicePixelRatio || 1, 2) * quality, 0.5);
  const w = Math.round(r.width * dpr);
  const h = Math.round(r.height * dpr);
  if (e.canvas.width !== w || e.canvas.height !== h) {
    e.canvas.width = w;
    e.canvas.height = h;
  }
  e.ctx.setTransform(w / r.width, 0, 0, h / r.height, 0, 0);
  e.ctx.clearRect(0, 0, r.width, r.height);
  return true;
}

// ── Gate: a field of constellation stars the camera flies through ──────────────────────────────────────────────────

const DEPTH = 2400;
const BANDS = 6;

interface Field {
  x: Float32Array;
  y: Float32Array;
  z: Float32Array;
  edges: Uint16Array;
}

let field: Field | undefined;

/** 420 stars in a box, each tied to its two nearest neighbours: the same constellation as the sky, in depth. */
function makeField(): Field {
  const n = 420;
  const r = mulberry32(11);
  const x = new Float32Array(n);
  const y = new Float32Array(n);
  const z = new Float32Array(n);
  for (let i = 0; i < n; i++) {
    x[i] = r() * 2 - 1;
    y[i] = r() * 2 - 1;
    z[i] = r() * DEPTH;
  }
  const edges: number[] = [];
  for (let i = 0; i < n; i++) {
    let a = -1;
    let b = -1;
    let da = Infinity;
    let db = Infinity;
    for (let j = 0; j < n; j++) {
      if (j === i) continue;
      const dx = x[i] - x[j];
      const dy = y[i] - y[j];
      const dz = (z[i] - z[j]) / 900;
      const d = dx * dx + dy * dy + dz * dz;
      if (d < da) {
        b = a;
        db = da;
        a = j;
        da = d;
      } else if (d < db) {
        b = j;
        db = d;
      }
    }
    if (i < a) edges.push(i, a);
    if (b >= 0 && i < b) edges.push(i, b);
  }
  return { x, y, z, edges: Uint16Array.from(edges) };
}

function drawGate(e: Entry): void {
  const r = e.canvas.getBoundingClientRect();
  if (!fit(e, r)) return;
  const f = (field ??= makeField());
  const p = progress(r);
  // The passage fades in and out at its ends; the camera crosses the whole field while the gate crosses the screen.
  const gate = clamp01(Math.min(p, 1 - p) * 5);
  if (gate <= 0) return;
  const persp = r.width <= 640 ? 420 : 600;
  const cam = -persp + p * (DEPTH + persp);
  const cx = r.width / 2;
  const cy = r.height / 2;
  const sx = r.width * 0.9 * e.flip;
  const sy = r.height * 0.9;
  const n = f.x.length;
  const px = new Float32Array(n);
  const py = new Float32Array(n);
  const band = new Int8Array(n);
  const scale = new Float32Array(n);
  for (let i = 0; i < n; i++) {
    const d = f.z[i] - cam;
    if (d < 24) {
      band[i] = -1;
      continue;
    }
    const s = persp / d;
    px[i] = cx + f.x[i] * sx * s;
    py[i] = cy + f.y[i] * sy * s;
    scale[i] = s;
    // Near stars are bright and heavy, far ones faint; a star fades out just before it passes the reader.
    const a = clamp01((DEPTH - d) / 900) * clamp01((d - 24) / 520);
    band[i] = a <= 0.02 ? -1 : Math.min(BANDS - 1, Math.floor(a * BANDS));
  }
  const ctx = e.ctx;
  ctx.strokeStyle = e.ink;
  ctx.fillStyle = e.ink;
  for (let b = 0; b < BANDS; b++) {
    const alpha = ((b + 1) / BANDS) * gate;
    ctx.globalAlpha = alpha * 0.4;
    ctx.lineWidth = 0.4 + b * 0.16;
    ctx.beginPath();
    for (let k = 0; k < f.edges.length; k += 2) {
      const i = f.edges[k];
      const j = f.edges[k + 1];
      if (band[i] < 0 || band[j] < 0 || Math.min(band[i], band[j]) !== b) continue;
      ctx.moveTo(px[i], py[i]);
      ctx.lineTo(px[j], py[j]);
    }
    ctx.stroke();
    ctx.globalAlpha = alpha;
    ctx.beginPath();
    for (let i = 0; i < n; i++) {
      if (band[i] !== b) continue;
      // Every ninth star is a hub: the square mark of Explore's map, larger.
      const size = clamp(scale[i] * (i % 9 === 0 ? 9 : 2.5), 1, i % 9 === 0 ? 22 : 6);
      ctx.rect(px[i] - size / 2, py[i] - size / 2, size, size);
    }
    ctx.fill();
  }
  ctx.globalAlpha = 1;
}

// ── Dust: each hub's starburst on Explore's map, turning in depth ─────────────────────────────────────────────────

const SPOKES = 30;

function readHubs(e: Entry): void {
  const map = e.canvas.parentElement;
  if (!map) return;
  const box = e.canvas.getBoundingClientRect();
  e.hubs = [...map.querySelectorAll<HTMLElement>('.xi-hub__mark')].flatMap((mark) => {
    const id = mark.closest<HTMLElement>('[data-hub]')?.dataset.hub;
    const m = mark.getBoundingClientRect();
    if (!id || m.width === 0) return [];
    return [{ id, x: m.left + m.width / 2 - box.left, y: m.top + m.height / 2 - box.top }];
  });
}

function drawDust(e: Entry): void {
  const r = e.canvas.getBoundingClientRect();
  if (!fit(e, r)) return;
  if (e.hubs.length === 0) readHubs(e);
  const tall = r.height > r.width;
  const near = (r.width * (tall ? 70 : 34)) / 1000;
  const far = (r.width * (tall ? 200 : 118)) / 1000;
  const turn = flying() ? progress(r) * Math.PI * 1.6 : 0.6;
  const tilt = 0.42;
  const ct = Math.cos(tilt);
  const st = Math.sin(tilt);
  const persp = far * 4;
  const ctx = e.ctx;
  for (const [h, hub] of e.hubs.entries()) {
    const lit = e.active === hub.id;
    const dim = e.active !== null && !lit;
    const rand = mulberry32(hash(hub.id));
    const a0 = turn * (h % 2 ? -1 : 1) + h;
    const ca = Math.cos(a0);
    const sa = Math.sin(a0);
    ctx.strokeStyle = lit ? e.lit : e.ink;
    ctx.fillStyle = lit ? e.lit : e.ink;
    ctx.lineWidth = 1;
    for (let i = 0; i < SPOKES; i++) {
      // A direction on the sphere and a radius, fixed per hub, then turned about the vertical axis and tilted.
      const u = rand() * 2 - 1;
      const t = rand() * Math.PI * 2;
      const rad = near + rand() ** 0.7 * (far - near);
      const q = Math.sqrt(1 - u * u);
      let x = q * Math.cos(t) * rad;
      const y0 = u * rad;
      let z = q * Math.sin(t) * rad;
      [x, z] = [x * ca + z * sa, z * ca - x * sa];
      const y = y0 * ct - z * st;
      z = y0 * st + z * ct;
      const s = persp / (persp + z);
      const depth = clamp01(0.5 - z / (2 * rad));
      ctx.globalAlpha = (dim ? 0.3 : 1) * (lit ? 0.5 + depth * 0.5 : 0.15 + depth * 0.35);
      ctx.beginPath();
      ctx.moveTo(hub.x, hub.y);
      ctx.lineTo(hub.x + x * s, hub.y + y * s);
      ctx.stroke();
      const dot = 1.2 + depth * 1.6 * s;
      ctx.globalAlpha = (dim ? 0.3 : 1) * (0.4 + depth * 0.6);
      ctx.beginPath();
      ctx.arc(hub.x + x * s, hub.y + y * s, dot, 0, Math.PI * 2);
      ctx.fill();
    }
  }
  ctx.globalAlpha = 1;
}

// ── Sky: the graph behind the page, flown through as the page scrolls ──────────────────────────────────────────────

/**
 * Shopify's edition page sets its panels flat over a graph in depth: hubs throwing spokes to small square nodes, near
 * ones bright and far ones faint, that the camera flies into as the page scrolls and slowly orbits. The field is 30 hubs
 * in a box `SKY_DEPTH` deep that repeats along the camera's path, so a page of any length never runs out of it.
 */
const SKY_DEPTH = 3200;
const SKY_SPREAD = 1500;
const SKY_PIVOT = SKY_DEPTH * 0.42;

interface Sky {
  /** Hubs: x, y in the box's units (-1..1), z in depth. */
  hx: Float32Array;
  hy: Float32Array;
  hz: Float32Array;
  /** Leaves: their hub, their offset from it, and whether they are a square node (else a dot). */
  lh: Uint16Array;
  lx: Float32Array;
  ly: Float32Array;
  lz: Float32Array;
  square: Uint8Array;
  /** Each hub's long line to its nearest neighbour. */
  link: Int16Array;
}

let sky: Sky | undefined;

function makeSky(): Sky {
  const n = 30;
  const r = mulberry32(2026);
  const hx = new Float32Array(n);
  const hy = new Float32Array(n);
  const hz = new Float32Array(n);
  for (let i = 0; i < n; i++) {
    hx[i] = r() * 2 - 1;
    hy[i] = r() * 2 - 1;
    hz[i] = (i + r()) * (SKY_DEPTH / n);
  }
  const lh: number[] = [];
  const lx: number[] = [];
  const ly: number[] = [];
  const lz: number[] = [];
  const square: number[] = [];
  for (let i = 0; i < n; i++) {
    const count = 6 + Math.floor(r() * 9);
    for (let k = 0; k < count; k++) {
      const a = r() * Math.PI * 2;
      const rad = 0.12 + r() ** 0.8 * 0.5;
      lh.push(i);
      lx.push(Math.cos(a) * rad);
      ly.push(Math.sin(a) * rad * 0.8);
      lz.push((r() * 2 - 1) * 240);
      square.push(r() < 0.4 ? 1 : 0);
    }
  }
  const link = new Int16Array(n).fill(-1);
  for (let i = 0; i < n; i++) {
    let best = Infinity;
    for (let j = 0; j < n; j++) {
      if (j === i) continue;
      const dz = Math.abs(hz[i] - hz[j]);
      if (dz > SKY_DEPTH / 6) continue;
      const d = (hx[i] - hx[j]) ** 2 + (hy[i] - hy[j]) ** 2 + (dz / SKY_SPREAD) ** 2;
      if (d < best) {
        best = d;
        link[i] = j;
      }
    }
  }
  return {
    hx,
    hy,
    hz,
    lh: Uint16Array.from(lh),
    lx: Float32Array.from(lx),
    ly: Float32Array.from(ly),
    lz: Float32Array.from(lz),
    square: Uint8Array.from(square),
    link,
  };
}

function drawSky(e: Entry): void {
  const r = e.canvas.getBoundingClientRect();
  if (!fit(e, r)) return;
  const f = (sky ??= makeSky());
  const y = scrollY;
  const persp = 720;
  const cam = y * 0.85;
  const turn = y * 0.00011;
  const ct = Math.cos(turn);
  const st = Math.sin(turn);
  const cx = r.width * 0.55;
  const cy = r.height * 0.5;
  const sy = SKY_SPREAD * 0.62;
  const n = f.hx.length;
  // Each hub's depth ahead of the camera, wrapped to the box; its leaves keep their offset from it, so a spoke never
  // splits across the seam.
  const hd = new Float32Array(n);
  for (let i = 0; i < n; i++) hd[i] = ((((f.hz[i] - cam) % SKY_DEPTH) + SKY_DEPTH) % SKY_DEPTH) + 40;
  const project = (x: number, yy: number, d: number, out: Float32Array, o: number): boolean => {
    const wx = x * SKY_SPREAD;
    const wz = d - SKY_PIVOT;
    const z = -wx * st + wz * ct + SKY_PIVOT;
    if (z < 60) return false;
    const s = persp / z;
    out[o] = cx + (wx * ct + wz * st) * s;
    out[o + 1] = cy + yy * sy * s;
    out[o + 2] = s;
    // Near is bright and far faint; a node fades out just before it reaches the reader.
    out[o + 3] = clamp01((SKY_DEPTH - z) / 1400) * clamp01((z - 60) / 420);
    return true;
  };
  const hp = new Float32Array(n * 4);
  const hok = new Uint8Array(n);
  for (let i = 0; i < n; i++) hok[i] = project(f.hx[i], f.hy[i], hd[i], hp, i * 4) ? 1 : 0;
  const m = f.lh.length;
  const lp = new Float32Array(m * 4);
  const lok = new Uint8Array(m);
  for (let k = 0; k < m; k++) {
    const h = f.lh[k];
    lok[k] = project(f.hx[h] + f.lx[k], f.hy[h] + f.ly[k], hd[h] + f.lz[k], lp, k * 4) ? 1 : 0;
  }
  const ctx = e.ctx;
  ctx.strokeStyle = e.ink;
  ctx.fillStyle = e.ink;
  const band = (a: number) => Math.min(BANDS - 1, Math.floor(a * BANDS));
  for (let b = 0; b < BANDS; b++) {
    const alpha = (b + 1) / BANDS;
    // Spokes and the long links between hubs.
    ctx.globalAlpha = alpha * 0.22;
    ctx.lineWidth = 0.5 + b * 0.1;
    ctx.beginPath();
    for (let k = 0; k < m; k++) {
      const h = f.lh[k];
      if (!lok[k] || !hok[h]) continue;
      const a = Math.min(lp[k * 4 + 3], hp[h * 4 + 3]);
      if (a <= 0.03 || band(a) !== b) continue;
      ctx.moveTo(hp[h * 4], hp[h * 4 + 1]);
      ctx.lineTo(lp[k * 4], lp[k * 4 + 1]);
    }
    for (let i = 0; i < n; i++) {
      const j = f.link[i];
      if (j < 0 || i > j || !hok[i] || !hok[j]) continue;
      const a = Math.min(hp[i * 4 + 3], hp[j * 4 + 3]) * 0.7;
      if (a <= 0.03 || band(a) !== b) continue;
      ctx.moveTo(hp[i * 4], hp[i * 4 + 1]);
      ctx.lineTo(hp[j * 4], hp[j * 4 + 1]);
    }
    ctx.stroke();
    // Nodes: a hub is a small solid square, a leaf a hollow square with a mark inside (Shopify's thumbnails), or a dot.
    ctx.globalAlpha = alpha * 0.85;
    ctx.beginPath();
    for (let i = 0; i < n; i++) {
      if (!hok[i]) continue;
      const a = hp[i * 4 + 3];
      if (a <= 0.03 || band(a) !== b) continue;
      const size = clamp(hp[i * 4 + 2] * 7, 2, 9);
      ctx.rect(hp[i * 4] - size / 2, hp[i * 4 + 1] - size / 2, size, size);
    }
    for (let k = 0; k < m; k++) {
      if (!lok[k]) continue;
      const a = lp[k * 4 + 3];
      if (a <= 0.03 || band(a) !== b) continue;
      const size = f.square[k] ? clamp(lp[k * 4 + 2] * 7, 1.5, 7) : clamp(lp[k * 4 + 2] * 2.4, 1, 3);
      ctx.rect(lp[k * 4] - size / 2, lp[k * 4 + 1] - size / 2, size, size);
    }
    ctx.fill();
    ctx.lineWidth = 1;
    ctx.beginPath();
    for (let k = 0; k < m; k++) {
      if (!lok[k] || !f.square[k]) continue;
      const a = lp[k * 4 + 3];
      if (a <= 0.03 || band(a) !== b) continue;
      const size = clamp(lp[k * 4 + 2] * 16, 4, 20);
      ctx.rect(lp[k * 4] - size / 2, lp[k * 4 + 1] - size / 2, size, size);
    }
    ctx.stroke();
  }
  drawLeaders(e, r);
  ctx.globalAlpha = 1;
}

/**
 * Shopify's leader lines: from the dot of the section you are in, at the left edge, to the bullet of every panel level
 * with it. The dot and the bullets are the stylesheet's (editions.css: the link's `::after` 12px from its end, the
 * panel's 9px in and 29px down); this only reads their boxes.
 */
function drawLeaders(e: Entry, r: DOMRect): void {
  if (r.width < 1024) return;
  const link = document.querySelector<HTMLElement>('.site-sidebar__sections a[aria-current="page"]');
  if (!link) return;
  const rtl = document.documentElement.dir === 'rtl';
  const lr = link.getBoundingClientRect();
  if (lr.width === 0) return;
  const dx = rtl ? lr.left + 14 : lr.right - 14;
  const dy = lr.top + lr.height / 2;
  const reach = r.height * 0.3;
  const ctx = e.ctx;
  ctx.strokeStyle = e.ink;
  ctx.lineWidth = 1;
  let drawn = 0;
  for (const item of document.querySelectorAll<HTMLElement>('[data-flyover-surface] .spine-item')) {
    const ir = item.getBoundingClientRect();
    if (ir.bottom < 0) continue;
    if (ir.top > r.height || drawn >= 4) break;
    const by = ir.top + 31.5;
    const off = Math.abs(by - dy);
    if (off > reach) continue;
    const bx = rtl ? ir.right - 11.5 : ir.left + 11.5;
    ctx.globalAlpha = 0.75 * Math.sqrt(1 - off / reach);
    ctx.beginPath();
    ctx.moveTo(dx, dy);
    ctx.lineTo(bx, by);
    ctx.stroke();
    drawn++;
  }
}

// ── The loop ──────────────────────────────────────────────────────────────────────────────────────────────────────

function draw(e: Entry): void {
  if (e.kind === 'gate') drawGate(e);
  else if (e.kind === 'sky') drawSky(e);
  else drawDust(e);
}

function adapt(now: number): void {
  const gap = now - last;
  last = now;
  // Only back-to-back frames say anything about the frame rate; a pause in scrolling does not.
  if (gap <= 0 || gap > 100) return;
  gaps.push(gap);
  if (gaps.length < 20) return;
  const slow = gaps.filter((g) => g > 20).length;
  gaps.length = 0;
  if (slow >= 2 && quality > 0.5) quality = Math.max(0.5, quality * 0.75);
}

function tick(now: number): void {
  frame = 0;
  adapt(now);
  for (const e of visible) draw(e);
  if (now < until && visible.size > 0) frame = requestAnimationFrame(tick);
  else last = 0;
}

function schedule(): void {
  if (visible.size === 0) return;
  until = performance.now() + LINGER;
  if (!frame) frame = requestAnimationFrame(tick);
}

function readInks(e: Entry): void {
  e.ink = getComputedStyle(e.canvas).color;
  e.lit = e.canvas.parentElement ? getComputedStyle(e.canvas.parentElement).color : e.ink;
}

function start(): void {
  io = new IntersectionObserver((records) => {
    for (const rec of records) {
      const e = entries.get(rec.target as HTMLCanvasElement);
      if (!e) continue;
      if (rec.isIntersecting) visible.add(e);
      else visible.delete(e);
    }
    schedule();
  });
  ro = new ResizeObserver((records) => {
    for (const rec of records) {
      const e = entries.get(rec.target as HTMLCanvasElement);
      if (e) e.hubs = [];
    }
    schedule();
  });
  // A theme, an edition or the flyover switch changes the root's attributes: re-read the inks and redraw.
  mo = new MutationObserver(() => {
    for (const e of entries.values()) readInks(e);
    for (const e of visible) draw(e);
  });
  mo.observe(document.documentElement, { attributes: true });
  addEventListener('scroll', schedule, { passive: true });
  addEventListener('resize', schedule, { passive: true });
}

function stop(): void {
  io?.disconnect();
  ro?.disconnect();
  mo?.disconnect();
  io = ro = mo = undefined;
  removeEventListener('scroll', schedule);
  removeEventListener('resize', schedule);
  if (frame) cancelAnimationFrame(frame);
  frame = 0;
}

/** Explore lights a hub's burst while its cluster or its index row is pointed at or focused, as the CSS lights its lines. */
function follow(e: Entry): () => void {
  const root = e.canvas.closest('.xi');
  if (!root) return () => {};
  const pick = (el: EventTarget | null) => {
    const id =
      el instanceof Element
        ? (el.closest<HTMLElement>('a')?.closest<HTMLElement>('[data-hub]')?.dataset.hub ?? null)
        : null;
    if (id === e.active) return;
    e.active = id;
    draw(e);
  };
  const over = (ev: Event) => pick(ev.target);
  const out = (ev: Event) => pick((ev as PointerEvent | FocusEvent).relatedTarget);
  root.addEventListener('pointerover', over);
  root.addEventListener('pointerout', out);
  root.addEventListener('focusin', over);
  root.addEventListener('focusout', out);
  return () => {
    root.removeEventListener('pointerover', over);
    root.removeEventListener('pointerout', out);
    root.removeEventListener('focusin', over);
    root.removeEventListener('focusout', out);
  };
}

export function register(canvas: HTMLCanvasElement, kind: Kind): () => void {
  const ctx = canvas.getContext('2d');
  if (!ctx || entries.has(canvas)) return () => {};
  if (entries.size === 0) start();
  const e: Entry = {
    canvas,
    ctx,
    kind,
    ink: '',
    lit: '',
    flip: gates++ % 2 ? -1 : 1,
    hubs: [],
    active: null,
    cleanup: () => {},
  };
  readInks(e);
  if (kind === 'dust') e.cleanup = follow(e);
  entries.set(canvas, e);
  io?.observe(canvas);
  ro?.observe(canvas);
  // The page can drop its own fallback (Explore's SVG dust) once a canvas is drawing.
  canvas.parentElement?.setAttribute('data-fly-canvas-live', '');
  return () => {
    e.cleanup();
    io?.unobserve(canvas);
    ro?.unobserve(canvas);
    visible.delete(e);
    entries.delete(canvas);
    canvas.parentElement?.removeAttribute('data-fly-canvas-live');
    if (entries.size === 0) stop();
  };
}
