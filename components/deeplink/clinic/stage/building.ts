/**
 * The clinic building: one group of real geometry per piece of the floor plan (`route.ts`), built once. Each piece is a
 * polygon of satin painted wall panels over a graphite kick plate, a poured-resin floor and a ceiling, with openings cut where
 * the route passes through, a door frame with a thin teal emissive edge at every entry, a teal guide line on the floor that
 * follows the camera's path round every corner, and what makes the room itself: ribs in the gallery, a glass partition in the
 * lab, a ring light in the optics lab and the theatre, a gantry in the foundry, a window wall in the last room.
 *
 * Everything is static. A piece's walls, floor, ceiling, trim and decor are merged per material into a few meshes; the
 * pieces' groups are shown or hidden by the walk's distance along the route (`show`), so only the rooms round the camera are drawn.
 */
import {
  AdditiveBlending,
  CircleGeometry,
  Color,
  CylinderGeometry,
  DoubleSide,
  Group,
  Matrix4,
  Mesh,
  MeshBasicMaterial,
  MeshLambertMaterial,
  MeshStandardMaterial,
  PlaneGeometry,
  RepeatWrapping,
  TorusGeometry,
  Vector3,
  type Material,
  type Texture,
} from 'three';
import { Builder, ceilingPlane, edgePoints, edgeSpans, floorPlane, Plan, polyBoxes, portalFrame, ribbon, slopedFloor, walls, type Opening, type RGB } from './arch';
import { fixtureSet, type FixtureSet } from './fixtures';
import type { Mats } from './kit';
import { FLOOR, localSamples, PIECES, PLINTH_AHEAD, PLINTH_SIDE, rampDrop, sideOf, STATIONS, visiblePieces, type Placed } from './route';
import type { TierSpec } from './quality';
import { floorMaps, glowTexture, shadowDisc, stripGlow, wallPanelMap } from './textures';

/** Plinth top, in world Y on the first floor: objects stand on it. */
export const PLINTH_TOP = -0.6;
/** The plinth and its object are drawn this much larger than life, about the point where the plinth meets the floor, so the products lead the picture. */
export const PRODUCT_SCALE = 1.2;
/** A height on an unscaled plinth, moved to where it stands once the group is scaled up from the floor (`level` is the floor's height above the first floor). */
function plinthY(y: number, level = 0) {
  return FLOOR + (y - FLOOR) * PRODUCT_SCALE + level;
}
/** Where room `k`'s product stands: on the plinth's top, in the world. */
export const plinthAt = (k: number) => {
  const st = STATIONS[k]!;
  return new Vector3(st.plinth.x, plinthY(PLINTH_TOP, st.level), st.plinth.z);
};
/** The heading the product is seen at: the walk's heading at the room. */
export const plinthHeading = (k: number) => STATIONS[k]!.plinth.h;

const TEAL_GLOW = '#19e6cf';

interface Arch {
  wall: MeshStandardMaterial;
  ceil: MeshStandardMaterial;
  floor: MeshStandardMaterial;
  floorDark: MeshStandardMaterial;
  frame: MeshStandardMaterial;
  panel: MeshStandardMaterial;
  warm: MeshStandardMaterial;
  glass: MeshStandardMaterial;
  glow: MeshBasicMaterial;
  glowWarm: MeshBasicMaterial;
  glowTeal: MeshBasicMaterial;
  guide: MeshBasicMaterial;
  plinth: MeshStandardMaterial;
  shadow: MeshBasicMaterial;
  topShadow: MeshBasicMaterial;
  fix: FixtureSet;
}

export interface Building {
  group: Group;
  /** How many pieces the floor plan has, and whether piece `i` has been built yet. */
  count: number;
  isBuilt(i: number): boolean;
  /** Builds piece `i` now (a no-op when it is built). The stage builds them in idle time; this is the fallback for a walk that gets there first. */
  ensure(i: number): void;
  /** Shows the pieces that can be seen from path distance `s`, hides the rest, and returns their indices. */
  show(s: number): number[];
  setTier(spec: TierSpec): void;
  dispose(): void;
}

interface Ctx {
  b: Builder;
  m: Mats;
  a: Arch;
  plan: Plan;
  placed: Placed;
  def: Placed['def'];
  openings: Opening[];
  level: number;
  /** World Y of the floor at the entry, and of the ceiling. */
  yFloor: number;
  ceil: number;
  floorAt: (x: number, f: number) => number;
  tint: { wall: RGB; floor: RGB; ceil: RGB };
}

