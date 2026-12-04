/**
 * Featured objects (Sprint 16, feature 11; plan §The plane model, reference F24 and E10). The special cards of the feed
 * (the sitewide announcement and the question of the day; `data-fly="feature"`; the fortune card the specification also
 * names was removed from the site, #1958) are already taller slabs
 * (07 lifts a `feature` 28 px). Here each also sits on a turntable drawn on the sheet around it, like the reference's
 * lifted object on its measured ring:
 *
 *  - a dashed ring in the muted ink (dash 6 4) of radius 0.6 of the card's diagonal;
 *  - degree ticks every 10 degrees, longer every 30, turning with the ambient clock at 2 degrees a second;
 *  - three connector stubs from the ring out to the margin, each ending in a `t-meta` label: the card's kind, the answer
 *    count when the card shows one (else its lift), and the ring's diameter.
 *
 * The labels live in margin slots reserved through the engine (P-7), so they never meet the sidebar or any other
 * keep-out, and the drawing is clipped to the reading strip plus the slots it was granted. The turntable is drawn in the
 * `under` layer, below every row's opaque face, so it shows in the margins and between rows, never over a row's text.
 * At most `MAX_FEATURED` at once. Minimum quality tier 1; ambient while a turntable is drawn.
 */
import type { DocRect, DrawingFamily, DrawingPlane, FamilyContext, FrameContext, MarginSlot, Plane } from '../types';
import { SLAB_LIFT_FEATURE } from './slabs';

const SVG_NS = 'http://www.w3.org/2000/svg';

// ── The numbers this family owns ────────────────────────────────────────────────────────────────────────────────────
export const MAX_FEATURED = 3;
export const FEATURED_TIER = 1;
/** The ring's radius, as a share of the card's diagonal. */
export const RING_SHARE = 0.6;
/** The ring's dashes: on, off, px. */
export const RING_DASH: readonly [number, number] = [6, 4];
/** Ticks every this many degrees, a long one every `TICK_LONG_EVERY`. */
export const TICK_STEP_DEG = 10;
export const TICK_LONG_EVERY_DEG = 30;
/** Tick lengths, px (they point inward from the ring). */
export const TICK_SHORT = 6;
export const TICK_LONG = 12;
/** The turntable's speed, degrees a second. */
export const TURN_DEG_PER_S = 2;
/** Connector stubs: how far each reaches past the ring, px, and how far apart their labels stand, px. */
export const STUB_LENGTH = 24;
export const STUB_GAP = 22;
/** A label's slot: its width and height, px. */
export const LABEL_W = 160;
export const LABEL_H = 16;
/** The gap between a stub's end and its label, px. */
export const LABEL_GAP = 4;
/** Stubs, and their vertical offsets from the card's centre. */
export const STUB_OFFSETS: readonly number[] = [-STUB_GAP, 0, STUB_GAP];

export type FeatureKind = 'announcement' | 'qotd';

// ── Pure helpers (tested in node) ───────────────────────────────────────────────────────────────────────────────────

export function ringRadius(w: number, h: number): number {
  return RING_SHARE * Math.hypot(w, h);
}

export interface Tick {
  deg: number;
  long: boolean;
}
/** Every tick of a turn: 36 of them, every third one long. */
export function ticks(): Tick[] {
  const out: Tick[] = [];
  for (let deg = 0; deg < 360; deg += TICK_STEP_DEG) out.push({ deg, long: deg % TICK_LONG_EVERY_DEG === 0 });
  return out;
}

/** The turntable's angle for the ambient clock, degrees in [0, 360). */
export function turnAngle(time: number): number {
  const a = (time * TURN_DEG_PER_S) % 360;
  return a < 0 ? a + 360 : a;
}

/** The tick marks as one SVG path, centred on (cx, cy), pointing inward from `r`. */
export function ticksPath(cx: number, cy: number, r: number): string {
  const d: string[] = [];
  for (const t of ticks()) {
    const a = (t.deg * Math.PI) / 180;
    const len = t.long ? TICK_LONG : TICK_SHORT;
    const x1 = cx + r * Math.cos(a);
    const y1 = cy + r * Math.sin(a);
    const x2 = cx + (r - len) * Math.cos(a);
    const y2 = cy + (r - len) * Math.sin(a);
    d.push(`M${round(x1)} ${round(y1)}L${round(x2)} ${round(y2)}`);
  }
  return d.join('');
}

