/**
 * h6_drive_room — Chapter 6, "Drive Room" (plan H4.6; story.md). The loop is broken and the corridor
 * runs straight to the engine room. Meridian's first party is already aboard, with tuned troopers whose
 * phase lamps drag the Unstrung into the present. In the Drive room the oldest Lind explains the string;
 * Voss arrives with the second wave; Sana Kade comes across with it and turns the lamps off; Voss is
 * beaten and surrenders; the player spares him or does not (`vossSpared`); Lind turns to the console and
 * the chapter ends (chapter 7 is the choice at the Drive).
 *
 *   x →  0      384  400        1088      1392 1408                         2688 2704       2992
 *        corridor A  the bay     corridor B  the DRIVE ROOM (two levels)         the vestibule
 *        (start)     (fight 1)               columns round the Drive, a gantry   (Voss's boat)
 *                                            C on three sides, Lind's console
 *
 * Beats: 1 corridor and machinery bay: a boarding party woken from the door (a tuned trooper pulls two
 * drifters across) · 2 the Drive room: Lind's two scenes (a lull) · 3 the east door is cut open and Voss
 * arrives; his lamps come on · 4 Sana appears on the gantry (after three pulls, or 40 s) and the lamps
 * go dark · 5 Voss surrenders (never dies before) and the player chooses · 6 Lind turns to the console,
 * `chapter_end`.
 *
 * Source units (inches), Z up. Pure data: no DOM. Every number is a named constant.
 */
import {
  box,
  pointLight,
  prism,
  v3,
  type BrushSource,
  type EntitySource,
  type LevelSource,
  type Vec3,
  type VisZone,
} from '../compiler';
import { modelPath } from '../assets/models/info';
import { corridor, hatchway, join, place, visOf, type Fragment } from './kit';

const WALL = 16;
const NODRAW = 'harmonic/nodraw';
const STEEL = 'harmonic/steel_plate';
const RUST = 'harmonic/steel_rust';
const PAINT = 'harmonic/paint_white_2030';
const ENAMEL = 'harmonic/enamel_green_2030';
const GRATING = 'harmonic/grating';
const HAZARD = 'harmonic/hazard_stripe';
const GLOW_COLD = 'harmonic/lamp_cold';
const GLOW_WARM = 'harmonic/lamp_warm';
const CONCRETE = 'harmonic/concrete';

/** Cold work-light blue, the Drive's own light, and the warm amber of Lind's console. */
const COLD: [number, number, number] = [150, 190, 255];
const CORE: [number, number, number] = [110, 170, 255];
const AMBER: [number, number, number] = [255, 214, 150];

/** Every light is scaled by this: the ship is dim by design, but the Drive room must read. */
const LIGHT_BOOST = 1.8;
const glowLight = (o: Parameters<typeof pointLight>[0]): EntitySource =>
  pointLight({ ...o, intensity: (o.intensity ?? 1) * LIGHT_BOOST });

// ─── layout ──────────────────────────────────────────────────────────────────────────────────

/** Corridor A (x 0..384) and the hatch after it; the bay's west wall is x 400..416. */
const CORR_A = 384;
/** The machinery bay interior. */
const BAY = { x0: 416, x1: 1072, y0: -320, y1: 320, h: 176 };
/** Corridor B from the bay's east wall to the Drive room's west wall. */
const CORR_B = { x0: 1088, length: 288 };
const HATCH_B_X = 1376;
/** The Drive room interior. The Drive stands at DRIVE (x, y). */
const ROOM = { x0: 1408, x1: 2688, y0: -640, y1: 640, h: 512 };
const DRIVE = { x: 2048, y: 0 };
/** The vestibule behind the east breach door. */
const VEST = { x0: 2704, x1: 2976, y0: -192, y1: 192, h: 160 };
/** The east door: a 128-wide, 128-high opening the breach door fills. */
const BREACH = { halfWidth: 64, height: 128 };
/** The gantry deck height (top) and its footprint. */
const GANTRY_Z = 208;
const GANTRY_W = 96;
const STAIR_X0 = 1440;
const STAIR_RUN = 12;
const STAIR_RISE = 8;
const STAIR_STEPS = GANTRY_Z / STAIR_RISE; // 26
const GANTRY_X0 = STAIR_X0 + STAIR_STEPS * STAIR_RUN; // 1752
/** The columns round the Drive. */
const COLUMNS = 8;
const COLUMN_RADIUS = 260;
const COLUMN_R = 20;
const DISC_Z = [96, 176, 256, 336, 416] as const;
const DISC_R = [150, 130, 112, 96, 80] as const;
/** Lind's console on the south dais. */
const DAIS = { x0: 1960, x1: 2140, y0: -620, y1: -420, z: 12 };
/** Seconds after the breach before Sana appears if the lamps have not pulled three times. */
export const SANA_FALLBACK_SECONDS = 40;
/** Pulls (people dragged over) that bring Sana in. */
export const SANA_AFTER_PULLS = 3;

/** Waypoints and boxes the test and the level share. */
export const H6 = {
  start: v3(96, 0, 1),
  room: ROOM,
  drive: DRIVE,
  bay: BAY,
  vest: VEST,
  gantryZ: GANTRY_Z,
  /** The critical path: corridor A, the bay, corridor B, in to the console. */
  path: [
    v3(96, 0, 0),
    v3(380, 0, 0),
    v3(520, 0, 0),
    v3(760, -100, 0),
    v3(1000, 0, 0),
    v3(1240, 0, 0),
    v3(1440, 0, 0),
    v3(1660, 0, 0),
  ],
  /** Where the lull starts (entering the Drive room's west end). */
  lindZone: { min: v3(1424, -200, 0), max: v3(1560, 200, 160) },
  lind: v3(2050, -430, DAIS.z),
  sana: v3(2630, 0, GANTRY_Z),
  console: { min: v3(1970, -480, 0), max: v3(2130, -370, 100) },
  consoleStand: v3(2050, -400, 0),
  breachDoor: {
    min: v3(2688, -BREACH.halfWidth, 0),
    max: v3(2704, BREACH.halfWidth, BREACH.height),
  },
};