export function buildBuilding(m: Mats): Building {
  const owned: { dispose(): void }[] = [];
  const keep = <T extends { dispose(): void }>(x: T): T => {
    owned.push(x);
    return x;
  };
  const tex = (t: Texture, ...rest: Texture[]) => {
    t.wrapS = t.wrapT = RepeatWrapping;
    keep(t);
    rest.forEach(keep);
    return t;
  };

  const wallMap = tex(wallPanelMap());
  const fl = floorMaps();
  tex(fl.map, fl.rough);
  const glowTex = keep(glowTexture());
  const stripTex = keep(stripGlow());
  const disc = keep(shadowDisc());
  const additive = (map: Texture, color: string, opacity: number) =>
    keep(
      new MeshBasicMaterial({
        map,
        color,
        transparent: true,
        opacity,
        blending: AdditiveBlending,
        depthWrite: false,
        side: DoubleSide,
        polygonOffset: true,
        polygonOffsetFactor: -2,
        polygonOffsetUnits: -2,
      }),
    );
  const a: Arch = {
    // Plain standard materials on the big surfaces: the walls, ceiling and floor fill the screen, so every term in their
    // shader is paid per pixel. No clearcoat, no bump (the panel relief is in the map); the floor's gloss is a low roughness.
    wall: keep(new MeshStandardMaterial({ color: '#ffffff', map: wallMap, vertexColors: true, roughness: 0.5, metalness: 0 })),
    ceil: keep(new MeshStandardMaterial({ color: '#ffffff', map: wallMap, vertexColors: true, roughness: 0.75 })),
    floor: keep(new MeshStandardMaterial({ color: '#ffffff', map: fl.map, vertexColors: true, roughnessMap: fl.rough, roughness: 0.6, metalness: 0.05 })),
    floorDark: keep(new MeshStandardMaterial({ color: '#262c31', map: fl.map, vertexColors: true, roughnessMap: fl.rough, roughness: 0.7, metalness: 0.25 })),
    frame: keep(new MeshStandardMaterial({ color: '#c9d0d5', roughness: 0.5 })),
    panel: keep(new MeshStandardMaterial({ color: '#ffffff', emissive: new Color('#ffffff'), emissiveIntensity: 2.2, roughness: 0.6 })),
    warm: keep(new MeshStandardMaterial({ color: '#fff4e4', emissive: new Color('#ffe9cf'), emissiveIntensity: 3.0, roughness: 0.6 })),
    glass: keep(new MeshStandardMaterial({ color: '#dbeef0', metalness: 0, roughness: 0.05, transparent: true, opacity: 0.16, depthWrite: false })),
    glow: additive(glowTex, '#ffffff', 0.3),
    glowWarm: additive(glowTex, '#ffe2b8', 0.34),
    glowTeal: additive(stripTex, TEAL_GLOW, 0.3),
    guide: additive(stripTex, TEAL_GLOW, 0.4),
    plinth: keep(new MeshStandardMaterial({ color: '#1a1f24', metalness: 0.35, roughness: 0.3 })),
    shadow: keep(new MeshBasicMaterial({ map: disc, color: '#0b1218', transparent: true, opacity: 0.5, depthWrite: false, side: DoubleSide })),
    topShadow: keep(new MeshBasicMaterial({ map: disc, color: '#0b1218', transparent: true, opacity: 0.55, depthWrite: false })),
    fix: fixtureSet(m, keep),
  };

  // The cheap twins of the big surfaces, for the lowest tier: Lambert has no specular and no image-based light, so they are
  // drawn only there (a material swap on the merged meshes, no rebuild).
  const lam = (m: MeshStandardMaterial) =>
    keep(new MeshLambertMaterial({ color: m.color, map: m.map, vertexColors: m.vertexColors }));
  const twins = new Map<Material, Material>([
    [a.wall, lam(a.wall)],
    [a.ceil, lam(a.ceil)],
    [a.floor, lam(a.floor)],
    [a.floorDark, lam(a.floorDark)],
    [a.frame, lam(a.frame)],
    [a.plinth, lam(a.plinth)],
  ]);
  const glowLevel = new Map<Material, number>([
    [a.glow, 2],
    [a.glowWarm, 2],
    [a.glowTeal, 1],
    [a.guide, 1],
  ]);

  const group = new Group();
  const pieces: ({ group: Group; meshes: { mesh: Mesh; std: Material }[] } | null)[] = PIECES.map(() => null);
  let spec: TierSpec | null = null;
  const apply = (p: NonNullable<(typeof pieces)[number]>) => {
    for (const { mesh, std } of p.meshes) {
      const twin = twins.get(std);
      if (twin) mesh.material = spec?.lambert ? twin : std;
      const level = glowLevel.get(std);
      if (level !== undefined) mesh.visible = (spec?.glows ?? 2) >= level;
    }
  };
  const ensure = (i: number) => {
    if (pieces[i]) return;
    const g = buildPiece(m, a, PIECES[i]!, keep);
    g.visible = false;
    const meshes = g.children.map((c) => ({ mesh: c as Mesh, std: (c as Mesh).material as Material }));
    const p = { group: g, meshes };
    pieces[i] = p;
    group.add(g);
    apply(p);
  };
  ensure(0);
  pieces[0]!.group.visible = true;
  return {
    group,
    count: PIECES.length,
    isBuilt: (i) => !!pieces[i],
    ensure,
    show(s) {
      const seen = visiblePieces(s);
      for (const i of seen) ensure(i);
      pieces.forEach((p, i) => {
        if (p) p.group.visible = seen.includes(i);
      });
      return seen;
    },
    setTier(next) {
      spec = next;
      for (const p of pieces) if (p) apply(p);
    },
    dispose() {
      for (const o of owned) o.dispose();
    },
  };
}

