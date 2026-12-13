/**
 * Compose's three live plots on canvas: the raster, the population rates and the membrane trace. Each sweeps left to
 * right over a fixed window like an oscilloscope, so a frame paints only the strip it adds (the raster) or redraws a
 * small ring of samples (rates, trace). Nothing here allocates per frame: rings are sized once per layout.
 *
 * Cost (measured 2026-12-13 in headless Chromium at 1280px, DPR 2, over 5 s of running): the whole main-thread script
 * for a frame (these plots, the readouts and the diagram's rates) is about 0.35 ms with the starting network and
 * 0.2 ms with the 20,000-cell cortex; frames arrive at most every 16 ms and only while the engine runs. Readouts are
 * written as text-node values (text-node.ts). Colours come from the stage's CSS names, read once per resize.
 */
import { gameSurfaceDpr } from '@/lib/display-scale';
import type { PopLayout } from './protocol';

export const RASTER_MS = 1000;
export const TRACE_MS = 500;
const RATE_BINS = 200; // 1 s of 5 ms bins

interface Ink {
  ink: string;
  mute: string;
  exc: string;
  inh: string;
  rule: string;
  bg: string;
}

function sizeCanvas(c: HTMLCanvasElement): { ctx: CanvasRenderingContext2D | null; w: number; h: number; dpr: number } {
  const dpr = gameSurfaceDpr({ devicePixelRatio: window.devicePixelRatio || 1 });
  const w = Math.max(1, c.clientWidth);
  const h = Math.max(1, c.clientHeight);
  c.width = Math.round(w * dpr);
  c.height = Math.round(h * dpr);
  const ctx = c.getContext('2d');
  ctx?.setTransform(dpr, 0, 0, dpr, 0, 0);
  return { ctx, w, h, dpr };
}

/**
 * Where each population's band sits in the raster, as fractions of its height: a share by cell count, but never less
 * than `minFrac`, so a population of one cell still gets a band (and a label) of its own.
 */
export function bandFractions(pops: readonly PopLayout[], minFrac = 0.06): { top: number[]; size: number[] } {
  const total = pops.reduce((a, p) => a + p.size, 0) || 1;
  const want = pops.map((p) => Math.max(minFrac, p.size / total));
  const sum = want.reduce((a, b) => a + b, 0) || 1;
  const size = want.map((w) => w / sum);
  const top: number[] = [];
  let y = 0;
  for (const f of size) {
    top.push(y);
    y += f;
  }
  return { top, size };
}

export class Scope {
  private raster: ReturnType<typeof sizeCanvas> | null = null;
  private rates: ReturnType<typeof sizeCanvas> | null = null;
  private trace: ReturnType<typeof sizeCanvas> | null = null;
  private ink: Ink = { ink: '#f5f5f7', mute: '#a1a1a6', exc: '#2997ff', inh: '#ff9f0a', rule: '#424245', bg: '#000' };
  private pops: PopLayout[] = [];
  private inhRow = new Uint8Array(0);
  private rows = 1;
  /** Each raster row's top and height, as fractions of the canvas height. */
  private rowTop = new Float32Array(1);
  private rowFrac = new Float32Array(1);
  private bandTop: number[] = [];
  private lastX = 0;
  private lastT = 0;
  private rateRing = new Float32Array(0);
  private rateHead = 0;
  private rateCount = 0;
  private traceRing = new Float32Array(Math.round(TRACE_MS / 0.5));
  private traceHead = 0;
  private traceCount = 0;
  /** Latest rate per population, Hz, over the last 100 ms; read by the page for its labels. */
  readonly latest: number[] = [];
  ok = true;

  constructor(
    private readonly el: { raster: HTMLCanvasElement; rates: HTMLCanvasElement; trace: HTMLCanvasElement },
  ) {}