/** The roster, asleep until its scene. `wave`: when it wakes. */
export const H6_ENEMIES = [
  { name: 'tuned_a1', cls: 'npc_meridian_tuned', wave: 'bay' },
  { name: 'trooper_a1', cls: 'npc_meridian_trooper', wave: 'bay' },
  { name: 'trooper_a2', cls: 'npc_meridian_trooper', wave: 'bay' },
  { name: 'shield_a1', cls: 'npc_meridian_shield', wave: 'bay' },
  { name: 'drifter_a1', cls: 'npc_unstrung_drifter', wave: 'bay' },
  { name: 'drifter_a2', cls: 'npc_unstrung_drifter', wave: 'bay' },
  { name: 'voss', cls: 'npc_meridian_voss', wave: 'breach' },
  { name: 'trooper_b1', cls: 'npc_meridian_trooper', wave: 'breach' },
  { name: 'trooper_b2', cls: 'npc_meridian_trooper', wave: 'breach' },
  { name: 'tuned_b1', cls: 'npc_meridian_tuned', wave: 'breach' },
  { name: 'tuned_b2', cls: 'npc_meridian_tuned', wave: 'breach' },
  { name: 'shield_b1', cls: 'npc_meridian_shield', wave: 'breach' },
  { name: 'drifter_b1', cls: 'npc_unstrung_drifter', wave: 'breach' },
  { name: 'drifter_b2', cls: 'npc_unstrung_drifter', wave: 'breach' },
  { name: 'drifter_b3', cls: 'npc_unstrung_drifter', wave: 'breach' },
  { name: 'drifter_b4', cls: 'npc_unstrung_drifter', wave: 'breach' },
] as const;

const TUNED_NAMES = ['tuned_a1', 'tuned_b1', 'tuned_b2'];
const MERIDIAN_NAMES = H6_ENEMIES.filter(
  (e) => e.cls.startsWith('npc_meridian_') && e.name !== 'voss',
).map((e) => e.name);

// ─── helpers ─────────────────────────────────────────────────────────────────────────────────

const model = (
  name: string,
  x: number,
  y: number,
  z: number,
  yaw: number,
  keys: Record<string, string> = {},
): EntitySource => ({
  classname: 'prop_dynamic',
  origin: v3(x, y, z),
  angles: v3(0, yaw, 0),
  keys: { model: modelPath(name), ...keys },
});

const dialogue = (
  name: string,
  script: string,
  outputs: string[] = [],
  extra: Record<string, string> = {},
): EntitySource => ({
  classname: 'harmonic_dialogue',
  keys: { targetname: name, script, ...extra },
  outputs,
});

const relay = (
  name: string,
  outputs: string[],
  extra: Record<string, string> = {},
): EntitySource => ({
  classname: 'logic_relay',
  keys: { targetname: name, ...extra },
  outputs,
});

const volume = (
  name: string,
  min: Vec3,
  max: Vec3,
  outputs: string[],
  opts: { once?: boolean; disabled?: boolean } = {},
): EntitySource => {
  const once = opts.once ?? true;
  return {
    classname: once ? 'trigger_once' : 'trigger_multiple',
    keys: {
      targetname: name,
      spawnflags: '1',
      ...(once ? {} : { wait: '0.1' }),
      ...(opts.disabled ? { StartDisabled: '1' } : {}),
    },
    brushes: [box(min, max, NODRAW)],
    outputs,
  };
};

interface Gap {
  wall: 'north' | 'south' | 'east' | 'west';
  /** Centre along the wall (an absolute coordinate). */
  at: number;
  width: number;
  height: number;
}

/** A hollow room: floor, ceiling and four walls (corners owned by north/south), with door gaps. */
function shell(
  min: Vec3,
  max: Vec3,
  mats: { wall: string; floor: string; ceiling: string },
  gaps: Gap[],
): BrushSource[] {
  const out: BrushSource[] = [
    box(v3(min.x - WALL, min.y - WALL, -WALL), v3(max.x + WALL, max.y + WALL, 0), mats.floor),
    box(
      v3(min.x - WALL, min.y - WALL, max.z),
      v3(max.x + WALL, max.y + WALL, max.z + WALL),
      mats.ceiling,
    ),
  ];
  const wall = (
    x0: number,
    y0: number,
    x1: number,
    y1: number,
    gap: Gap | undefined,
    along: 'x' | 'y',
  ): void => {
    if (!gap) {
      out.push(box(v3(x0, y0, 0), v3(x1, y1, max.z), mats.wall));
      return;
    }
    const a = gap.at - gap.width / 2;
    const b = gap.at + gap.width / 2;
    if (along === 'x') {
      out.push(
        box(v3(x0, y0, 0), v3(a, y1, max.z), mats.wall),
        box(v3(b, y0, 0), v3(x1, y1, max.z), mats.wall),
        box(v3(a, y0, gap.height), v3(b, y1, max.z), mats.wall),
      );
    } else {
      out.push(
        box(v3(x0, y0, 0), v3(x1, a, max.z), mats.wall),
        box(v3(x0, b, 0), v3(x1, y1, max.z), mats.wall),
        box(v3(x0, a, gap.height), v3(x1, b, max.z), mats.wall),
      );
    }
  };
  const g = (w: Gap['wall']) => gaps.find((x) => x.wall === w);
  wall(min.x - WALL, min.y - WALL, max.x + WALL, min.y, g('south'), 'x');
  wall(min.x - WALL, max.y, max.x + WALL, max.y + WALL, g('north'), 'x');
  wall(min.x - WALL, min.y, min.x, max.y, g('west'), 'y');
  wall(max.x, min.y, max.x + WALL, max.y, g('east'), 'y');
  return out;
}

// ─── corridors (the kit) ─────────────────────────────────────────────────────────────────────