// ---------------------------------------------------------------------------------------------------------------------
// One piece

/** Wall panel size by room: bigger plates in the tall rooms, finer in the low ones. */
const PANEL: Partial<Record<Placed['def']['kind'], number>> = { hall: 1.5, bayHigh: 1.7, suite: 1.25, dark: 0.8, vestibule: 0.8, passage: 1.3 };

const WARM: RGB = [1, 0.945, 0.87];
const COOL: RGB = [0.97, 0.99, 1.02];

function look(kind: Placed['def']['kind']): { wall: RGB; floor: RGB; ceil: RGB } {
  switch (kind) {
    case 'dark':
      return { wall: [0.4, 0.45, 0.5], floor: [0.42, 0.46, 0.5], ceil: [0.32, 0.36, 0.4] };
    case 'bayHigh':
      return { wall: [0.62, 0.66, 0.7], floor: [1, 1, 1], ceil: [0.55, 0.58, 0.62] };
    case 'passage':
      return { wall: [0.78, 0.8, 0.83], floor: [0.5, 0.52, 0.54], ceil: [0.7, 0.72, 0.75] };
    case 'suite':
      return { wall: WARM, floor: [1, 0.97, 0.93], ceil: [1, 0.975, 0.94] };
    case 'airlock':
      return { wall: [0.98, 1.02, 1.05], floor: [0.96, 0.99, 1.02], ceil: [0.98, 1, 1.03] };
    case 'vestibule':
      return { wall: [0.9, 0.93, 0.96], floor: [0.82, 0.85, 0.88], ceil: [0.88, 0.9, 0.93] };
    default:
      return { wall: COOL, floor: [0.98, 0.99, 1], ceil: [0.96, 0.98, 1] };
  }
}

