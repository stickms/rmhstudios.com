/**
 * Formulas with live plots (Sprint 16, 14; REF-F28, E14): small mathematics written in the margins every `FORMULA_STEP`
 * px, alternating sides, `FORMULA_OFFSET` px out from the strip's edge, each with a 96 × 40 plot of its curve over a
 * 4 × 2 hairline grid and a readout of the parameter that is moving it (`φ 4.79`). Beside the reading row's slab sit the
 * two inspector readouts (the bend's angle there, and `exp` of the same exponent) with a plot of the bend and a mark at
 * the probed point.
 *
 * A mark is two lying planes in the margin layer: an SVG holding the formula (text, always left to right) and the
 * readout, and a canvas tile for the plot. The parameter is a function of the ambient clock and the scroll
 * (`plotClock`), so the plots move while the reader is engaged and stop with the ambient clock; a frame redraws a plot
 * only when its parameter moved and only for a mark that is on the screen, at most `MAX_FORMULAS` of them. Space is
 * asked of the margin lanes (P-7): a mark that gets none draws nothing. Ink comes from the frame's `ink`, re-read when
 * the theme changes; the formula's own type and the readout's come from `formulas.css`.
 */
import { FOLD_DEG, FOLD_DEG_PHONE, SHARPNESS, SHARPNESS_PHONE } from '../constants';
import {
  FORMULAS,
  GRID_COLS,
  GRID_ROWS,
  MAX_POINTS,
  OFFSET_PX,
  PLOT_H,
  PLOT_W,
  fillTemplate,
  formatFixed,
  inspect,
  paramAt,
  placements,
  plotClock,
  samplePlot,
  stepFor,
  type Formula,
} from '../formulas/catalogue';
import type {
  DocRect,
  DrawingFamily,
  DrawingPlane,
  FamilyContext,
  FrameContext,
  Ink,
  MarginSlot,
  Plane,
} from '../types';
import { createGuard, type MarkGuard } from './mark-guard';
import { textWidth } from './mark-text';

/** Margin priority: below the callouts (50) and the rulers (90). */
const PRIORITY = 30;
const INSPECTOR_PRIORITY = 35;
const TEXT_SIZE = 12;
const LINE_H = 15;
const TEXT_BASELINE = 12;
/** Gap between the text and the plot, between the plot and the readout, px. */
const GAP = 4;
const READ_GAP = 8;
/** The widest readout (`μ −1.23`), px. */
const READ_W = 60;
/** The mark's own padding under the plot, px. */
const FOOT = 1;
/** A mark farther than this (px) outside the screen redraws nothing. */
const SLACK = 80;

export interface MarkSize {
  /** The plane's size in document px. */
  w: number;
  h: number;
  lines: string[];
  /** A phone's mark runs down the edge band, read downward like the rulers: the layout is turned a quarter turn. */
  vertical: boolean;
  /** Local px (before the quarter turn): the text's width, the plot's top and left. */
  textW: number;
  plotTop: number;
  plotLeft: number;
}

/**
 * What a formula occupies. On a desktop: its text lines over the plot and its readout. On a phone the lane is the
 * 40 px edge band, so the same parts are set in one row (text, plot, readout) and turned to read downward.
 */
export function markSize(lines: readonly string[], readout: boolean, vertical = false): MarkSize {
  const textW = Math.ceil(lines.reduce((m, l) => Math.max(m, textWidth(l, TEXT_SIZE, true)), 0));
  if (vertical) {
    const length = textW + GAP + PLOT_W + (readout ? READ_GAP + READ_W : 0);
    return { w: PLOT_H, h: length, lines: [...lines], vertical, textW, plotTop: 0, plotLeft: textW + GAP };
  }
  const plotTop = lines.length * LINE_H + GAP;
  const w = Math.max(textW, PLOT_W + (readout ? READ_GAP + READ_W : 0));
  return { w, h: plotTop + PLOT_H + FOOT, lines: [...lines], vertical, textW, plotTop, plotLeft: 0 };
}