function approach(): Fragment {
  return join(
    place(corridor({ length: CORR_A, era: '2030', name: 'ca' }), v3(0, 0, 0)),
    place(hatchway({ door: 'open', era: '2030', name: 'hatch_a' }), v3(CORR_A, 0, 0)),
    place(corridor({ length: CORR_B.length, era: '2030', name: 'cb' }), v3(CORR_B.x0, 0, 0)),
    place(hatchway({ door: 'open', era: '2030', name: 'hatch_b' }), v3(HATCH_B_X, 0, 0)),
  );
}

// ─── the machinery bay ───────────────────────────────────────────────────────────────────────

/** Cover in the bay: [x, y, w, d, h] boxes and [x, y] pillars. */
const BAY_BLOCKS: Array<[number, number, number, number, number]> = [
  [560, -200, 80, 56, 52],
  [560, 150, 80, 56, 52],
  [700, -60, 56, 120, 44],
  [840, -230, 96, 56, 56],
  [840, 180, 96, 56, 56],
  [980, 60, 48, 48, 60],
];
const BAY_PILLARS: Array<[number, number]> = [
  [640, -120],
  [640, 120],
  [800, 0],
  [920, -130],
  [920, 130],
];

function bay(): { brushes: BrushSource[]; entities: EntitySource[]; zone: VisZone } {
  const { x0, x1, y0, y1, h } = BAY;
  const brushes: BrushSource[] = shell(
    v3(x0, y0, 0),
    v3(x1, y1, h),
    { wall: RUST, floor: STEEL, ceiling: PAINT },
    [
      { wall: 'west', at: 0, width: 64, height: 104 },
      { wall: 'east', at: 0, width: 64, height: 104 },
    ],
  );
  // The bay's floor is grating along the lanes; hazard edging along the walls.
  brushes.push(
    box(v3(x0, y0, 0), v3(x1, y0 + 6, 2), HAZARD),
    box(v3(x0, y1 - 6, 0), v3(x1, y1, 2), HAZARD),
    box(v3(x0 + 24, -40, 0), v3(x1 - 24, 40, 1), GRATING),
  );
  for (const [x, y, w, d, hh] of BAY_BLOCKS) {
    brushes.push(box(v3(x, y, 0), v3(x + w, y + d, hh), ENAMEL));
    brushes.push(box(v3(x + 4, y + 4, hh), v3(x + w - 4, y + d - 4, hh + 4), STEEL));
  }
  for (const [x, y] of BAY_PILLARS) {
    brushes.push(prism(v3(x, y, 0), 20, h, 8, STEEL));
    brushes.push(prism(v3(x, y, 40), 22, 6, 8, GLOW_COLD));
  }
  // Overhead beams.
  for (let x = x0 + 80; x < x1; x += 160)
    brushes.push(box(v3(x, y0, h - 24), v3(x + 24, y1, h), STEEL));
  const entities: EntitySource[] = [];
  const lamps: Array<[number, number]> = [
    [500, -180],
    [500, 180],
    [740, 0],
    [840, -200],
    [840, 200],
    [1000, 0],
  ];
  for (const [x, y] of lamps) {
    brushes.push(box(v3(x - 12, y - 4, h - 4), v3(x + 12, y + 4, h), GLOW_COLD));
    entities.push(
      glowLight({
        origin: v3(x, y, h - 16),
        color: COLD,
        intensity: 0.85,
        radius: 400,
        falloff: 110,
        bounce: 0.2,
        size: 8,
      }),
    );
  }
  entities.push(
    glowLight({
      origin: v3(1040, 0, 70),
      color: AMBER,
      intensity: 0.5,
      radius: 220,
      falloff: 70,
      bounce: 0.15,
      size: 6,
    }),
  );
  return {
    brushes,
    entities,
    zone: {
      name: 'bay',
      min: v3(x0 - WALL, y0 - WALL, -WALL),
      max: v3(x1 + WALL, y1 + WALL, h + WALL),
    },
  };
}

// ─── the Drive room ──────────────────────────────────────────────────────────────────────────

const polar = (i: number, n: number, r: number): { x: number; y: number } => ({
  x: DRIVE.x + r * Math.cos((2 * Math.PI * i) / n),
  y: DRIVE.y + r * Math.sin((2 * Math.PI * i) / n),
});

