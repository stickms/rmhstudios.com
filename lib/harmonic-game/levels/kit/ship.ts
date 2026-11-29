/**
 * The ship kit (plan H4.0): one consistent MV Saint Ilse interior for chapters 4-7.
 *
 * Pure builders return a `Fragment` (`{ brushes, entities, zones?, portals? }`) in a LOCAL frame and
 * `place(fragment, origin, yaw)` moves it into the level (yaw 0/90/180/270 about Z, origin on the
 * 16-unit grid). Nothing here touches the DOM, `Math.random` or the clock.
 *
 * LOCAL FRAMES (z = 0 is the walking deck, Z up, inches)
 *  - corridor / bulkhead / hatchway / layeredWall: run along +x from x = 0, centred on y = 0.
 *    A corridor of length L covers x 0..L; a hatchway or bulkhead covers x 0..16, so
 *    `corridor(L)` + `hatchway()` placed at x = L + `corridor()` at x = L + 16 butt exactly.
 *  - rooms (cabin, messHall, workshop, engineRoomBay): the interior is x 0..w (depth), y -d/2..d/2,
 *    entered through the OPEN x = 0 face. Place the room against a corridor's outer wall face
 *    (corridor wall outer face = y +-(width/2 + 16)) and cut a `doors` gap in that corridor wall.
 *  - porthole: a wall panel x 0..16 (interior side +x); a sealed view chamber sits behind it at
 *    x -48..0 (keep that volume clear).
 *  - companionway: lower deck at x = 0 (z = 0), upper deck at x = run (z = rise).
 *
 * ERAS. `era: '1971' | '2030' | 'both'` (default '1971') picks the material pair (`ROLE` table) and the
 * light preset: 1971 = steady warm-white ceiling lamps; 2030 = every other lamp dead, a cold flickering
 * emergency glow (a `func_brush` toggled by a `logic_timer`; the baked light itself does not flicker).
 * `'both'` emits every era-dependent brush twice, tagged `layer: 'past'` / `'present'` (H2.1), and both
 * light presets. Layered brushes receive light but cast no shadow (H5.1), so `both` is flatter lit.
 *
 * GRID. Origins and lengths are multiples of 16 and every `box` brush lands on whole units (any yaw,
 * integer origin); only sloped parts (stair slabs, rails, pipes, chamfers) use plane brushes.
 *
 * BUDGETS (`SHIP_BUDGET`, enforced by `ship.test.ts`; one era, brushes in the fragment and
 * `compileLevel`'s `facesBefore`): about 25 brushes / 150 faces per 64 units of corridor, 40-80
 * brushes for a room, 10 for a hatch. `era: 'both'` doubles every era-dependent brush. Dev-ship (the
 * whole loop, ~60 pieces) is the stress case; the vis zones every piece declares keep it cheap.
 */
import {
  box,
  pointLight,
  spotLight,
  v3,
  type BoxFaceName,
  type BrushSource,
  type EntitySource,
  type Vec3,
  type VisPortal,
  type VisSource,
  type VisZone,
} from '../../compiler';
import { modelPath } from '../../assets/models/info';

// ─── types ──────────────────────────────────────────────────────────────────────────────────────

export type Era = '1971' | '2030' | 'both';
export type Yaw = 0 | 90 | 180 | 270;

export interface Fragment {
  brushes: BrushSource[];
  entities: EntitySource[];
  /** Vis zones (H5.2) in the fragment's frame; feed `visOf(...)`. */
  zones?: VisZone[];
  portals?: VisPortal[];
}

/** Dimensions every piece shares (inches). */
export const SHIP = {
  /** Thickness of walls, decks, ceilings and bulkheads. */
  wall: 16,
  corridorWidth: 64,
  corridorHeight: 104,
  /** Doorway / hatch opening (clear, above the coaming). */
  openingWidth: 48,
  openingHeight: 96,
  /** Raised watertight-door sill the player steps over. */
  coaming: 8,
  /** Top of the green lower wall band. */
  bandHeight: 40,
  /** Spacing of structural frames in a corridor. */
  ribEvery: 64,
  /** Spacing of ceiling lamps in a corridor. */
  lampEvery: 96,
  /** Deck-to-deck height of a companionway with the default corridor height. */
  deckRise: 120,
} as const;

/** Documented ceilings (brushes / faces) per piece in its default configuration, one era. */
export const SHIP_BUDGET = {
  /** Length 64, default width/height. `faces` is compileLevel's `facesBefore` (before H5.2 culling). */
  corridor64: { brushes: 30, faces: 190 },
  /** Each further 64 units of corridor (frames, lamp, fittings). */
  corridorPerRib: { brushes: 25, faces: 150 },
  hatchway: { brushes: 10, faces: 80 },
  bulkhead: { brushes: 6, faces: 32 },
  junction: { brushes: 12, faces: 70 },
  companionway: { brushes: 45, faces: 280 },
  cabin: { brushes: 50, faces: 290 },
  messHall: { brushes: 60, faces: 350 },
  workshop: { brushes: 70, faces: 410 },
  engineRoomBay: { brushes: 80, faces: 550 },
  porthole: { brushes: 20, faces: 110 },
  rail: { brushes: 8, faces: 40 },
  layeredWall: { brushes: 14, faces: 84 },
} as const;

// ─── materials by role ──────────────────────────────────────────────────────────────────────────

/** Material roles and their 1971 / 2030 pair. Chapters may reference the table for hand-built brushes. */
export const ROLE = {
  wall: ['harmonic/paint_white_1971', 'harmonic/paint_white_2030'],
  ceiling: ['harmonic/paint_white_1971', 'harmonic/paint_white_2030'],
  band: ['harmonic/enamel_green_1971', 'harmonic/enamel_green_2030'],
  deck: ['harmonic/linoleum_1971', 'harmonic/linoleum_2030'],
  frame: ['harmonic/steel_plate', 'harmonic/steel_rust'],
  pipe: ['harmonic/enamel_green_1971', 'harmonic/steel_rust'],
  steel: ['harmonic/steel_plate', 'harmonic/steel_plate'],
  grate: ['harmonic/grating', 'harmonic/grating'],
  wood: ['harmonic/wood_deck', 'harmonic/wood_deck'],
  hazard: ['harmonic/hazard_stripe', 'harmonic/hazard_stripe'],
  glass: ['harmonic/glass', 'harmonic/glass'],
  lamp: ['harmonic/lamp_warm', 'harmonic/lamp_cold'],
  ice: ['harmonic/ice', 'harmonic/ice'],
  snow: ['harmonic/snow', 'harmonic/snow'],
  nodraw: ['harmonic/nodraw', 'harmonic/nodraw'],
  enamel: ['harmonic/enamel_green_1971', 'harmonic/enamel_green_2030'],
  bulk: ['harmonic/paint_white_1971', 'harmonic/paint_white_2030'],
} as const;
export type Role = keyof typeof ROLE;

export const eraMaterial = (role: Role, era: '1971' | '2030'): string =>
  ROLE[role][era === '1971' ? 0 : 1];

/** Light presets (sRGB 0..255). */
export const LIGHT = {
  '1971': {
    color: [255, 238, 210] as [number, number, number],
    intensity: 0.9,
    radius: 320,
    falloff: 120,
    bounce: 0.35,
  },
  '2030': {
    color: [150, 190, 255] as [number, number, number],
    intensity: 0.7,
    radius: 240,
    falloff: 90,
    bounce: 0.2,
  },
  /** Flicker: random gap between toggles of an emergency glow, seconds. */
  flicker: [0.12, 2.6] as const,
} as const;

// ─── geometry helpers ───────────────────────────────────────────────────────────────────────────

const clean = (n: number): number => (Math.abs(n) < 1e-9 ? 0 : Math.round(n * 1e6) / 1e6);
const dot = (a: Vec3, b: Vec3): number => a.x * b.x + a.y * b.y + a.z * b.z;
const cross = (a: Vec3, b: Vec3): Vec3 =>
  v3(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x);
const unit = (a: Vec3): Vec3 => {
  const l = Math.hypot(a.x, a.y, a.z);
  return v3(a.x / l, a.y / l, a.z / l);
};