/** Where a mark goes in the slot it was granted: `OFFSET_PX` out from the strip on a desktop, hugging it on a phone. */
export function markRect(
  slot: DocRect,
  size: { w: number; h: number },
  strip: { left: number; right: number },
  phone: boolean,
): DocRect | null {
  if (slot.w < size.w || slot.w <= 0) return null;
  const left = slot.x + slot.w / 2 < (strip.left + strip.right) / 2;
  const dist = left ? strip.left - (slot.x + slot.w) : slot.x - strip.right;
  const gap = phone ? 0 : Math.min(Math.max(0, OFFSET_PX - dist), slot.w - size.w);
  return { x: left ? slot.x + slot.w - gap - size.w : slot.x + gap, y: slot.y, w: size.w, h: size.h };
}

/** A hairline's coordinate snapped onto whole device pixels (an odd-width line is centred on one). */
export function snap(v: number, dpr: number): number {
  const width = Math.max(1, Math.round(dpr));
  const half = width % 2 === 1 ? 0.5 : 0;
  return (Math.round(v * dpr - half) + half) / dpr;
}

/** What the plot draws on: the part of the 2D context it uses (a recording fake satisfies it in the tests). */
export interface PlotContext {
  clearRect(x: number, y: number, w: number, h: number): void;
  beginPath(): void;
  moveTo(x: number, y: number): void;
  lineTo(x: number, y: number): void;
  stroke(): void;
  strokeStyle: string | CanvasGradient | CanvasPattern;
  lineWidth: number;
  lineJoin?: CanvasLineJoin;
  lineCap?: CanvasLineCap;
}

const buffer = new Float32Array(2 * MAX_POINTS);

/**
 * Draws one plot: the 4 × 2 grid in `ink.border`, the curve in `ink.text`, one pixel wide, and, when asked, a small
 * cross at a point of the curve (the inspector's probe). `marker` is in the curve's own units.
 */
export function drawPlot(
  g: PlotContext,
  formula: Formula,
  p: number,
  dpr: number,
  ink: Pick<Ink, 'text' | 'border'>,
  marker?: { x: number; y: number },
): number {
  g.clearRect(0, 0, PLOT_W, PLOT_H);
  g.lineWidth = 1;
  g.strokeStyle = ink.border;
  g.beginPath();
  for (let i = 0; i <= GRID_COLS; i += 1) {
    const x = Math.min(PLOT_W - 0.5 / dpr, Math.max(0.5 / dpr, snap((PLOT_W * i) / GRID_COLS, dpr)));
    g.moveTo(x, 0);
    g.lineTo(x, PLOT_H);
  }
  for (let j = 0; j <= GRID_ROWS; j += 1) {
    const y = Math.min(PLOT_H - 0.5 / dpr, Math.max(0.5 / dpr, snap((PLOT_H * j) / GRID_ROWS, dpr)));
    g.moveTo(0, y);
    g.lineTo(PLOT_W, y);
  }
  g.stroke();
  const n = samplePlot(formula, p, PLOT_W, PLOT_H, buffer);
  g.strokeStyle = ink.text;
  g.lineJoin = 'round';
  g.beginPath();
  g.moveTo(buffer[0] ?? 0, buffer[1] ?? 0);
  for (let i = 1; i < n; i += 1) g.lineTo(buffer[2 * i] ?? 0, buffer[2 * i + 1] ?? 0);
  g.stroke();
  if (marker) {
    const { x: bx, y: by } = formula.box;
    const mx = ((marker.x - bx[0]) / (bx[1] - bx[0] || 1)) * PLOT_W;
    const my = PLOT_H - ((marker.y - by[0]) / (by[1] - by[0] || 1)) * PLOT_H;
    if (Number.isFinite(mx + my)) {
      const cx = Math.min(PLOT_W - 3, Math.max(3, mx));
      const cy = Math.min(PLOT_H - 3, Math.max(3, my));
      g.beginPath();
      g.moveTo(cx - 3, cy);
      g.lineTo(cx + 3, cy);
      g.moveTo(cx, cy - 3);
      g.lineTo(cx, cy + 3);
      g.stroke();
    }
  }
  return n;
}

interface Mark {
  key: string;
  kind: 'formula' | 'inspector';
  /** The formula's absolute index, or the reading row's plane id. */
  index: number;
  formula: Formula;
  side: 'start' | 'end';
  y: number;
  size: MarkSize;
  slot: MarginSlot | null;
  svg: DrawingPlane | null;
  canvas: DrawingPlane | null;
  /** What the planes were last placed for, what the readout last said, what the plot was last drawn for. */
  geoKey: string;
  textKey: string;
  plotKey: string;
  readEls: SVGTextElement[];
  hidden: boolean;
}

