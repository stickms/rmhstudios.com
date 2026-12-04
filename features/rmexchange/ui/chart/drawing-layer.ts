/**
 * Draws the chart's drawings: a lightweight-charts series primitive on the candle series, so it repaints with the
 * chart (zoom, pan, live bars) and never runs a frame loop of its own. Anchors are (time, price); each paint maps
 * them through the loaded bars ({@link timeToLogical}) and the series' price scale.
 */
import type {
  IChartApi,
  IPrimitivePaneRenderer,
  IPrimitivePaneView,
  ISeriesApi,
  ISeriesPrimitive,
  Logical,
  SeriesAttachedParameter,
  SeriesType,
  Time,
} from 'lightweight-charts';
import type { Candle } from '@features/rmexchange/engine/types';
import {
  FIB_LEVELS,
  fibPrice,
  logicalToTime,
  textBox,
  timeToLogical,
  type Anchor,
  type Drawing,
  type Projected,
  type Pt,
  type ToolKind,
} from './drawings';

/** fancy-canvas's render target, taken from the renderer's signature (fancy-canvas is not a direct dependency). */
type RenderTarget = Parameters<IPrimitivePaneRenderer['draw']>[0];

export interface LayerColors {
  ink: string;
  muted: string;
  accent: string;
  bg: string;
  font: string;
}

const HANDLE_R = 5;

export class DrawingLayer implements ISeriesPrimitive<Time> {
  drawings: Drawing[] = [];
  selected: string | null = null;
  /** A drawing being placed: its kind, the anchors so far, and the pointer (mouse only) for the preview. */
  pending: { kind: ToolKind; points: Anchor[]; hover: Anchor | null } | null = null;
  visible = true;
  colors: LayerColors = { ink: '#111', muted: '#666', accent: '#2563eb', bg: '#fff', font: 'sans-serif' };
  candles: readonly Candle[] = [];
  private times: number[] = [];
  private stepMs = 60_000;
  private chart: IChartApi | null = null;
  private series: ISeriesApi<SeriesType> | null = null;
  private requestUpdate: (() => void) | null = null;
  private readonly view: IPrimitivePaneView = { renderer: () => this.renderer };
  private readonly renderer: IPrimitivePaneRenderer = { draw: (target) => this.draw(target) };

  attached(p: SeriesAttachedParameter<Time>) {
    this.chart = p.chart;
    this.series = p.series;
    this.requestUpdate = p.requestUpdate;
  }

  detached() {
    this.chart = this.series = this.requestUpdate = null;
  }

  paneViews() {
    return [this.view];
  }

  /** Asks the chart to repaint (it coalesces requests into its next frame). */
  update() {
    this.requestUpdate?.();
  }

  setBars(candles: readonly Candle[], stepMs: number) {
    this.candles = candles;
    if (this.times.length !== candles.length || this.times[0] !== candles[0]?.t || this.stepMs !== stepMs) {
      this.times = candles.map((c) => c.t);
    } else if (candles.length) {
      this.times[candles.length - 1] = candles[candles.length - 1].t;
    }
    this.stepMs = stepMs;
    this.update();
  }

  logical(t: number): number {
    return timeToLogical(this.times, t, this.stepMs);
  }

  timeAt(logical: number): number {
    return logicalToTime(this.times, logical, this.stepMs);
  }

  /** Screen point (CSS px in the main pane) of an anchor, or null with no bars / off the price scale. */
  toPoint(a: Anchor): Pt | null {
    if (!this.chart || !this.series) return null;
    const l = this.logical(a.t);
    if (!Number.isFinite(l)) return null;
    const x = this.chart.timeScale().logicalToCoordinate(l as Logical);
    const y = this.series.priceToCoordinate(a.p);
    return x === null || y === null ? null : { x, y };
  }

  /** The (logical, price) under a screen point. */
  fromPoint(x: number, y: number): { logical: number; p: number } | null {
    if (!this.chart || !this.series || this.times.length === 0) return null;
    const l = this.chart.timeScale().coordinateToLogical(x);
    const p = this.series.coordinateToPrice(y);
    return l === null || p === null ? null : { logical: l, p };
  }