type FaceRoles = Partial<Record<BoxFaceName, Role>>;
type Mk = (res: (r: Role) => string) => BrushSource;

/** Collects brushes/entities for one era choice. */
class Builder {
  brushes: BrushSource[] = [];
  entities: EntitySource[] = [];
  zones: VisZone[] = [];
  constructor(readonly era: Era) {}

  /** Eras this builder emits, with the layer tag each carries. */
  get eras(): { era: '1971' | '2030'; layer?: 'past' | 'present' }[] {
    if (this.era === 'both')
      return [
        { era: '1971', layer: 'past' },
        { era: '2030', layer: 'present' },
      ];
    return [{ era: this.era }];
  }

  /** Adds a brush made by `mk`; in `both`, a pair tagged by layer unless both eras give the same brush. */
  add(mk: Mk): void {
    if (this.era !== 'both') {
      this.brushes.push(mk((r) => eraMaterial(r, this.era as '1971' | '2030')));
      return;
    }
    const a = mk((r) => eraMaterial(r, '1971'));
    const c = mk((r) => eraMaterial(r, '2030'));
    if (JSON.stringify(a) === JSON.stringify(c)) this.brushes.push(a);
    else this.brushes.push({ ...a, layer: 'past' }, { ...c, layer: 'present' });
  }

  box(
    min: Vec3,
    max: Vec3,
    role: Role,
    faces?: FaceRoles,
    contents?: BrushSource['contents'],
  ): void {
    this.add((res) => {
      const f: BrushSource['faces'] = {};
      for (const [k, r] of Object.entries(faces ?? {}))
        f[k as BoxFaceName] = { material: res(r as Role) };
      return box(min, max, res(role), {
        ...(faces ? { faces: f } : {}),
        ...(contents ? { contents } : {}),
      });
    });
  }

  /** A plane brush (planes given with unit-ish normals). */
  planes(planes: { normal: Vec3; dist: number }[], role: Role): void {
    this.add((res) => ({
      planes: planes.map((p) => ({ normal: p.normal, dist: p.dist })),
      material: res(role),
    }));
  }

  /** A straight tube (n-gon) from A to B; `r` is the circumradius. */
  tube(a: Vec3, b: Vec3, r: number, sides: number, role: Role): void {
    const d = unit(v3(b.x - a.x, b.y - a.y, b.z - a.z));
    const h = Math.abs(d.z) < 0.9 ? v3(0, 0, 1) : v3(1, 0, 0);
    const u = unit(cross(h, d));
    const w = cross(d, u);
    const apothem = r * Math.cos(Math.PI / sides);
    const pl: { normal: Vec3; dist: number }[] = [
      { normal: d, dist: dot(d, b) },
      { normal: v3(-d.x, -d.y, -d.z), dist: -dot(d, a) },
    ];
    for (let k = 0; k < sides; k++) {
      const t = ((k + 0.5) * 2 * Math.PI) / sides;
      const n = v3(
        u.x * Math.cos(t) + w.x * Math.sin(t),
        u.y * Math.cos(t) + w.y * Math.sin(t),
        u.z * Math.cos(t) + w.z * Math.sin(t),
      );
      pl.push({ normal: v3(clean(n.x), clean(n.y), clean(n.z)), dist: clean(dot(n, a) + apothem) });
    }
    this.planes(
      pl.map((p) => ({
        normal: v3(clean(p.normal.x), clean(p.normal.y), clean(p.normal.z)),
        dist: clean(p.dist),
      })),
      role,
    );
  }

  /** A wall-like slab split into the green lower band (z < `bandHeight`) and the cream upper part. */
  wall(min: Vec3, max: Vec3, faces?: FaceRoles): void {
    const bh = SHIP.bandHeight;
    if (max.z <= bh) {
      this.box(min, max, 'band', faces);
    } else if (min.z >= bh) {
      this.box(min, max, 'wall', faces);
    } else {
      this.box(min, v3(max.x, max.y, bh), 'band', faces);
      this.box(v3(min.x, min.y, bh), max, 'wall', faces);
    }
  }

  entity(e: EntitySource): void {
    this.entities.push(e);
  }

  done(): Fragment {
    return {
      brushes: this.brushes,
      entities: this.entities,
      ...(this.zones.length ? { zones: this.zones } : {}),
    };
  }
}

const half = (n: number): number => n / 2;

// ─── lamps ──────────────────────────────────────────────────────────────────────────────────────

interface LampSpec {
  x: number;
  y: number;
  /** Ceiling underside z. */
  z: number;
  /** Index, for the sparse 2030 pattern and unique names. */
  i: number;
  name: string;
}

/** A ceiling lamp fixture (housing + glow + light) per era; the 2030 preset lights every other slot. */
function lamp(b: Builder, raw: LampSpec): void {
  const s = {
    ...raw,
    x: Math.round(raw.x / 2) * 2,
    y: Math.round(raw.y / 2) * 2,
    z: Math.round(raw.z),
  };
  b.box(v3(s.x - 10, s.y - 5, s.z - 4), v3(s.x + 10, s.y + 5, s.z), 'steel');
  for (const { era, layer } of b.eras) {
    const lit = era === '1971' || s.i % 2 === 0;
    if (!lit) continue;
    const preset = LIGHT[era];
    const min = v3(s.x - 8, s.y - 3, s.z - 6);
    const max = v3(s.x + 8, s.y + 3, s.z - 4);
    const mat = eraMaterial('lamp', era);
    const glow: BrushSource = box(min, max, mat);
    if (era === '2030') {
      const flicker = s.i % 4 === 0;
      const gname = `${s.name}_glow${s.i}`;
      b.entity({
        classname: 'func_brush',
        keys: { targetname: gname, solidity: '1' },
        ...(layer ? { layer } : {}),
        brushes: [glow],
      });
      if (flicker)
        b.entity({
          classname: 'logic_timer',
          keys: {
            targetname: `${gname}_timer`,
            UseRandomTime: '1',
            LowerRandomBound: String(LIGHT.flicker[0]),
            UpperRandomBound: String(LIGHT.flicker[1]),
          },
          outputs: [`OnTimer ${gname},Toggle,,0,-1`],
        });
    } else {
      b.brushes.push(layer ? { ...glow, layer } : glow);
    }
    b.entity(
      pointLight({
        origin: v3(s.x, s.y, s.z - 12),
        color: preset.color,
        intensity: preset.intensity,
        radius: preset.radius,
        falloff: preset.falloff,
        bounce: preset.bounce,
        size: 8,
      }),
    );
  }
}

// ─── corridor ───────────────────────────────────────────────────────────────────────────────────

export interface DoorGap {
  /** Centre along the corridor, from its start. */
  at: number;
  side: 'left' | 'right';
  width?: number;
  height?: number;
}

export interface CorridorOptions {
  length: number;
  width?: number;
  height?: number;
  era?: Era;
  /** Structural frames every N units (0 = none). Default 64. */
  ribEvery?: number;
  /** Ceiling lamps every N units (0 = none). Default 96. */
  lampEvery?: number;
  /** Doorways cut into the side walls (rooms attach here). */
  doors?: DoorGap[];
  /** Overhead pipes and cable tray. Default true. */
  fittings?: boolean;
  name?: string;
}

/**
 * A corridor: deck, side walls (green band below, cream above, steel trim), ceiling, a frame every
 * `ribEvery`, overhead pipes + cable tray, ceiling lamps. Open at both ends.
 */
