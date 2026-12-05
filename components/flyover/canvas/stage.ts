/**
 * The flyover's canvas stage (docs/flyover.md "Canvas"). It draws the flyover's 3D decoration: the constellations a
 * gate flies through, and the starbursts on Explore's map, which turn in depth. Text is never drawn here: posts, titles
 * and labels stay HTML, and the stylesheet still tilts them.
 *
 * Every frame is scroll-linked (R5: nothing moves at rest). One passive scroll listener schedules at most one
 * animation frame, and that frame redraws only the canvases an IntersectionObserver reports on screen. Each frame reads
 * the canvas's rect and writes nothing to the DOM, so it causes no layout. Each backing store is clamped to a DPR of 2
 * and reallocated only when its box changes size. Inks come from CSS (`color` on the canvas and its parent), so Day,
 * Night and every theme draw in their own ink. They are re-read when the root's attributes change.
 */
import { clamp, clamp01 } from '@/lib/core/math';
import { mulberry32 } from '@/lib/core/rng';

type Kind = 'gate' | 'dust';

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

// ── The loop ──────────────────────────────────────────────────────────────────────────────────────────────────────

function draw(e: Entry): void {
  if (e.kind === 'gate') drawGate(e);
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