function buildPiece(m: Mats, a: Arch, placed: Placed, keep: <T extends { dispose(): void }>(x: T) => T): Group {
  const def = placed.def;
  const world = new Matrix4().makeRotationY(placed.pose.h).setPosition(placed.pose.x, 0, placed.pose.z);
  const b = new Builder(world);
  const plan = new Plan(def.poly);
  const level = placed.level0;
  const yFloor = FLOOR + level;
  const floorAt = (_x: number, f: number) => yFloor - rampDrop(def, f);

  const openings: Opening[] = [];
  const next = PIECES[placed.index + 1];
  const cut = (x: number, f: number, ap: { w: number; top: number }, lv: number) => {
    const at = plan.edgeAt(x, f);
    if (at) openings.push({ edge: at.edge, c: at.t, w: ap.w, top: ap.top + lv });
  };
  if (def.entry) cut(0, 0, def.entry, level);
  if (next?.def.entry) cut(placed.exitLocal.x, -placed.exitLocal.z, next.def.entry, placed.level1);

  const c: Ctx = { b, m, a, plan, placed, def, openings, level, yFloor, ceil: def.ceil, floorAt, tint: look(def.kind) };
  const round = def.kind === 'round' || def.kind === 'theatre' || def.kind === 'curve';

  // Shell: walls with the route's openings cut, floor, ceiling.
  walls(
    b,
    a.wall,
    plan,
    openings,
    (_x, z) => floorAt(0, -z),
    def.ceil,
    { tint: c.tint.wall, yFloor: FLOOR + level, yCeil: def.ceil, smooth: round, panel: PANEL[def.kind] ?? 1 },
  );
  if (def.ramp) slopedFloor(b, a.floor, plan.P[0]![0], plan.P[1]![0], 0, plan.lens[1]!, (f) => floorAt(0, f), c.tint.floor);
  else floorPlane(b, def.kind === 'bayHigh' ? a.floorDark : a.floor, plan, yFloor, c.tint.floor);
  ceilingPlane(b, a.ceil, plan, def.ceil, c.tint.ceil);
  if (def.entry) portalFrame(b, a.frame, m.teal, { w: def.entry.w, top: def.entry.top + level }, yFloor);

  // The guide line: the camera's path drawn on the floor, a thin teal line with a soft spill.
  const path = localSamples(def, 0.3).map((p) => [p.x, p.f] as const);
  ribbon(b, m.teal, path, 0.022, (x, f) => floorAt(x, f) + 0.006);
  ribbon(b, a.guide, path, 0.3, (x, f) => floorAt(x, f) + 0.005);

  if (def.room !== undefined) plinth(c, sideOf(def.room) * PLINTH_SIDE, (def.rest ?? 0) + PLINTH_AHEAD);

  DECOR[def.kind](c);
  return b.finish(keep);
}

const M = (x: number, y: number, f: number, s = 1) => new Matrix4().makeScale(s, s, s).setPosition(x, y, -f);

/** A plinth: graphite body, brushed top, teal band, and soft contact shadows on the floor and on the top. */
function plinth(c: Ctx, x: number, f: number) {
  const { b, a, m, level } = c;
  const S = PRODUCT_SCALE;
  const Y = (y: number) => plinthY(y, level);
  b.add(a.plinth, new CylinderGeometry(0.46, 0.46, 0.6, 72), M(x, Y(FLOOR + 0.3), f, S));
  b.add(m.satin, new CylinderGeometry(0.455, 0.455, 0.012, 72), M(x, Y(PLINTH_TOP - 0.006), f, S));
  b.add(m.teal, new TorusGeometry(0.4615, 0.0045, 8, 96).rotateX(Math.PI / 2), M(x, Y(PLINTH_TOP - 0.03), f, S));
  b.add(m.dark, new CylinderGeometry(0.435, 0.435, 0.05, 72), M(x, Y(FLOOR + 0.025), f, S));
  b.add(a.shadow, new CircleGeometry(0.95, 48).rotateX(-Math.PI / 2), M(x, FLOOR + level + 0.002, f, S));
  b.add(a.topShadow, new CircleGeometry(0.42, 40).rotateX(-Math.PI / 2), M(x, Y(PLINTH_TOP + 0.002), f, S));
}

// ---------------------------------------------------------------------------------------------------------------------
// Shared furniture

/** Kick plate, teal edge light with its spill, and a handrail along every wall, except across the openings. */
function trim(c: Ctx, o: { kick?: boolean; teal?: boolean; rail?: boolean; spill?: boolean; skip?: ReadonlySet<number> }) {
  const { b, m, a, plan, openings, floorAt } = c;
  const slope = !!c.def.ramp;
  for (let i = 0; i < plan.n; i++) {
    if (o.skip?.has(i)) continue;
    for (const [t0, t1] of edgeSpans(plan, i, openings)) {
      const max = slope ? 0.6 : 2;
      if (o.kick !== false) polyBoxes(b, m.graphite, edgePoints(plan, i, t0, t1, 0.016, max), (x, f) => floorAt(x, f) + 0.06, 0.03, 0.12);
      if (o.teal !== false) {
        const pts = edgePoints(plan, i, t0, t1, 0.13, max);
        if (slope) ribbon(b, m.teal, pts, 0.01, (x, f) => floorAt(x, f) + 0.004);
        else polyBoxes(b, m.teal, pts, (x, f) => floorAt(x, f) + 0.003, 0.02, 0.006);
        if (o.spill !== false) ribbon(b, a.glowTeal, pts, 0.36, (x, f) => floorAt(x, f) + 0.004);
      }
      if (o.rail) {
        const pts = edgePoints(plan, i, t0, t1, 0.06, slope ? 0.6 : 1.5);
        b.tube(m.titanium, pts.map(([x, f]) => [x, floorAt(x, f) + 0.9, f] as const), 0.022, 8);
      }
    }
  }
}