const SVG_NS = 'http://www.w3.org/2000/svg';
let ctx: FamilyContext | null = null;
let guard: MarkGuard | null = null;
let offTheme: (() => void) | null = null;
let themeDirty = false;
const marks = new Map<string, Mark>();

const lang = (): string => (typeof document === 'undefined' ? '' : document.documentElement.lang);

function newMark(
  kind: Mark['kind'],
  key: string,
  index: number,
  formula: Formula,
  side: 'start' | 'end',
  y: number,
  vertical: boolean,
): Mark {
  const lines = kind === 'formula' ? formula.text.split('\n') : ['Y = 00.0°', 'exp(0.00) ≈ 000.0'];
  return {
    key,
    kind,
    index,
    formula,
    side,
    y,
    size: markSize(lines, kind === 'formula', vertical),
    slot: null,
    svg: null,
    canvas: null,
    geoKey: '',
    textKey: '',
    plotKey: '',
    readEls: [],
    hidden: false,
  };
}

function reserve(c: FamilyContext, m: Mark, phone: boolean): void {
  m.slot?.release();
  m.slot = c.margins.reserve({
    family: 'formulas',
    side: m.kind === 'inspector' ? 'either' : phone ? 'either' : m.side,
    y: m.y,
    h: m.size.h,
    w: phone || m.kind === 'inspector' ? m.size.w : m.size.w + OFFSET_PX,
    minW: m.size.w,
    priority: m.kind === 'inspector' ? INSPECTOR_PRIORITY : PRIORITY,
  });
}

function drop(m: Mark): void {
  guard?.forget(m.key);
  m.slot?.release();
  m.svg?.remove();
  m.canvas?.remove();
  m.slot = null;
  m.svg = null;
  m.canvas = null;
  m.readEls = [];
  m.geoKey = '';
  m.textKey = '';
  m.plotKey = '';
}

function setHidden(m: Mark, hidden: boolean): void {
  if (m.hidden === hidden) return;
  m.hidden = hidden;
  const display = hidden ? 'none' : '';
  if (m.svg) (m.svg.el as HTMLElement).style.display = display;
  if (m.canvas) (m.canvas.el as HTMLElement).style.display = display;
}

/** The readout's lines. A formula's is its parameter (`φ 4.79`); the inspector's are two templates with words. */
function readoutLines(c: FamilyContext, m: Mark, p: number, insp: Inspected | null): string[] {
  if (m.kind === 'formula') return [`${m.formula.param.name} ${formatFixed(p, 2, lang())}`];
  if (!insp) return ['', ''];
  return [
    fillTemplate(c.labels['formulas-readout-angle'] ?? 'Y = {{deg}}°', { deg: formatFixed(insp.deg, 1, lang()) }),
    fillTemplate(c.labels['formulas-readout-exp'] ?? 'exp({{arg}}) ≈ {{value}}', {
      arg: formatFixed(insp.arg, 2, lang()),
      value: formatFixed(insp.exp, 1, lang()),
    }),
  ];
}