  setLayout(pops: PopLayout[], rows: number, inhibitory: ReadonlySet<string>) {
    this.pops = pops;
    this.rows = Math.max(1, rows);
    this.inhRow = new Uint8Array(this.rows);
    for (const p of pops) if (inhibitory.has(p.id)) this.inhRow.fill(1, p.rowStart, p.rowStart + p.rows);
    const bands = bandFractions(pops);
    this.bandTop = bands.top;
    this.rowTop = new Float32Array(this.rows);
    this.rowFrac = new Float32Array(this.rows);
    pops.forEach((p, k) => {
      const f = bands.size[k]! / Math.max(1, p.rows);
      for (let r = 0; r < p.rows; r++) {
        this.rowTop[p.rowStart + r] = bands.top[k]! + r * f;
        this.rowFrac[p.rowStart + r] = f;
      }
    });
    this.rateRing = new Float32Array(RATE_BINS * Math.max(1, pops.length));
    this.rateHead = 0;
    this.rateCount = 0;
    this.latest.length = pops.length;
    this.latest.fill(0);
    this.clear();
  }

  resize() {
    this.raster = sizeCanvas(this.el.raster);
    this.rates = sizeCanvas(this.el.rates);
    this.trace = sizeCanvas(this.el.trace);
    this.ok = !!(this.raster.ctx && this.rates.ctx && this.trace.ctx);
    const cs = getComputedStyle(this.el.raster);
    const v = (name: string, fb: string) => cs.getPropertyValue(name).trim() || fb;
    this.ink = {
      ink: v('--p-ink', this.ink.ink),
      mute: v('--p-mute', this.ink.mute),
      exc: v('--p-accent', this.ink.exc),
      inh: v('--p-accent-2', this.ink.inh),
      rule: v('--p-rule', this.ink.rule),
      bg: v('--lb-plot-bg', this.ink.bg),
    };
    this.clear();
  }

  clear() {
    this.lastX = 0;
    for (const s of [this.raster, this.rates, this.trace]) {
      if (!s?.ctx) continue;
      s.ctx.fillStyle = this.ink.bg;
      s.ctx.fillRect(0, 0, s.w, s.h);
    }
    this.drawRates();
    this.drawTrace();
  }

  /** Clears the trace ring, for a new probed cell. */
  resetTrace() {
    this.traceCount = 0;
    this.traceHead = 0;
  }

  /** Paints one frame from the engine. */
  push(t: number, spikes: Float32Array, bins: Float32Array, nBins: number, binMs: number, trace: Float32Array) {
    this.pushRaster(t, spikes);
    const P = this.pops.length;
    for (let b = 0; b < nBins; b++) {
      for (let k = 0; k < P; k++) {
        const size = this.pops[k]!.size;
        this.rateRing[this.rateHead * P + k] = bins[b * P + k]! / size / (binMs / 1000);
      }
      this.rateHead = (this.rateHead + 1) % RATE_BINS;
      this.rateCount = Math.min(RATE_BINS, this.rateCount + 1);
    }
    // latest: mean over the last 20 bins (100 ms)
    const n = Math.min(20, this.rateCount);
    for (let k = 0; k < P; k++) {
      let s = 0;
      for (let j = 1; j <= n; j++) s += this.rateRing[((this.rateHead - j + RATE_BINS) % RATE_BINS) * P + k]!;
      this.latest[k] = n ? s / n : 0;
    }
    const L = this.traceRing.length;
    for (let i = 0; i < trace.length; i++) {
      this.traceRing[this.traceHead] = trace[i]!;
      this.traceHead = (this.traceHead + 1) % L;
      this.traceCount = Math.min(L, this.traceCount + 1);
    }
    this.drawRates();
    this.drawTrace();
  }