export function corridor(o: CorridorOptions): Fragment {
  const L = o.length;
  const W = o.width ?? SHIP.corridorWidth;
  const H = o.height ?? SHIP.corridorHeight;
  const T = SHIP.wall;
  const b = new Builder(o.era ?? '1971');
  const name = o.name ?? 'corridor';
  const hw = half(W);
  if (L % 16 || W % 16 || W < 48)
    throw new Error('corridor: length/width must be multiples of 16, width >= 48');

  b.box(v3(0, -hw - T, -T), v3(L, hw + T, 0), 'deck', { top: 'deck' });
  b.box(v3(0, -hw - T, H), v3(L, hw + T, H + T), 'ceiling');

  const doors = o.doors ?? [];
  const gaps = (side: 'left' | 'right') =>
    doors
      .filter((d) => d.side === side)
      .map((d) => ({
        a: d.at - (d.width ?? SHIP.openingWidth) / 2,
        b: d.at + (d.width ?? SHIP.openingWidth) / 2,
        h: d.height ?? SHIP.openingHeight,
      }))
      .sort((p, q) => p.a - q.a);
  for (const side of ['left', 'right'] as const) {
    const s = side === 'left' ? 1 : -1;
    const y0 = s > 0 ? hw : -hw - T;
    const y1 = s > 0 ? hw + T : -hw;
    let cursor = 0;
    const jamb = (dir: 'east' | 'west'): FaceRoles => ({ [dir]: 'frame' });
    for (const g of gaps(side)) {
      if (g.a > cursor) b.wall(v3(cursor, y0, 0), v3(g.a, y1, H), jamb('east'));
      b.wall(v3(g.a, y0, g.h), v3(g.b, y1, H), { bottom: 'frame' });
      // raised sill with a hazard top
      b.box(v3(g.a, y0, 0), v3(g.b, y1, SHIP.coaming), 'frame', { top: 'hazard' });
      cursor = g.b;
      void jamb;
    }
    // faces of the segment after a gap face the gap with their west side
    if (cursor < L)
      b.wall(v3(cursor, y0, 0), v3(L, y1, H), cursor > 0 ? { west: 'frame' } : undefined);
    // steel trim along the band line (broken by doorways)
    let tc = 0;
    const ty0 = s > 0 ? hw - 2 : -hw;
    const ty1 = s > 0 ? hw : -hw + 2;
    const tz0 = SHIP.bandHeight - 2;
    for (const g of [...gaps(side), { a: L, b: L, h: 0 }]) {
      if (g.a > tc) b.box(v3(tc, ty0, tz0), v3(g.a, ty1, tz0 + 4), 'frame');
      tc = g.b;
    }
  }

  const rib = o.ribEvery ?? SHIP.ribEvery;
  const inGap = (x0: number, x1: number): boolean =>
    doors.some(
      (d) =>
        x1 > d.at - (d.width ?? SHIP.openingWidth) / 2 - 8 &&
        x0 < d.at + (d.width ?? SHIP.openingWidth) / 2 + 8,
    );
  const ribs: number[] = [];
  if (rib > 0) for (let x = rib / 2; x < L; x += rib) ribs.push(x);
  for (const x of ribs) {
    const x0 = x - 4;
    const x1 = x + 4;
    b.box(v3(x0, -hw, H - 6), v3(x1, hw, H), 'frame');
    if (!inGap(x0, x1)) {
      b.box(v3(x0, -hw, 0), v3(x1, -hw + 6, H - 6), 'frame');
      b.box(v3(x0, hw - 6, 0), v3(x1, hw, H - 6), 'frame');
    }
  }

  if (o.fittings !== false && H >= 96) {
    const px = [0, L];
    const lowPipe = H - 18;
    b.tube(v3(px[0], -hw + 6, lowPipe), v3(px[1], -hw + 6, lowPipe), 2.5, 8, 'pipe');
    b.tube(v3(px[0], -hw + 6, H - 6), v3(px[1], -hw + 6, H - 6), 4, 8, 'pipe');
    b.tube(v3(px[0], hw - 6, H - 6), v3(px[1], hw - 6, H - 6), 3, 8, 'pipe');
    // cable tray down the middle: floor, two sides, cable bundles
    if (W >= 64) {
      const tz = H - 10;
      b.box(v3(0, -12, tz), v3(L, 12, tz + 2), 'frame');
      b.box(v3(0, -12, tz + 2), v3(L, -10, tz + 5), 'frame');
      b.box(v3(0, 10, tz + 2), v3(L, 12, tz + 5), 'frame');
      b.box(v3(0, -8, tz + 2), v3(L, -2, tz + 4), 'steel');
      b.box(v3(0, 1, tz + 2), v3(L, 7, tz + 4), 'steel');
      for (const x of ribs) {
        b.box(v3(x - 1, -11, tz + 5), v3(x + 1, 11, H), 'frame');
        b.box(v3(x - 3, -hw + 4, H - 14), v3(x + 3, -hw + 12, H - 12), 'frame');
      }
    }
  }

  const lampEvery = o.lampEvery ?? SHIP.lampEvery;
  if (lampEvery > 0) {
    let i = 0;
    for (let x = lampEvery / 2; x < L; x += lampEvery, i++) {
      const nearRib = ribs.some((r) => Math.abs(r - x) < 12);
      lamp(b, { x: nearRib ? x + 16 : x, y: 0, z: H - 8, i, name });
    }
  }
  b.zones.push({ name, min: v3(0, -hw - T, -T), max: v3(L, hw + T, H + T) });
  return b.done();
}

// ─── junction ───────────────────────────────────────────────────────────────────────────────────

export type Side = 'west' | 'east' | 'north' | 'south';

export interface JunctionOptions {
  /** Which sides connect to a corridor; the others are walled. Default all four. */
  open?: Side[];
  width?: number;
  height?: number;
  era?: Era;
  name?: string;
}

/**
 * A square corner / tee / cross, interior x 0..width, y -width/2..width/2 (axis-aligned: place with
 * yaw 0 and name the open sides in world terms). Corridors butt onto it: a west corridor ends at x = 0
 * (its local +x pointing east), a north corridor starts at y = width/2. Where two open sides are
 * adjacent the corridors share the inner-corner wall cell (identical material).
 */
export function junction(o: JunctionOptions = {}): Fragment {
  const W = o.width ?? SHIP.corridorWidth;
  const H = o.height ?? SHIP.corridorHeight;
  const T = SHIP.wall;
  const hw = half(W);
  const open = new Set<Side>(o.open ?? ['west', 'east', 'north', 'south']);
  const b = new Builder(o.era ?? '1971');
  const name = o.name ?? 'junction';
  b.box(v3(0, -hw, -T), v3(W, hw, 0), 'deck', { top: 'deck' });
  b.box(v3(0, -hw, H), v3(W, hw, H + T), 'ceiling');
  const x0 = open.has('west') ? 0 : -T;
  const x1 = open.has('east') ? W : W + T;
  const post = (min: Vec3, max: Vec3, face: BoxFaceName): void => {
    b.wall(min, max, { [face]: 'frame' });
    b.box(v3(min.x, min.y, -T), v3(max.x, max.y, 0), 'deck');
    b.box(v3(min.x, min.y, H), v3(max.x, max.y, H + T), 'ceiling');
  };
  if (!open.has('north')) post(v3(x0, hw, 0), v3(x1, hw + T, H), 'bottom');
  if (!open.has('south')) post(v3(x0, -hw - T, 0), v3(x1, -hw, H), 'bottom');
  if (!open.has('west')) post(v3(-T, -hw, 0), v3(0, hw, H), 'bottom');
  if (!open.has('east')) post(v3(W, -hw, 0), v3(W + T, hw, H), 'bottom');
  // corner posts of steel, so every corner reads as a frame
  for (const [cx, cy] of [
    [0, hw],
    [W, hw],
    [0, -hw],
    [W, -hw],
  ] as const) {
    const sx = cx === 0 ? 1 : -1;
    const sy = cy > 0 ? -1 : 1;
    const ax = Math.min(cx, cx + sx * 6);
    const ay = Math.min(cy, cy + sy * 6);
    b.box(v3(ax, ay, 0), v3(ax + 6, ay + 6, H), 'frame');
  }
  b.box(v3(0, -hw, H - 6), v3(W, hw, H), 'frame');
  lamp(b, { x: W / 2, y: 0, z: H - 8, i: 0, name });
  b.zones.push({ name, min: v3(0, -hw, -T), max: v3(W, hw, H + T) });
  return b.done();
}

// ─── bulkhead / hatchway ────────────────────────────────────────────────────────────────────────

export type DoorState = 'open' | 'closed' | 'func_door';