const round = (n: number): number => Math.round(n * 100) / 100;

/** Where a horizontal line `dy` from the centre meets the ring: the half-width of the ring there, or null above or below it. */
export function ringHalfWidth(r: number, dy: number): number | null {
  const q = r * r - dy * dy;
  return q > 0 ? Math.sqrt(q) : null;
}

/**
 * How far the ring reaches beyond the reading strip on each side at its widest stub, px, for a card centred at `cx`: the
 * room a stub's slot must add to be clear of the ring.
 */
export function ringOverhang(cx: number, r: number, strip: { left: number; right: number }): number {
  return Math.max(0, cx + r - strip.right, strip.left - (cx - r));
}

/** The slot a stub asks for: past the ring's overhang, the stub's length and the label. */
export function slotWidth(overhang: number): number {
  return Math.ceil(overhang + STUB_LENGTH + LABEL_W);
}

/** The card's kind, from the marker the three components carry. */
export function featureKind(el: Pick<Element, 'getAttribute'>): FeatureKind | null {
  const v = el.getAttribute('data-fly-feature');
  return v === 'announcement' || v === 'qotd' ? v : null;
}

/** The answer count a question card shows ("See all 12 answers"), or null. ASCII digits only (other numerals: none). */
export function answerCount(text: string): number | null {
  const m = /\d[\d,.   ]*/.exec(text);
  if (!m) return null;
  const n = Number(m[0].replace(/\D/g, ''));
  return Number.isFinite(n) ? n : null;
}

// ── The family ──────────────────────────────────────────────────────────────────────────────────────────────────────

interface Stub {
  readonly dy: number;
  readonly text: string;
  slot: MarginSlot | null;
  line: SVGLineElement;
  label: HTMLElement;
}
interface Table {
  readonly card: Plane;
  readonly rect: DocRect;
  readonly plane: DrawingPlane;
  readonly svg: SVGSVGElement;
  readonly ring: Element;
  readonly ticksEl: Element;
  readonly turn: SVGGElement;
  /** The plane's box now, document px. */
  box: DocRect;
  readonly cx: number;
  readonly cy: number;
  /** The ring's centre inside the plane. */
  lx: number;
  ly: number;
  readonly stubs: Stub[];
  angle: number;
}
interface State {
  readonly ctx: FamilyContext;
  readonly tables: Map<number, Table>;
  sig: string;
}

let state: State | null = null;

const sameRect = (a: DocRect, b: DocRect): boolean => a.x === b.x && a.y === b.y && a.w === b.w && a.h === b.h;

/** The texts of the three stubs, in order. */
function stubTexts(ctx: FamilyContext, card: Plane, diameter: number): string[] {
  const kind = featureKind(card.el);
  const L = ctx.labels;
  const kindLabel =
    kind === 'announcement'
      ? L['keycaps-feature-announcement']
      : kind === 'qotd'
        ? L['keycaps-feature-qotd']
        : undefined;
  let second = ctx.format.number(SLAB_LIFT_FEATURE, 'px');
  if (kind === 'qotd') {
    const link = card.el.querySelector("a[href$='/qotd']");
    const n = link ? answerCount(link.textContent ?? '') : null;
    if (n !== null) second = `${L['keycaps-feature-answers'] ?? 'Answers'} ${ctx.format.number(n)}`;
  }
  return [kindLabel ?? '', second, ctx.format.number(Math.round(diameter), 'px')];
}

