/**
 * Wireframe solids you can throw (Sprint 16, 16; REF-F29, E15, E30): a torus, an icosahedron, a trefoil knot, a sphere,
 * a Möbius strip, a helix, a saddle, a tesseract, a Klein bottle and the spine bead float in the margins, turning on the
 * ambient clock, each named with a dimension on the drawing sheet, and can be grabbed, spun and thrown.
 *
 * A solid is three things. A square canvas tile in the margin layer, facing the camera and floating `SOLID_FLOAT · H`
 * above the sheet, holds the mesh (rotated, projected with a local perspective from the anchor's own depth, its edges
 * sorted by depth: the far ones in the muted ink, the near ones in the ink, 1 px). A lying SVG in the under layer holds
 * what belongs to the sheet: the hatched footprint (no shadow), the leader and the two label lines. A hit region over
 * the solid grabs it (`grab`, then `grabbing`), turns it with the globe's trackball and throws it; the throw decays at
 * 1.6 per second back to the idle turn and rebounds off the slot's edges. All of it lives in a slot asked of the margin
 * lanes (P-7), below the formulas; a solid that gets none, or whose slot meets chrome, is not drawn.
 *
 * Nothing moves at rest: a frame redraws a solid only when the ambient clock turned it, a hand moved it or the picture
 * (size, ink, held) changed, and asks for the next one only while a throw is still spinning or travelling. The mesh
 * and the motion are in `solids/`; this file wires them to the planes, the hit regions and the clock.
 */
import type {
  DocRect,
  DrawingFamily,
  DrawingPlane,
  FamilyContext,
  FrameContext,
  HitRegion,
  Ink,
  MarginRequest,
  MarginSlot,
} from '../types';
import {
  LABEL_H,
  MIN_D,
  MIN_D_PHONE,
  PRIORITY,
  SLOT_TILE,
  createBody,
  dragTo,
  extraSpin,
  floatFor,
  grab,
  makeProjected,
  projectMesh,
  release,
  room,
  solidSlots,
  step,
  tilePose,
  type Body,
  type Projected,
  type SolidSlot,
} from '../solids/dynamics';
import { meshFor, type Mesh } from '../solids/meshes';
import { mayReseat, seat, type SeatMemo } from './graph-math';
import { createGuard, type MarkGuard } from './mark-guard';
import { fitText } from './mark-text';

const SVG_NS = 'http://www.w3.org/2000/svg';
const TEXT_SIZE = 12;
const NAME_BASELINE = 14;
const DIM_BASELINE = 29;
/** The footprint is an ellipse of this height to width on the sheet. */
const FOOT_SQUASH = 0.85;
/** The leader's end under the tile, px. */
const LEADER_GAP = 3;
/** The pointer's grip is a little wider than the drawing, share of its radius. */
const GRIP = 1.12;

interface Screen {
  x: number;
  y: number;
  r: number;
  ok: boolean;
}

interface Solid {
  slot: SolidSlot;
  /** The height the tile floats at, px (a viewport's worth, `floatFor`). */
  float: number;
  mesh: Mesh;
  proj: Projected;
  body: Body;
  slotReq: MarginSlot | null;
  /** The rows and size the slot was asked for. */
  asked: string;
  /** Where and against which sample of chrome the solid last looked for other room (15's seat search). */
  memo: SeatMemo | null;
  tile: DrawingPlane | null;
  sheet: DrawingPlane | null;
  foot: SVGEllipseElement | null;
  leader: SVGLineElement | null;
  unhit: (() => void) | null;
  /** Where the solid is on the screen, for the hit region. */
  screen: Screen;
  hidden: boolean;
  /** Drawn and on the screen in the last frame: only such a solid wants the ambient clock (R5, O-16-4). */
  live: boolean;
  /** What the tile and the sheet were last drawn from. */
  drawKey: string;
  sheetKey: string;
  matrix: string;
  /** The tile and the diameter used by the last frame, for the pointer handlers. */
  d: number;
  tileW: number;
  dirty: boolean;
}

