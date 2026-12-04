/**
 * The callouts (Sprint 16, 08, FR-2; REF-F26, E12): every post on the sheet is named out in the margin by a leader line,
 * a small ring at the row's outer corner, a leader angled 30° out to the lane and a horizontal underline carrying the
 * author's name and the post's age. Consecutive posts by the same author fan from one label.
 *
 * What a callout says is the plane's `meta.label` and `meta.time` and nothing else: never the post's text, so a content
 * warning, a muted word or a locked post cannot leak into the margin. This module reads no other part of a row. A name
 * is member text, drawn with the direction of its own first strong character (the SVG counterpart of `dir="auto"` and
 * `<bdi>`; validation V-14), which is why the drawing is proven in its own test and not listed in `USER_TEXT_RENDERERS`.
 *
 * A callout's room is a margin slot (P-7): where `reserve` says no on one side the other is tried, then the post goes
 * unnamed until the picture changes. Slots are released when the row leaves the window. On a phone only the post at the
 * reading row and the next are named, set along the edge band (Q8). Plans are made from the planes the engine hands
 * over; settled, a frame compares a few numbers.
 */
import type { DrawingFamily, DrawingPlane, FamilyContext, FrameContext, MarginRequest, MarginSlot } from '../types';
import { createGuard, type MarkGuard } from './mark-guard';
import { anchorFor, firstStrongDirection, fitText, relativeTime, type TextDir } from './mark-text';

/** The leader's angle off the horizontal, degrees (REF-F26). */
export const LEADER_DEG = 30;
const TAN = Math.tan((LEADER_DEG * Math.PI) / 180);
/** The ring's radius, px (a 3 px ring). */
export const RING_R = 3;
/**
 * The ring's gap to the row's edge, px: a rigid plane is tangent to the bent sheet at its own centre, so near the top
 * and bottom of the viewport its far end lands a few px inside the row's drawn edge; the gap holds that error so the
 * ring never lands on the row's text (the integration pass measured a ring 6 px inside the edge at the viewport top).
 */
const RING_GAP = RING_R + 8;
/** The ring sits this far below the row's top, px. */
const RING_DY = 12;
/** What the request assumes the leader's run to be before the slot's place is known, px. */
const LEAD_RUN = 56;
/** The label block: the name above the underline, the time below it. */
export const BLOCK_H = 40;
const UNDERLINE_Y = 22;
const NAME_SIZE = 13;
const TIME_SIZE = 12;
export const CALLOUT_W = 176;
const CALLOUT_MIN_W = 96;
export const PHONE_CALLOUT_W = 24;
const PHONE_CALLOUT_MIN_W = 14;
const PRIORITY = 50;
/** Most rows that fan from one label. */
export const MAX_FAN = 4;
/** Rows are named from this far above the viewport to this far below, in viewport heights. */
const NAMED_ABOVE = 1;
const NAMED_BELOW = 1.5;

export interface CalloutRow {
  id: number;
  /** Document px. */
  y: number;
  h: number;
  x: number;
  w: number;
  label: string;
  time?: number | undefined;
}
export type Side = 'start' | 'end';

/** Consecutive rows (in document order) by the same author make one group, at most `MAX_FAN`. */
export function groupRows(rows: readonly CalloutRow[], max: number = MAX_FAN): CalloutRow[][] {
  const out: CalloutRow[][] = [];
  for (const row of rows) {
    const last = out[out.length - 1];
    if (last && (last[0] as CalloutRow).label === row.label && last.length < max) last.push(row);
    else out.push([row]);
  }
  return out;
}

/**
 * Posts alternate sides down the column. A group keeps the side it was given (`memory`, by its first row's id), so the
 * alternation never flips as the window slides; a new group takes the opposite of its neighbour above, else below.
 */