function build(st: State, card: Plane, f: FrameContext): Table {
  const { ctx } = st;
  const { rect } = card;
  const r = ringRadius(rect.w, rect.h);
  const cx = rect.x + rect.w / 2;
  const cy = rect.y + rect.h / 2;
  const width = slotWidth(ringOverhang(cx, r, f.strip));
  const texts = stubTexts(ctx, card, 2 * r);
  const slots: Array<MarginSlot | null> = STUB_OFFSETS.map((dy, i) =>
    texts[i] === ''
      ? null
      : ctx.margins.reserve({
          family: 'featured',
          side: 'either',
          y: cy + dy - LABEL_H / 2,
          h: LABEL_H,
          w: width,
          minW: STUB_LENGTH + 48,
          priority: 3,
        }),
  );
  const box = boxFor(f.strip, slots, cy, r);
  const plane = ctx.plane({ layer: 'under', kind: 'div', rect: box });
  const el = plane.el as HTMLElement;
  el.classList.add('fly-turntable');
  const doc = el.ownerDocument;
  const svg = doc.createElementNS(SVG_NS, 'svg') as SVGSVGElement;
  svg.setAttribute('class', 'fly-turntable-svg');
  const turn = doc.createElementNS(SVG_NS, 'g') as SVGGElement;
  const ring = doc.createElementNS(SVG_NS, 'circle');
  ring.setAttribute('class', 'fly-turntable-ring');
  ring.setAttribute('r', String(round(r)));
  ring.setAttribute('stroke-dasharray', `${RING_DASH[0]} ${RING_DASH[1]}`);
  const tickPath = doc.createElementNS(SVG_NS, 'path');
  tickPath.setAttribute('class', 'fly-turntable-ticks');
  turn.appendChild(ring);
  turn.appendChild(tickPath);
  svg.appendChild(turn);
  // The drawing first, so the labels (boxes) come after it in the plane.
  el.appendChild(svg);
  const stubs: Stub[] = STUB_OFFSETS.map((dy, i) => {
    const line = doc.createElementNS(SVG_NS, 'line') as SVGLineElement;
    line.setAttribute('class', 'fly-turntable-stub');
    line.style.display = 'none';
    svg.appendChild(line);
    const label = doc.createElement('div');
    label.className = 'fly-turntable-label t-meta';
    label.setAttribute('dir', 'auto');
    label.textContent = texts[i] ?? '';
    label.style.display = 'none';
    el.appendChild(label);
    return { dy, text: texts[i] ?? '', slot: slots[i] ?? null, line, label };
  });
  const table: Table = {
    card,
    rect: { ...rect },
    plane,
    svg,
    ring,
    ticksEl: tickPath,
    turn,
    box: { x: Number.NaN, y: 0, w: 0, h: 0 },
    cx,
    cy,
    lx: 0,
    ly: r,
    stubs,
    angle: Number.NaN,
  };
  fit(table, f.strip);
  return table;
}

/** The plane's box: the reading strip, widened by every slot that was granted, as tall as the ring. */
function boxFor(
  strip: { left: number; right: number },
  slots: ReadonlyArray<MarginSlot | null>,
  cy: number,
  r: number,
): DocRect {
  let left = strip.left;
  let right = strip.right;
  for (const s of slots) {
    if (!s || s.rect.w <= 0) continue;
    left = Math.min(left, s.rect.x);
    right = Math.max(right, s.rect.x + s.rect.w);
  }
  return { x: left, y: cy - r, w: right - left, h: 2 * r };
}

/** The margins' last picture may have moved a slot: refit the plane and the ring to it, then the stubs. */
function fit(t: Table, strip: { left: number; right: number }): void {
  const r = ringRadius(t.rect.w, t.rect.h);
  const box = boxFor(
    strip,
    t.stubs.map((s) => s.slot),
    t.cy,
    r,
  );
  if (!sameRect(box, t.box)) {
    t.box = box;
    t.plane.setRect(box);
    t.svg.setAttribute('width', String(round(box.w)));
    t.svg.setAttribute('height', String(round(box.h)));
    t.lx = t.cx - box.x;
    t.ring.setAttribute('cx', String(round(t.lx)));
    t.ring.setAttribute('cy', String(round(t.ly)));
    t.ticksEl.setAttribute('d', ticksPath(t.lx, t.ly, r));
    t.angle = Number.NaN;
  }
  placeStubs(t, box);
}