let ctx: FamilyContext | null = null;
let guard: MarkGuard | null = null;
let offTheme: (() => void) | null = null;
let patterns = 0;
const solids = new Map<number, Solid>();

/** The slot a solid asks for on `side`, `dy` px down from its place. */
function askFor(s: Solid, side: 'start' | 'end', phone: boolean, dy = 0): MarginRequest {
  return {
    family: 'solids',
    side,
    y: s.slot.y + dy,
    h: s.slot.h,
    w: s.slot.d * SLOT_TILE,
    // A phone's lane is the gutter and the edge band: the solid there fills the slot and has no room to travel.
    minW: phone ? MIN_D_PHONE : MIN_D * SLOT_TILE,
    priority: PRIORITY,
    // The tile floats above the sheet, so it lands further out on the screen than the sheet under it: its lane is the
    // one at its own height (the integration pass saw tiles granted room that ran 150 px past the viewport's edge).
    z: s.float,
  };
}

const other = (side: 'start' | 'end'): 'start' | 'end' => (side === 'start' ? 'end' : 'start');

function reserve(c: FamilyContext, s: Solid, phone: boolean): void {
  s.asked = `${s.slot.y}|${s.slot.h}|${s.slot.side}`;
  s.memo = null;
  s.slotReq =
    c.margins.reserve(askFor(s, s.slot.side, phone)) ?? c.margins.reserve(askFor(s, other(s.slot.side), phone));
}

/** Shares of the slot's height a solid may move down (or up) its column to find room clear of chrome. */
const SHIFTS = [0, 0.5, 1, -0.5] as const;

/**
 * The diameter a slot of `r` gives and the box on the sheet the solid covers there, reaching up by its float; null when
 * the slot is narrower than the smallest solid worth drawing.
 */
function bodyOf(f: FrameContext, s: Solid, r: DocRect): { d: number; body: DocRect } | null {
  const phone = f.vp.phone;
  const tile = r.w;
  const d = Math.min(s.slot.d, phone && tile < MIN_D_PHONE * SLOT_TILE ? tile : tile / SLOT_TILE);
  if (!(r.w > 0) || d < (phone ? MIN_D_PHONE : MIN_D)) return null;
  // Chrome and the screen's edges are tested against the solid's own footprint, not the whole slot: a slot that fills
  // its lane reaches the lane's edge exactly, which is the viewport's.
  // The solid floats, so on the screen it stands higher up the page than its footprint: the box reaches up by the float.
  const rise = floatFor(f.vp.h) * 1.2 + d * 0.3;
  return { d, body: { x: r.x + (tile - d) / 2, y: r.y + (tile - d) / 2 - rise, w: d, h: d + rise } };
}

/**
 * A solid whose room meets chrome on the screen looks for other room (P-7; 15's seat search): its own side first, then
 * the other, each at its place and a little down or up its column; at most once per `RESEAT_PX` of scroll or new
 * sample of chrome. The first room clear of chrome wins; with none, the solid keeps no slot and is not drawn.
 */
function reseat(c: FamilyContext, f: FrameContext, s: Solid, key: string): void {
  s.memo = { scrollY: f.vp.scrollY, chrome: guard?.count() ?? 0 };
  s.slotReq?.release();
  s.slotReq = null;
  const asks: MarginRequest[] = [];
  for (const side of [s.slot.side, other(s.slot.side)]) {
    for (const k of SHIFTS) asks.push(askFor(s, side, f.vp.phone, Math.round(k * s.slot.h)));
  }
  const got = seat(c, asks, (r) => {
    const b = bodyOf(f, s, r);
    return b !== null && !(guard?.blocked(`solid-${key}:try`, f, b.body, f.vp.phone) ?? false);
  });
  s.slotReq = got?.slot ?? null;
}