  project(d: Drawing): Projected | null {
    const pts = d.points.map((a) => this.toPoint(a));
    if (pts.some((q) => q === null)) return null;
    const out: Projected = { drawing: d, pts: pts as Pt[] };
    if (d.kind === 'fib') {
      out.levels = FIB_LEVELS.map((lv) => this.series?.priceToCoordinate(fibPrice(d, lv)) ?? NaN);
    }
    return out;
  }

  projected(): Projected[] {
    return this.drawings.map((d) => this.project(d)).filter((p): p is Projected => p !== null);
  }

  private draw(target: RenderTarget) {
    if (!this.visible) return;
    target.useMediaCoordinateSpace(({ context: ctx, mediaSize }) => {
      ctx.save();
      ctx.lineWidth = 1.5;
      ctx.font = `12px ${this.colors.font}`;
      for (const pr of this.projected()) this.shape(ctx, pr, mediaSize.width, pr.drawing.id === this.selected);
      const pend = this.pending;
      if (pend) {
        const pts = [...pend.points, ...(pend.hover ? [pend.hover] : [])];
        if (pts.length === 2 || (pts.length === 1 && pend.kind === 'hline')) {
          const pr = this.project({ id: '', kind: pend.kind, points: pts, text: '' });
          if (pr) this.shape(ctx, pr, mediaSize.width, false);
        }
        for (const a of pend.points) {
          const q = this.toPoint(a);
          if (q) this.handle(ctx, q);
        }
      }
      ctx.restore();
    });
  }

  private shape(ctx: CanvasRenderingContext2D, pr: Projected, width: number, selected: boolean) {
    const { drawing: d, pts } = pr;
    const [a, b] = pts;
    const c = this.colors;
    ctx.strokeStyle = selected ? c.accent : c.ink;
    ctx.fillStyle = selected ? c.accent : c.ink;
    ctx.beginPath();
    switch (d.kind) {
      case 'trend':
        ctx.moveTo(a.x, a.y);
        ctx.lineTo(b.x, b.y);
        ctx.stroke();
        break;
      case 'ray': {
        ctx.moveTo(a.x, a.y);
        const dx = b.x - a.x;
        const dy = b.y - a.y;
        // Extend past the right (or left) edge along the direction a -> b.
        const k = dx === 0 ? 1e4 : Math.max(1, (dx > 0 ? width - a.x : -a.x) / dx);
        ctx.lineTo(a.x + dx * k, a.y + dy * k);
        ctx.stroke();
        break;
      }
      case 'hline':
        ctx.moveTo(0, a.y);
        ctx.lineTo(width, a.y);
        ctx.stroke();
        ctx.fillText(d.points[0].p.toFixed(2), 4, a.y - 4);
        break;
      case 'rect':
        ctx.rect(Math.min(a.x, b.x), Math.min(a.y, b.y), Math.abs(b.x - a.x), Math.abs(b.y - a.y));
        ctx.stroke();
        ctx.globalAlpha = 0.08;
        ctx.fill();
        ctx.globalAlpha = 1;
        break;
      case 'fib': {
        const [x0, x1] = [Math.min(a.x, b.x), Math.max(a.x, b.x)];
        FIB_LEVELS.forEach((lv, i) => {
          const y = pr.levels?.[i];
          if (y === undefined || !Number.isFinite(y)) return;
          ctx.globalAlpha = lv === 0 || lv === 1 ? 1 : 0.7;
          ctx.beginPath();
          ctx.moveTo(x0, y);
          ctx.lineTo(x1, y);
          ctx.stroke();
          ctx.fillText(`${lv} (${fibPrice(d, lv).toFixed(2)})`, x0 + 4, y - 3);
        });
        ctx.globalAlpha = 1;
        break;
      }
      case 'text': {
        const r = textBox(a, d.text ?? '');
        if (selected) ctx.strokeRect(r.x, r.y, r.w, r.h);
        ctx.fillText(d.text || '…', r.x + 4, r.y + 14);
        break;
      }
    }
    if (selected) for (const q of pts) this.handle(ctx, q);
  }

  private handle(ctx: CanvasRenderingContext2D, q: Pt) {
    ctx.save();
    ctx.beginPath();
    ctx.arc(q.x, q.y, HANDLE_R, 0, Math.PI * 2);
    ctx.fillStyle = this.colors.bg;
    ctx.fill();
    ctx.strokeStyle = this.colors.accent;
    ctx.lineWidth = 2;
    ctx.stroke();
    ctx.restore();
  }
}