/** Put each stub and label where its slot is now (a lost slot hides both). */
function placeStubs(t: Table, box: DocRect): void {
  const r = ringRadius(t.rect.w, t.rect.h);
  for (const s of t.stubs) {
    const slot = s.slot;
    const half = ringHalfWidth(r, s.dy);
    if (!slot || slot.rect.w <= 0 || half === null || s.text === '') {
      s.line.style.display = 'none';
      s.label.style.display = 'none';
      continue;
    }
    const sr = slot.rect;
    const toEnd = sr.x + sr.w / 2 >= t.cx;
    const ringX = t.cx + (toEnd ? half : -half);
    const labelEdge = toEnd ? Math.max(ringX + STUB_LENGTH, sr.x) : Math.min(ringX - STUB_LENGTH, sr.x + sr.w);
    const y = t.cy + s.dy - box.y;
    s.line.setAttribute('x1', String(round(ringX - box.x)));
    s.line.setAttribute('x2', String(round(labelEdge - box.x)));
    s.line.setAttribute('y1', String(round(y)));
    s.line.setAttribute('y2', String(round(y)));
    s.line.style.display = '';
    const st = s.label.style;
    st.display = '';
    st.top = `${round(y - LABEL_H / 2)}px`;
    st.height = `${LABEL_H}px`;
    st.right = '';
    if (toEnd) {
      const from = labelEdge + LABEL_GAP;
      st.left = `${round(from - box.x)}px`;
      st.width = `${round(Math.max(0, sr.x + sr.w - from))}px`;
      st.textAlign = 'left';
    } else {
      const to = labelEdge - LABEL_GAP;
      st.left = `${round(sr.x - box.x)}px`;
      st.width = `${round(Math.max(0, to - sr.x))}px`;
      st.textAlign = 'right';
    }
  }
}

function remove(t: Table): void {
  for (const s of t.stubs) s.slot?.release();
  t.plane.remove();
}

function reconcile(st: State, f: FrameContext): void {
  const cards = f.tier >= FEATURED_TIER ? f.planes.filter((p) => p.kind === 'feature' && p.rect.w >= 8) : [];
  const nearest = [...cards]
    .sort((a, b) => Math.abs(a.rect.y - f.cam.focusY) - Math.abs(b.rect.y - f.cam.focusY))
    .slice(0, MAX_FEATURED);
  const keep = new Set(nearest.map((p) => p.id));
  for (const [id, t] of [...st.tables]) {
    if (!keep.has(id)) {
      remove(t);
      st.tables.delete(id);
    }
  }
  for (const card of nearest) {
    const had = st.tables.get(card.id);
    if (had && sameRect(had.rect, card.rect)) {
      fit(had, f.strip);
      continue;
    }
    if (had) {
      remove(had);
      st.tables.delete(card.id);
    }
    st.tables.set(card.id, build(st, card, f));
  }
}

export const family: DrawingFamily = {
  id: 'featured',
  minTier: FEATURED_TIER,
  // Ambient only while a turntable is drawn: a page without a featured card leaves the ambient clock to whoever else
  // needs it, and with nobody, nothing is pending at rest (R5, O-16-4). The engine reads this again after every frame.
  get ambient(): boolean {
    return state !== null && state.tables.size > 0;
  },

  mount(ctx) {
    state = { ctx, tables: new Map(), sig: '' };
  },

  layout(f) {
    if (state) reconcile(state, f);
  },

  frame(f) {
    const st = state;
    if (!st) return false;
    const sig = `${f.planes.length}:${f.planes[0]?.id ?? -1}:${f.planes[f.planes.length - 1]?.id ?? -1}:${f.tier}`;
    if (sig !== st.sig) {
      st.sig = sig;
      reconcile(st, f);
    }
    if (!f.ambient) return false;
    const angle = Math.round(turnAngle(f.time) * 20) / 20;
    for (const t of st.tables.values()) {
      if (t.angle === angle) continue;
      t.angle = angle;
      t.turn.setAttribute('transform', `rotate(${angle} ${round(t.lx)} ${round(t.ly)})`);
    }
    return false;
  },

  unmount() {
    const st = state;
    state = null;
    if (!st) return;
    for (const t of st.tables.values()) remove(t);
    st.tables.clear();
  },
};