/** The Stillwater Drive itself: a plinth, a spine of stacked field discs, a cage of columns. */
function theDrive(): { brushes: BrushSource[]; entities: EntitySource[] } {
  const c = v3(DRIVE.x, DRIVE.y, 0);
  const brushes: BrushSource[] = [];
  const entities: EntitySource[] = [];
  // Floor inlay: a glowing ring set in a steel disc.
  brushes.push(prism(c, 352, 1.5, 24, GLOW_COLD, 0));
  brushes.push(prism(c, 340, 2, 24, STEEL, 0));
  brushes.push(prism(c, 200, 3, 16, HAZARD, 0));
  // Plinth, spine, discs and their glowing rims.
  brushes.push(prism(c, 176, 24, 16, STEEL, 11.25));
  brushes.push(prism(c, 168, 6, 16, GLOW_COLD, 11.25));
  brushes.push(prism(v3(DRIVE.x, DRIVE.y, 24), 30, ROOM.h - 24, 12, GLOW_COLD));
  for (const z of [70, 150, 230, 310, 390, 470])
    brushes.push(prism(v3(DRIVE.x, DRIVE.y, z), 40, 22, 12, STEEL));
  DISC_Z.forEach((z, i) => {
    brushes.push(prism(v3(DRIVE.x, DRIVE.y, z), DISC_R[i], 10, 24, STEEL));
    brushes.push(prism(v3(DRIVE.x, DRIVE.y, z + 3), DISC_R[i] + 3, 3, 24, GLOW_COLD));
    brushes.push(prism(v3(DRIVE.x, DRIVE.y, z - 22), 40, 6, 12, GLOW_COLD));
  });
  // The columns: cover at the foot, bands of light up the shaft.
  for (let i = 0; i < COLUMNS; i++) {
    const p = polar(i, COLUMNS, COLUMN_RADIUS);
    brushes.push(prism(v3(p.x, p.y, 0), 30, 16, 8, STEEL));
    brushes.push(prism(v3(p.x, p.y, 0), COLUMN_R, ROOM.h, 8, STEEL));
    for (const z of [90, 210, 330, 450])
      brushes.push(prism(v3(p.x, p.y, z), COLUMN_R + 2, 6, 8, GLOW_COLD));
  }
  // Four arms tying the cardinal columns to the spine.
  for (const z of [300]) {
    brushes.push(
      box(v3(DRIVE.x + 36, DRIVE.y - 4, z), v3(DRIVE.x + COLUMN_RADIUS, DRIVE.y + 4, z + 8), STEEL),
      box(v3(DRIVE.x - COLUMN_RADIUS, DRIVE.y - 4, z), v3(DRIVE.x - 36, DRIVE.y + 4, z + 8), STEEL),
      box(v3(DRIVE.x - 4, DRIVE.y + 36, z), v3(DRIVE.x + 4, DRIVE.y + COLUMN_RADIUS, z + 8), STEEL),
      box(v3(DRIVE.x - 4, DRIVE.y - COLUMN_RADIUS, z), v3(DRIVE.x + 4, DRIVE.y - 36, z + 8), STEEL),
    );
  }
  // The Drive's own light: three cold sources up the spine and a low spill on the floor.
  for (const [z, intensity, radius] of [
    [60, 1.4, 620],
    [250, 2.4, 1000],
    [440, 1.6, 700],
  ] as const)
    entities.push(
      glowLight({
        origin: v3(DRIVE.x, DRIVE.y, z),
        color: CORE,
        intensity,
        radius,
        falloff: 160,
        bounce: 0.3,
        size: 20,
      }),
    );
  return { brushes, entities };
}

/** Cover blocks on the Drive room floor: [x, y, w, d, h]. */
const ROOM_BLOCKS: Array<[number, number, number, number, number]> = [
  [1640, -300, 96, 64, 60],
  [1640, 236, 96, 64, 60],
  [2400, -330, 96, 64, 60],
  [2400, 266, 96, 64, 60],
  [1540, -90, 48, 48, 44],
  [1540, 42, 48, 48, 44],
  [2540, -150, 48, 96, 52],
  [2540, 54, 48, 96, 52],
];