/** A U of three bars across the room: a rib of the gallery or the curved hall. */
function uRib(c: Ctx, f: number, hw: number, y0: number, y1: number, rot = 0, mid = 0) {
  const { b, m } = c;
  const th = 0.14;
  const cs = Math.cos(rot);
  const sn = Math.sin(rot);
  // Posts at both ends of the bar, a bar overhead; `rot` turns the whole U about its middle in the plan.
  for (const side of [-1, 1]) b.box(m.titanium, mid + cs * (side * (hw - th / 2)) , (y0 + y1) / 2, f + sn * (side * (hw - th / 2)), th, y1 - y0, th, rot);
  b.box(m.titanium, mid, y1 - th / 2, f, hw * 2, th, th, rot);
}

/** Ceiling light panels in a metal bezel, centred at `(x, f)` with sizes `(sx, sf)`. */
function lights(c: Ctx, list: readonly (readonly [number, number, number, number])[], material: Material = c.a.panel) {
  const { b, m } = c;
  for (const [x, f, sx, sf] of list) {
    b.box(material, x, c.ceil - 0.04, f, sx, 0.012, sf);
    b.box(m.aluminium, x, c.ceil - 0.02, f, sx + 0.12, 0.04, sf + 0.12);
  }
}

/** A soft additive pool of light on the floor. */
function pool(c: Ctx, x: number, f: number, sx: number, sf: number, material: Material = c.a.glow, rot = 0) {
  const g = new PlaneGeometry(sx, sf).rotateX(-Math.PI / 2);
  c.b.add(material, g, new Matrix4().makeRotationY(rot).setPosition(x, c.floorAt(x, f) + 0.004, -f));
}

/** A freestanding glass wall along `(x0, f0)` to `(x1, f1)`: a pane, rails top and foot, mullions between. */
function glassWall(c: Ctx, x0: number, f0: number, x1: number, f1: number, y0: number, y1: number, every: number) {
  const { b, m, a } = c;
  const len = Math.hypot(x1 - x0, f1 - f0);
  const rot = Math.atan2(f1 - f0, x1 - x0);
  const mx = (x0 + x1) / 2;
  const mf = (f0 + f1) / 2;
  b.box(a.glass, mx, (y0 + y1) / 2, mf, len, y1 - y0, 0.012, rot, 2);
  b.box(m.titanium, mx, y1 - 0.035, mf, len, 0.07, 0.08, rot);
  b.box(m.titanium, mx, y0 + 0.05, mf, len, 0.1, 0.08, rot);
  const n = Math.max(1, Math.round(len / every));
  for (let k = 0; k <= n; k++) {
    const t = k / n;
    b.box(m.titanium, x0 + (x1 - x0) * t, (y0 + y1) / 2, f0 + (f1 - f0) * t, 0.06, y1 - y0, 0.08, rot);
  }
}

// ---------------------------------------------------------------------------------------------------------------------
// Rooms