export interface BulkheadOptions {
  /** Clear width of the corridor this closes (its walls extend 16 beyond). Default 64. */
  w?: number;
  /** Clear height. Default 104. */
  h?: number;
  /** Absent = a solid bulkhead plate; otherwise an opening with a raised coaming and a door. */
  door?: DoorState;
  era?: Era;
  name?: string;
}

/**
 * A full cross-section partition 16 deep (x 0..16): deck and ceiling slabs, wall blocks to the
 * corridor's outer walls, and (with `door`) a 48 x 96 opening over a raised coaming. `func_door`
 * slides toward local +y into the wall and is named `name` (default `hatch`).
 */
export function bulkhead(o: BulkheadOptions = {}): Fragment {
  const W = o.w ?? SHIP.corridorWidth;
  const H = o.h ?? SHIP.corridorHeight;
  const T = SHIP.wall;
  const hw = half(W);
  const ow = half(SHIP.openingWidth);
  const name = o.name ?? 'hatch';
  const b = new Builder(o.era ?? '1971');
  b.box(v3(0, -hw - T, -T), v3(T, hw + T, 0), 'deck', { top: 'deck' });
  b.box(v3(0, -hw - T, H), v3(T, hw + T, H + T), 'ceiling');
  if (!o.door) {
    b.wall(v3(0, -hw - T, 0), v3(T, hw + T, H));
  } else {
    b.wall(v3(0, ow, 0), v3(T, hw + T, H), { south: 'frame' });
    b.wall(v3(0, -hw - T, 0), v3(T, -ow, H), { north: 'frame' });
    b.wall(v3(0, -ow, SHIP.openingHeight), v3(T, ow, H), { bottom: 'frame' });
    b.box(v3(0, -ow, 0), v3(T, ow, SHIP.coaming), 'frame', { top: 'hazard' });
    const leaf = (): BrushSource[] => {
      const z0 = SHIP.coaming;
      const z1 = SHIP.openingHeight;
      const out: BrushSource[] = [
        box(v3(4, -ow - 2, z0), v3(12, ow + 2, z1), eraMaterial('steel', '1971')),
      ];
      return out;
    };
    const wheel = (): BrushSource => {
      const bb = new Builder('1971');
      bb.tube(v3(12, 0, 48), v3(15, 0, 48), 9, 8, 'frame');
      return bb.brushes[0];
    };
    if (o.door === 'closed') {
      for (const br of leaf()) b.brushes.push(br);
      b.brushes.push(wheel());
    } else if (o.door === 'func_door') {
      b.entity({
        classname: 'func_door',
        angles: v3(0, 0, 0),
        keys: {
          targetname: name,
          movedir: '0 90 0',
          speed: '96',
          wait: '-1',
          lip: '0',
          spawnflags: '256',
        },
        brushes: [...leaf(), wheel()],
      });
    }
  }
  b.zones.push({ name, min: v3(0, -hw - T, -T), max: v3(T, hw + T, H + T) });
  return b.done();
}

export interface HatchwayOptions {
  door?: DoorState;
  name?: string;
  era?: Era;
  /** Corridor width / height it closes. */
  width?: number;
  height?: number;
}

/** A watertight hatch in a corridor cross-section: `bulkhead` with the door defaulting to open. */
export function hatchway(o: HatchwayOptions = {}): Fragment {
  return bulkhead({ w: o.width, h: o.height, door: o.door ?? 'open', era: o.era, name: o.name });
}

// ─── companionway ───────────────────────────────────────────────────────────────────────────────

export interface CompanionwayOptions {
  /** Height gained (multiple of 8). Default `SHIP.deckRise` (one deck). */
  rise?: number;
  /** Horizontal length (multiple of 16; run/steps must be an integer). Default 2 x rise; run / (rise/8 + 1) must be whole. */
  run?: number;
  width?: number;
  height?: number;
  era?: Era;
  name?: string;
}

/**
 * A steel stair between decks: steps rise 8 each, enclosed by side walls and a sloped ceiling that
 * keeps the corridor's headroom, with a handrail on both walls. Lower deck at x = 0, upper at x = run.
 */
export function companionway(o: CompanionwayOptions = {}): Fragment {
  const rise = o.rise ?? SHIP.deckRise;
  const run = o.run ?? SHIP.deckRise * 2;
  const W = o.width ?? SHIP.corridorWidth;
  const H = o.height ?? SHIP.corridorHeight;
  const T = SHIP.wall;
  const hw = half(W);
  const steps = rise / 8;
  /** The Source step-up probe lifts the hull 18, so the stair ceiling floats 16 above the corridor's. */
  const STEP_HEADROOM = 16;
  // The first tread is double deep: a hull standing on step 1 must clear the lower corridor's ceiling
  // while the step-up probe lifts it, so step 1 starts one tread further in.
  const tread = run / (steps + 1);
  if (!Number.isInteger(steps) || !Number.isInteger(tread))
    throw new Error('companionway: rise % 8 and run/(rise/8 + 1) must be whole');
  const k = 8 / tread;
  const lastNose = steps * tread;
  const name = o.name ?? 'stair';
  const b = new Builder(o.era ?? '1971');
  for (let i = 0; i < steps; i++) {
    const x0 = i === 0 ? 0 : (i + 1) * tread;
    const x1 = (i + 2) * tread;
    b.box(v3(x0, -hw, -T), v3(x1, hw, (i + 1) * 8), 'frame', { top: 'grate' });
  }
  // side walls: green band along the slope + cream above, plus the structural block under it
  for (const s of [1, -1]) {
    const y0 = s > 0 ? hw : -hw - T;
    const y1 = s > 0 ? hw + T : -hw;
    const slope = (z: number): { normal: Vec3; dist: number } => ({
      normal: v3(-k, 0, 1),
      dist: z,
    });
    const base = (): { normal: Vec3; dist: number }[] => [
      { normal: v3(1, 0, 0), dist: run },
      { normal: v3(-1, 0, 0), dist: 0 },
      { normal: v3(0, 1, 0), dist: y1 },
      { normal: v3(0, -1, 0), dist: -y0 },
    ];
    b.planes([...base(), { normal: v3(0, 0, -1), dist: T }, slope(SHIP.bandHeight)], 'band');
    b.planes(
      [
        ...base(),
        { normal: v3(0, 0, 1), dist: rise + H + 3 * T },
        { normal: v3(k, 0, -1), dist: -SHIP.bandHeight },
      ],
      'wall',
    );
  }
  // sloped ceiling slab above the headroom line z = H + k x
  const ceil = (): { normal: Vec3; dist: number }[] => [
    { normal: v3(1, 0, 0), dist: run },
    { normal: v3(-1, 0, 0), dist: 0 },
    { normal: v3(0, 1, 0), dist: hw + T },
    { normal: v3(0, -1, 0), dist: hw + T },
    { normal: v3(0, 0, 1), dist: rise + H + 3 * T },
    { normal: v3(k, 0, -1), dist: -(H + STEP_HEADROOM) },
  ];
  b.planes(ceil(), 'ceiling');
  // handrails and posts
  for (const s of [1, -1]) {
    const y = s * (hw - 4);
    b.tube(v3(0, y, 34), v3(lastNose, y, rise + 34), 1.5, 6, 'frame');
    b.tube(v3(0, y, 16), v3(lastNose, y, rise + 16), 1, 6, 'frame');
    for (let i = 0; i < steps; i += 3) {
      const x = (i + 1) * tread;
      b.box(v3(x, y - 1, (i + 1) * 8), v3(x + 2, y + 1, (i + 1) * 8 + 34), 'frame');
    }
  }
  const lx = run / 2;
  lamp(b, { x: lx, y: 0, z: H + STEP_HEADROOM + k * lx - 8, i: 0, name });
  b.zones.push({ name, min: v3(0, -hw - T, -T), max: v3(run, hw + T, rise + H + 3 * T) });
  return b.done();
}

// ─── rail ───────────────────────────────────────────────────────────────────────────────────────

export interface RailOptions {
  length: number;
  height?: number;
  era?: Era;
}