function driveRoom(): { brushes: BrushSource[]; entities: EntitySource[]; zone: VisZone } {
  const { x0, x1, y0, y1, h } = ROOM;
  const brushes: BrushSource[] = shell(
    v3(x0, y0, 0),
    v3(x1, y1, h),
    { wall: PAINT, floor: CONCRETE, ceiling: RUST },
    [
      { wall: 'west', at: 0, width: 64, height: 104 },
      { wall: 'east', at: 0, width: BREACH.halfWidth * 2, height: BREACH.height },
    ],
  );
  const entities: EntitySource[] = [];
  // Wall ribs and light slits on the north and south walls, and on the east and west walls.
  for (let x = x0 + 80; x < x1 - 40; x += 160) {
    brushes.push(box(v3(x, y1 - 14, 0), v3(x + 24, y1, h), STEEL));
    brushes.push(box(v3(x, y0, 0), v3(x + 24, y0 + 14, h), STEEL));
    brushes.push(box(v3(x + 70, y1 - 3, 250), v3(x + 82, y1, 470), GLOW_COLD));
    brushes.push(box(v3(x + 70, y0, 250), v3(x + 82, y0 + 3, 470), GLOW_COLD));
    brushes.push(box(v3(x, y1 - 14, 0), v3(x + 24, y1, 24), ENAMEL));
  }
  for (const y of [-480, -320, -160, 160, 320, 480]) {
    brushes.push(box(v3(x1 - 14, y - 12, 0), v3(x1, y + 12, h), STEEL));
    brushes.push(box(v3(x0, y - 12, 0), v3(x0 + 14, y + 12, h), STEEL));
    brushes.push(box(v3(x1 - 3, y + 40, 250), v3(x1, y + 52, 470), GLOW_COLD));
  }
  // Ceiling beams.
  for (let y = y0 + 64; y < y1; y += 192)
    brushes.push(box(v3(x0, y, h - 32), v3(x1, y + 24, h), STEEL));
  for (let x = x0 + 96; x < x1; x += 224)
    brushes.push(box(v3(x, y0, h - 20), v3(x + 20, y1, h), STEEL));
  // The gantry: C-shaped, north, south and east, on columns, with rails and stairs.
  const gz = GANTRY_Z;
  const deck = (xa: number, ya: number, xb: number, yb: number): void => {
    brushes.push(
      box(v3(xa, ya, gz - 8), v3(xb, yb, gz), GRATING, { faces: { bottom: { material: STEEL } } }),
    );
    brushes.push(box(v3(xa, ya, gz - 24), v3(xb, yb, gz - 8), STEEL));
  };
  deck(GANTRY_X0, y1 - GANTRY_W, x1, y1);
  deck(GANTRY_X0, y0, x1, y0 + GANTRY_W);
  deck(x1 - GANTRY_W, y0 + GANTRY_W, x1, y1 - GANTRY_W);
  // The gantry's inner rails.
  const rail = (xa: number, ya: number, xb: number, yb: number): void => {
    brushes.push(box(v3(xa, ya, gz + 34), v3(xb, yb, gz + 38), STEEL));
    brushes.push(box(v3(xa, ya, gz + 16), v3(xb, yb, gz + 19), STEEL));
  };
  const post = (x: number, y: number): void =>
    void brushes.push(box(v3(x - 2, y - 2, gz), v3(x + 2, y + 2, gz + 38), STEEL));
  rail(GANTRY_X0, y1 - GANTRY_W - 4, x1 - GANTRY_W, y1 - GANTRY_W);
  rail(GANTRY_X0, y0 + GANTRY_W, x1 - GANTRY_W, y0 + GANTRY_W + 4);
  rail(x1 - GANTRY_W - 4, y0 + GANTRY_W, x1 - GANTRY_W, y1 - GANTRY_W);
  for (let x = GANTRY_X0 + 16; x < x1 - GANTRY_W; x += 160) {
    post(x, y1 - GANTRY_W - 2);
    post(x, y0 + GANTRY_W + 2);
  }
  for (let y = y0 + GANTRY_W + 80; y < y1 - GANTRY_W; y += 160) post(x1 - GANTRY_W - 2, y);
  // Support columns under the gantry's inner edge.
  for (let x = GANTRY_X0 + 120; x < x1 - GANTRY_W; x += 280) {
    brushes.push(box(v3(x, y1 - GANTRY_W - 16, 0), v3(x + 16, y1 - GANTRY_W, gz - 24), STEEL));
    brushes.push(box(v3(x, y0 + GANTRY_W, 0), v3(x + 16, y0 + GANTRY_W + 16, gz - 24), STEEL));
  }
  // Stairs up to the gantry's west ends, along the north and south walls.
  const stair = (ya: number): void => {
    for (let i = 0; i < STAIR_STEPS; i++) {
      const xa = STAIR_X0 + i * STAIR_RUN;
      brushes.push(
        box(v3(xa, ya, 0), v3(xa + STAIR_RUN, ya + 80, (i + 1) * STAIR_RISE), STEEL, {
          faces: { top: { material: GRATING } },
        }),
      );
    }
  };
  stair(y1 - 80);
  stair(y0);
  // Floor cover.
  for (const [x, y, w, d, hh] of ROOM_BLOCKS) {
    brushes.push(box(v3(x, y, 0), v3(x + w, y + d, hh), ENAMEL));
    brushes.push(box(v3(x + 4, y + 4, hh), v3(x + w - 4, y + d - 4, hh + 4), STEEL));
  }
  // Lind's dais and console on the south side.
  const D = DAIS;
  brushes.push(box(v3(D.x0, D.y0, 0), v3(D.x1, D.y1, D.z), STEEL));
  brushes.push(box(v3(D.x0, D.y1 - 6, D.z), v3(D.x1, D.y1, D.z + 1), HAZARD));
  brushes.push(box(v3(1996, -500, D.z), v3(2104, -470, D.z + 40), STEEL));
  brushes.push(box(v3(1992, -504, D.z + 40), v3(2108, -466, D.z + 46), ENAMEL));
  // Console readouts: thin amber and cold strips set in the desk, not slabs of light.
  for (let x = 2004; x < 2100; x += 24) {
    brushes.push(box(v3(x, -496, D.z + 46), v3(x + 16, -490, D.z + 48), GLOW_WARM));
    brushes.push(box(v3(x + 4, -482, D.z + 46), v3(x + 12, -476, D.z + 48), GLOW_COLD));
  }
  brushes.push(box(v3(2006, -640, 120), v3(2094, -626, 330), STEEL));
  for (const x of [2022, 2044, 2066])
    brushes.push(box(v3(x, -626, 140), v3(x + 6, -624, 310), GLOW_WARM));
  // The lamp board on the east gantry: where Sana stands.
  brushes.push(box(v3(x1 - 40, -44, gz), v3(x1 - 14, 44, gz + 52), STEEL));
  brushes.push(box(v3(x1 - 44, -40, gz + 28), v3(x1 - 40, 40, gz + 48), GLOW_COLD));
  // Room lights: ceiling rings round the Drive, gantry lamps, the console's amber.
  for (let i = 0; i < 6; i++) {
    const p = polar(i + 0.5, 6, 470);
    brushes.push(box(v3(p.x - 16, p.y - 6, h - 6), v3(p.x + 16, p.y + 6, h), GLOW_COLD));
    entities.push(
      glowLight({
        origin: v3(p.x, p.y, h - 20),
        color: COLD,
        intensity: 0.8,
        radius: 520,
        falloff: 130,
        bounce: 0.25,
        size: 10,
      }),
    );
  }
  for (const [x, y] of [
    [1900, y1 - 50],
    [2300, y1 - 50],
    [1900, y0 + 50],
    [2300, y0 + 50],
    [x1 - 50, 0],
  ] as const)
    entities.push(
      glowLight({
        origin: v3(x, y, gz + 90),
        color: COLD,
        intensity: 0.7,
        radius: 360,
        falloff: 90,
        bounce: 0.2,
        size: 8,
      }),
    );
  entities.push(
    glowLight({
      origin: v3(2050, -540, 120),
      color: AMBER,
      intensity: 1.3,
      radius: 360,
      falloff: 90,
      bounce: 0.25,
      size: 10,
    }),
    glowLight({
      origin: v3(1480, 0, 90),
      color: COLD,
      intensity: 0.7,
      radius: 300,
      falloff: 80,
      bounce: 0.2,
      size: 8,
    }),
  );
  return {
    brushes,
    entities,
    zone: {
      name: 'drive',
      min: v3(x0 - WALL, y0 - WALL, -WALL),
      max: v3(x1 + WALL, y1 + WALL, h + WALL),
    },
  };
}

// ─── the vestibule and the breach door ───────────────────────────────────────────────────────