function dropSolid(s: Solid, key = ''): void {
  if (key !== '') guard?.forget(`solid-${key}`);
  s.unhit?.();
  s.unhit = null;
  s.slotReq?.release();
  s.slotReq = null;
  s.tile?.remove();
  s.sheet?.remove();
  s.tile = null;
  s.sheet = null;
  s.foot = null;
  s.leader = null;
}

function hide(s: Solid): void {
  s.screen.ok = false;
  s.live = false;
  if (s.hidden) return;
  s.hidden = true;
  for (const plane of [s.tile, s.sheet]) if (plane) (plane.el as HTMLElement).style.display = 'none';
}

function show(s: Solid): void {
  if (!s.hidden) return;
  s.hidden = false;
  for (const plane of [s.tile, s.sheet]) if (plane) (plane.el as HTMLElement).style.display = '';
}

function region(s: Solid, id: number): HitRegion {
  return {
    id: `solids-${id}`,
    cursor: 'grab',
    contains: (vx, vy) => s.screen.ok && Math.hypot(vx - s.screen.x, vy - s.screen.y) <= s.screen.r * GRIP,
    onDown(e) {
      if (!s.screen.ok) return false;
      grab(s.body, e.clientX, e.clientY, e.timeStamp / 1000);
      s.dirty = true;
      ctx?.request('physics');
      return true;
    },
    onMove(e) {
      if (!s.body.held) return;
      dragTo(s.body, e.clientX, e.clientY, e.timeStamp / 1000, s.screen.x, s.screen.y, s.screen.r);
      s.dirty = true;
      ctx?.request('physics');
    },
    onUp(e) {
      release(s.body, e.timeStamp / 1000);
      s.dirty = true;
      ctx?.request('physics');
    },
  };
}

function makeSheet(c: FamilyContext, s: Solid, rect: { x: number; y: number; w: number; h: number }): void {
  const plane = c.plane({ layer: 'under', kind: 'svg', rect });
  s.sheet = plane;
  const el = plane.el as SVGSVGElement;
  el.setAttribute('class', 'fly-plane fly-so');
  const doc = el.ownerDocument;
  const id = `fly-so-hatch-${(patterns += 1)}`;
  const defs = doc.createElementNS(SVG_NS, 'defs');
  const pattern = doc.createElementNS(SVG_NS, 'pattern');
  pattern.setAttribute('id', id);
  pattern.setAttribute('width', '4');
  pattern.setAttribute('height', '4');
  pattern.setAttribute('patternUnits', 'userSpaceOnUse');
  pattern.setAttribute('patternTransform', 'rotate(45)');
  const stroke = doc.createElementNS(SVG_NS, 'line');
  stroke.setAttribute('class', 'fly-so-hatch');
  stroke.setAttribute('x1', '0');
  stroke.setAttribute('y1', '0');
  stroke.setAttribute('x2', '0');
  stroke.setAttribute('y2', '4');
  pattern.appendChild(stroke);
  defs.appendChild(pattern);
  el.appendChild(defs);
  const foot = doc.createElementNS(SVG_NS, 'ellipse');
  foot.setAttribute('class', 'fly-so-foot');
  foot.setAttribute('fill', `url(#${id})`);
  el.appendChild(foot);
  s.foot = foot as SVGEllipseElement;
  const leader = doc.createElementNS(SVG_NS, 'line');
  leader.setAttribute('class', 'fly-so-leader');
  el.appendChild(leader);
  s.leader = leader as SVGLineElement;
  for (const cls of ['fly-so-name', 'fly-so-dim']) {
    const text = doc.createElementNS(SVG_NS, 'text');
    text.setAttribute('class', cls);
    text.setAttribute('text-anchor', 'middle');
    el.appendChild(text);
  }
}

/** The label's two lines: the solid's name (a translated string) and its dimensions (symbols and the page's digits). */
function labelLines(c: FamilyContext, s: Solid): { name: string; dims: string } {
  const name = c.labels[`solids-${s.mesh.id}`] ?? s.mesh.id;
  const dims = s.mesh.dims.map((d) => `${d.sym} ${c.format.number(d.value)}`).join(' · ');
  return { name, dims };
}