export function assignSides(groups: readonly CalloutRow[][], memory: Map<number, Side>): Side[] {
  const sides: Array<Side | null> = groups.map((g) => memory.get((g[0] as CalloutRow).id) ?? null);
  const opposite = (s: Side): Side => (s === 'start' ? 'end' : 'start');
  for (let i = 0; i < sides.length; i += 1) {
    if (sides[i] !== null) continue;
    const above = i > 0 ? sides[i - 1] : null;
    sides[i] = above ? opposite(above) : 'start';
  }
  for (let i = sides.length - 1; i >= 0; i -= 1) {
    const g = groups[i] as CalloutRow[];
    if (memory.has((g[0] as CalloutRow).id)) continue;
    // A leading new group lines up with the remembered group below it.
    if (i === 0 && sides.length > 1 && memory.has(((groups[1] as CalloutRow[])[0] as CalloutRow).id)) {
      sides[0] = opposite(sides[1] as Side);
    }
  }
  groups.forEach((g, i) => memory.set((g[0] as CalloutRow).id, sides[i] as Side));
  return sides as Side[];
}

/** The phone's callouts: the row at the reading row and the one after it. */
export function readingRows(rows: readonly CalloutRow[], focusY: number): CalloutRow[] {
  if (rows.length === 0) return [];
  let at = rows.findIndex((r) => r.y <= focusY && focusY < r.y + r.h);
  if (at < 0) {
    let best = Number.POSITIVE_INFINITY;
    rows.forEach((r, i) => {
      const d = Math.min(Math.abs(r.y - focusY), Math.abs(r.y + r.h - focusY));
      if (d < best) {
        best = d;
        at = i;
      }
    });
  }
  return rows.slice(at, at + 2);
}

/** The margin request for a group: the label block sits so that a 30° leader from the first row's corner meets it. */
export function requestFor(first: CalloutRow, side: Side, phone: boolean): MarginRequest {
  if (phone) {
    return {
      family: 'callouts',
      side,
      y: first.y + RING_DY,
      h: Math.max(40, Math.min(first.h - RING_DY, 160)),
      w: PHONE_CALLOUT_W,
      minW: PHONE_CALLOUT_MIN_W,
      priority: PRIORITY,
    };
  }
  return {
    family: 'callouts',
    side,
    y: Math.round(first.y + RING_DY - LEAD_RUN * TAN - UNDERLINE_Y),
    h: BLOCK_H,
    w: CALLOUT_W,
    minW: CALLOUT_MIN_W,
    priority: PRIORITY,
  };
}

export interface CalloutShape {
  /** The drawing plane's document rectangle. */
  rect: { x: number; y: number; w: number; h: number };
  /** Rings, in plane px. */
  rings: Array<{ x: number; y: number }>;
  /** One path: every leader and the underline. */
  path: string;
  name: { x: number; y: number; text: string; anchor: 'start' | 'end'; dir: TextDir; rotate: boolean };
  time: { x: number; y: number; text: string; anchor: 'start' | 'end'; dir: TextDir; rotate: boolean } | null;
}

export interface ShapeInput {
  rows: readonly CalloutRow[];
  slot: { x: number; y: number; w: number; h: number };
  /** The lane's physical side of the strip. */
  side: 'left' | 'right';
  phone: boolean;
  name: string;
  time: string;
}

const PAD = 4;
/** A phone's label is set along the edge band: the glyphs stand this far to the right of their baseline, px. */
const PHONE_ASCENT = 11;

