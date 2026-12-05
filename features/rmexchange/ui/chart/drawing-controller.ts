/**
 * Pointer handling for drawings, on the chart's container in the capture phase (before lightweight-charts sees the
 * event), so grabbing a drawing never also pans the chart.
 *
 * - A drawing tool places anchors by click or tap: a two-point tool takes two (tap-tap on a phone, where there is no
 *   hover; a mouse also gets a live preview of the second point). Then the tool returns to select.
 * - Select: press on a drawing to select it and drag it; press on a selected drawing's handle to move that anchor.
 *   Pressing empty chart deselects and pans as usual.
 * - Magnet: new and dragged anchors snap to the nearest bar's open time and OHLC price.
 */
import type { IChartApi } from 'lightweight-charts';
import type { DrawingLayer } from './drawing-layer';
import { POINTS, TEXT_MAX, hitTest, newId, snap, type Anchor, type Drawing, type Tool } from './drawings';

/** Mouse and pen tolerance; a finger gets the 44px target (22px radius). */
const TOL_FINE = 7;
const TOL_TOUCH = 22;
/** A press that moves less than this is a click/tap, not a pan. */
const TAP_SLOP = 6;

export interface DrawingState {
  tool: Tool;
  magnet: boolean;
  selected: Drawing | null;
  count: number;
  /** Anchors placed so far for the active tool. */
  placed: number;
}

interface Grab {
  id: string;
  handle: number | null;
  pointer: number;
  start: { logical: number; p: number };
  original: Anchor[];
  moved: boolean;
}

export class DrawingController {
  tool: Tool = 'select';
  magnet = false;
  private grab: Grab | null = null;
  private down: { x: number; y: number; id: number } | null = null;
  private enabled = true;

  constructor(
    private readonly el: HTMLElement,
    private readonly chart: IChartApi,
    private readonly layer: DrawingLayer,
    private readonly onChange: (s: DrawingState) => void,
    private readonly onSave: (drawings: Drawing[]) => void,
  ) {
    el.addEventListener('pointerdown', this.onDown, true);
    el.addEventListener('pointermove', this.onMove, true);
    el.addEventListener('pointerup', this.onUp, true);
    el.addEventListener('pointercancel', this.onCancel, true);
    // lightweight-charts reads mouse/touch events of the same press: keep them from it while a drawing is held.
    for (const type of ['mousedown', 'mousemove', 'touchstart', 'touchmove'] as const) el.addEventListener(type, this.swallow, true);
  }

  destroy() {
    const el = this.el;
    el.removeEventListener('pointerdown', this.onDown, true);
    el.removeEventListener('pointermove', this.onMove, true);
    el.removeEventListener('pointerup', this.onUp, true);
    el.removeEventListener('pointercancel', this.onCancel, true);
    for (const type of ['mousedown', 'mousemove', 'touchstart', 'touchmove'] as const) el.removeEventListener(type, this.swallow, true);
  }

  state(): DrawingState {
    const l = this.layer;
    return {
      tool: this.tool,
      magnet: this.magnet,
      selected: l.drawings.find((d) => d.id === l.selected) ?? null,
      count: l.drawings.length,
      placed: l.pending?.points.length ?? 0,
    };
  }

  /** Drawings are off in tick mode (its axis is trade numbers, not time). */
  setEnabled(on: boolean) {
    this.enabled = on;
    this.layer.visible = on;
    if (!on) this.setTool('select');
    this.layer.update();
  }

  setDrawings(drawings: Drawing[]) {
    this.layer.drawings = drawings;
    this.layer.selected = null;
    this.layer.pending = null;
    this.layer.update();
    this.emit();
  }

  setTool(tool: Tool) {
    this.tool = tool;
    this.layer.pending = tool === 'select' ? null : { kind: tool, points: [], hover: null };
    if (tool !== 'select') this.layer.selected = null;
    this.layer.update();
    this.emit();
  }

  setMagnet(on: boolean) {
    this.magnet = on;
    this.emit();
  }

  deleteSelected() {
    const l = this.layer;
    if (!l.selected) return;
    l.drawings = l.drawings.filter((d) => d.id !== l.selected);
    l.selected = null;
    this.commit();
  }

  clearAll() {
    this.layer.drawings = [];
    this.layer.selected = null;
    this.commit();
  }

  setText(id: string, text: string) {
    const d = this.layer.drawings.find((x) => x.id === id);
    if (!d || d.kind !== 'text') return;
    d.text = text.slice(0, TEXT_MAX);
    this.commit();
  }