function drawSheet(c: FamilyContext, f: FrameContext, s: Solid, w: number, d: number, tile: number, cos: number): void {
  const el = s.sheet?.el as SVGSVGElement | undefined;
  if (!el || !s.foot || !s.leader) return;
  const cx = w / 2 + s.body.ox;
  // The foot is the ground point under the solid: a step up the tile (`-oy`) is a step up the sheet of `cos`.
  const cy = tile / 2 + s.body.oy * cos;
  const rx = d * 0.5;
  const ry = rx * FOOT_SQUASH;
  s.foot.setAttribute('cx', String(round(cx)));
  s.foot.setAttribute('cy', String(round(cy)));
  s.foot.setAttribute('rx', String(round(rx)));
  s.foot.setAttribute('ry', String(round(ry)));
  s.leader.setAttribute('x1', String(round(cx)));
  s.leader.setAttribute('y1', String(round(cy + ry)));
  s.leader.setAttribute('x2', String(round(w / 2)));
  s.leader.setAttribute('y2', String(round(tile + LEADER_GAP)));
  const key = `${w}|${d}|${tile}|${f.vp.rtl}|${c.labels[`solids-${s.mesh.id}`] ?? ''}`;
  if (key === s.sheetKey) return;
  s.sheetKey = key;
  const { name, dims } = labelLines(c, s);
  const texts = el.querySelectorAll('text');
  const lines: Array<[string, number, boolean]> = [
    [fitText(name, w, TEXT_SIZE), NAME_BASELINE, false],
    [fitText(dims, w, TEXT_SIZE, true), DIM_BASELINE, true],
  ];
  lines.forEach(([text, y, numeric], i) => {
    const node = texts[i];
    if (!node) return;
    node.setAttribute('x', String(round(w / 2)));
    node.setAttribute('y', String(round(tile + y)));
    node.setAttribute('direction', numeric ? 'ltr' : f.vp.rtl ? 'rtl' : 'ltr');
    node.textContent = text;
  });
}

const round = (n: number): number => Math.round(n * 100) / 100;

function drawTile(s: Solid, f: FrameContext, d: number, tile: number, scale: number, depth: number): void {
  const g = s.tile?.ctx2d;
  if (!g) return;
  const held = s.body.held;
  g.clearRect(0, 0, tile, tile);
  projectMesh(s.mesh, s.body.q, tile / 2 + s.body.ox, tile / 2 + s.body.oy, d / 2, depth, s.proj);
  const hair = 1 / Math.max(scale, 0.3);
  g.lineCap = 'butt';
  g.lineJoin = 'round';
  const e = s.mesh.edges;
  const xyz = s.proj.xyz;
  const order = s.proj.order;
  const keys = s.proj.keys;
  let k = 0;
  const batch = (to: 'back' | 'front', ink: string, width: number): void => {
    g.beginPath();
    for (; k < order.length; k += 1) {
      const idx = order[k] as number;
      if ((to === 'back') !== (keys[idx] as number) < 0) break;
      const a = (e[2 * idx] as number) * 3;
      const b = (e[2 * idx + 1] as number) * 3;
      g.moveTo(xyz[a] as number, xyz[a + 1] as number);
      g.lineTo(xyz[b] as number, xyz[b + 1] as number);
    }
    g.strokeStyle = ink;
    g.lineWidth = width;
    g.stroke();
  };
  const ink: Ink = f.ink;
  batch('back', ink.muted, hair);
  batch('front', ink.text, held ? hair * 1.5 : hair);
}

function ensure(c: FamilyContext, s: Solid, rect: { x: number; y: number; w: number; h: number }, tile: number): void {
  if (!s.sheet) makeSheet(c, s, rect);
  if (!s.tile) {
    s.tile = c.plane({ layer: 'margin', kind: 'canvas', rect: { x: rect.x, y: rect.y, w: tile, h: tile } });
    (s.tile.el as HTMLElement).setAttribute('class', 'fly-plane fly-so-tile');
  }
  if (!s.unhit) s.unhit = c.hit.add(region(s, s.slot.index));
}

