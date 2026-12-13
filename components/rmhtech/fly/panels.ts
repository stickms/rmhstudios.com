/**
 * The three instrument panels beside the arena, each a 2D canvas redrawn when a brain frame arrives (about 15 times a
 * second, never on a frame loop of its own): the spike raster, one rate trace per descending-neuron group, and the
 * brain seen from the front with each spike lit where its neuron sits. Buffers are allocated once; the pixel ratio is
 * held to `gameSurfaceDpr()`. Labels and values are HTML beside the canvases, so every word is translated and read.
 */
import { gameSurfaceDpr } from '@/lib/display-scale';

export interface Inks {
  ink: string;
  mute: string;
  accent: string;
  accent2: string;
  rule: string;
}

export function readInks(el: Element): Inks {
  const cs = getComputedStyle(el);
  const v = (name: string, fallback: string) => cs.getPropertyValue(name).trim() || fallback;
  return {
    ink: v('--ai-on-screen', '#f5f5f7'),
    mute: v('--ai-muted', '#a1a1a6'),
    accent: v('--ai-phosphor', '#2997ff'),
    accent2: v('--ai-peri', '#ff9f0a'),
    rule: v('--ai-hairline-s', '#424245'),
  };
}

function fit(canvas: HTMLCanvasElement): { w: number; h: number; dpr: number } {
  const rect = canvas.getBoundingClientRect();
  const dpr = gameSurfaceDpr(window);
  const w = Math.max(1, Math.round(rect.width * dpr));
  const h = Math.max(1, Math.round(rect.height * dpr));
  if (canvas.width !== w || canvas.height !== h) {
    canvas.width = w;
    canvas.height = h;
  }
  return { w, h, dpr };
}

/* ── raster ─────────────────────────────────────────────────────────────── */

const RASTER_CAP = 80000;

export class RasterPanel {
  private readonly t = new Float32Array(RASTER_CAP);
  private readonly row = new Uint8Array(RASTER_CAP);
  private head = 0;
  private size = 0;
  constructor(
    private readonly canvas: HTMLCanvasElement,
    private readonly rows: number,
    private readonly fixed: number,
    private inks: Inks,
    private readonly windowMs = 1000,
  ) {}

  setInks(inks: Inks): void {
    this.inks = inks;
  }

  clear(): void {
    this.head = 0;
    this.size = 0;
  }

  /** Add a frame's raster spikes ((row << 24) | step) starting at brain time t0 with step dt. */
  add(raster: Uint32Array, t0: number, dt: number): void {
    for (let k = 0; k < raster.length; k++) {
      const v = raster[k]!;
      this.t[this.head] = t0 + (v & 0xffffff) * dt;
      this.row[this.head] = v >>> 24;
      this.head = (this.head + 1) % RASTER_CAP;
      if (this.size < RASTER_CAP) this.size++;
    }
  }

  draw(now: number): void {
    const ctx = this.canvas.getContext('2d');
    if (!ctx) return;
    const { w, h, dpr } = fit(this.canvas);
    ctx.clearRect(0, 0, w, h);
    const rh = h / this.rows;
    const from = now - this.windowMs;
    ctx.fillStyle = this.inks.rule;
    ctx.fillRect(0, this.fixed * rh, w, Math.max(1, dpr));
    const tick = Math.max(1, Math.round(1.2 * dpr));
    const tall = Math.max(1, rh * 0.9);
    for (const pass of [0, 1]) {
      ctx.fillStyle = pass === 0 ? this.inks.accent2 : this.inks.ink;
      for (let k = 0; k < this.size; k++) {
        const i = (this.head - 1 - k + RASTER_CAP) % RASTER_CAP;
        const t = this.t[i]!;
        if (t < from) continue;
        const r = this.row[i]!;
        if ((r < this.fixed) !== (pass === 0)) continue;
        const x = ((t - from) / this.windowMs) * w;
        ctx.fillRect(x, r * rh, tick, tall);
      }
    }
  }
}

/* ── one rate trace ─────────────────────────────────────────────────────── */

const TRACE_CAP = 600;

export class TracePanel {
  private readonly t = new Float32Array(TRACE_CAP);
  private readonly v = new Float32Array(TRACE_CAP);
  private head = 0;
  private size = 0;
  constructor(
    private readonly canvas: HTMLCanvasElement,
    private inks: Inks,
    private readonly max: number,
    private readonly windowMs = 6000,
  ) {}