  /** Places an anchor at a screen point, as a click or tap with a drawing tool does. */
  place(x: number, y: number) {
    const l = this.layer;
    const pend = l.pending;
    const a = this.anchorAt(x, y, true);
    if (!pend || !a) return;
    pend.points.push(a);
    pend.hover = null;
    if (pend.points.length === POINTS[pend.kind]) {
      const d: Drawing = { id: newId(), kind: pend.kind, points: pend.points };
      if (d.kind === 'text') d.text = '';
      l.drawings = [...l.drawings, d];
      l.selected = d.id;
      l.pending = null;
      this.tool = 'select';
      this.commit();
      return;
    }
    l.update();
    this.emit();
  }

  private commit() {
    this.layer.update();
    this.onSave(this.layer.drawings);
    this.emit();
  }

  private emit() {
    this.onChange(this.state());
  }

  private local(e: PointerEvent) {
    const r = this.el.getBoundingClientRect();
    return { x: e.clientX - r.left, y: e.clientY - r.top };
  }

  /** Inside the main pane's plot area (not a price or time axis, not an indicator pane). */
  private inPlot(x: number, y: number) {
    const pane = this.chart.panes()[0];
    return x >= 0 && y >= 0 && x <= this.chart.timeScale().width() && (!pane || y <= pane.getHeight());
  }

  private anchorAt(x: number, y: number, magnet: boolean): Anchor | null {
    const at = this.layer.fromPoint(x, y);
    if (!at) return null;
    if (magnet && this.magnet) {
      const s = snap(this.layer.candles, at.logical, at.p);
      if (s) return s;
    }
    return { t: this.layer.timeAt(at.logical), p: at.p };
  }

  private setPanZoom(on: boolean) {
    this.chart.applyOptions({ handleScroll: on, handleScale: on });
  }

  private readonly swallow = (e: Event) => {
    if (this.grab) e.stopPropagation();
  };

  private readonly onDown = (e: PointerEvent) => {
    if (!this.enabled || e.button > 0) return;
    const { x, y } = this.local(e);
    if (!this.inPlot(x, y)) return;
    this.down = { x, y, id: e.pointerId };
    if (this.tool !== 'select') return;
    const l = this.layer;
    const hit = hitTest(l.projected(), { x, y }, e.pointerType === 'touch' ? TOL_TOUCH : TOL_FINE, l.selected);
    if (!hit) {
      if (l.selected) {
        l.selected = null;
        l.update();
        this.emit();
      }
      return;
    }
    const d = l.drawings.find((q) => q.id === hit.id);
    const start = l.fromPoint(x, y);
    if (!d || !start) return;
    l.selected = d.id;
    this.grab = { id: d.id, handle: hit.handle, pointer: e.pointerId, start, original: d.points.map((a) => ({ ...a })), moved: false };
    this.setPanZoom(false);
    this.el.setPointerCapture?.(e.pointerId);
    e.stopPropagation();
    e.preventDefault();
    l.update();
    this.emit();
  };

  private readonly onMove = (e: PointerEvent) => {
    const l = this.layer;
    const g = this.grab;
    const { x, y } = this.local(e);
    if (g && e.pointerId === g.pointer) {
      e.stopPropagation();
      const d = l.drawings.find((q) => q.id === g.id);
      if (!d) return;
      if (g.handle !== null) {
        const a = this.anchorAt(x, y, true);
        if (a) d.points[g.handle] = a;
      } else {
        const at = l.fromPoint(x, y);
        if (!at) return;
        const dl = at.logical - g.start.logical;
        const dp = at.p - g.start.p;
        d.points = g.original.map((a) => ({ t: l.timeAt(l.logical(a.t) + dl), p: a.p + dp }));
      }
      g.moved = true;
      l.update();
      return;
    }
    // Mouse preview of the next anchor while placing.
    if (l.pending && e.pointerType === 'mouse' && this.inPlot(x, y)) {
      l.pending.hover = this.anchorAt(x, y, true);
      l.update();
    }
  };

  private readonly onUp = (e: PointerEvent) => {
    const g = this.grab;
    if (g && e.pointerId === g.pointer) {
      e.stopPropagation();
      this.grab = null;
      this.setPanZoom(true);
      if (g.moved) this.commit();
      return;
    }
    const down = this.down;
    this.down = null;
    if (!this.enabled || this.tool === 'select' || !down || down.id !== e.pointerId) return;
    const { x, y } = this.local(e);
    if (Math.hypot(x - down.x, y - down.y) > TAP_SLOP) return; // a pan, not a placement
    this.place(x, y);
  };

  private readonly onCancel = (e: PointerEvent) => {
    const g = this.grab;
    this.down = null;
    if (!g || e.pointerId !== g.pointer) return;
    // The press was taken away (a system gesture): put the drawing back.
    const d = this.layer.drawings.find((q) => q.id === g.id);
    if (d) d.points = g.original;
    this.grab = null;
    this.setPanZoom(true);
    this.layer.update();
  };
}