function update(c: FamilyContext, f: FrameContext, s: Solid, key: string): boolean {
  let fit = s.slotReq ? bodyOf(f, s, s.slotReq.rect) : null;
  let clash = fit !== null && (guard?.blocked(`solid-${key}`, f, fit.body, f.vp.phone) ?? false);
  if ((fit === null || clash) && mayReseat(s.memo, f.vp.scrollY, guard?.count() ?? 0)) {
    reseat(c, f, s, key);
    fit = s.slotReq ? bodyOf(f, s, s.slotReq.rect) : null;
    clash = false;
  }
  const slot = s.slotReq;
  if (!slot || fit === null || clash) {
    hide(s);
    return false;
  }
  const r = slot.rect;
  const tile = r.w;
  const d = fit.d;
  const sheetRect = { x: r.x, y: r.y, w: tile, h: Math.min(r.h, tile + LABEL_H) };
  const float = floatFor(f.vp.h);
  const xc = r.x + tile / 2;
  const yc = r.y + tile / 2;
  const pose = tilePose(f.geometry, f.cam, f.vp, xc, yc, tile, float);
  ensure(c, s, sheetRect, tile);
  if (!s.tile || !s.sheet) return false;
  show(s);
  s.d = d;
  s.tileW = tile;
  // The sheet and the tile follow the slot (a slot moves when the picture re-allocates).
  if (
    s.sheet.rect.x !== sheetRect.x ||
    s.sheet.rect.y !== sheetRect.y ||
    s.sheet.rect.w !== sheetRect.w ||
    s.sheet.rect.h !== sheetRect.h
  ) {
    s.sheet.setRect(sheetRect);
  }
  if (s.tile.rect.x !== pose.rect.x || s.tile.rect.y !== pose.rect.y || s.tile.rect.w !== tile)
    s.tile.setRect(pose.rect);
  s.tile.setPose({ lift: pose.lift, stand: pose.stand });
  // Posed in this frame already: the engine writes the same matrix from the next one.
  const matrix = f.geometry.planeMatrix(
    pose.rect,
    { lift: pose.lift, stand: pose.stand, yaw: 0, raise: 0 },
    f.cam,
    f.vp,
  );
  if (matrix !== s.matrix) {
    (s.tile.el as HTMLElement).style.transform = matrix;
    s.matrix = matrix;
  }
  // The solid's middle on the screen: the ground point under it, up the tile by `-oy`, `float + (-oy)·sin` high.
  const up = -s.body.oy;
  const gx = xc + s.body.ox;
  const gy = yc - up * pose.cos;
  const p = f.geometry.project(gx, gy, float + up * pose.sin, f.cam, f.vp);
  s.screen = { x: p.x, y: p.y, r: (d / 2) * p.scale, ok: p.visible && p.scale > 0 };
  const sr = s.screen.r;
  s.live = s.screen.ok && p.x + sr > 0 && p.x - sr < f.vp.w && p.y + sr > 0 && p.y - sr < f.vp.h;
  const opacity = f.cam.rise >= 1 ? '' : String(Math.round(f.cam.rise * 100) / 100);
  (s.tile.el as HTMLElement).style.opacity = opacity;
  (s.sheet.el as unknown as HTMLElement).style.opacity = opacity;
  const drawKey = [
    tile,
    d,
    f.ink.text,
    f.ink.muted,
    s.body.held,
    f.vp.dpr,
    Math.round(p.scale * 50),
    Math.round(p.depth / 20),
  ].join('|');
  // A solid off the screen keeps turning but is not drawn: it is drawn once it comes into view.
  if (s.live && (s.dirty || drawKey !== s.drawKey)) {
    s.dirty = false;
    s.drawKey = drawKey;
    drawTile(s, f, d, tile, p.scale, p.depth);
    drawSheet(c, f, s, tile, d, tile, pose.cos);
  }
  return true;
}