  setInks(inks: Inks): void {
    this.inks = inks;
  }

  clear(): void {
    this.head = 0;
    this.size = 0;
  }

  add(t: number, value: number): void {
    this.t[this.head] = t;
    this.v[this.head] = value;
    this.head = (this.head + 1) % TRACE_CAP;
    if (this.size < TRACE_CAP) this.size++;
  }

  draw(now: number): void {
    const ctx = this.canvas.getContext('2d');
    if (!ctx) return;
    const { w, h, dpr } = fit(this.canvas);
    ctx.clearRect(0, 0, w, h);
    ctx.fillStyle = this.inks.rule;
    ctx.fillRect(0, h - dpr, w, dpr);
    if (this.size < 2) return;
    const from = now - this.windowMs;
    ctx.beginPath();
    let started = false;
    for (let k = this.size - 1; k >= 0; k--) {
      const i = (this.head - 1 - k + TRACE_CAP) % TRACE_CAP;
      const t = this.t[i]!;
      if (t < from) continue;
      const x = ((t - from) / this.windowMs) * w;
      const y = h - 1.5 * dpr - Math.min(1, this.v[i]! / this.max) * (h - 4 * dpr);
      if (started) ctx.lineTo(x, y);
      else {
        ctx.moveTo(x, y);
        started = true;
      }
    }
    ctx.strokeStyle = this.inks.accent;
    ctx.lineWidth = 1.5 * dpr;
    ctx.lineJoin = 'round';
    ctx.stroke();
  }
}

/* ── the brain from the front ───────────────────────────────────────────── */

export class BrainMapPanel {
  private readonly glow: HTMLCanvasElement;
  constructor(
    private readonly base: HTMLCanvasElement,
    glow: HTMLCanvasElement,
    private readonly pos: Uint8Array,
    private inks: Inks,
  ) {
    this.glow = glow;
    this.paintBase();
  }

  setInks(inks: Inks): void {
    this.inks = inks;
    this.paintBase();
  }

  /** Every neuron as a faint point: the outline of the brain, drawn once. */
  paintBase(): void {
    const ctx = this.base.getContext('2d');
    if (!ctx) return;
    const { w, h } = fit(this.base);
    fit(this.glow);
    const counts = new Uint16Array(256 * 256);
    const n = this.pos.length / 2;
    for (let i = 0; i < n; i++) counts[this.pos[2 * i + 1]! * 256 + this.pos[2 * i]!]!++;
    const img = ctx.createImageData(256, 256);
    const [r, g, b] = rgb(this.inks.mute);
    for (let k = 0; k < counts.length; k++) {
      const c = counts[k]!;
      if (!c) continue;
      img.data[4 * k] = r;
      img.data[4 * k + 1] = g;
      img.data[4 * k + 2] = b;
      img.data[4 * k + 3] = Math.min(150, 26 + c * 6);
    }
    const tmp = document.createElement('canvas');
    tmp.width = 256;
    tmp.height = 256;
    tmp.getContext('2d')?.putImageData(img, 0, 0);
    ctx.clearRect(0, 0, w, h);
    ctx.imageSmoothingEnabled = true;
    ctx.drawImage(tmp, 0, 0, w, h);
  }

  clear(): void {
    const ctx = this.glow.getContext('2d');
    ctx?.clearRect(0, 0, this.glow.width, this.glow.height);
  }

  /** Fade what was lit, then light this frame's spikes. */
  add(dots: Uint32Array): void {
    const ctx = this.glow.getContext('2d');
    if (!ctx) return;
    const { w, h, dpr } = fit(this.glow);
    ctx.globalCompositeOperation = 'destination-out';
    ctx.fillStyle = 'rgba(0,0,0,0.28)';
    ctx.fillRect(0, 0, w, h);
    ctx.globalCompositeOperation = 'source-over';
    ctx.fillStyle = this.inks.accent;
    const s = Math.max(2, Math.round(1.8 * dpr));
    for (let k = 0; k < dots.length; k++) {
      const i = dots[k]!;
      const x = (this.pos[2 * i]! / 255) * (w - s);
      const y = (this.pos[2 * i + 1]! / 255) * (h - s);
      ctx.fillRect(x, y, s, s);
    }
  }
}

function rgb(color: string): [number, number, number] {
  const m = /^#?([0-9a-f]{6})$/i.exec(color.trim());
  if (!m) return [161, 161, 166];
  const n = parseInt(m[1]!, 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}