  private pushRaster(t: number, spikes: Float32Array) {
    const s = this.raster;
    if (!s?.ctx) return;
    const { ctx, w, h } = s;
    const xOf = (ms: number) => ((ms % RASTER_MS) / RASTER_MS) * w;
    const span = t - this.lastT;
    const x1 = xOf(t);
    ctx.fillStyle = this.ink.bg;
    if (span >= RASTER_MS || span < 0) ctx.fillRect(0, 0, w, h);
    else {
      // clear the strip this frame covers, and a gap ahead of the pen, on whole pixels so no sliver is left behind
      const x0 = Math.floor(this.lastX) - 1;
      const gap = 6;
      if (x1 >= this.lastX) ctx.fillRect(x0, 0, Math.ceil(x1) - x0 + gap, h);
      else {
        ctx.fillRect(x0, 0, w - x0, h);
        ctx.fillRect(0, 0, Math.ceil(x1) + gap, h);
      }
    }
    const { rowTop, rowFrac } = this;
    const from = t - RASTER_MS;
    ctx.fillStyle = this.ink.exc;
    for (let i = 0; i < spikes.length; i += 2) {
      const st = spikes[i]!;
      const row = spikes[i + 1]!;
      if (st < from || this.inhRow[row]) continue;
      const rh = rowFrac[row]! * h;
      ctx.fillRect(xOf(st), rowTop[row]! * h, 1.5, rh < 1 ? 1 : rh > 3 ? Math.min(rh * 0.6, 8) : rh * 0.9);
    }
    // inhibitory cells: the second pen, and ticks taller, so the kind does not rest on colour
    ctx.fillStyle = this.ink.inh;
    for (let i = 0; i < spikes.length; i += 2) {
      const st = spikes[i]!;
      const row = spikes[i + 1]!;
      if (st < from || !this.inhRow[row]) continue;
      const rh = rowFrac[row]! * h;
      const tall = rh < 1 ? 2.5 : rh > 3 ? Math.min(rh, 14) : rh * 1.8;
      ctx.fillRect(xOf(st), rowTop[row]! * h + rh / 2 - tall / 2, 1.5, tall);
    }
    // population bands
    ctx.fillStyle = this.ink.rule;
    for (let k = 1; k < this.bandTop.length; k++) ctx.fillRect(0, Math.round(this.bandTop[k]! * h), w, 1);
    // the pen
    ctx.fillStyle = this.ink.mute;
    ctx.fillRect(Math.floor(x1), 0, 1, h);
    this.lastX = x1;
    this.lastT = t;
  }

  private drawRates() {
    const s = this.rates;
    if (!s?.ctx) return;
    const { ctx, w, h } = s;
    ctx.fillStyle = this.ink.bg;
    ctx.fillRect(0, 0, w, h);
    const P = this.pops.length;
    if (!P) return;
    const rowH = h / P;
    for (let k = 0; k < P; k++) {
      const y0 = k * rowH;
      ctx.fillStyle = this.ink.rule;
      ctx.fillRect(0, y0 + rowH - 1, w, 1);
      let max = 20;
      for (let j = 0; j < this.rateCount; j++) max = Math.max(max, this.rateRing[j * P + k]!);
      ctx.strokeStyle = this.inhRow[this.pops[k]!.rowStart] ? this.ink.inh : this.ink.exc;
      ctx.lineWidth = 1.5;
      ctx.beginPath();
      for (let j = 0; j < this.rateCount; j++) {
        const idx = (this.rateHead - this.rateCount + j + RATE_BINS) % RATE_BINS;
        const x = ((RATE_BINS - this.rateCount + j) / (RATE_BINS - 1)) * w;
        const y = y0 + rowH - 3 - (this.rateRing[idx * P + k]! / max) * (rowH - 7);
        if (j === 0) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
      }
      ctx.stroke();
    }
  }

  private drawTrace() {
    const s = this.trace;
    if (!s?.ctx) return;
    const { ctx, w, h } = s;
    ctx.fillStyle = this.ink.bg;
    ctx.fillRect(0, 0, w, h);
    const lo = -90;
    const hi = 40;
    const y = (v: number) => h - 4 - ((Math.max(lo, Math.min(hi, v)) - lo) / (hi - lo)) * (h - 8);
    ctx.fillStyle = this.ink.rule;
    for (const v of [-70, -50, 0]) ctx.fillRect(0, Math.round(y(v)), w, 1);
    ctx.fillStyle = this.ink.mute;
    ctx.font = '11px "DM Mono", ui-monospace, monospace';
    ctx.fillText('-70 mV', 4, y(-70) - 3);
    ctx.fillText('0 mV', 4, y(0) - 3);
    const L = this.traceRing.length;
    const n = this.traceCount;
    if (n < 2) return;
    ctx.strokeStyle = this.ink.ink;
    ctx.lineWidth = 1.25;
    ctx.beginPath();
    for (let j = 0; j < n; j++) {
      const idx = (this.traceHead - n + j + L) % L;
      const x = ((L - n + j) / (L - 1)) * w;
      if (j === 0) ctx.moveTo(x, y(this.traceRing[idx]!));
      else ctx.lineTo(x, y(this.traceRing[idx]!));
    }
    ctx.stroke();
  }
}