function sync(f: FrameContext): boolean {
  const c = ctx;
  if (!c) return false;
  // Tier 1 is a phone (one solid per 4000 px) or a weak desktop (none); from tier 2 up, every device has them.
  const wanted = f.tier >= 2 || f.vp.phone;
  const want = wanted ? solidSlots(f.strip.top, f.strip.bottom, f.vp.scrollY, f.vp.h, f.vp.phone) : [];
  const keep = new Set(want.map((w) => w.index));
  for (const [index, s] of solids) {
    if (!keep.has(index)) {
      dropSolid(s, String(index));
      solids.delete(index);
    }
  }
  for (const slot of want) {
    if (!solids.has(slot.index)) {
      const mesh = meshFor(slot.id);
      const s: Solid = {
        slot,
        float: floatFor(f.vp.h),
        mesh,
        proj: makeProjected(mesh),
        body: createBody(slot.index, f.time),
        slotReq: null,
        asked: '',
        memo: null,
        tile: null,
        sheet: null,
        foot: null,
        leader: null,
        unhit: null,
        screen: { x: 0, y: 0, r: 0, ok: false },
        hidden: true,
        live: false,
        drawKey: '',
        sheetKey: '',
        matrix: '',
        d: slot.d,
        tileW: slot.d * SLOT_TILE,
        dirty: true,
      };
      solids.set(slot.index, s);
      reserve(c, s, f.vp.phone);
    } else {
      (solids.get(slot.index) as Solid).slot = slot;
    }
  }
  let moving = false;
  for (const [index, s] of solids) {
    const idle = f.ambient ? Math.min(Math.max(f.time - s.body.time, 0), 0.25) : 0;
    s.body.time = f.time;
    const reach = room(s.tileW, s.d);
    const before = s.body.q[0];
    const wasMoving = extraSpin(s.body) > 0 || s.body.vx !== 0 || s.body.vy !== 0;
    if (step(s.body, f.dt, idle, reach, reach)) moving = true;
    // Turned by the clock, a throw or a hand: redraw.
    if (idle > 0 || wasMoving || s.body.q[0] !== before) s.dirty = true;
    update(c, f, s, String(index));
  }
  return moving;
}

export const family: DrawingFamily = {
  id: 'solids',
  minTier: 1,
  // The ambient clock turns the solids, so it is wanted only while one is drawn on the screen or a throw is still moving
  // (R5 amendment, as 11, 14 and 15): a page whose window holds none in view leaves nothing pending at rest. The engine
  // re-reads this after every frame.
  get ambient(): boolean {
    for (const s of solids.values()) {
      if (s.live || s.body.held || extraSpin(s.body) > 0 || s.body.vx !== 0 || s.body.vy !== 0) return true;
    }
    return false;
  },
  mount(c) {
    ctx = c;
    guard = createGuard(c, typeof document === 'undefined' ? null : document);
    offTheme = c.on('theme', () => {
      for (const s of solids.values()) {
        s.dirty = true;
        s.drawKey = '';
      }
      c.request('layout');
    });
  },
  layout(f) {
    const c = ctx;
    if (!c) return;
    guard?.sample(f.vp.h);
    // A slot lost, or never granted, is asked for again whenever the picture is re-measured.
    for (const s of solids.values()) {
      s.float = floatFor(f.vp.h);
      if (!s.slotReq || s.slotReq.rect.w <= 0 || s.asked !== `${s.slot.y}|${s.slot.h}|${s.slot.side}`) {
        s.slotReq?.release();
        reserve(c, s, f.vp.phone);
      }
      s.drawKey = '';
      s.sheetKey = '';
    }
  },
  frame(f) {
    return sync(f);
  },
  unmount() {
    for (const [index, s] of solids) dropSolid(s, String(index));
    solids.clear();
    offTheme?.();
    offTheme = null;
    guard = null;
    ctx = null;
  },
};