function vestibule(): { brushes: BrushSource[]; entities: EntitySource[]; zone: VisZone } {
  const { x0, x1, y0, y1, h } = VEST;
  const brushes: BrushSource[] = shell(
    v3(x0, y0, 0),
    v3(x1, y1, h),
    { wall: RUST, floor: STEEL, ceiling: PAINT },
    [],
  );
  // The boat's boarding clamp on the east wall, hazard edging, crates.
  brushes.push(
    box(v3(x1 - 12, -64, 0), v3(x1, 64, 120), HAZARD),
    box(v3(x1 - 20, -56, 8), v3(x1 - 12, 56, 112), STEEL),
    box(v3(x0 + 40, y0, 0), v3(x0 + 104, y0 + 40, 48), ENAMEL),
    box(v3(x0 + 40, y1 - 40, 0), v3(x0 + 104, y1, 48), ENAMEL),
  );
  const entities: EntitySource[] = [
    glowLight({
      origin: v3(2800, 0, h - 16),
      color: COLD,
      intensity: 0.9,
      radius: 360,
      falloff: 100,
      bounce: 0.2,
      size: 8,
    }),
    glowLight({
      origin: v3(2940, 0, 100),
      color: [255, 190, 130],
      intensity: 0.8,
      radius: 260,
      falloff: 80,
      bounce: 0.2,
      size: 8,
    }),
  ];
  brushes.push(box(v3(2788, -14, h - 4), v3(2812, 14, h), GLOW_COLD));
  return {
    brushes,
    entities,
    zone: {
      name: 'vest',
      min: v3(x0 - WALL, y0 - WALL, -WALL),
      max: v3(x1 + WALL, y1 + WALL, h + WALL),
    },
  };
}

// ─── enemies and nav ─────────────────────────────────────────────────────────────────────────

const TUNED_TINT = '150 205 255';
const VOSS_TINT = '215 190 160';

function npc(
  cls: string,
  name: string,
  squad: string,
  x: number,
  y: number,
  yaw: number,
  keys: Record<string, string> = {},
): EntitySource {
  return {
    classname: cls,
    origin: v3(x, y, 0),
    angles: v3(0, yaw, 0),
    ...(cls === 'npc_unstrung_drifter' ? { layer: 'past' as const } : {}),
    keys: { targetname: name, squad, startasleep: '1', ...keys },
  };
}

function enemies(): EntitySource[] {
  const t = { rendercolor: TUNED_TINT };
  return [
    npc('npc_meridian_tuned', 'tuned_a1', 'a', 980, 120, 180, t),
    npc('npc_meridian_trooper', 'trooper_a1', 'a', 940, -150, 180),
    npc('npc_meridian_trooper', 'trooper_a2', 'a', 1000, -30, 180),
    npc('npc_meridian_shield', 'shield_a1', 'a', 880, 170, 180),
    npc('npc_unstrung_drifter', 'drifter_a1', 'ua', 700, 210, 270),
    npc('npc_unstrung_drifter', 'drifter_a2', 'ua', 760, -230, 90),
    npc('npc_meridian_voss', 'voss', 'b', 2900, 0, 180, { rendercolor: VOSS_TINT }),
    npc('npc_meridian_trooper', 'trooper_b1', 'b', 2790, -70, 180),
    npc('npc_meridian_trooper', 'trooper_b2', 'b', 2790, 70, 180),
    npc('npc_meridian_tuned', 'tuned_b1', 'b', 2850, -110, 180, t),
    npc('npc_meridian_tuned', 'tuned_b2', 'b', 2850, 110, 180, t),
    npc('npc_meridian_shield', 'shield_b1', 'b', 2750, 0, 180),
    npc('npc_unstrung_drifter', 'drifter_b1', 'ub', 2480, -250, 180),
    npc('npc_unstrung_drifter', 'drifter_b2', 'ub', 2480, 250, 180),
    npc('npc_unstrung_drifter', 'drifter_b3', 'ub', 2150, -420, 90),
    npc('npc_unstrung_drifter', 'drifter_b4', 'ub', 2150, 420, 270),
  ];
}

function nodes(): EntitySource[] {
  const out: EntitySource[] = [];
  const add = (x: number, y: number): void =>
    void out.push({ classname: 'info_node', origin: v3(x, y, 0) });
  for (let x = 140; x <= 380; x += 80) add(x, 0);
  for (let x = 450; x <= 1050; x += 120) for (const y of [-240, -120, 0, 120, 240]) add(x, y);
  for (let x = 1100; x <= 1380; x += 90) add(x, 0);
  const near = (x: number, y: number, r: number): boolean =>
    Math.hypot(x - DRIVE.x, y - DRIVE.y) < r;
  for (let x = 1450; x <= 2650; x += 100)
    for (const y of [-580, -430, -300, -150, 0, 150, 300, 430, 580]) {
      if (near(x, y, 225)) continue;
      if (y < -380 && x > DAIS.x0 - 30 && x < DAIS.x1 + 30) continue;
      add(x, y);
    }
  add(2696, 0);
  for (const x of [2740, 2840, 2940]) for (const y of [-110, 0, 110]) add(x, y);
  return out;
}

// ─── the story flow ──────────────────────────────────────────────────────────────────────────

const group = (names: readonly string[], input: string, delay = 0): string[] =>
  names.map((n) => `OnTrigger ${n},${input},,${delay},1`);