/** A guard rail along +x (posts every 32, top and mid bars); a 2-wide footprint centred on y = 0. */
export function rail(o: RailOptions): Fragment {
  const h = o.height ?? 36;
  const b = new Builder(o.era ?? '1971');
  for (let x = 0; x <= o.length; x += 32) {
    const x0 = Math.min(x, o.length - 2);
    b.box(v3(x0, -1, 0), v3(x0 + 2, 1, h), 'frame');
  }
  b.box(v3(0, -1, h), v3(o.length, 1, h + 2), 'frame');
  b.box(v3(0, -1, h / 2), v3(o.length, 1, h / 2 + 2), 'frame');
  return b.done();
}

// ─── porthole ───────────────────────────────────────────────────────────────────────────────────

export type PortholeView = 'sea' | 'ice' | 'void';

export interface PortholeOptions {
  /** Wall panel width (y span). Default 64. */
  w?: number;
  h?: number;
  view?: PortholeView;
  era?: Era;
  name?: string;
  /** Aperture centre height. Default 56. */
  at?: number;
}

/**
 * A wall panel x 0..16 with a 24 x 24 chamfered porthole, a glass pane and a sealed view chamber
 * behind it (x -48..0, light inside). Interior side is +x.
 */
export function porthole(o: PortholeOptions = {}): Fragment {
  const W = o.w ?? 64;
  const H = o.h ?? SHIP.corridorHeight;
  const T = SHIP.wall;
  const hw = half(W);
  const c = o.at ?? 56;
  const view = o.view ?? 'sea';
  const b = new Builder(o.era ?? '1971');
  const z0 = c - 12;
  const z1 = c + 12;
  const wallBox = (min: Vec3, max: Vec3, faces: FaceRoles) => b.wall(min, max, faces);
  wallBox(v3(0, -hw, 0), v3(T, hw, z0), { top: 'frame' });
  wallBox(v3(0, -hw, z1), v3(T, hw, H), { bottom: 'frame' });
  wallBox(v3(0, -hw, z0), v3(T, -12, z1), { north: 'frame' });
  wallBox(v3(0, 12, z0), v3(T, hw, z1), { south: 'frame' });
  // chamfers: triangular prisms in the four corners of the square aperture
  const tri = (sy: number, sz: number): void => {
    const yc = sy * 12;
    const zc = sz > 0 ? z1 : z0;
    b.planes(
      [
        { normal: v3(1, 0, 0), dist: T },
        { normal: v3(-1, 0, 0), dist: 0 },
        { normal: v3(0, sy, 0), dist: sy * yc },
        { normal: v3(0, 0, sz), dist: sz * zc },
        { normal: v3(0, -sy, -sz), dist: -(sy * (yc - sy * 7) + sz * zc) },
      ],
      'frame',
    );
  };
  tri(1, 1);
  tri(-1, 1);
  tri(1, -1);
  tri(-1, -1);
  b.box(v3(7, -12, z0), v3(9, 12, z1), 'glass', undefined, 'window');
  // view chamber
  const back = view === 'void' ? 'nodraw' : view === 'ice' ? 'snow' : 'ice';
  const floor = view === 'void' ? 'nodraw' : view === 'ice' ? 'snow' : 'ice';
  const cz0 = z0 - 16;
  const cz1 = z1 + 16;
  b.box(v3(-48, -40, cz0 - 8), v3(0, 40, cz0), floor);
  b.box(v3(-48, -40, cz1), v3(0, 40, cz1 + 8), back);
  b.box(v3(-56, -48, cz0 - 8), v3(-48, 48, cz1 + 8), back);
  b.box(v3(-48, -48, cz0 - 8), v3(0, -40, cz1 + 8), back);
  b.box(v3(-48, 40, cz0 - 8), v3(0, 48, cz1 + 8), back);
  if (view !== 'void') {
    b.entity(
      pointLight({
        origin: v3(-24, 0, c),
        color: view === 'ice' ? [225, 235, 250] : [170, 200, 235],
        intensity: view === 'ice' ? 1.4 : 1.0,
        radius: 200,
        falloff: 60,
        bounce: 0.5,
        size: 12,
      }),
    );
  }
  b.zones.push({ name: o.name ?? 'porthole', min: v3(-56, -hw, 0), max: v3(T, hw, H) });
  return b.done();
}

// ─── rooms ──────────────────────────────────────────────────────────────────────────────────────

interface RoomShell {
  w: number;
  d: number;
  h: number;
}

/** Floor, ceiling and the three closed walls of a room (the x = 0 face stays open); far wall optionally a porthole. */
function shell(b: Builder, r: RoomShell, farPorthole?: PortholeOptions): void {
  const { w, d, h } = r;
  const T = SHIP.wall;
  const hd = half(d);
  b.box(v3(0, -hd - T, -T), v3(w + T, hd + T, 0), 'deck', { top: 'deck' });
  b.box(v3(0, -hd - T, h), v3(w + T, hd + T, h + T), 'ceiling');
  b.wall(v3(0, hd, 0), v3(w, hd + T, h));
  b.wall(v3(0, -hd - T, 0), v3(w, -hd, h));
  if (farPorthole) {
    const p = place(
      porthole({ ...farPorthole, w: d + 2 * T, h, era: b.era }),
      v3(w + T, 0, 0),
      180,
    );
    b.brushes.push(...p.brushes);
    b.entities.push(...p.entities);
  } else {
    b.wall(v3(w, -hd - T, 0), v3(w + T, hd + T, h));
  }
  b.zones.push({
    name: '',
    min: v3(0, -hd - T, -T),
    max: v3(w + T + (farPorthole ? 56 : 0), hd + T, h + T),
  });
}

const prop = (name: string, at: Vec3, yaw: number): EntitySource => ({
  classname: 'prop_dynamic',
  origin: at,
  angles: v3(0, yaw, 0),
  keys: { model: modelPath(name), DefaultAnim: 'idle' },
});

const zoneName = (b: Builder, name: string): void => {
  b.zones[b.zones.length - 1].name = name;
};

export interface CabinOptions {
  /** Depth (x) and span (y). */
  w: number;
  d: number;
  bunks?: 0 | 1 | 2;
  locker?: boolean;
  porthole?: PortholeView | false;
  era?: Era;
  name?: string;
}

/** A crew cabin: bunks along a side wall, a desk, a locker, a porthole in the far wall, two lamps. */
export function cabin(o: CabinOptions): Fragment {
  const h = SHIP.corridorHeight;
  const b = new Builder(o.era ?? '1971');
  const name = o.name ?? 'cabin';
  const { w, d } = o;
  if (w < 112 || d < 96 || w % 16 || d % 16)
    throw new Error('cabin: w >= 112, d >= 96, multiples of 16');
  const hd = half(d);
  shell(
    b,
    { w, d, h },
    o.porthole === false ? undefined : { view: o.porthole ?? 'sea', name: `${name}_view` },
  );
  zoneName(b, name);
  const bunks = o.bunks ?? 1;
  for (let n = 0; n < bunks; n++) {
    const y1 = n === 0 ? hd : -hd + 32;
    const y0 = y1 - 32;
    const x0 = 16;
    const x1 = x0 + 80;
    for (const px of [x0, x1 - 2])
      for (const py of [y0, y1 - 2]) b.box(v3(px, py, 0), v3(px + 2, py + 2, 72), 'frame');
    for (const [z, mat] of [
      [14, 'band'],
      [46, 'band'],
    ] as const) {
      b.box(v3(x0, y0, z), v3(x1, y1, z + 4), 'steel');
      b.box(v3(x0 + 2, y0 + 2, z + 4), v3(x1 - 2, y1 - 2, z + 10), mat);
      b.box(v3(x0 + 4, y0 + 2, z + 10), v3(x0 + 20, y1 - 2, z + 14), 'wall');
    }
    b.box(v3(x0, y0, 72), v3(x1, y1, 74), 'frame');
  }
  if (o.locker !== false) b.entity(prop('locker', v3(w - 16, hd - 18, 0), 180));
  // desk with a drawer pedestal against the opposite wall
  const dy = bunks > 1 ? 0 : -hd + 20;
  b.box(v3(w - 28, dy - 20, 28), v3(w - 4, dy + 20, 30), 'wood');
  b.box(v3(w - 28, dy - 20, 0), v3(w - 4, dy - 14, 28), 'frame');
  b.box(v3(w - 28, dy + 14, 0), v3(w - 4, dy + 20, 28), 'frame');
  for (let i = 0; i < 2; i++) lamp(b, { x: w * (i === 0 ? 0.3 : 0.75), y: 0, z: h - 8, i, name });
  return b.done();
}