/** Everything a callout draws, in the plane's own pixels (pure: the drawing only writes this out). */
export function calloutShape(input: ShapeInput): CalloutShape {
  const { rows, slot, side, phone } = input;
  const first = rows[0] as CalloutRow;
  const left = side === 'left';
  // The ring sits outside the row's edge (RING_GAP), so it never lands on the row's own text.
  const ringX = left ? first.x - RING_GAP : first.x + first.w + RING_GAP;
  const innerX = left ? slot.x + slot.w : slot.x;
  const outerX = left ? slot.x : slot.x + slot.w;
  const run = Math.abs(ringX - innerX);
  // The leader meets the label's line; the first ring sits where a 30° leader leaves the row, inside its height.
  const ulY = phone ? slot.y : slot.y + UNDERLINE_Y;
  const rings = rows.map((r, i) => ({
    x: ringX,
    y: i === 0 ? clampY(ulY + run * TAN, first) : clampY(r.y + RING_DY, r),
  }));
  const xs = [slot.x, slot.x + slot.w, ringX];
  const ys = [slot.y, slot.y + slot.h, ulY, ...rings.map((p) => p.y)];
  const x0 = Math.floor(Math.min(...xs));
  const y0 = Math.floor(Math.min(...ys));
  const rect = {
    x: x0 - PAD,
    y: y0 - PAD,
    w: Math.ceil(Math.max(...xs)) - x0 + 2 * PAD,
    h: Math.ceil(Math.max(...ys)) - y0 + 2 * PAD,
  };
  const lx = (x: number): number => x - rect.x;
  const ly = (y: number): number => y - rect.y;
  let path = rings.map((p) => `M${lx(p.x)} ${ly(p.y)}L${lx(innerX)} ${ly(ulY)}`).join('');
  path += phone ? `M${lx(innerX)} ${ly(ulY)}v${slot.h}` : `M${lx(innerX)} ${ly(ulY)}H${lx(outerX)}`;
  const localRings = rings.map((p) => ({ x: lx(p.x), y: ly(p.y) }));
  const nameDir = firstStrongDirection(input.name);
  if (phone) {
    // Set down the edge band, the rule beside it, the time after the name.
    const joined = input.time === '' ? input.name : `${input.name} \u00b7 ${input.time}`;
    return {
      rect,
      rings: localRings,
      path,
      name: {
        x: lx(left ? innerX - 4 - PHONE_ASCENT : innerX + 4),
        y: ly(ulY + 2),
        text: fitText(joined, slot.h - 2, NAME_SIZE),
        anchor: nameDir === 'ltr' ? 'start' : 'end',
        dir: nameDir,
        rotate: true,
      },
      time: null,
    };
  }
  const align: 'left' | 'right' = left ? 'right' : 'left';
  const room = Math.abs(outerX - innerX) - 2;
  const timeText = fitText(input.time, room, TIME_SIZE, true);
  const timeDir = firstStrongDirection(input.time);
  return {
    rect,
    rings: localRings,
    path,
    name: {
      x: lx(innerX),
      y: ly(ulY) - 6,
      text: fitText(input.name, room, NAME_SIZE),
      anchor: anchorFor(align, nameDir),
      dir: nameDir,
      rotate: false,
    },
    time:
      timeText === ''
        ? null
        : {
            x: lx(innerX),
            y: ly(ulY) + TIME_SIZE + 3,
            text: timeText,
            anchor: anchorFor(align, timeDir),
            dir: timeDir,
            rotate: false,
          },
  };
}

function clampY(y: number, row: CalloutRow): number {
  return Math.min(Math.max(y, row.y + 4), row.y + Math.max(row.h - 4, 4));
}

// ── The family ──────────────────────────────────────────────────────────────────────────────────────────────────────

interface Callout {
  key: string;
  signature: string;
  rows: CalloutRow[];
  side: Side;
  slot: MarginSlot | null;
  plane: DrawingPlane | null;
  drawn: string;
  hidden: boolean;
  /** True once the other side has been tried for a screen-space clash, until the picture changes. */
  flipped: boolean;
  /** The shape last computed, and the key it was computed for. */
  shape: CalloutShape | null;
  shapeKey: string;
}

const SVG_NS = 'http://www.w3.org/2000/svg';
let ctx: FamilyContext | null = null;
let guard: MarkGuard | null = null;
const callouts = new Map<string, Callout>();
const memory = new Map<number, Side>();
let lastRise = -1;

function rowsOf(f: FrameContext): CalloutRow[] {
  const lo = f.vp.scrollY - NAMED_ABOVE * f.vp.h;
  const hi = f.vp.scrollY + NAMED_BELOW * f.vp.h;
  const rows: CalloutRow[] = [];
  // Only `meta.label` and `meta.time` are read from a plane: never its element, never its text.
  for (const p of f.planes) {
    const label = p.meta.label;
    if (p.kind !== 'row' || !label || p.rect.h <= 0) continue;
    if (p.rect.y + p.rect.h < lo || p.rect.y > hi) continue;
    rows.push({ id: p.id, y: p.rect.y, h: p.rect.h, x: p.rect.x, w: p.rect.w, label, time: p.meta.time });
  }
  return rows.sort((a, b) => a.y - b.y);
}