function build(c: FamilyContext, f: FrameContext, m: Mark, rect: DocRect): void {
  const { size } = m;
  const plot: DocRect = size.vertical
    ? { x: rect.x, y: rect.y + size.plotLeft, w: PLOT_H, h: PLOT_W }
    : { x: rect.x, y: rect.y + size.plotTop, w: PLOT_W, h: PLOT_H };
  const posed = (plane: DrawingPlane, r: DocRect): void => {
    // Posed in this frame already: the engine writes the matrix only from the next one (no flat flash).
    (plane.el as HTMLElement).style.transform = f.geometry.planeMatrix(
      r,
      { lift: 0, stand: 0, yaw: 0, raise: 0 },
      f.cam,
      f.vp,
    );
  };
  if (!m.svg) {
    m.svg = c.plane({ layer: 'margin', kind: 'svg', rect });
    posed(m.svg, rect);
    const el = m.svg.el as SVGSVGElement;
    el.setAttribute('class', 'fly-plane fly-fm');
    const doc = el.ownerDocument;
    // A phone's mark is turned to read downward: (x, y) of the row layout lands at (w − y, x) of the plane.
    let parent: Element = el;
    if (size.vertical) {
      parent = doc.createElementNS(SVG_NS, 'g');
      parent.setAttribute('transform', `translate(${size.w} 0) rotate(90)`);
      el.appendChild(parent);
    }
    const mk = (cls: string, x: number, y: number): SVGTextElement => {
      const node = doc.createElementNS(SVG_NS, 'text') as SVGTextElement;
      node.setAttribute('class', cls);
      node.setAttribute('x', String(x));
      node.setAttribute('y', String(y));
      node.setAttribute('direction', 'ltr');
      node.setAttribute('text-anchor', 'start');
      parent.appendChild(node);
      return node;
    };
    const top = size.vertical ? (PLOT_H - size.lines.length * LINE_H) / 2 : 0;
    if (m.kind === 'formula') {
      size.lines.forEach((line, i) => {
        mk('fly-fm-text', 0, top + TEXT_BASELINE + i * LINE_H).textContent = line;
      });
      m.readEls = [
        size.vertical
          ? mk('fly-fm-read', size.plotLeft + PLOT_W + READ_GAP, PLOT_H / 2 + 4)
          : mk('fly-fm-read', PLOT_W + READ_GAP, size.plotTop + PLOT_H / 2 + 4),
      ];
    } else m.readEls = [mk('fly-fm-read', 0, TEXT_BASELINE), mk('fly-fm-read', 0, TEXT_BASELINE + LINE_H)];
  } else m.svg.setRect(rect);
  if (!m.canvas) {
    m.canvas = c.plane({ layer: 'margin', kind: 'canvas', rect: plot });
    posed(m.canvas, plot);
    (m.canvas.el as HTMLElement).setAttribute('class', 'fly-plane fly-fm-plot');
  } else m.canvas.setRect(plot);
  m.plotKey = '';
  m.textKey = '';
}

/** Is the mark's centre near enough to the screen to be worth a redraw? */
function onScreen(f: FrameContext, rect: DocRect): boolean {
  const p = f.geometry.project(rect.x + rect.w / 2, rect.y + rect.h / 2, 0, f.cam, f.vp);
  return p.visible && p.y > -SLACK && p.y < f.vp.h + SLACK && p.x > -SLACK && p.x < f.vp.w + SLACK;
}

function readingRow(planes: readonly Plane[], focusY: number): { row: Plane; next: Plane | null } | null {
  let row: Plane | null = null;
  let best = Number.POSITIVE_INFINITY;
  for (const p of planes) {
    if (p.kind !== 'row') continue;
    const inside = p.rect.y <= focusY && focusY < p.rect.y + p.rect.h;
    const d = inside ? 0 : Math.min(Math.abs(p.rect.y - focusY), Math.abs(p.rect.y + p.rect.h - focusY));
    if (d < best) {
      best = d;
      row = p;
    }
  }
  if (!row) return null;
  let next: Plane | null = null;
  for (const p of planes) {
    if (p.kind === 'row' && p.rect.y >= row.rect.y + row.rect.h - 1 && (!next || p.rect.y < next.rect.y)) next = p;
  }
  return { row, next };
}

function drawMark(c: FamilyContext, f: FrameContext, m: Mark, insp: Inspected | null): void {
  const slot = m.slot;
  if (!slot || slot.rect.w <= 0) return setHidden(m, true);
  const rect = markRect(slot.rect, m.size, f.strip, f.vp.phone);
  if (!rect) return setHidden(m, true);
  // Chrome stays chrome as the eye sees it; on a phone a lane that reaches past the screen's edge is unreadable.
  if (guard?.blocked(m.key, f, rect, f.vp.phone)) return setHidden(m, true);
  const geo = `${rect.x}|${rect.y}|${rect.w}|${f.vp.dpr}`;
  if (!m.svg || m.geoKey !== geo) {
    build(c, f, m, rect);
    m.geoKey = geo;
  }
  setHidden(m, false);
  if (!onScreen(f, rect)) return;
  const p = m.kind === 'formula' ? paramAt(m.formula, plotClock(f.time, f.vp.scrollY), m.index) : insp ? insp.u : 0;
  const lines = readoutLines(c, m, p, insp);
  const textKey = lines.join('\n');
  if (m.textKey !== textKey) {
    m.textKey = textKey;
    lines.forEach((line, i) => {
      const el = m.readEls[i];
      if (el && el.textContent !== line) el.textContent = line;
    });
  }
  const g = m.canvas?.ctx2d;
  if (!g) return;
  const key = `${p.toFixed(3)}|${f.ink.text}|${f.ink.border}|${f.vp.dpr}|${geo}`;
  if (m.plotKey === key && !themeDirty) return;
  m.plotKey = key;
  const turn = m.size.vertical;
  if (turn) {
    g.save();
    g.translate(PLOT_H, 0);
    g.rotate(Math.PI / 2);
  }
  if (m.kind === 'formula') drawPlot(g, m.formula, p, f.vp.dpr, f.ink);
  else if (insp) drawPlot(g, m.formula, insp.sharpness, f.vp.dpr, f.ink, { x: insp.u, y: insp.deg });
  if (turn) g.restore();
}