export interface RoomOptions {
  w: number;
  d: number;
  era?: Era;
  name?: string;
  porthole?: PortholeView | false;
}

/** A mess hall: bolted tables with benches, a galley counter along the far wall, lockers, four lamps. */
export function messHall(o: RoomOptions): Fragment {
  const h = SHIP.corridorHeight;
  const b = new Builder(o.era ?? '1971');
  const name = o.name ?? 'mess';
  const { w, d } = o;
  const hd = half(d);
  shell(
    b,
    { w, d, h },
    o.porthole === false ? undefined : { view: o.porthole ?? 'sea', name: `${name}_view` },
  );
  zoneName(b, name);
  // tables in rows along x, benches either side
  const rows = Math.max(1, Math.floor((d - 48) / 64));
  const cols = Math.max(1, Math.floor((w - 64) / 96));
  for (let r = 0; r < rows; r++) {
    const cy = rows === 1 ? 0 : -hd + 32 + (r * (d - 64)) / (rows - 1);
    for (let c = 0; c < cols; c++) {
      const x0 = 24 + c * 96;
      const x1 = x0 + 72;
      b.box(v3(x0, cy - 12, 28), v3(x1, cy + 12, 30), 'wood');
      b.box(v3(x0 + 8, cy - 4, 0), v3(x0 + 14, cy + 4, 28), 'frame');
      b.box(v3(x1 - 14, cy - 4, 0), v3(x1 - 8, cy + 4, 28), 'frame');
      for (const sy of [-1, 1]) {
        const by = cy + sy * 20;
        b.box(v3(x0 + 4, by - 5, 16), v3(x1 - 4, by + 5, 18), 'wood');
        b.box(v3(x0 + 10, by - 1, 0), v3(x0 + 14, by + 1, 16), 'frame');
        b.box(v3(x1 - 14, by - 1, 0), v3(x1 - 10, by + 1, 16), 'frame');
      }
    }
  }
  // galley counter along the far wall (north side), with a steel top and a serving shelf
  b.box(v3(8, hd - 24, 0), v3(w - 8, hd, 34), 'steel');
  b.box(v3(8, hd - 24, 34), v3(w - 8, hd, 36), 'frame');
  b.box(v3(8, hd - 8, 36), v3(w - 8, hd, 60), 'band');
  b.box(v3(8, hd - 10, 60), v3(w - 8, hd, 62), 'frame');
  b.entity(prop('locker', v3(w - 14, -hd + 16, 0), 180));
  b.entity(prop('crate', v3(18, -hd + 18, 0), 0));
  const nl = Math.max(2, Math.round(w / 96));
  for (let i = 0; i < nl; i++) lamp(b, { x: ((i + 0.5) * w) / nl, y: 0, z: h - 8, i, name });
  return b.done();
}

/** Dr. Lind's workshop: a long bench, pegboard tool racks, a lathe, a stool, crates and a work lamp. */
export function workshop(o: RoomOptions): Fragment {
  const h = SHIP.corridorHeight;
  const b = new Builder(o.era ?? '1971');
  const name = o.name ?? 'workshop';
  const { w, d } = o;
  const hd = half(d);
  shell(
    b,
    { w, d, h },
    o.porthole === false ? undefined : { view: o.porthole ?? 'sea', name: `${name}_view` },
  );
  zoneName(b, name);
  // bench along the +y wall: top, legs, lower shelf, vise
  const bx0 = 16;
  const bx1 = w - 16;
  b.box(v3(bx0, hd - 28, 34), v3(bx1, hd, 37), 'wood');
  b.box(v3(bx0, hd - 28, 8), v3(bx1, hd - 4, 10), 'wood');
  for (let x = bx0; x < bx1; x += 48) b.box(v3(x, hd - 28, 0), v3(x + 3, hd - 25, 34), 'frame');
  b.box(v3(bx1 - 3, hd - 28, 0), v3(bx1, hd - 25, 34), 'frame');
  b.box(v3(bx0 + 24, hd - 22, 37), v3(bx0 + 40, hd - 12, 46), 'steel');
  // pegboard with tool silhouettes above it
  b.box(v3(bx0, hd - 3, 44), v3(bx1, hd, 84), 'wood');
  for (let x = bx0 + 8, i = 0; x < bx1 - 12; x += 20, i++) {
    const len = 14 + (i % 3) * 8;
    b.box(v3(x, hd - 6, 78 - len), v3(x + 3, hd - 3, 78), 'steel');
    b.box(v3(x - 3, hd - 6, 78 - len - 6), v3(x + 6, hd - 3, 78 - len), i % 2 ? 'frame' : 'band');
  }
  // lathe on the opposite wall
  b.box(v3(24, -hd + 4, 0), v3(w * 0.5, -hd + 28, 30), 'band');
  b.box(v3(24, -hd + 4, 30), v3(w * 0.5, -hd + 28, 33), 'steel');
  b.box(v3(28, -hd + 12, 33), v3(48, -hd + 24, 46), 'frame');
  b.tube(v3(52, -hd + 18, 40), v3(w * 0.5 - 8, -hd + 18, 40), 4, 8, 'steel');
  b.box(v3(w * 0.5 - 8, -hd + 12, 33), v3(w * 0.5 - 2, -hd + 24, 44), 'frame');
  // stool, drums, crates
  b.box(v3(w * 0.5 + 24, -8, 18), v3(w * 0.5 + 38, 6, 20), 'wood');
  b.box(v3(w * 0.5 + 29, -1, 0), v3(w * 0.5 + 33, 1, 18), 'frame');
  b.entity(prop('oil_drum', v3(w - 20, -hd + 18, 0), 0));
  b.entity(prop('crate', v3(w - 22, -hd + 52, 0), 20));
  b.entity(prop('locker', v3(w - 14, -hd + 4 + 56, 0), 180));
  const nl = Math.max(2, Math.round(w / 96));
  for (let i = 0; i < nl; i++) lamp(b, { x: ((i + 0.5) * w) / nl, y: 0, z: h - 8, i, name });
  // a focused work lamp over the bench
  for (const { era } of b.eras) {
    const p = LIGHT[era];
    b.entity(
      spotLight({
        origin: v3(w / 2, hd - 36, 80),
        pitch: 75,
        yaw: 90,
        cone: 55,
        inner: 30,
        color: era === '1971' ? [255, 232, 190] : [190, 210, 255],
        intensity: p.intensity * (era === '1971' ? 1.0 : 0.5),
        radius: 200,
        falloff: 70,
        bounce: 0.2,
        size: 6,
      }),
    );
  }
  return b.done();
}

export interface EngineBayOptions {
  w: number;
  d: number;
  /** Ceiling height. Default 144. */
  h?: number;
  era?: Era;
  name?: string;
}

/**
 * An engine room bay: a 32-wide grating walkway round a 64-deep machinery pit (engine block,
 * cylinders, exhaust and feed pipes), rails along the pit edge, caged lamps. Needs w, d >= 128.
 */