function drop(c: Callout): void {
  guard?.forget(c.key);
  c.slot?.release();
  c.plane?.remove();
  c.slot = null;
  c.plane = null;
}

function tryReserve(c: FamilyContext, call: Callout, phone: boolean): void {
  const first = call.rows[0] as CalloutRow;
  const other: Side = call.side === 'start' ? 'end' : 'start';
  for (const side of [call.side, other]) {
    const slot = c.margins.reserve(requestFor(first, side, phone));
    if (slot) {
      call.slot = slot;
      call.side = side;
      memory.set(first.id, side);
      return;
    }
  }
  call.slot = null;
}

function draw(c: FamilyContext, f: FrameContext, call: Callout): void {
  const slot = call.slot;
  const r = slot?.rect;
  const min = f.vp.phone ? PHONE_CALLOUT_MIN_W : CALLOUT_MIN_W;
  if (!slot || !r || r.w < min) {
    if (call.plane && !call.hidden) {
      (call.plane.el as HTMLElement).style.display = 'none';
      call.hidden = true;
    }
    return;
  }
  const first = call.rows[0] as CalloutRow;
  const lang = typeof document === 'undefined' ? undefined : document.documentElement.lang || undefined;
  const time = first.time === undefined ? '' : relativeTime(first.time, Date.now(), lang);
  const side: 'left' | 'right' = r.x + r.w / 2 < (f.strip.left + f.strip.right) / 2 ? 'left' : 'right';
  const key = `${call.signature}|${r.x}|${r.y}|${r.w}|${r.h}|${side}|${f.vp.phone}|${time}|${first.x}|${first.w}`;
  // The shape is kept with the key it was made for; the guard is asked every frame, because scrolling moves a drawn
  // callout on the screen (under the sticky dock, say) while nothing in its key changes. The guard's cache makes a
  // settled frame one string compare.
  if (call.shapeKey !== key || !call.shape) {
    call.shape = calloutShape({ rows: call.rows, slot: r, side, phone: f.vp.phone, name: first.label, time });
    call.shapeKey = key;
  }
  const shape = call.shape;
  const inner = {
    x: shape.rect.x + PAD,
    y: shape.rect.y + PAD,
    w: shape.rect.w - 2 * PAD,
    h: shape.rect.h - 2 * PAD,
  };
  if (guard?.blocked(call.key, f, inner, f.vp.phone)) {
    // It would reach under chrome on the screen: the other side once, then not at all. A callout already drawn keeps
    // its slot and only hides: scrolling carried it under a pinned box, and scrolling will carry it out again.
    if (!call.flipped && !call.plane) {
      call.flipped = true;
      const first = call.rows[0] as CalloutRow;
      call.slot?.release();
      call.side = call.side === 'start' ? 'end' : 'start';
      const slot2 = c.margins.reserve(requestFor(first, call.side, f.vp.phone));
      call.slot = slot2;
      if (slot2) memory.set(first.id, call.side);
    }
    if (call.plane && !call.hidden) {
      (call.plane.el as HTMLElement).style.display = 'none';
      call.hidden = true;
    }
    call.drawn = '';
    return;
  }
  if (call.plane && call.drawn === key && !call.hidden) return;
  if (!call.plane) {
    call.plane = c.plane({ layer: 'margin', kind: 'svg', rect: shape.rect });
    (call.plane.el as HTMLElement).style.transform = f.geometry.planeMatrix(
      shape.rect,
      { lift: 0, stand: 0, yaw: 0, raise: 0 },
      f.cam,
      f.vp,
    );
  } else call.plane.setRect(shape.rect);
  const el = call.plane.el as SVGSVGElement;
  el.style.display = '';
  call.hidden = false;
  call.drawn = key;
  el.setAttribute('class', 'fly-plane fly-co');
  el.replaceChildren();
  const doc = el.ownerDocument;
  const path = doc.createElementNS(SVG_NS, 'path');
  path.setAttribute('class', 'fly-co-line');
  path.setAttribute('d', shape.path);
  el.appendChild(path);
  for (const ring of shape.rings) {
    const dot = doc.createElementNS(SVG_NS, 'circle');
    dot.setAttribute('class', 'fly-co-ring');
    dot.setAttribute('cx', String(ring.x));
    dot.setAttribute('cy', String(ring.y));
    dot.setAttribute('r', String(RING_R));
    el.appendChild(dot);
  }
  const g = doc.createElementNS(SVG_NS, 'g');
  g.setAttribute('class', 'fly-co-text');
  g.setAttribute('data-fly-co-text', '');
  const put = (t: NonNullable<CalloutShape['time']>, cls: string): void => {
    const node = doc.createElementNS(SVG_NS, 'text');
    node.setAttribute('class', cls);
    node.setAttribute('x', String(t.x));
    node.setAttribute('y', String(t.y));
    node.setAttribute('direction', t.dir);
    node.setAttribute('text-anchor', t.anchor);
    if (t.rotate) node.setAttribute('transform', `rotate(90 ${t.x} ${t.y})`);
    node.textContent = t.text;
    g.appendChild(node);
  };
  put(shape.name, 'fly-co-name');
  if (shape.time) put(shape.time, 'fly-co-time');
  el.appendChild(g);
  lastRise = -1;
}