function flow(): EntitySource[] {
  const bay = H6_ENEMIES.filter((e) => e.wave === 'bay').map((e) => e.name);
  const breach = H6_ENEMIES.filter((e) => e.wave === 'breach').map((e) => e.name);
  const breachFight = breach.filter((n) => n !== 'voss' && !n.startsWith('drifter'));
  const breachDrifters = breach.filter((n) => n.startsWith('drifter'));
  const lz = H6.lindZone;
  const cn = H6.console;
  const fire = (names: readonly string[], input: string, delay = 0): string[] =>
    names.map((n) => `${n},${input},,${delay},1`);
  return [
    { classname: 'info_player_start', origin: H6.start, angles: v3(0, 0, 0) },
    // Weapons: an armoury locker left open in corridor A (chapters start empty).
    { classname: 'harmonic_weapon_pulse', origin: v3(180, -14, 0) },
    { classname: 'harmonic_weapon_coil', origin: v3(220, -14, 0) },
    { classname: 'harmonic_weapon_tuner', origin: v3(260, -14, 0) },
    { classname: 'harmonic_ammo_pulse', origin: v3(180, 14, 0) },
    { classname: 'harmonic_ammo_coil', origin: v3(220, 14, 0) },
    { classname: 'harmonic_ammo_coil', origin: v3(260, 14, 0) },
    { classname: 'harmonic_ammo_pulse', origin: v3(1470, 120, 0) },
    { classname: 'harmonic_ammo_coil', origin: v3(1470, -120, 0) },
    { classname: 'harmonic_ammo_coil', origin: v3(1700, 280, 0) },
    // 1 · the approach.
    { classname: 'logic_auto', outputs: ['OnMapSpawn arrive_dialogue,Start,,1.5,1'] },
    dialogue('arrive_dialogue', 'ch6.arrive'),
    volume('bay_wake', v3(420, -300, 0), v3(480, 300, 100), [
      ...group(bay, 'Wake'),
      ...group(['tuned_a1', 'trooper_a1', 'trooper_a2', 'shield_a1'], 'SetEnemy', 1.2),
    ]),
    dialogue('lamp_dialogue', 'ch6.lamp'),
    // 2 · the lull: Lind explains the string, then the console.
    volume('lind_zone', lz.min, lz.max, ['OnTrigger lind1_dialogue,Start,,0.5,1']),
    dialogue('lind1_dialogue', 'ch6.lind1', ['OnFinished lind2_dialogue,Start,,1,1']),
    dialogue('lind2_dialogue', 'ch6.lind2', ['OnFinished breach_start,Trigger,,1.5,1']),
    // 3 · the breach: the east door is cut open, Voss speaks, the lamps come on at "Lamps on".
    relay('breach_start', [
      'OnTrigger breach_door,Open,,0,1',
      'OnTrigger breach_shake,StartShake,,0,1',
      'OnTrigger breach_sound,PlaySound,,0,1',
      ...group(breachDrifters, 'Wake', 0.5),
      ...group(['voss', ...breachFight], 'Wake', 0.5),
      'OnTrigger breach_dialogue,Start,,1.2,1',
      'OnTrigger sana_timer,Enable,,1.2,1',
    ]),
    dialogue('breach_dialogue', 'ch6.breach', ['OnLine5 lamps_on,Trigger,,0,1'], {
      interrupt: '1',
    }),
    relay('lamps_on', [...group(['voss', ...breachFight], 'SetEnemy', 0)]),
    {
      classname: 'func_door',
      keys: {
        targetname: 'breach_door',
        movedir: '-90 0 0',
        speed: '400',
        wait: '-1',
        lip: '0',
      },
      brushes: [box(H6.breachDoor.min, H6.breachDoor.max, STEEL)],
    },
    {
      classname: 'env_shake',
      keys: {
        targetname: 'breach_shake',
        amplitude: '3',
        radius: '1800',
        duration: '1.5',
        frequency: '14',
        spawnflags: '5',
      },
      origin: v3(2690, 0, 60),
    },
    {
      classname: 'ambient_generic',
      keys: { targetname: 'breach_sound', message: 'ship.groan', spawnflags: '49', health: '10' },
    },
    // 4 · Sana: three pulls bring her in, or the fallback timer. She is shown, speaks, and darkens the lamps.
    {
      classname: 'math_counter',
      keys: { targetname: 'pull_count', max: String(SANA_AFTER_PULLS) },
      outputs: ['OnHitMax sana_relay,Trigger,,0,1'],
    },
    {
      classname: 'logic_timer',
      keys: {
        targetname: 'sana_timer',
        RefireTime: String(SANA_FALLBACK_SECONDS),
        StartDisabled: '1',
      },
      outputs: ['OnTimer sana_relay,Trigger,,0,1', 'OnTimer sana_timer,Disable,,0,1'],
    },
    relay('sana_relay', [
      'OnTrigger sana,Enable,,0,1',
      'OnTrigger sana_sound,PlaySound,,0,1',
      'OnTrigger flag_sana,Test,,1,1',
    ]),
    {
      classname: 'harmonic_flag',
      keys: { targetname: 'flag_sana', flag: 'sanaHelped' },
      outputs: ['OnTrue sana_helped_dialogue,Start,,0,1', 'OnFalse sana_alone_dialogue,Start,,0,1'],
    },
    dialogue(
      'sana_helped_dialogue',
      'ch6.sana_helped',
      ['OnLine3 lamps_off,Trigger,,0,1', 'OnFinished sana_done,Trigger,,0.5,1'],
      { interrupt: '1' },
    ),
    dialogue(
      'sana_alone_dialogue',
      'ch6.sana_alone',
      ['OnLine3 lamps_off,Trigger,,0,1', 'OnFinished sana_done,Trigger,,0.5,1'],
      { interrupt: '1' },
    ),
    relay('lamps_off', [
      ...fire(TUNED_NAMES, 'LampOff').map((s) => `OnTrigger ${s}`),
      'OnTrigger lamps_off_sound,PlaySound,,0,1',
    ]),
    {
      classname: 'ambient_generic',
      keys: {
        targetname: 'lamps_off_sound',
        message: 'tuner.listen_off',
        spawnflags: '49',
        health: '10',
      },
    },
    {
      classname: 'ambient_generic',
      keys: { targetname: 'sana_sound', message: 'door.open', spawnflags: '49', health: '10' },
    },
    model('ines', H6.sana.x, H6.sana.y, H6.sana.z, 180, {
      targetname: 'sana',
      rendercolor: '140 170 205',
      solid: '0',
      StartDisabled: '1',
    }),
    // 5 · the surrender: waits for Sana's scene, then Voss and the player talk; every Meridian stands down.
    {
      classname: 'math_counter',
      keys: { targetname: 'surrender_gate', max: '2' },
      outputs: ['OnHitMax surrender_relay,Trigger,,0,1'],
    },
    relay('sana_done', ['OnTrigger surrender_gate,Add,1,0,1']),
    relay('voss_down', [
      'OnTrigger surrender_gate,Add,1,0,1',
      'OnTrigger sana_relay,Trigger,,0,1',
      'OnTrigger sana_timer,Disable,,0,1',
    ]),
    relay('surrender_relay', [
      ...fire(MERIDIAN_NAMES, 'Sleep').map((s) => `OnTrigger ${s}`),
      'OnTrigger surrender_dialogue,Start,,0.2,1',
    ]),
    dialogue('surrender_dialogue', 'ch6.surrender', ['OnFinished choice_relay,Trigger,,0.6,1'], {
      interrupt: '1',
    }),
    relay('choice_relay', [
      'OnTrigger finale_zone,Enable,,0,1',
      'OnTrigger choice_hint,ShowHint,,0,1',
    ]),
    {
      classname: 'harmonic_hint',
      keys: {
        targetname: 'choice_hint',
        hintkey: 'ch6.hint.choice',
        hinttext: 'Voss has surrendered. Fire to finish him, or go to the console.',
        duration: '0',
      },
    },
    // The choice. Shooting him after he surrenders sets vossSpared 0; walking to the console with him alive sets 1.
    relay('killed_relay', [
      'OnTrigger flag_voss,Set,vossSpared 0,0,1',
      'OnTrigger spare_relay,Disable,,0,1',
      'OnTrigger fate_killed,Enable,,0,1',
      'OnTrigger finale_zone,Enable,,0,1',
      'OnTrigger choice_hint,HideHint,,0,1',
      'OnTrigger killed_dialogue,Start,,0.4,1',
    ]),
    dialogue('killed_dialogue', 'ch6.killed', [], { interrupt: '1' }),
    volume(
      'finale_zone',
      cn.min,
      cn.max,
      [
        'OnTrigger spare_relay,Trigger,,0,1',
        'OnTrigger fate_killed,Trigger,,0,1',
        'OnTrigger finale_zone,Disable,,0.1,1',
      ],
      { once: false, disabled: true },
    ),
    relay('spare_relay', [
      'OnTrigger flag_voss,Set,vossSpared 1,0,1',
      'OnTrigger killed_relay,Disable,,0,1',
      'OnTrigger choice_hint,HideHint,,0,1',
      'OnTrigger spared_dialogue,Start,,0.3,1',
    ]),
    dialogue('spared_dialogue', 'ch6.spared', ['OnFinished end_relay,Trigger,,0.8,1'], {
      interrupt: '1',
    }),
    relay('fate_killed', ['OnTrigger end_relay,Trigger,,0.6,1'], { StartDisabled: '1' }),
    {
      classname: 'harmonic_flag',
      keys: { targetname: 'flag_voss', flag: 'vossSpared' },
    },
    // 6 · Lind turns to the console; the chapter ends.
    relay('end_relay', [
      'OnTrigger lind_front,Disable,,0,1',
      'OnTrigger lind_back,Enable,,0,1',
      'OnTrigger end_dialogue,Start,,0.5,1',
    ]),
    dialogue('end_dialogue', 'ch6.end', ['OnFinished chapter_end,End,,2,1'], { interrupt: '1' }),
    model('lind_old', H6.lind.x, H6.lind.y, H6.lind.z, 90, {
      targetname: 'lind_front',
      rendercolor: '235 225 205',
      solid: '0',
    }),
    model('lind_old', H6.lind.x, H6.lind.y, H6.lind.z, 270, {
      targetname: 'lind_back',
      rendercolor: '235 225 205',
      solid: '0',
      StartDisabled: '1',
    }),
    {
      classname: 'harmonic_chapter_end',
      origin: v3(2050, -400, 60),
      keys: { targetname: 'chapter_end' },
    },
  ];
}