export function engineRoomBay(o: EngineBayOptions): Fragment {
  const { w, d } = o;
  const h = o.h ?? 144;
  const T = SHIP.wall;
  const hd = half(d);
  const name = o.name ?? 'engine';
  const pit = -64;
  const walk = 32;
  if (w < 128 || d < 128) throw new Error('engineRoomBay: w, d >= 128');
  const b = new Builder(o.era ?? '1971');
  b.box(v3(0, -hd - T, pit - T), v3(w + T, hd + T, pit), 'frame', { top: 'frame' });
  b.box(v3(0, -hd - T, h), v3(w + T, hd + T, h + T), 'ceiling');
  b.wall(v3(0, hd, pit), v3(w, hd + T, h));
  b.wall(v3(0, -hd - T, pit), v3(w, -hd, h));
  b.wall(v3(w, -hd - T, pit), v3(w + T, hd + T, h));
  // grating walkways (8 thick) on steel stanchions
  const slab = (x0: number, y0: number, x1: number, y1: number): void =>
    b.box(v3(x0, y0, -8), v3(x1, y1, 0), 'grate', { top: 'grate', bottom: 'frame' });
  slab(0, -hd, walk, hd);
  slab(w - walk, -hd, w, hd);
  slab(walk, -hd, w - walk, -hd + walk);
  slab(walk, hd - walk, w - walk, hd);
  for (const [x, y] of [
    [walk - 2, -hd + walk - 2],
    [walk - 2, hd - walk],
    [w - walk, -hd + walk - 2],
    [w - walk, hd - walk],
  ] as const)
    b.box(v3(x, y, pit), v3(x + 2, y + 2, -8), 'frame');
  // machinery: block, cylinders, flywheel housing, pipes
  const mx0 = walk + 24;
  const mx1 = w - walk - 24;
  const my = Math.min(24, hd - walk - 16);
  b.box(v3(mx0, -my, pit), v3(mx1, my, pit + 52), 'enamel');
  b.box(v3(mx0 - 4, -my - 4, pit + 52), v3(mx1 + 4, my + 4, pit + 58), 'frame');
  const cyl = Math.max(2, Math.floor((mx1 - mx0) / 40));
  for (let i = 0; i < cyl; i++) {
    const cx = mx0 + 20 + (i * (mx1 - mx0 - 40)) / Math.max(1, cyl - 1);
    b.tube(v3(cx, 0, pit + 58), v3(cx, 0, pit + 96), 13, 8, 'enamel');
    b.tube(v3(cx, 0, pit + 96), v3(cx, 0, pit + 102), 9, 8, 'frame');
    b.tube(v3(cx, 0, pit + 102), v3(cx, 0, h - 8), 3, 6, 'pipe');
  }
  b.tube(v3(mx0, 0, pit + 40), v3(mx0 - 20, 0, pit + 40), 14, 8, 'frame');
  b.tube(v3(mx0 + 4, -my - 8, pit + 26), v3(mx1 - 4, -my - 8, pit + 26), 5, 8, 'pipe');
  b.tube(v3(mx0 + 4, my + 8, pit + 26), v3(mx1 - 4, my + 8, pit + 26), 5, 8, 'pipe');
  b.tube(v3(w - 10, -hd + 12, pit), v3(w - 10, -hd + 12, h), 7, 8, 'pipe');
  // hazard edge along the pit lip and a rail around it
  for (const [x0, y0, x1, y1] of [
    [walk - 4, -hd + walk - 4, w - walk + 4, -hd + walk],
    [walk - 4, hd - walk, w - walk + 4, hd - walk + 4],
    [walk - 4, -hd + walk, walk, hd - walk],
    [w - walk, -hd + walk, w - walk + 4, hd - walk],
  ] as const)
    b.box(v3(x0, y0, 0), v3(x1, y1, 2), 'hazard');
  const rl = (x0: number, y0: number, x1: number, y1: number): void => {
    const f = (a: Vec3, c: Vec3): void => {
      b.tube(v3(a.x, a.y, 36), v3(c.x, c.y, 36), 1.5, 6, 'frame');
      b.tube(v3(a.x, a.y, 18), v3(c.x, c.y, 18), 1, 6, 'frame');
    };
    f(v3(x0, y0, 0), v3(x1, y1, 0));
    const n = Math.max(1, Math.round(Math.hypot(x1 - x0, y1 - y0) / 32));
    for (let i = 0; i <= n; i++) {
      const x = x0 + ((x1 - x0) * i) / n;
      const y = y0 + ((y1 - y0) * i) / n;
      b.box(v3(x - 1, y - 1, 2), v3(x + 1, y + 1, 36), 'frame');
    }
  };
  rl(walk + 2, -hd + walk + 2, w - walk - 2, -hd + walk + 2);
  rl(walk + 2, hd - walk - 2, w - walk - 2, hd - walk - 2);
  rl(walk + 2, -hd + walk + 2, walk + 2, hd - walk - 2);
  rl(w - walk - 2, -hd + walk + 2, w - walk - 2, hd - walk - 2);
  const nl = Math.max(2, Math.round(w / 96));
  for (let i = 0; i < nl; i++)
    lamp(b, { x: ((i + 0.5) * w) / nl, y: i % 2 ? hd - 16 : -hd + 16, z: h - 8, i, name });
  b.zones.push({ name, min: v3(0, -hd - T, pit - T), max: v3(w + T, hd + T, h + T) });
  return b.done();
}

// ─── layered walls and era blends ───────────────────────────────────────────────────────────────

export type WallKind = 'solid' | 'open' | 'grate' | 'glass';

export interface LayeredWallOptions {
  /** Clear width of the corridor it plugs (y span); default 64. Its side walls extend 16 beyond. */
  w?: number;
  h?: number;
  /** What the wall is in each era. */
  past: WallKind;
  present: WallKind;
  /** Make each era's wall a Tuner target (`harmonic_tunable`), named `<name>_past` / `<name>_present`. */
  tunable?: boolean;
  name?: string;
  /** Material pair of the fixed deck/ceiling/side blocks. Default 1971. */
  era?: Era;
}

/**
 * A partition x 0..16 that is one thing in 1971 and another in 2030, for phase puzzles: a
 * `solid` plate, a `grate` (see-through, impassable), `glass`, or nothing (`open`). Each era's wall is
 * layer-tagged; with `tunable` it is a `harmonic_tunable` entity instead (the Tuner shifts it).
 */
export function layeredWall(o: LayeredWallOptions): Fragment {
  const W = o.w ?? SHIP.corridorWidth;
  const H = o.h ?? SHIP.corridorHeight;
  const hw = half(W);
  const name = o.name ?? 'lwall';
  const parts: Fragment[] = [];
  // the fixed part: deck, ceiling and the corridor's outer wall blocks, so the corridor stays sealed
  const fixed = new Builder(o.era ?? '1971');
  fixed.box(v3(0, -hw - SHIP.wall, -SHIP.wall), v3(SHIP.wall, hw + SHIP.wall, 0), 'deck', {
    top: 'deck',
  });
  fixed.box(v3(0, -hw - SHIP.wall, H), v3(SHIP.wall, hw + SHIP.wall, H + SHIP.wall), 'ceiling');
  fixed.wall(v3(0, hw, 0), v3(SHIP.wall, hw + SHIP.wall, H));
  fixed.wall(v3(0, -hw - SHIP.wall, 0), v3(SHIP.wall, -hw, H));
  parts.push(fixed.done());
  for (const [layer, era] of [
    ['past', '1971'],
    ['present', '2030'],
  ] as const) {
    const kind = o[layer];
    if (kind === 'open') continue;
    const b = new Builder(era);
    if (kind === 'solid') b.wall(v3(0, -hw, 0), v3(SHIP.wall, hw, H));
    else if (kind === 'grate') {
      b.box(v3(0, -hw, 0), v3(SHIP.wall, hw, 8), 'frame');
      b.box(v3(0, -hw, H - 8), v3(SHIP.wall, hw, H), 'frame');
      b.box(v3(6, -hw, 8), v3(10, hw, H - 8), 'grate');
    } else {
      b.box(v3(0, -hw, 0), v3(SHIP.wall, hw, 8), 'frame');
      b.box(v3(0, -hw, H - 8), v3(SHIP.wall, hw, H), 'frame');
      b.box(v3(6, -hw, 8), v3(10, hw, H - 8), 'glass', undefined, 'window');
    }
    const f = b.done();
    if (o.tunable) {
      parts.push({
        brushes: [],
        entities: [
          {
            classname: 'harmonic_tunable',
            keys: { targetname: `${name}_${layer}` },
            layer,
            brushes: f.brushes,
          },
        ],
      });
    } else {
      parts.push({ brushes: f.brushes.map((br) => ({ ...br, layer })), entities: [] });
    }
  }
  return join(...parts);
}