/** The labels rise with the lift: invisible for its first 280 ms, then up into place (REF-F26). */
function applyRise(f: FrameContext): void {
  if (f.cam.rise === lastRise) return;
  lastRise = f.cam.rise;
  const rise = f.cam.rise;
  for (const call of callouts.values()) {
    const g = (call.plane?.el as SVGSVGElement | undefined)?.querySelector('[data-fly-co-text]') as SVGGElement | null;
    if (!g) continue;
    g.style.opacity = String(Math.min(1, Math.max(0, rise)));
    g.style.transform = rise >= 1 ? '' : `translateY(${((1 - rise) * 10).toFixed(2)}px)`;
  }
}

function sync(f: FrameContext): void {
  const c = ctx;
  if (!c) return;
  let rows = rowsOf(f);
  if (f.vp.phone) rows = readingRows(rows, f.cam.focusY);
  const groups = f.vp.phone ? rows.map((r) => [r]) : groupRows(rows);
  const sides = assignSides(groups, memory);
  const wanted = new Map<string, { rows: CalloutRow[]; side: Side }>();
  groups.forEach((g, i) => wanted.set(`c${(g[0] as CalloutRow).id}`, { rows: g, side: sides[i] as Side }));
  for (const [key, call] of callouts) {
    const w = wanted.get(key);
    const signature = w ? w.rows.map((r) => r.id).join(',') : '';
    if (!w || call.signature !== signature) {
      drop(call);
      callouts.delete(key);
    } else call.rows = w.rows;
  }
  for (const [key, w] of wanted) {
    let call = callouts.get(key);
    if (!call) {
      call = {
        key,
        signature: w.rows.map((r) => r.id).join(','),
        rows: w.rows,
        side: w.side,
        slot: null,
        plane: null,
        drawn: '',
        hidden: false,
        flipped: false,
        shape: null,
        shapeKey: '',
      };
      callouts.set(key, call);
      tryReserve(c, call, f.vp.phone);
    }
    draw(c, f, call);
  }
  // Ids forgotten by the window do not pile up in the side memory.
  if (memory.size > 400) {
    const keep = new Set(rows.map((r) => r.id));
    for (const id of memory.keys()) if (!keep.has(id)) memory.delete(id);
  }
  applyRise(f);
}

export const family: DrawingFamily = {
  id: 'callouts',
  minTier: 1,
  mount(c) {
    ctx = c;
    guard = createGuard(c, typeof document === 'undefined' ? null : document);
  },
  layout(f) {
    const c = ctx;
    if (!c) return;
    guard?.sample(f.vp.h);
    for (const call of callouts.values()) call.flipped = false;
    // A callout that found no room is asked again whenever the picture is re-measured.
    for (const call of callouts.values()) {
      if (!call.slot || call.slot.rect.w <= 0) {
        call.slot?.release();
        tryReserve(c, call, f.vp.phone);
      }
    }
  },
  frame(f) {
    sync(f);
    return false;
  },
  unmount() {
    for (const call of callouts.values()) drop(call);
    callouts.clear();
    memory.clear();
    lastRise = -1;
    guard = null;
    ctx = null;
  },
};