/** Outputs on the NPCs themselves: the first lamp pull, each breach lamp pull, Voss's surrender and death. */
function npcOutputs(list: EntitySource[]): EntitySource[] {
  const out = [
    ['tuned_a1', ['OnPull lamp_dialogue,Start,,0.3,1']],
    ['tuned_b1', ['OnPull pull_count,Add,1,0,-1']],
    ['tuned_b2', ['OnPull pull_count,Add,1,0,-1']],
    ['voss', ['OnSurrender voss_down,Trigger,,0.4,1', 'OnDeath killed_relay,Trigger,,0,1']],
  ] as const;
  for (const [name, outs] of out) {
    const e = list.find((x) => x.keys?.targetname === name)!;
    e.outputs = [...(e.outputs ?? []), ...outs];
  }
  return list;
}

function ambience(): EntitySource[] {
  return [
    {
      classname: 'ambient_generic',
      keys: { targetname: 'groan', message: 'ship.groan', spawnflags: '49', health: '6' },
    },
    {
      classname: 'logic_timer',
      keys: { UseRandomTime: '1', LowerRandomBound: '14', UpperRandomBound: '30' },
      outputs: ['OnTimer groan,PlaySound,,0,-1'],
    },
  ];
}

export function h6DriveRoomSource(): LevelSource {
  const ap = approach();
  const ba = bay();
  const dr = driveRoom();
  const th = theDrive();
  const ve = vestibule();
  const zones: Fragment = {
    brushes: [],
    entities: [],
    zones: [ba.zone, dr.zone, ve.zone],
  };
  const f = join(ap, zones);
  return {
    id: 'h6_drive_room',
    title: 'Drive Room',
    exposure: 'shelter',
    exposureArea: 'ship_2030',
    startLayer: 'present',
    ambientLight: { color: [90, 120, 170], intensity: 0.3 },
    grade: { exposure: 1.5, bloom: 0.5 },
    fog: { color: [14, 22, 40], start: 400, end: 4200, maxDensity: 0.45 },
    vis: visOf(f, { hops: 3 }),
    world: [...f.brushes, ...ba.brushes, ...dr.brushes, ...th.brushes, ...ve.brushes],
    entities: [
      ...f.entities,
      ...ba.entities,
      ...dr.entities,
      ...th.entities,
      ...ve.entities,
      ...flow(),
      ...nodes(),
      ...npcOutputs(enemies()),
      ...ambience(),
    ],
  };
}