export interface EraBlendOptions {
  /** Builds the 1971 version of the space (its brushes and entities are tagged `past`). */
  past?: (era: '1971') => Fragment;
  /** Builds the 2030 version (tagged `present`). */
  present?: (era: '2030') => Fragment;
}

/**
 * Different geometry per era: runs each builder with that era and tags every brush and brush entity
 * `layer: 'past' | 'present'`. Lights, zones and portals pass through untagged. Example: an intact
 * 1971 hatch and a collapsed 2030 one in the same place.
 */
export function eraBlend(o: EraBlendOptions): Fragment {
  const parts: Fragment[] = [];
  const tag = (f: Fragment, layer: 'past' | 'present'): Fragment => ({
    ...f,
    brushes: f.brushes.map((br) => ({ ...br, layer })),
    entities: f.entities.map((e) => (e.brushes?.length ? { ...e, layer } : e)),
  });
  if (o.past) parts.push(tag(o.past('1971'), 'past'));
  if (o.present) parts.push(tag(o.present('2030'), 'present'));
  return join(...parts);
}

// ─── transform and join ─────────────────────────────────────────────────────────────────────────

export function join(...parts: Fragment[]): Fragment {
  const zones = parts.flatMap((p) => p.zones ?? []);
  const portals = parts.flatMap((p) => p.portals ?? []);
  return {
    brushes: parts.flatMap((p) => p.brushes),
    entities: parts.flatMap((p) => p.entities),
    ...(zones.length ? { zones } : {}),
    ...(portals.length ? { portals } : {}),
  };
}

const rotP = (p: Vec3, yaw: Yaw): Vec3 => {
  switch (yaw) {
    case 90:
      return v3(-p.y + 0, p.x, p.z);
    case 180:
      return v3(-p.x + 0, -p.y + 0, p.z);
    case 270:
      return v3(p.y, -p.x + 0, p.z);
    default:
      return p;
  }
};
const addV = (a: Vec3, b: Vec3): Vec3 => v3(a.x + b.x + 0, a.y + b.y + 0, a.z + b.z + 0);
const COMPASS_ORDER: BoxFaceName[] = ['east', 'north', 'west', 'south'];
const rotFace = (n: BoxFaceName, yaw: Yaw): BoxFaceName => {
  const i = COMPASS_ORDER.indexOf(n);
  return i < 0 ? n : COMPASS_ORDER[(i + yaw / 90) % 4];
};

function rotBox(min: Vec3, max: Vec3, yaw: Yaw, origin: Vec3): { min: Vec3; max: Vec3 } {
  const a = addV(rotP(min, yaw), origin);
  const c = addV(rotP(max, yaw), origin);
  return {
    min: v3(Math.min(a.x, c.x), Math.min(a.y, c.y), Math.min(a.z, c.z)),
    max: v3(Math.max(a.x, c.x), Math.max(a.y, c.y), Math.max(a.z, c.z)),
  };
}

function xformBrush(br: BrushSource, yaw: Yaw, origin: Vec3): BrushSource {
  const out: BrushSource = { ...br };
  if (br.box) {
    out.box = rotBox(br.box.min, br.box.max, yaw, origin);
    if (br.faces) {
      const f: NonNullable<BrushSource['faces']> = {};
      for (const [k, v] of Object.entries(br.faces)) f[rotFace(k as BoxFaceName, yaw)] = v;
      out.faces = f;
    }
  }
  if (br.planes) {
    out.planes = br.planes.map((p) => {
      const n = rotP(p.normal, yaw);
      return { ...p, normal: n, dist: clean(p.dist + dot(n, origin)) };
    });
  }
  return out;
}

export interface PlaceOptions {
  /** Prefix for every targetname in the fragment and the I/O that refers to them (several copies of a piece). */
  prefix?: string;
}

/** Rotates a fragment about Z by `yaw` (0/90/180/270), then moves it by `origin`. */
export function place(f: Fragment, origin: Vec3, yaw: Yaw = 0, opts: PlaceOptions = {}): Fragment {
  if (![0, 90, 180, 270].includes(yaw))
    throw new Error(`place: yaw ${yaw} must be 0, 90, 180 or 270`);
  const names = new Set<string>();
  if (opts.prefix) for (const e of f.entities) if (e.keys?.targetname) names.add(e.keys.targetname);
  const rn = (s: string): string => (opts.prefix && names.has(s) ? opts.prefix + s : s);
  const entities = f.entities.map((e) => {
    const o: EntitySource = { ...e };
    if (e.origin) o.origin = addV(rotP(e.origin, yaw), origin);
    if (e.angles) o.angles = v3(e.angles.x, (e.angles.y + yaw) % 360, e.angles.z);
    else if (yaw !== 0 && e.brushes === undefined && e.origin && /^light_spot$/.test(e.classname))
      o.angles = v3(0, yaw, 0);
    if (e.brushes) o.brushes = e.brushes.map((br) => xformBrush(br, yaw, origin));
    if (e.keys) {
      const k = { ...e.keys };
      if (k.movedir) {
        const [p, y, r] = k.movedir.split(/\s+/).map(Number);
        k.movedir = `${p} ${(y + yaw) % 360} ${r}`;
      }
      if (k.targetname) k.targetname = rn(k.targetname);
      if (k.target) k.target = rn(k.target);
      o.keys = k;
    }
    if (e.outputs)
      o.outputs = e.outputs.map((s) => {
        const sp = s.indexOf(' ');
        const parts = s.slice(sp + 1).split(',');
        parts[0] = rn(parts[0]);
        return `${s.slice(0, sp)} ${parts.join(',')}`;
      });
    return o;
  });
  const zones = f.zones?.map((z) => ({
    ...z,
    name: opts.prefix ? opts.prefix + z.name : z.name,
    ...rotBox(z.min, z.max, yaw, origin),
  }));
  const portals = f.portals?.map((p) => ({
    ...p,
    a: opts.prefix ? opts.prefix + p.a : p.a,
    b: opts.prefix ? opts.prefix + p.b : p.b,
    ...rotBox(p.min, p.max, yaw, origin),
  }));
  return {
    brushes: f.brushes.map((br) => xformBrush(br, yaw, origin)),
    entities,
    ...(zones ? { zones } : {}),
    ...(portals ? { portals } : {}),
  };
}

// ─── vis ────────────────────────────────────────────────────────────────────────────────────────

/**
 * PVS-lite for a placed ship: the fragments' zones plus a portal wherever two zones touch (the
 * contact rectangle, a conservative superset of the real doorway). Pass explicit `portals` for
 * anything that is not face-to-face.
 */
export function visOf(f: Fragment, opts: { hops?: number; portals?: VisPortal[] } = {}): VisSource {
  const zones = f.zones ?? [];
  const portals: VisPortal[] = [...(f.portals ?? []), ...(opts.portals ?? [])];
  for (let i = 0; i < zones.length; i++)
    for (let j = i + 1; j < zones.length; j++) {
      const a = zones[i];
      const c = zones[j];
      const lo = v3(
        Math.max(a.min.x, c.min.x),
        Math.max(a.min.y, c.min.y),
        Math.max(a.min.z, c.min.z),
      );
      const hi = v3(
        Math.min(a.max.x, c.max.x),
        Math.min(a.max.y, c.max.y),
        Math.min(a.max.z, c.max.z),
      );
      const dx = hi.x - lo.x;
      const dy = hi.y - lo.y;
      const dz = hi.z - lo.z;
      if (dx < 0 || dy < 0 || dz < 0) continue;
      const flat = [dx, dy, dz].filter((n) => n === 0).length;
      if (flat > 1) continue;
      portals.push({
        a: a.name,
        b: c.name,
        min: v3(lo.x - (dx === 0 ? 1 : 0), lo.y - (dy === 0 ? 1 : 0), lo.z - (dz === 0 ? 1 : 0)),
        max: v3(hi.x + (dx === 0 ? 1 : 0), hi.y + (dy === 0 ? 1 : 0), hi.z + (dz === 0 ? 1 : 0)),
      });
    }
  return { zones, portals, ...(opts.hops !== undefined ? { hops: opts.hops } : {}) };
}