const DECOR: Record<Placed['def']['kind'], (c: Ctx) => void> = {
  /** The lobby: a wide, tall hall; a long slot of light in the end wall, a clerestory down the west wall, two lines of light overhead. */
  hall(c) {
    const { b, a } = c;
    trim(c, { rail: false });
    lights(c, [
      [-2.5, 7.5, 0.6, 12.5],
      [2.5, 7.5, 0.6, 12.5],
    ]);
    pool(c, -2.5, 7.5, 1.9, 13.5);
    pool(c, 2.5, 7.5, 1.9, 13.5);
    // the slot in the end wall
    b.box(a.frame, -0.6, 2.35, 15.46, 8.2, 0.7, 0.06);
    b.box(a.panel, -0.6, 2.35, 15.43, 8, 0.5, 0.03);
    pool(c, -0.6, 13.9, 7.6, 2, a.glow);
    // the clerestory
    b.box(a.frame, -4.96, 2.5, 5.2, 0.06, 0.8, 9.4);
    b.box(a.panel, -4.93, 2.5, 5.2, 0.03, 0.6, 9.2);
  },

  /** A low vestibule between two doors: compression before the lab opens out. */
  vestibule(c) {
    const { b, m, a } = c;
    trim(c, { rail: false });
    lights(c, [[0, 2, 0.6, 2.4]]);
    for (const sx of [-1, 1]) b.box(m.tealDim, sx * 2.55, c.ceil - 0.16, 2, 0.03, 0.03, 3.6);
    pool(c, 0, 2, 1.6, 3.4, a.glow);
    void a;
  },

  /** The research wing: a glazed lab bay. A glass partition with mullions on the east side, a bench and instruments behind it. */
  bay(c) {
    const { b, m, a } = c;
    trim(c, { rail: true });
    lights(c, [
      [-1.6, 3.5, 0.6, 1.8],
      [-1.6, 8.5, 0.6, 1.8],
      [1.2, 3.5, 0.6, 1.8],
      [1.2, 8.5, 0.6, 1.8],
    ]);
    pool(c, -1.6, 6, 1.6, 8);
    pool(c, 1.2, 6, 1.6, 8);
    glassWall(c, 2.5, 0.8, 2.5, 12.4, FLOOR + 0.1, c.ceil - 0.02, 1.9);
    b.box(a.fix.casework, 2.5, FLOOR + 0.28, 6.6, 0.1, 0.36, 11.6);
    // the bench behind the glass
    b.box(a.fix.casework, 3.55, FLOOR + 0.55, 6.6, 0.8, 1.1, 10.6);
    b.box(m.graphite, 3.55, FLOOR + 1.11, 6.6, 0.86, 0.04, 10.7);
    for (const f of [2.4, 5.4, 8.4, 11]) {
      b.box(m.polymer, 3.6, FLOOR + 1.3, f, 0.34, 0.34, 0.5);
      b.box(m.screen, 3.36, FLOOR + 1.36, f, 0.02, 0.18, 0.3);
    }
    for (const f of [3.9, 6.9, 9.7]) b.post(m.polymer, 3.5, f, FLOOR + 1.13, FLOOR + 1.5, 0.07, 14);
  },

  /** The T-junction: you come out of the stem into a cross hall. Left, a light wall; right, the door on. */
  junction(c) {
    const { b, a } = c;
    trim(c, { rail: false });
    lights(c, [
      [0, 1.1, 0.6, 1.2],
      [-0.4, 5.2, 0.7, 3.2],
      [3.4, 5.2, 0.7, 3.2],
    ]);
    pool(c, 0.5, 5.2, 9, 5.5);
    // the far wall's long window and the left arm's end
    b.box(a.frame, 0.8, 0.5, 8.16, 9.2, 0.9, 0.06);
    b.box(a.panel, 0.8, 0.5, 8.13, 9, 0.7, 0.03);
    b.box(a.frame, -4.56, 0.5, 5.2, 0.06, 0.9, 4.2);
    b.box(a.panel, -4.53, 0.5, 5.2, 0.03, 0.7, 4);
    pool(c, -3.6, 5.2, 2.6, 4.4, a.glow);
  },

  /** The scan room: round, with the scanner on its centre. Rings in the floor and in the ceiling, a teal waist line round the wall. */
  round(c) {
    const { b, m, a } = c;
    trim(c, { rail: false });
    const ctr = [1.4, 5.8] as const;
    for (const [r, t] of [
      [2.3, 0.014],
      [3.7, 0.01],
      [5.3, 0.008],
    ] as const) {
      b.ring(m.teal, ctr[0], c.yFloor + 0.004, ctr[1], r, t, 96);
    }
    b.ring(m.tealDim, ctr[0], c.ceil - 0.05, ctr[1], 4.6, 0.025, 96);
    b.ring(a.panel, ctr[0], c.ceil - 0.05, ctr[1], 1.6, 0.04, 64);
    pool(c, ctr[0], ctr[1], 8.5, 8.5, a.glow);
  },

  /** The airlock: a glass tube inside a plain shell; sliding doors at both ends, parked open. */
  airlock(c) {
    const { b, m, a } = c;
    trim(c, { rail: false, spill: false, teal: false });
    for (const sx of [-1, 1]) glassWall(c, sx * 1.9, 0.12, sx * 1.9, 3.88, FLOOR + 0.02, c.ceil - 0.02, 1.25);
    lights(c, [[0, 2, 0.5, 2.6]]);
    pool(c, 0, 2, 3, 3.6);
    for (const sx of [-1, 1]) b.box(m.teal, sx * 2.86, 0.3, 2, 0.02, 0.03, 3.6);
    for (const f of [0.45, 3.55]) {
      b.box(m.graphite, 0, c.ceil - 0.2, f, 4, 0.22, 0.2);
      for (const sx of [-1, 1]) b.box(a.glass, sx * 1.6, -0.1, f, 0.62, 2.1, 0.03, 0, 2);
    }
  },

  /** The optics lab: dark and low, lit by a ring over the instrument and a slot of light along the wall. */
  dark(c) {
    const { b, m, a } = c;
    trim(c, { rail: false });
    const x = -1.4;
    const f = 7.6;
    // a ring of light on the floor round the instrument, and a fainter one wider out
    b.ring(m.teal, x, c.yFloor + 0.004, f, 1.55, 0.022, 80);
    b.ring(m.tealDim, x, c.yFloor + 0.004, f, 2.3, 0.012, 80);
    pool(c, x, f, 6, 6, a.glowTeal);
    pool(c, x, f, 5, 5, a.glow);
    b.box(a.panel, 0.4, c.ceil - 0.03, 7.2, 0.14, 0.012, 10);
    b.box(m.tealDim, 3.94, FLOOR + 0.14, 7.2, 0.04, 0.05, 9.6);
    pool(c, 3.2, 7.2, 1.4, 10, a.glowTeal);
  },

  /** The curved corridor: radial ribs round the bend, a curved strip of light overhead. */
  curve(c) {
    const { b, m } = c;
    trim(c, { rail: true });
    const R = 5;
    for (let k = 1; k <= 7; k++) {
      const phi = (k * Math.PI) / 2 / 8;
      const mx = R - R * Math.cos(phi);
      const mf = R * Math.sin(phi);
      uRib(c, mf, 2.6, c.yFloor, c.ceil, Math.PI - phi, mx);
    }
    const strip: [number, number][] = [];
    for (let k = 0; k <= 16; k++) {
      const phi = (k * Math.PI) / 2 / 16;
      strip.push([R - R * Math.cos(phi), R * Math.sin(phi)]);
    }
    polyBoxes(b, c.a.panel, strip, c.ceil - 0.04, 0.5, 0.012);
    polyBoxes(b, m.aluminium, strip, c.ceil - 0.02, 0.62, 0.04);
  },

  /** The neural gallery: the old long hall: ribs every 2.4 m, a light panel between each pair, handrails. */
  gallery(c) {
    const { b, m } = c;
    trim(c, { rail: true });
    for (let f = 1.2; f < 18; f += 2.4) uRib(c, f, 2.6, c.yFloor, c.ceil);
    for (let f = 2.4; f < 18; f += 2.4) {
      lights(c, [[0, f, 0.58, 1.5]]);
      pool(c, 0, f, 1.5, 2.8);
    }
    void m;
    void b;
  },

  /** The ramp down to the foundry: handrails on both walls, the floor falling under them. */
  ramp(c) {
    const { b, m } = c;
    trim(c, { rail: true });
    lights(c, [
      [0, 1.8, 0.58, 1.5],
      [0, 4.2, 0.58, 1.5],
    ]);
    pool(c, 0, 3, 1.5, 5.4);
    for (let f = 0.6; f < 6; f += 1.5) for (const sx of [-1, 1]) b.box(m.tealDim, sx * 2.47, c.floorAt(0, f) + 0.003, f, 0.02, 0.006, 0.4);
  },

  /** The foundry: a taller, industrial bay with a graphite floor, a gantry rail overhead and columns on the east wall. */
  bayHigh(c) {
    const { b, m, a } = c;
    trim(c, { rail: false, spill: true });
    lights(c, [
      [-2.2, 3, 0.22, 3.4],
      [2.2, 3, 0.22, 3.4],
      [-2.2, 8, 0.22, 3.4],
      [2.2, 8, 0.22, 3.4],
      [-2.2, 13, 0.22, 3.4],
      [2.2, 13, 0.22, 3.4],
    ]);
    for (const x of [-2.2, 2.2]) pool(c, x, 8, 1.4, 16);
    // the gantry beam, a trolley and its hook
    b.box(m.titanium, 0, c.ceil - 0.42, 8.5, 0.34, 0.3, 16.6);
    for (const sx of [-1, 1]) b.box(m.titanium, sx * 4.0, c.ceil - 0.5, 8.5, 0.16, 0.16, 16.6);
    b.box(m.graphite, 0, c.ceil - 0.74, 13, 0.5, 0.2, 0.7);
    b.tube(m.titanium, [[0, c.ceil - 0.84, 13], [0, c.ceil - 1.5, 13]], 0.014, 6);
    b.box(m.titanium, 0, c.ceil - 1.58, 13, 0.1, 0.14, 0.1);
    // columns and pipework on the east wall
    for (const f of [1.6, 5.4, 15.4]) b.box(m.graphite, 4.0, (c.ceil + c.yFloor) / 2, f, 0.34, c.ceil - c.yFloor, 0.34);
    for (const y of [0.9, 1.1]) b.tube(m.aluminium, [[4.1, y, 0.2], [4.1, y, 10.2]], 0.045, 8);
    // floor markings: two bay lines and a drain grate along the centre
    for (const sx of [-1, 1]) b.box(m.tealDim, sx * 1.1, c.yFloor + 0.003, 8.5, 0.05, 0.006, 16.4);
    b.box(m.dark, 0, c.yFloor + 0.004, 8.5, 0.5, 0.008, 16.4);
    void a;
  },

  /** The roller-door passage: a shutter drum and half-raised slats at its mouth, low strip lights. */
  passage(c) {
    const { b, m, a } = c;
    trim(c, { rail: false });
    const top = (c.def.entry?.top ?? 1.65) + c.level;
    b.box(m.graphite, 0, top + 0.28, 0.2, 3.9, 0.36, 0.36);
    for (let k = 0; k < 4; k++) b.box(m.aluminium, 0, top - 0.04 - k * 0.07, 0.2, 3.1, 0.05, 0.03);
    lights(c, [
      [0, 2, 0.5, 1.6],
      [0, 5, 0.5, 1.6],
    ]);
    pool(c, 0, 3.5, 1.6, 6);
    void a;
  },

  /** The theatre: a round room under a ring of light that circles the lamp. */
  theatre(c) {
    const { b, m, a } = c;
    trim(c, { rail: false });
    const x = 0;
    const f = 7.2;
    b.ring(a.panel, x, c.ceil - 0.06, f, 3.0, 0.07, 96);
    b.ring(m.tealDim, x, c.ceil - 0.06, f, 4.6, 0.02, 96);
    b.ring(m.teal, x, c.yFloor + 0.004, f, 3.0, 0.014, 96);
    b.ring(m.tealDim, x, c.yFloor + 0.004, f, 5.4, 0.01, 96);
    pool(c, x, f, 8, 8, a.glow);
  },

  /** The recovery suite: warm white, a calm room, and a tall window wall of light at the end of the route. */
  suite(c) {
    const { b, m, a } = c;
    trim(c, { rail: false, spill: false });
    // the window wall
    b.box(a.frame, 0, 0.45, 13.97, 7.2, 3.3, 0.06);
    b.box(a.warm, 0, 0.45, 13.94, 6.9, 3.1, 0.03);
    for (let k = -3; k <= 3; k++) b.box(a.frame, k * 1.15, 0.45, 13.9, 0.035, 3.1, 0.05);
    b.box(a.frame, 0, 0.7, 13.9, 6.9, 0.035, 0.05);
    pool(c, 0, 12, 7, 4.5, a.glowWarm);
    lights(c, [
      [-1.6, 4, 0.7, 1.6],
      [1.6, 4, 0.7, 1.6],
      [-1.6, 9, 0.7, 1.6],
      [1.6, 9, 0.7, 1.6],
    ], a.warm);
    pool(c, 0, 6.5, 4.5, 9, a.glowWarm);
    // a low bench under the window
    b.box(m.aluminium, 0, FLOOR + 0.2, 12.4, 3.2, 0.06, 0.5);
    b.box(a.fix.casework, 0, FLOOR + 0.12, 12.4, 3.0, 0.2, 0.42);
  },
};