type Inspected = ReturnType<typeof inspect> & { sharpness: number };

const INSPECTOR_FORMULA: Formula = FORMULAS.find((x) => x.id === 'bend') ?? (FORMULAS[0] as Formula);

function inspectAt(f: FrameContext, found: { next: Plane | null }): Inspected | null {
  if (!found.next) return null;
  const sharpness = f.vp.phone ? SHARPNESS_PHONE : SHARPNESS;
  const fold = f.vp.phone ? FOLD_DEG_PHONE : FOLD_DEG;
  const distance = found.next.rect.y + found.next.rect.h - f.cam.focusY;
  return { ...inspect(distance, f.vp.h, sharpness, fold), sharpness };
}

function sync(f: FrameContext): void {
  const c = ctx;
  if (!c) return;
  // One rule for every device: tier 3 every 700 px, tiers 2 and 1 every 1400 px; the inspector from tier 2.
  const want = placements(f.strip.top, f.strip.bottom, f.vp.scrollY, f.vp.h, f.cam.focusY, stepFor(f.vp.phone, f.tier));
  const keep = new Set<string>();
  for (const s of want) {
    const key = `f${s.index}`;
    keep.add(key);
    let m = marks.get(key);
    if (m && m.size.vertical !== f.vp.phone) {
      // The window crossed the phone breakpoint: the layout is the other one.
      drop(m);
      marks.delete(key);
      m = undefined;
    }
    if (!m) {
      m = newMark('formula', key, s.index, FORMULAS[s.index % FORMULAS.length] as Formula, s.side, s.y, f.vp.phone);
      marks.set(key, m);
      reserve(c, m, f.vp.phone);
    }
    drawMark(c, f, m, null);
  }
  // The inspector: desktop only, beside the reading row.
  if (!f.vp.phone && f.tier >= 2) {
    const found = readingRow(f.planes, f.cam.focusY);
    const insp = found ? inspectAt(f, found) : null;
    if (insp && found) {
      const key = `i${found.row.id}`;
      keep.add(key);
      let m = marks.get(key);
      if (!m) {
        // The row it sits beside changed: the old readout goes, the new one is asked for.
        for (const [k, other] of marks) {
          if (other.kind !== 'inspector') continue;
          drop(other);
          marks.delete(k);
        }
        m = newMark('inspector', key, found.row.id, INSPECTOR_FORMULA, 'start', found.row.rect.y, false);
        marks.set(key, m);
        reserve(c, m, false);
      }
      drawMark(c, f, m, insp);
    }
  }
  for (const [k, m] of marks) {
    if (!keep.has(k)) {
      drop(m);
      marks.delete(k);
    }
  }
  themeDirty = false;
}

export const family: DrawingFamily = {
  id: 'formulas',
  minTier: 1,
  ambient: true,
  mount(c) {
    ctx = c;
    guard = createGuard(c, typeof document === 'undefined' ? null : document);
    themeDirty = false;
    offTheme = c.on('theme', () => {
      themeDirty = true;
      c.request('layout');
    });
  },
  layout(f) {
    // A slot lost or never granted is asked for again whenever the picture is re-measured.
    const c = ctx;
    if (!c) return;
    guard?.sample(f.vp.h);
    for (const m of marks.values()) {
      if (!m.slot || m.slot.rect.w <= 0) reserve(c, m, f.vp.phone);
    }
  },
  frame(f) {
    sync(f);
    return false;
  },
  unmount() {
    for (const m of marks.values()) drop(m);
    marks.clear();
    offTheme?.();
    offTheme = null;
    guard = null;
    ctx = null;
  },
};
