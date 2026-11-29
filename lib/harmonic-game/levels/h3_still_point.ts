/**
 * h3_still_point — Chapter 3, "Still Point" (plan H4.3; story.md). Night. Ines leaves the control
 * mast with the tuning keys while Sana Kade starts the attunement (a four-minute count). She
 * crosses the open ice to the focus of the array, Meridian squads converging from the camp, tunes
 * the focus with Sana while the *Saint Ilse* flickers faster and faster, and when it coheres runs
 * the ship's collapsing gangway inside ninety seconds. Sana is cut off by the compound gate and
 * stays behind. The ship unmoors with Ines aboard.
 *
 *   x →  0     320        1850-2170   3000       4200-4500      4960          5480 ... 6760    7000
 *        mast  open ice   relay shed   sniper     the focus      compound      gangway legs    the ship
 *        room  + cover    (heater)     platform   tent + Sana    fence + gate  (5 switchbacks) (deck 312)
 *
 * Beats: 1 control mast (count starts, branch on `sanaHelped`) · 2 open ice: wave 1 woken leaving
 * the mast, the sniper, the shed, wave 2, wave 3 at the focus · 3 the focus: ship flickers in rising
 * bursts, Voss on the PA; the count and arrival both done -> the ship coheres, the gate zone arms ·
 * 4 through the gate (it slams, Sana stays, the cut squad wakes), the checkpoint at the gangway
 * foot, the ninety-second run up segments that fall away behind the player; the timer's failure
 * fades the ship and kills (the checkpoint reload) · 5 the deck, the floe drops away, `chapter_end`.
 *
 * The ship is two `func_brush`es of the same shape: a never-solid ghost that flickers, and a solid
 * copy enabled when it coheres. Enemy counts: 2 + 1 + 3 + 3 + 2 + 2 = 13, all asleep until woken.
 *
 * Source units (inches), Z up. Pure data: no DOM. Every number is a named constant.
 */
import type { Vec3 } from '../../tf2-game/core/vec';
import {
  box,
  lightEnvironment,
  pointLight,
  prism,
  v3,
  wedge,
  type BrushSource,
  type EntitySource,
  type LevelSource,
  type PlaneSource,
  type VisPortal,
  type VisSource,
  type VisZone,
} from '../compiler';
import { modelPath } from '../assets/models/info';

const SNOW = 'harmonic/snow';
const ICE = 'harmonic/ice';
const ROCK = 'harmonic/concrete';
const STEEL = 'harmonic/steel_plate';
const RUST = 'harmonic/steel_rust';
const OLD = 'harmonic/paint_white_1971';
const NEW = 'harmonic/paint_white_2030';
const WOOD = 'harmonic/wood_deck';
const GRATING = 'harmonic/grating';
const HAZARD = 'harmonic/hazard_stripe';
const NODRAW = 'harmonic/nodraw';

/** The world: the ice field, the compound and the ship. The east floor is the floe (no world floor). */
const WORLD = { min: v3(-400, -2200, 0), max: v3(8400, 2200, 4200) };
const WALL = 16;

// ─── layout constants ────────────────────────────────────────────────────────────────────────

/** Where the compound fence runs (the whole world's width), with the gate in its middle. */
const FENCE_X = 4960;
const GATE_HALF = 70;
const GATE_HEIGHT = 130;
/** The floe: the east ground, a slab that drops away at the end. Its top is FLOE_TOP. */
const FLOE_TOP = 24;
const FLOE = { x0: FENCE_X, x1: 7800, y0: -1100, y1: 1000 };
const FLOE_DROP_SPEED = 90;
const FLOE_DROP_DEPTH = 700;

/** The gangway: LEGS switchbacks running along the hull, each LEG_SEGMENTS long. */
const LEGS = 5;
const LEG_SEGMENTS = 4;
const SEG_LEN = 280;
const LEG_Y0 = -760;
const LEG_Y1 = LEG_Y0 + SEG_LEN * LEG_SEGMENTS; // 360
const LEG_HALF = 56;
const LEG_PITCH = 320;
const LEG_X0 = 5480;
const LEG_Z0 = 36;
const LEG_RISE = 69;
const DECK_Z = LEG_Z0 + LEG_RISE * (LEGS - 1); // 312
const SLAB = 14;
const RAIL_H = 30;
const CROSS_LEN = 112;
/** A segment falls when the player reaches the one this many places ahead of it. */
const COLLAPSE_LAG = 3;
const COLLAPSE_SPEED = 260;
const COLLAPSE_DEPTH = 420;
/** The run: the ship holds this long once the player starts up the gangway. */
export const RUN_SECONDS = 90;
/** The count to the still point, in seconds. */
export const ATTUNE_SECONDS = 240;
/** The ship's flicker after a failed run, until it is gone. */
const FAIL_KILL_DELAY = 1.5;

/** The ship, hull axis along Y, bow toward +Y, west face at SHIP.x - HALF_BEAM. */
const SHIP = { x: 7000, y0: -900, hullEnd: 380, bowLen: 320, halfBeam: 150, z0: 40 };

/** Waypoints and boxes the test and the level share. */
export const H3 = {
  start: v3(60, 0, 1),
  mast: { min: v3(0, -150, 0), max: v3(320, 150, 120) },
  mastDoor: { y0: -48, y1: 48, height: 100 },
  heaterMast: v3(250, 90, 0),
  sanaMast: v3(180, -90, 0),
  armory: v3(150, 100, 0),
  shed: { min: v3(1850, -130, 0), max: v3(2170, 130, 120) },
  heaterShed: v3(2090, 70, 0),
  tower: { x: 3000, y: -600, half: 80, height: 120 },
  /** The focus: a heated tent with the tuning console, south door. */
  tent: { min: v3(4250, 280, 0), max: v3(4530, 540, 120), doorX: 4390 },
  heaterTent: v3(4500, 330, 0),
  sanaFocus: v3(4400, 470, 0),
  fenceX: FENCE_X,
  gate: { halfWidth: GATE_HALF, height: GATE_HEIGHT },
  floe: FLOE,
  floeTop: FLOE_TOP,
  deckZ: DECK_Z,
  legs: {
    count: LEGS,
    segments: LEG_SEGMENTS,
    y0: LEG_Y0,
    y1: LEG_Y1,
    x0: LEG_X0,
    pitch: LEG_PITCH,
  },
  ship: SHIP,
  /** The critical path from the mast to the focus tent's doorway. */
  path: [
    v3(60, 0, 1),
    v3(300, 0, 0),
    v3(700, 0, 0),
    v3(1500, 0, 0),
    v3(1850, 0, 0),
    v3(2010, 0, 0),
    v3(2400, 0, 0),
    v3(3400, 0, 0),
    v3(4000, 0, 0),
    v3(4390, 200, 0),
    v3(4390, 340, 0),
  ],
};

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

/** A prop plus an invisible solid footprint, so the player cannot walk through it. */
function solidProp(
  name: string,
  x: number,
  y: number,
  z: number,
  yaw: number,
  half: [number, number],
  height: number,
): { entity: EntitySource; collide: BrushSource } {
  return {
    entity: model(name, x, y, z, yaw),
    collide: box(v3(x - half[0], y - half[1], z), v3(x + half[0], y + half[1], z + height), NODRAW),
  };
}

function volume(
  name: string,
  min: Vec3,
  max: Vec3,
  outputs: string[],
  opts: { once?: boolean; disabled?: boolean } = {},
): EntitySource {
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
}

function shelter(name: string, min: Vec3, max: Vec3, hintkey: string, text: string): EntitySource {
  return {
    classname: 'trigger_harmonic_exposure',
    keys: { targetname: name, mode: 'shelter', area: 'camp_interior', hint: text, hintkey },
    brushes: [box(min, max, NODRAW)],
  };
}

const dialogue = (name: string, script: string, outputs: string[] = []): EntitySource => ({
  classname: 'harmonic_dialogue',
  keys: { targetname: name, script },
  outputs,
});

const hint = (name: string, key: string, text: string, duration = 0): EntitySource => ({
  classname: 'harmonic_hint',
  keys: { targetname: name, hintkey: key, hinttext: text, duration: String(duration) },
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

/** Room walls (no doors): a hollow box with door gaps on named walls. Local, doors are absolute. */
interface Gap {
  wall: 'north' | 'south' | 'east' | 'west';
  at: number;
  width: number;
  height: number;
}
function hollow(
  min: Vec3,
  max: Vec3,
  material: string,
  gaps: Gap[],
  floor = material,
): BrushSource[] {
  const out: BrushSource[] = [
    box(v3(min.x, min.y, -WALL), v3(max.x, max.y, 0), floor),
    box(v3(min.x, min.y, max.z), v3(max.x, max.y, max.z + WALL), material),
  ];
  // North and south walls span x; east and west span y (corners owned by north/south).
  const ns = (y0: number, y1: number, wall: 'north' | 'south'): void => {
    const gap = gaps.find((g) => g.wall === wall);
    if (!gap) {
      out.push(box(v3(min.x - WALL, y0, 0), v3(max.x + WALL, y1, max.z), material));
      return;
    }
    const a = gap.at - gap.width / 2;
    const b = gap.at + gap.width / 2;
    out.push(
      box(v3(min.x - WALL, y0, 0), v3(a, y1, max.z), material),
      box(v3(b, y0, 0), v3(max.x + WALL, y1, max.z), material),
      box(v3(a, y0, gap.height), v3(b, y1, max.z), material),
    );
  };
  const ew = (x0: number, x1: number, wall: 'east' | 'west'): void => {
    const gap = gaps.find((g) => g.wall === wall);
    if (!gap) {
      out.push(box(v3(x0, min.y, 0), v3(x1, max.y, max.z), material));
      return;
    }
    const a = gap.at - gap.width / 2;
    const b = gap.at + gap.width / 2;
    out.push(
      box(v3(x0, min.y, 0), v3(x1, a, max.z), material),
      box(v3(x0, b, 0), v3(x1, max.y, max.z), material),
      box(v3(x0, a, gap.height), v3(x1, b, max.z), material),
    );
  };
  ns(min.y - WALL, min.y, 'south');
  ns(max.y, max.y + WALL, 'north');
  ew(min.x - WALL, min.x, 'west');
  ew(max.x, max.x + WALL, 'east');
  return out;
}
/** Deterministic scatter (a small LCG): same level every build. */
function rng(seed: number): () => number {
  let s = seed >>> 0;
  return () => {
    s = (Math.imul(s, 1664525) + 1013904223) >>> 0;
    return s / 4294967296;
  };
}

// ─── terrain and cover ───────────────────────────────────────────────────────────────────────

/** Night: dark blue-grey fog, thick enough that the far masts stand as black columns. */
const FOG = { color: [20, 28, 42] as [number, number, number], start: 80, end: 2800, max: 0.96 };

/** Pressure ridges and crates: the cover. [x, y, length (x), width (y), height]. */
const RIDGES: Array<[number, number, number, number, number]> = [
  [900, 260, 240, 40, 84],
  [1150, -300, 220, 40, 84],
  [1500, 420, 260, 44, 90],
  [1560, -220, 200, 40, 80],
  [2500, 260, 240, 40, 84],
  [2640, -360, 240, 40, 84],
  [3250, 300, 260, 44, 90],
  [3400, -280, 240, 40, 84],
  [3640, 80, 40, 220, 84],
  [3800, -420, 220, 40, 84],
  [4000, 360, 220, 40, 84],
  [4150, -160, 40, 260, 84],
  [4560, -380, 240, 40, 84],
  [4600, 120, 220, 40, 84],
];

function terrain(): { brushes: BrushSource[]; entities: EntitySource[] } {
  const { min, max } = WORLD;
  const brushes: BrushSource[] = [
    // The west floor (the ice field); the east floor is the floe plus a dark sea far below.
    box(v3(min.x, min.y, -WALL), v3(FENCE_X, max.y, 0), ICE),
    box(v3(FENCE_X, min.y, -1800), v3(max.x, max.y, -1784), ROCK),
    // Walls and a snow ceiling far above the fog's end (the `sky` slab is not fogged).
    box(v3(min.x - WALL, min.y - WALL, -1800), v3(min.x, max.y + WALL, max.z), SNOW),
    box(v3(max.x, min.y - WALL, -1800), v3(max.x + WALL, max.y + WALL, max.z), SNOW),
    box(v3(min.x, min.y - WALL, -1800), v3(max.x, min.y, max.z), SNOW),
    box(v3(min.x, max.y, -1800), v3(max.x, max.y + WALL, max.z), SNOW),
    box(v3(min.x, min.y, max.z), v3(max.x, max.y, max.z + WALL), SNOW),
    // Scoured sea ice along the lane, rock under the focus.
    box(v3(400, -240, 0), v3(1800, 240, 1), ROCK),
    box(v3(4100, -500, 0), v3(4800, 660, 1), ROCK),
  ];
  const entities: EntitySource[] = [];
  for (const [x, y, lx, ly, h] of RIDGES)
    brushes.push(box(v3(x, y, 0), v3(x + lx, y + ly, h), ICE));
  // Crates and sledges: solid cover props.
  const crates: Array<[string, number, number, number, [number, number], number]> = [
    ['crate', 1250, 120, 20, [18, 18], 32],
    ['crate', 1285, 135, 70, [18, 18], 32],
    ['crate', 1980, -380, 0, [18, 18], 32],
    ['crate', 2800, 140, 40, [18, 18], 32],
    ['crate', 2830, 170, 10, [18, 18], 32],
    ['oil_drum', 3550, -120, 0, [12, 12], 36],
    ['oil_drum', 3580, -140, 0, [12, 12], 36],
    ['crate', 3900, 160, 30, [18, 18], 32],
    ['crate', 4260, -30, 80, [18, 18], 32],
    ['oil_drum', 4700, -200, 0, [12, 12], 36],
  ];
  for (const [name, x, y, yaw, half, h] of crates) {
    const p = solidProp(name, x, y, 0, yaw, half, h);
    brushes.push(p.collide);
    entities.push(p.entity);
  }
  // Sledges: a low wooden bed with two runners (cover to kneel behind).
  for (const [x, y] of [
    [2200, 300],
    [3050, 250],
    [3720, -380],
  ] as const) {
    brushes.push(
      box(v3(x, y, 10), v3(x + 130, y + 44, 30), WOOD),
      box(v3(x, y - 4, 0), v3(x + 130, y + 2, 10), STEEL),
      box(v3(x, y + 40, 0), v3(x + 130, y + 48, 10), STEEL),
    );
  }
  // Banked snow off the lane: low humps that break the flat horizon.
  const r = rng(2030);
  for (let i = 0; i < 70; i++) {
    const x = -300 + r() * 5200;
    const y = (r() < 0.5 ? -1 : 1) * (800 + r() * 1300);
    const w = 160 + r() * 280;
    const h = 24 + r() * 50;
    brushes.push(prism(v3(x, y, 0), w * 0.5, h, 5 + Math.floor(r() * 3), SNOW, r() * 72));
  }
  // Marker poles along the lane, and the lamp posts that light the focus.
  for (let x = 700; x < 4300; x += 400)
    entities.push(model('lamp_post', x, (x / 400) % 2 ? 150 : -150, 0, 90));
  return { brushes, entities };
}

// ─── the control mast room ───────────────────────────────────────────────────────────────────

function mastRoom(): { brushes: BrushSource[]; entities: EntitySource[] } {
  const m = H3.mast;
  const d = H3.mastDoor;
  const brushes = [
    ...hollow(
      m.min,
      m.max,
      OLD,
      [{ wall: 'east', at: (d.y0 + d.y1) / 2, width: d.y1 - d.y0, height: d.height }],
      STEEL,
    ),
    // The console desk Sana works at, and the screen above it.
    box(v3(120, -130, 0), v3(240, -70, 30), STEEL),
    box(v3(176, -134, 40), v3(184, -66, 100), ICE),
    box(
      v3(H3.heaterMast.x - 12, H3.heaterMast.y - 16, 0),
      v3(H3.heaterMast.x + 12, H3.heaterMast.y + 16, 43),
      NODRAW,
    ),
    // The mast itself, on the roof's north side.
    prism(v3(160, 260, 0), 36, 800, 6, STEEL),
    box(v3(100, 257, 600), v3(220, 263, 608), STEEL),
  ];
  const sana = {
    classname: 'prop_dynamic',
    origin: H3.sanaMast,
    angles: v3(0, 90, 0),
    keys: { targetname: 'sana_mast', model: modelPath('ines'), rendercolor: '140 170 205' },
  } satisfies EntitySource;
  return {
    brushes,
    entities: [
      { classname: 'info_player_start', origin: H3.start, angles: v3(0, 0, 0) },
      shelter(
        'cold_mast',
        m.min,
        m.max,
        'harmonic:hint_ch2_mast',
        'The control mast. Warm and quiet.',
      ),
      {
        classname: 'harmonic_heater',
        origin: H3.heaterMast,
        angles: v3(0, 180, 0),
        keys: { targetname: 'mast_heater', radius: '200' },
      },
      sana,
      // Meridian's armory: a locker left open. Weapons and ammo for the ice (chapters start empty).
      { classname: 'harmonic_weapon_pulse', origin: v3(H3.armory.x, H3.armory.y, 0) },
      { classname: 'harmonic_weapon_coil', origin: v3(H3.armory.x + 40, H3.armory.y, 0) },
      { classname: 'harmonic_ammo_pulse', origin: v3(H3.armory.x, H3.armory.y + 30, 0) },
      { classname: 'harmonic_ammo_coil', origin: v3(H3.armory.x + 40, H3.armory.y + 30, 0) },
      { classname: 'harmonic_ammo_coil', origin: v3(H3.armory.x + 80, H3.armory.y + 30, 0) },
      model('locker', 40, 130, 0, 270),
      model('crate', 280, -130, 0, 20),
    ],
  };
}

// ─── countdown hints ─────────────────────────────────────────────────────────────────────────

const clock = (s: number): string => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;

/** The marks (seconds remaining) the count is shown at. */
const ATTUNE_MARKS = [240, 210, 180, 150, 120, 90, 60, 30, 15, 5];
const RUN_MARKS = [90, 75, 60, 45, 30, 20, 10, 5];

/** The catalogue of every countdown hint (the test and the locale agree on these). */
export const attuneHint = (mark: number): { key: string; text: string } => ({
  key: `ch3.hint.attune.${mark}`,
  text: `Still point in ${clock(mark)}.`,
});
export const runHint = (mark: number): { key: string; text: string } => ({
  key: `ch3.hint.run.${mark}`,
  text: `The ship holds for ${mark} seconds.`,
});

/**
 * A countdown: one `logic_timer` per mark, armed together by `<name>_start` and disarmed by
 * `<name>_stop`; each fires its hint once at (total - mark) seconds.
 */
function countdown(
  name: string,
  total: number,
  marks: number[],
  hintOf: (mark: number) => { key: string; text: string },
): EntitySource[] {
  const out: EntitySource[] = [];
  const starts: string[] = [];
  const stops: string[] = [];
  for (const mark of marks) {
    const h = hintOf(mark);
    const timer = `${name}_t${mark}`;
    const hn = `${name}_h${mark}`;
    out.push(hint(hn, h.key, h.text, 0));
    out.push({
      classname: 'logic_timer',
      keys: {
        targetname: timer,
        RefireTime: String(Math.max(0.05, total - mark)),
        StartDisabled: '1',
      },
      outputs: [`OnTimer ${hn},ShowHint,,0,1`, `OnTimer ${timer},Disable,,0,1`],
    });
    starts.push(`OnTrigger ${timer},Enable,,0,1`);
    stops.push(`OnTrigger ${timer},Disable,,0,1`, `OnTrigger ${hn},HideHint,,0,1`);
  }
  out.push(relay(`${name}_start`, starts), relay(`${name}_stop`, stops));
  return out;
}

// ─── enemies ─────────────────────────────────────────────────────────────────────────────────

type NpcClass = 'npc_meridian_trooper' | 'npc_meridian_shield' | 'npc_meridian_sniper';

function npc(
  classname: NpcClass,
  name: string,
  squad: string,
  x: number,
  y: number,
  z: number,
  yaw: number,
): EntitySource {
  return {
    classname,
    origin: v3(x, y, z),
    angles: v3(0, yaw, 0),
    keys: { targetname: name, squad, startasleep: '1' },
  };
}

/** The roster: names are `<kind>_<squad>`. Thirteen in all, asleep until their wave is woken. */
export const H3_ENEMIES = [
  { name: 'trooper_w1a', squad: 'w1', wave: 'wave1' },
  { name: 'trooper_w1b', squad: 'w1', wave: 'wave1' },
  { name: 'sniper_t1', squad: 'tower', wave: 'sniper' },
  { name: 'shield_w2', squad: 'w2', wave: 'wave2' },
  { name: 'trooper_w2a', squad: 'w2', wave: 'wave2' },
  { name: 'trooper_w2b', squad: 'w2', wave: 'wave2' },
  { name: 'trooper_w3a', squad: 'w3', wave: 'wave3' },
  { name: 'trooper_w3b', squad: 'w3', wave: 'wave3' },
  { name: 'shield_w3', squad: 'w3', wave: 'wave3' },
  { name: 'trooper_cut1', squad: 'cut', wave: 'cut' },
  { name: 'trooper_cut2', squad: 'cut', wave: 'cut' },
  { name: 'trooper_run1', squad: 'run', wave: 'run' },
  { name: 'trooper_run2', squad: 'run', wave: 'run' },
] as const;

function enemies(): EntitySource[] {
  const t = H3.tower;
  return [
    npc('npc_meridian_trooper', 'trooper_w1a', 'w1', 1300, 650, 0, 250),
    npc('npc_meridian_trooper', 'trooper_w1b', 'w1', 1380, 560, 0, 250),
    npc('npc_meridian_sniper', 'sniper_t1', 'tower', t.x, t.y, t.height + 1, 180),
    npc('npc_meridian_shield', 'shield_w2', 'w2', 3500, 360, 0, 200),
    npc('npc_meridian_trooper', 'trooper_w2a', 'w2', 3600, 520, 0, 200),
    npc('npc_meridian_trooper', 'trooper_w2b', 'w2', 3620, -40, 0, 200),
    npc('npc_meridian_trooper', 'trooper_w3a', 'w3', 4700, -500, 0, 180),
    npc('npc_meridian_trooper', 'trooper_w3b', 'w3', 4700, 640, 0, 180),
    npc('npc_meridian_shield', 'shield_w3', 'w3', 4760, 100, 0, 180),
    npc('npc_meridian_trooper', 'trooper_cut1', 'cut', 4620, 320, 0, 0),
    npc('npc_meridian_trooper', 'trooper_cut2', 'cut', 4640, 480, 0, 0),
    npc('npc_meridian_trooper', 'trooper_run1', 'run', 5700, -520, FLOE_TOP, 90),
    npc('npc_meridian_trooper', 'trooper_run2', 'run', 6000, -560, FLOE_TOP, 90),
  ];
}

function wakeAll(wave: string, delay = 0): string[] {
  return H3_ENEMIES.filter((e) => e.wave === wave).map(
    (e) => `OnTrigger ${e.name},Wake,,${delay},1`,
  );
}

/** The nav lattice: nodes across the ice field and the east floe (links are validated). */
function nodes(): EntitySource[] {
  const out: EntitySource[] = [];
  for (let x = 400; x <= 4800; x += 300)
    for (const y of [-900, -600, -300, 0, 300, 600, 900])
      out.push({ classname: 'info_node', origin: v3(x, y, 0) });
  for (let x = 5100; x <= 6100; x += 250)
    for (const y of [-900, -600, -300])
      out.push({ classname: 'info_node', origin: v3(x, y, FLOE_TOP) });
  return out;
}

// ─── the relay shed ──────────────────────────────────────────────────────────────────────────

function shed(): { brushes: BrushSource[]; entities: EntitySource[] } {
  const s = H3.shed;
  const brushes = [
    ...hollow(s.min, s.max, WOOD, [
      { wall: 'west', at: 0, width: 96, height: 96 },
      { wall: 'east', at: 0, width: 96, height: 96 },
    ]),
    box(v3(1900, 96, 0), v3(2060, 126, 22), WOOD),
    box(
      v3(H3.heaterShed.x - 12, H3.heaterShed.y - 16, 0),
      v3(H3.heaterShed.x + 12, H3.heaterShed.y + 16, 43),
      NODRAW,
    ),
  ];
  return {
    brushes,
    entities: [
      shelter(
        'cold_shed',
        s.min,
        s.max,
        'harmonic:hint_ch3_shed',
        'A relay shed. The heater is on.',
      ),
      {
        classname: 'harmonic_heater',
        origin: H3.heaterShed,
        angles: v3(0, 180, 0),
        keys: { targetname: 'shed_heater', radius: '200' },
      },
      model('locker', 2120, -100, 0, 180),
      dialogue('hut_dialogue', 'ch3.hut'),
      volume('hut_zone', v3(1860, -100, 0), v3(1940, 100, 110), [
        'OnStartTouch hut_dialogue,Start,,0.3,1',
      ]),
      { classname: 'logic_autosave', keys: { targetname: 'save_shed' } },
      volume('save_shed_zone', v3(2200, -100, 0), v3(2260, 100, 110), [
        'OnStartTouch save_shed,Save,,0,1',
      ]),
    ],
  };
}

// ─── the sniper platform ─────────────────────────────────────────────────────────────────────

function towerPlatform(): { brushes: BrushSource[]; entities: EntitySource[] } {
  const t = H3.tower;
  return {
    brushes: [
      box(v3(t.x - t.half, t.y - t.half, 0), v3(t.x + t.half, t.y + t.half, t.height), STEEL),
      box(
        v3(t.x - t.half - 8, t.y - t.half - 8, t.height - 8),
        v3(t.x + t.half + 8, t.y + t.half + 8, t.height),
        HAZARD,
      ),
    ],
    entities: [model('antenna_mast', t.x + t.half - 14, t.y + t.half - 14, t.height, 0)],
  };
}

// ─── the focus: tent, console, Sana ──────────────────────────────────────────────────────────

function focusTent(): { brushes: BrushSource[]; entities: EntitySource[] } {
  const t = H3.tent;
  const brushes = [
    ...hollow(t.min, t.max, NEW, [{ wall: 'south', at: t.doorX, width: 96, height: 100 }], STEEL),
    // The tuning console: a long desk with a pale screen.
    box(v3(4300, 500, 0), v3(4500, 540, 34), STEEL),
    box(v3(4330, 528, 40), v3(4470, 536, 100), ICE),
    box(
      v3(H3.heaterTent.x - 12, H3.heaterTent.y - 16, 0),
      v3(H3.heaterTent.x + 12, H3.heaterTent.y + 16, 43),
      NODRAW,
    ),
    // The focus mast itself: a tall lattice on the roof.
    prism(v3(4390, 410, 120), 30, 700, 6, STEEL),
    box(v3(4330, 407, 520), v3(4450, 413, 528), STEEL),
  ];
  return {
    brushes,
    entities: [
      shelter(
        'cold_tent',
        t.min,
        t.max,
        'harmonic:hint_ch3_tent',
        'The focus tent. Warm. The console hums.',
      ),
      {
        classname: 'harmonic_heater',
        origin: H3.heaterTent,
        angles: v3(0, 180, 0),
        keys: { targetname: 'tent_heater', radius: '200' },
      },
      {
        classname: 'prop_dynamic',
        origin: H3.sanaFocus,
        angles: v3(0, 270, 0),
        keys: {
          targetname: 'sana_focus',
          model: modelPath('ines'),
          rendercolor: '140 170 205',
          StartDisabled: '1',
        },
      },
      model('crate', 4290, 300, 0, 10),
    ],
  };
}

// ─── the compound fence and gate ─────────────────────────────────────────────────────────────

function fence(): { brushes: BrushSource[]; entities: EntitySource[] } {
  const { min, max } = WORLD;
  const g = GATE_HALF;
  const brushes: BrushSource[] = [
    // Chain-link either side of the gate, the whole width of the world, over the floe's step.
    box(v3(FENCE_X, min.y, 0), v3(FENCE_X + 4, -g - 10, 130), GRATING),
    box(v3(FENCE_X, g + 10, 0), v3(FENCE_X + 4, max.y, 130), GRATING),
    box(v3(FENCE_X - 2, min.y, 128), v3(FENCE_X + 6, -g - 10, 134), STEEL),
    box(v3(FENCE_X - 2, g + 10, 128), v3(FENCE_X + 6, max.y, 134), STEEL),
    box(v3(FENCE_X - 6, -g - 14, 0), v3(FENCE_X + 10, -g - 2, 150), HAZARD),
    box(v3(FENCE_X - 6, g + 2, 0), v3(FENCE_X + 10, g + 14, 150), HAZARD),
    // The ground steps up onto the floe through the gate.
    wedge(v3(FENCE_X - 160, -g, 0), v3(FENCE_X, g, FLOE_TOP), 'east', ICE),
  ];
  const entities: EntitySource[] = [
    {
      // The gate: open (sunk into the ground) until `gate_cut` closes it behind the player.
      classname: 'func_door',
      keys: {
        targetname: 'gate',
        movedir: '90 0 0',
        speed: '420',
        wait: '-1',
        lip: '-60',
        spawnflags: '1',
      },
      brushes: [box(v3(FENCE_X - 4, -g, 0), v3(FENCE_X + 8, g, GATE_HEIGHT), STEEL)],
    },
  ];
  for (let y = -1800; y <= 1800; y += 360) {
    if (Math.abs(y) < 120) continue;
    entities.push(model('lamp_post', FENCE_X - 30, y, 0, 0));
  }
  entities.push(
    model('lamp_post', FENCE_X - 30, -110, 0, 0),
    model('lamp_post', FENCE_X - 30, 110, 0, 0),
  );
  return { brushes, entities };
}

// ─── the ship ────────────────────────────────────────────────────────────────────────────────

/** A convex block with a pointed end: plan view is a rectangle capped by a triangle (+y bow). */
function bow(
  cx: number,
  y0: number,
  halfWidth: number,
  length: number,
  z0: number,
  z1: number,
  material: string,
): BrushSource {
  const n = Math.hypot(length, halfWidth);
  const planes: PlaneSource[] = [
    { normal: v3(0, 0, 1), dist: z1 },
    { normal: v3(0, 0, -1), dist: -z0 },
    { normal: v3(0, -1, 0), dist: -y0 },
    {
      normal: v3(length / n, halfWidth / n, 0),
      dist: (length * (cx + halfWidth) + halfWidth * y0) / n,
    },
    {
      normal: v3(-length / n, halfWidth / n, 0),
      dist: (-length * (cx - halfWidth) + halfWidth * y0) / n,
    },
  ];
  return { planes, material };
}

/**
 * The Saint Ilse's shape: a hull whose deck top is DECK_Z, a white sheer band, a cargo house,
 * bridge and funnel on the after deck (kept off the walk from the gangway bridge to the deck zone).
 */
function shipBrushes(mode: 'solid' | 'ghost' | 'collide' = 'solid'): BrushSource[] {
  const { x, y0, hullEnd, bowLen, halfBeam: hw, z0 } = SHIP;
  const deck = DECK_Z;
  const list = [
    box(v3(x - hw, y0, z0), v3(x + hw, hullEnd, deck), OLD),
    bow(x, hullEnd, hw, bowLen, z0, deck, OLD),
    box(v3(x - hw - 4, y0, z0), v3(x + hw + 4, hullEnd, z0 + 40), RUST),
    box(v3(x - hw - 6, y0, deck - 44), v3(x + hw + 6, hullEnd, deck - 8), HAZARD),
    // After deckhouse, bridge, funnel, masts.
    box(v3(x - 90, y0 + 60, deck), v3(x + 90, y0 + 460, deck + 140), OLD),
    box(v3(x - 70, y0 + 120, deck + 140), v3(x + 70, y0 + 380, deck + 250), OLD),
    box(v3(x - 56, y0 + 170, deck + 250), v3(x + 56, y0 + 310, deck + 320), STEEL),
    prism(v3(x, y0 + 560, deck), 44, 220, 8, RUST),
    box(v3(x + 96, hullEnd - 120, deck), v3(x + 104, hullEnd - 112, deck + 480), STEEL),
    box(v3(x - 4, y0 + 236, deck + 320), v3(x + 4, y0 + 244, deck + 700), STEEL),
  ];
  if (mode === 'solid') return list;
  // The ghost is one pale, glassy tone (the 1971 outline seen through the ice); the collision is invisible.
  return list.map((b) => ({ ...b, material: mode === 'ghost' ? ICE : NODRAW }));
}

/** Flicker timeline of the arrival burst (seconds): on/off pairs, ending dark. Faster each time. */
const ARRIVAL_FLICKER_S = [0, 1.4, 2.2, 2.9, 3.4, 3.8, 4.1, 4.3, 4.45, 4.55] as const;
/** The cohere burst, then the solid copy takes over at the last entry. */
const COHERE_FLICKER_S = [0, 0.6, 0.95, 1.2, 1.4, 1.55, 1.67, 1.76, 1.84, 1.9] as const;
const COHERE_SOLID_S = 2.4;

function shipEntities(): EntitySource[] {
  const arrival = ARRIVAL_FLICKER_S.map(
    (t, i) => `OnTrigger ship_ghost,${i % 2 === 0 ? 'Enable' : 'Disable'},,${t},1`,
  );
  const cohere = COHERE_FLICKER_S.map(
    (t, i) => `OnTrigger ship_ghost,${i % 2 === 0 ? 'Enable' : 'Disable'},,${t},1`,
  );
  return [
    {
      classname: 'func_brush',
      keys: { targetname: 'ship_ghost', solidity: '1', StartDisabled: '1' },
      brushes: shipBrushes('ghost'),
    },
    {
      // The solid ship as seen: a never-solid copy, so a reload (which does not re-sync a brush's
      // collision) cannot leave it solid while it is faded.
      classname: 'func_brush',
      keys: { targetname: 'ship_solid', solidity: '1', StartDisabled: '1' },
      brushes: shipBrushes(),
    },
    {
      // Its collision: an invisible copy enabled once, when the ship coheres.
      classname: 'func_brush',
      keys: { targetname: 'ship_collide', StartDisabled: '1' },
      brushes: shipBrushes('collide'),
    },
    relay('ship_arrival', [...arrival, 'OnTrigger ship_groan,PlaySound,,0.3,1']),
    relay('ship_cohere', [
      ...cohere,
      `OnTrigger ship_ghost,Disable,,${COHERE_SOLID_S},1`,
      `OnTrigger ship_solid,Enable,,${COHERE_SOLID_S},1`,
      `OnTrigger ship_collide,Enable,,${COHERE_SOLID_S},1`,
      `OnTrigger ship_groan,PlaySound,,${COHERE_SOLID_S},1`,
      `OnTrigger cohere_dialogue,Start,,${COHERE_SOLID_S + 0.8},1`,
      `OnTrigger gate_zone,Enable,,${COHERE_SOLID_S},1`,
      `OnTrigger hint_gate,ShowHint,,${COHERE_SOLID_S + 0.5},1`,
    ]),
    {
      classname: 'ambient_generic',
      keys: { targetname: 'ship_groan', message: 'ship.groan', spawnflags: '49', health: '10' },
    },
  ];
}

// ─── the gangway ─────────────────────────────────────────────────────────────────────────────

interface Segment {
  index: number;
  name: string;
  /** The walkable footprint (for the trigger and the test). */
  min: Vec3;
  max: Vec3;
  /** The centre of the walkway at floor height (a path waypoint). */
  at: Vec3;
}

const legX = (leg: number): number => LEG_X0 + LEG_PITCH * leg;
const legZ = (leg: number): number => LEG_Z0 + LEG_RISE * leg;

/** Every collapsible segment, in walking order: leg 0's four, a crossover, leg 1's four, ... */
export function gangwaySegments(): Segment[] {
  const out: Segment[] = [];
  for (let leg = 0; leg < LEGS; leg++) {
    const north = leg % 2 === 0;
    const cx = legX(leg);
    const z = legZ(leg);
    for (let k = 0; k < LEG_SEGMENTS; k++) {
      const a = north ? LEG_Y0 + k * SEG_LEN : LEG_Y1 - (k + 1) * SEG_LEN;
      const b = a + SEG_LEN;
      out.push({
        index: out.length,
        name: `seg_${out.length}`,
        min: v3(cx - LEG_HALF, a, z - SLAB),
        max: v3(cx + LEG_HALF, b, z),
        at: v3(cx, (a + b) / 2, z),
      });
    }
    if (leg < LEGS - 1) {
      const y0 = north ? LEG_Y1 : LEG_Y0 - CROSS_LEN;
      const y1 = north ? LEG_Y1 + CROSS_LEN : LEG_Y0;
      out.push({
        index: out.length,
        name: `seg_${out.length}`,
        min: v3(cx - LEG_HALF, y0, z - SLAB),
        max: v3(legX(leg + 1) + LEG_HALF, y1, legZ(leg + 1)),
        at: v3((cx + legX(leg + 1)) / 2, (y0 + y1) / 2, (z + legZ(leg + 1)) / 2),
      });
    }
  }
  return out;
}

function segmentBrushes(
  s: Segment,
  leg: number | null,
  near = false,
  openEast?: [number, number],
): BrushSource[] {
  if (leg !== null) {
    // A straight leg piece: the slab and a low rail either side.
    const z = s.max.z;
    return [
      box(s.min, s.max, NEW),
      box(v3(s.min.x, s.min.y, z), v3(s.min.x + 6, s.max.y, z + RAIL_H), HAZARD),
      ...(openEast
        ? [
            box(v3(s.max.x - 6, s.min.y, z), v3(s.max.x, openEast[0], z + RAIL_H), HAZARD),
            box(v3(s.max.x - 6, openEast[1], z), v3(s.max.x, s.max.y, z + RAIL_H), HAZARD),
          ]
        : [box(v3(s.max.x - 6, s.min.y, z), v3(s.max.x, s.max.y, z + RAIL_H), HAZARD)]),
    ];
  }
  // A crossover: flat at the leg's height, a ramp up, flat at the next leg's height. The legs
  // enter and leave through the near edge; rails close the far edge, both ends and the ramp's side.
  const c = s.min.x + LEG_HALF * 2;
  const z0 = s.min.z + SLAB;
  const z1 = s.max.z;
  const e = s.max.x - LEG_HALF * 2;
  const farY: [number, number] = near ? [s.min.y, s.min.y + 6] : [s.max.y - 6, s.max.y];
  const nearY: [number, number] = near ? [s.max.y - 6, s.max.y] : [s.min.y, s.min.y + 6];
  return [
    box(v3(s.min.x, s.min.y, z0 - SLAB), v3(c, s.max.y, z0), STEEL),
    wedge(v3(c, s.min.y, z0), v3(e, s.max.y, z1), 'east', STEEL),
    box(v3(e, s.min.y, z1 - SLAB), v3(s.max.x, s.max.y, z1), STEEL),
    box(v3(s.min.x, farY[0], z0), v3(s.max.x, farY[1], z1 + RAIL_H), HAZARD),
    box(v3(c, nearY[0], z0), v3(e, nearY[1], z1 + RAIL_H), HAZARD),
    box(v3(s.min.x, s.min.y, z0), v3(s.min.x + 6, s.max.y, z0 + RAIL_H), HAZARD),
    box(v3(s.max.x - 6, s.min.y, z1), v3(s.max.x, s.max.y, z1 + RAIL_H), HAZARD),
  ];
}

function gangway(): { brushes: BrushSource[]; entities: EntitySource[] } {
  const segs = gangwaySegments();
  const entities: EntitySource[] = [];
  for (const s of segs) {
    const isCross = (s.index + 1) % (LEG_SEGMENTS + 1) === 0;
    const leg = isCross ? null : Math.floor(s.index / (LEG_SEGMENTS + 1));
    entities.push({
      classname: 'func_door',
      keys: {
        targetname: s.name,
        movedir: '90 0 0',
        speed: String(COLLAPSE_SPEED),
        wait: '-1',
        lip: String(-COLLAPSE_DEPTH),
      },
      brushes: segmentBrushes(
        s,
        leg,
        Math.floor(s.index / (LEG_SEGMENTS + 1)) % 2 === 1,
        s.index === segs.length - 1
          ? [s.min.y + SEG_LEN / 2 - 40, s.min.y + SEG_LEN / 2 + 40]
          : undefined,
      ),
    });
    // Stepping onto segment n sheds the segment COLLAPSE_LAG places behind it.
    const behind = segs[s.index - COLLAPSE_LAG];
    if (behind) {
      entities.push(
        volume(
          `walk_${s.index}`,
          v3(s.min.x, s.min.y, s.max.z - 8),
          v3(s.max.x, s.max.y, s.max.z + 110),
          [`OnStartTouch ${behind.name},Open,,0,1`],
        ),
      );
    }
  }
  // Warm work lamps with heating coils at each landing (the run is outdoors for ~40 s).
  for (const s of segs.filter((x) => (x.index + 1) % (LEG_SEGMENTS + 1) === 0)) {
    const southCell = Math.floor(s.index / (LEG_SEGMENTS + 1)) % 2 === 1;
    entities.push({
      classname: 'harmonic_heater',
      origin: v3(s.max.x - LEG_HALF, southCell ? s.min.y + 24 : s.max.y - 24, s.max.z),
      keys: { radius: '420' },
    });
  }
  // The bridge from the last leg to the hull top (never falls).
  const last = segs[segs.length - 1];
  const bridge = box(
    v3(last.max.x, last.min.y + SEG_LEN / 2 - 40, DECK_Z - SLAB),
    v3(SHIP.x - SHIP.halfBeam + 20, last.min.y + SEG_LEN / 2 + 40, DECK_Z),
    STEEL,
  );
  return { brushes: [bridge], entities };
}

/** The point on the deck the finish trigger sits at. */
const DECK_FINISH = { min: v3(6900, 200, DECK_Z), max: v3(7100, 330, DECK_Z + 120) };

// ─── the run, fail and finish ────────────────────────────────────────────────────────────────

function runEntities(): EntitySource[] {
  const segs = gangwaySegments();
  const first = segs[0];
  const lastSeg = segs[segs.length - 1];
  const gx0 = LEG_X0 - LEG_HALF - 80;
  const gx1 = legX(LEGS - 1) + LEG_HALF + 80;
  return [
    // The checkpoint at the gangway foot: a failed run reloads here.
    { classname: 'logic_autosave', keys: { targetname: 'save_foot' } },
    volume(
      'foot_save_zone',
      v3(first.min.x - 30, first.min.y - 260, FLOE_TOP),
      v3(first.max.x + 30, first.min.y - 200, FLOE_TOP + 100),
      ['OnStartTouch save_foot,Save,,0,1'],
    ),
    // Stepping onto the first segment starts the ninety seconds.
    volume(
      'run_start',
      v3(first.min.x, first.min.y, first.max.z - 8),
      v3(first.max.x, first.min.y + 60, first.max.z + 110),
      [
        'OnStartTouch run_timer,Enable,,0,1',
        'OnStartTouch run_start_hints,Trigger,,0,1',
        'OnStartTouch pit_hurt,Enable,,0,1',
        'OnStartTouch run_dialogue,Start,,0.5,1',
        ...wakeAll('run', 0.3).map((o) => o.replace('OnTrigger', 'OnStartTouch')),
      ],
    ),
    relay('run_start_hints', ['OnTrigger run_clock_start,Trigger,,0,1']),
    {
      classname: 'logic_timer',
      keys: { targetname: 'run_timer', RefireTime: String(RUN_SECONDS), StartDisabled: '1' },
      outputs: ['OnTimer run_timer,Disable,,0,1', 'OnTimer run_fail,Trigger,,0,1'],
    },
    ...countdown('run_clock', RUN_SECONDS, RUN_MARKS, runHint),
    // Failure: the ship lets go of the ice (it fades), and the player with it: a reload at the foot.
    relay('run_fail', [
      'OnTrigger ship_solid,Disable,,0,1',
      'OnTrigger ship_ghost,Enable,,0,1',
      'OnTrigger ship_ghost,Disable,,0.5,1',
      'OnTrigger ship_ghost,Enable,,0.8,1',
      'OnTrigger ship_ghost,Disable,,1,1',
      'OnTrigger fail_dialogue,Start,,0.5,1',
      `OnTrigger !player,SetHealth,-1000,${FAIL_KILL_DELAY},1`,
      'OnTrigger run_clock_stop,Trigger,,0,1',
    ]),
    // The pit under the gangway: a fall kills at once (the run is then a reload).
    {
      classname: 'trigger_hurt',
      keys: { targetname: 'pit_hurt', StartDisabled: '1', damage: '1000', damagetype: '0' },
      brushes: [
        box(
          v3(gx0, LEG_Y0 - 20, FLOE_TOP - 6),
          v3(gx1, LEG_Y1 + CROSS_LEN + 40, FLOE_TOP + 6),
          NODRAW,
        ),
      ],
    },
    dialogue('run_dialogue', 'ch3.run'),
    dialogue('fail_dialogue', 'ch3.fail'),
    // The finish: on the deck. Stops the timer; the ice falls away; the chapter ends.
    volume('deck_zone', DECK_FINISH.min, DECK_FINISH.max, [
      'OnStartTouch run_timer,Disable,,0,1',
      'OnStartTouch run_clock_stop,Trigger,,0,1',
      'OnStartTouch pit_hurt,Disable,,0,1',
      'OnStartTouch deck_dialogue,Start,,0.5,1',
      'OnStartTouch floe,Open,,2,1',
      'OnStartTouch floe_shake,StartShake,,2,1',
    ]),
    {
      classname: 'env_shake',
      keys: {
        targetname: 'floe_shake',
        amplitude: '2',
        radius: '2000',
        duration: '6',
        frequency: '12',
        spawnflags: '5',
      },
      origin: v3(SHIP.x, 100, DECK_Z + 40),
    },
    dialogue('deck_dialogue', 'ch3.deck', ['OnFinished chapter_end,End,,2,1']),
    {
      classname: 'func_door',
      keys: {
        targetname: 'floe',
        movedir: '90 0 0',
        speed: String(FLOE_DROP_SPEED),
        wait: '-1',
        lip: String(-FLOE_DROP_DEPTH),
      },
      brushes: [box(v3(FLOE.x0, FLOE.y0, 0), v3(FLOE.x1, FLOE.y1, FLOE_TOP), ICE)],
    },
    {
      classname: 'harmonic_chapter_end',
      origin: v3(DECK_FINISH.min.x, DECK_FINISH.min.y, DECK_Z + 40),
      keys: { targetname: 'chapter_end' },
    },
    // Last piece to know about: the last segment must never be sealed behind the player.
    { classname: 'info_target', origin: lastSeg.at, keys: { targetname: 'gangway_end' } },
  ];
}

// ─── the story flow ──────────────────────────────────────────────────────────────────────────

function flow(): EntitySource[] {
  const fx = FENCE_X;
  return [
    {
      classname: 'harmonic_flag',
      keys: { targetname: 'flag_sana', flag: 'sanaHelped' },
      outputs: ['OnTrue mast_helped_dialogue,Start,,0,1', 'OnFalse mast_alone_dialogue,Start,,0,1'],
    },
    // 1 · the mast: common scene, then the branch on `sanaHelped`, then the attunement.
    { classname: 'logic_auto', outputs: ['OnMapSpawn mast_dialogue,Start,,2,1'] },
    dialogue('mast_dialogue', 'ch3.mast', ['OnFinished flag_sana,Test,,0.4,1']),
    dialogue('mast_helped_dialogue', 'ch3.mast_helped', [
      'OnFinished attune_dialogue,Start,,0.5,1',
    ]),
    dialogue('mast_alone_dialogue', 'ch3.mast_alone', ['OnFinished attune_dialogue,Start,,0.5,1']),
    dialogue('attune_dialogue', 'ch3.attune', ['OnLine1 attune_relay,Trigger,,0,1']),
    relay('attune_relay', [
      'OnTrigger attune_timer,Enable,,0,1',
      'OnTrigger attune_clock_start,Trigger,,0,1',
    ]),
    {
      classname: 'logic_timer',
      keys: { targetname: 'attune_timer', RefireTime: String(ATTUNE_SECONDS), StartDisabled: '1' },
      outputs: [
        'OnTimer attune_timer,Disable,,0,1',
        'OnTimer ready,Add,1,0,1',
        'OnTimer hint_window,ShowHint,,0,1',
      ],
    },
    ...countdown('attune_clock', ATTUNE_SECONDS, ATTUNE_MARKS, attuneHint),
    hint('hint_window', 'ch3.hint.window', 'The still point is open.', 8),
    hint('hint_go', 'ch3.hint.go', 'Cross the ice to the focus. Squads are converging.', 8),
    // Both the count and the player's arrival must be done before the ship coheres.
    {
      classname: 'math_counter',
      keys: { targetname: 'ready', min: '0', max: '2' },
      outputs: ['OnHitMax ship_cohere,Trigger,,0.5,1', 'OnHitMax attune_clock_stop,Trigger,,0,1'],
    },
    // Leaving the mast: Sana goes by the trench; wave 1 wakes; the first checkpoint with the count running.
    { classname: 'logic_autosave', keys: { targetname: 'save_mast' } },
    dialogue('wave1_dialogue', 'ch3.wave1'),
    volume('mast_exit', v3(330, -60, 0), v3(380, 60, 110), [
      'OnStartTouch sana_mast,Disable,,0,1',
      'OnStartTouch save_mast,Save,,0.2,1',
      'OnStartTouch hint_go,ShowHint,,1,1',
    ]),
    relay('wave1_wake', wakeAll('wave1')),
    volume('wave1_zone', v3(700, -240, 0), v3(780, 240, 110), [
      'OnStartTouch wave1_wake,Trigger,,0,1',
      'OnStartTouch wave1_dialogue,Start,,1,1',
    ]),
    // The sniper wakes before the shed; wave 2 after it.
    dialogue('sniper_dialogue', 'ch3.sniper'),
    relay('sniper_wake', wakeAll('sniper')),
    volume('sniper_zone', v3(2300, -240, 0), v3(2380, 240, 110), [
      'OnStartTouch sniper_wake,Trigger,,0,1',
      'OnStartTouch sniper_dialogue,Start,,1,1',
    ]),
    relay('wave2_wake', wakeAll('wave2')),
    volume('wave2_zone', v3(2900, -260, 0), v3(2960, 260, 110), [
      'OnStartTouch wave2_wake,Trigger,,0,1',
    ]),
    relay('wave3_wake', wakeAll('wave3')),
    volume('wave3_zone', v3(3900, -300, 0), v3(3960, 300, 110), [
      'OnStartTouch wave3_wake,Trigger,,0,1',
    ]),
    // 3 · the focus: arrival counts toward the cohere; the arrival flicker; Sana's scene.
    dialogue('focus_dialogue', 'ch3.focus'),
    { classname: 'logic_autosave', keys: { targetname: 'save_focus' } },
    volume('focus_zone', v3(4330, 300, 0), v3(4450, 380, 110), [
      'OnStartTouch ready,Add,1,0.3,1',
      'OnStartTouch focus_dialogue,Start,,0.3,1',
      'OnStartTouch ship_arrival,Trigger,,1,1',
      'OnStartTouch save_focus,Save,,0.5,1',
    ]),
    // 4 · coheres: `ship_cohere` arms the gate zone; passing through slams the gate.
    dialogue('cohere_dialogue', 'ch3.cohere'),
    hint('hint_gate', 'ch3.hint.gate', 'Through the gate. Then up the gangway.', 10),
    relay('gate_cut', [
      'OnTrigger gate,Close,,0,1',
      'OnTrigger branch_farewell,Trigger,,0.8,1',
      ...wakeAll('cut', 0.5),
      'OnTrigger hint_gate,HideHint,,0,1',
    ]),
    relay('branch_farewell', ['OnTrigger flag_sana_farewell,Test,,0,1']),
    {
      classname: 'harmonic_flag',
      keys: { targetname: 'flag_sana_farewell', flag: 'sanaHelped' },
      outputs: [
        'OnTrue farewell_helped_dialogue,Start,,0,1',
        'OnFalse farewell_alone_dialogue,Start,,0,1',
      ],
    },
    dialogue('farewell_helped_dialogue', 'ch3.farewell_helped'),
    dialogue('farewell_alone_dialogue', 'ch3.farewell_alone'),
    volume(
      'gate_zone',
      v3(fx + 40, -GATE_HALF, FLOE_TOP),
      v3(fx + 120, GATE_HALF, FLOE_TOP + 110),
      ['OnStartTouch gate_cut,Trigger,,0,1'],
      { disabled: true },
    ),
  ];
}

// ─── lights ──────────────────────────────────────────────────────────────────────────────────

const WARM: [number, number, number] = [255, 168, 92];
const LAMP: [number, number, number] = [255, 214, 150];
const FLOOD: [number, number, number] = [190, 210, 240];
const SCREEN: [number, number, number] = [150, 190, 230];

function lights(): EntitySource[] {
  const s = H3.shed;
  const t = H3.tent;
  const out: EntitySource[] = [
    // A faint moon and a dim, cold dome.
    lightEnvironment({
      color: [120, 150, 210],
      intensity: 0.32,
      yaw: 210,
      elevation: 28,
      sky: [30, 46, 84],
      skyIntensity: 1.1,
      skyAbove: WORLD.max.z - 40,
    }),
    pointLight({
      origin: v3(180, 0, 100),
      color: LAMP,
      intensity: 1.2,
      radius: 380,
      falloff: 100,
      bounce: 0.35,
      size: 8,
    }),
    pointLight({
      origin: v3(178, -90, 70),
      color: SCREEN,
      intensity: 0.7,
      radius: 200,
      falloff: 60,
      bounce: 0.2,
      size: 6,
    }),
    pointLight({
      origin: v3(H3.heaterMast.x - 20, H3.heaterMast.y - 10, 46),
      color: WARM,
      intensity: 1.2,
      radius: 300,
      falloff: 90,
      bounce: 0.3,
      size: 8,
    }),
    pointLight({
      origin: v3((s.min.x + s.max.x) / 2, 0, 100),
      color: LAMP,
      intensity: 1.0,
      radius: 380,
      falloff: 100,
      bounce: 0.35,
      size: 8,
    }),
    pointLight({
      origin: v3(H3.heaterShed.x - 20, H3.heaterShed.y - 10, 46),
      color: WARM,
      intensity: 1.2,
      radius: 300,
      falloff: 90,
      bounce: 0.3,
      size: 8,
    }),
    pointLight({
      origin: v3((t.min.x + t.max.x) / 2, (t.min.y + t.max.y) / 2, 100),
      color: SCREEN,
      intensity: 1.2,
      radius: 400,
      falloff: 100,
      bounce: 0.35,
      size: 8,
    }),
    // Floodlights over the focus and at the gate.
    pointLight({
      origin: v3(4390, 120, 300),
      color: FLOOD,
      intensity: 1.6,
      radius: 900,
      falloff: 220,
      bounce: 0.2,
      size: 20,
    }),
    pointLight({
      origin: v3(FENCE_X + 80, 0, 260),
      color: FLOOD,
      intensity: 1.4,
      radius: 800,
      falloff: 200,
      bounce: 0.2,
      size: 20,
    }),
    pointLight({
      origin: v3(3000, -480, 220),
      color: [255, 90, 70],
      intensity: 0.5,
      radius: 320,
      falloff: 100,
      bounce: 0.1,
      size: 6,
    }),
  ];
  // The ship's lit ports along the west face (cool white, so the hull reads at night), and
  // work lamps along every leg of the gangway.
  for (let y = -760; y <= 340; y += 220)
    out.push(
      pointLight({
        origin: v3(SHIP.x - SHIP.halfBeam - 70, y, 190),
        color: [225, 235, 255],
        intensity: 2.2,
        radius: 760,
        falloff: 180,
        bounce: 0.25,
        size: 12,
      }),
    );
  for (let leg = 0; leg < LEGS; leg++)
    for (const y of [-560, -60, 240])
      out.push(
        pointLight({
          origin: v3(legX(leg), y, legZ(leg) + 100),
          color: LAMP,
          intensity: 1.5,
          radius: 520,
          falloff: 130,
          bounce: 0.2,
          size: 8,
        }),
      );
  return out;
}

// ─── visibility (PVS-lite, H5.2): three rooms and one open field ─────────────────────────────

function visSource(): VisSource {
  const pad = (b: { min: Vec3; max: Vec3 }, ztop: number): { min: Vec3; max: Vec3 } => ({
    min: v3(b.min.x - WALL, b.min.y - WALL, -WALL),
    max: v3(b.max.x + WALL, b.max.y + WALL, ztop),
  });
  const zones: VisZone[] = [
    { name: 'mast', ...pad(H3.mast, 136) },
    { name: 'shed', ...pad(H3.shed, 136) },
    { name: 'tent', ...pad(H3.tent, 136) },
    {
      name: 'field',
      min: v3(WORLD.min.x - 100, WORLD.min.y - 100, -2000),
      max: v3(WORLD.max.x + 100, WORLD.max.y + 100, WORLD.max.z + 100),
    },
  ];
  const portal = (room: string, min: Vec3, max: Vec3): VisPortal => ({
    a: room,
    b: 'field',
    min,
    max,
  });
  const m = H3.mast;
  const s = H3.shed;
  const t = H3.tent;
  const portals: VisPortal[] = [
    portal(
      'mast',
      v3(m.max.x + WALL / 2 - 1, H3.mastDoor.y0, 0),
      v3(m.max.x + WALL / 2 + 1, H3.mastDoor.y1, H3.mastDoor.height),
    ),
    portal('shed', v3(s.min.x - WALL / 2 - 1, -48, 0), v3(s.min.x - WALL / 2 + 1, 48, 96)),
    portal('shed', v3(s.max.x + WALL / 2 - 1, -48, 0), v3(s.max.x + WALL / 2 + 1, 48, 96)),
    portal(
      'tent',
      v3(t.doorX - 48, t.min.y - WALL / 2 - 1, 0),
      v3(t.doorX + 48, t.min.y - WALL / 2 + 1, 100),
    ),
  ];
  return { zones, portals, hops: 2 };
}

// ─── assembly ────────────────────────────────────────────────────────────────────────────────

function ambience(): EntitySource[] {
  return [
    {
      classname: 'ambient_generic',
      keys: { targetname: 'gust', message: 'wind.gust', spawnflags: '49', health: '8' },
    },
    {
      classname: 'logic_timer',
      keys: { UseRandomTime: '1', LowerRandomBound: '9', UpperRandomBound: '19' },
      outputs: ['OnTimer gust,PlaySound,,0,-1'],
    },
  ];
}

export function h3StillPointSource(): LevelSource {
  const te = terrain();
  const ma = mastRoom();
  const sh = shed();
  const to = towerPlatform();
  const fo = focusTent();
  const fe = fence();
  const ga = gangway();
  return {
    id: 'h3_still_point',
    title: 'Still Point',
    exposure: 'outdoor',
    exposureArea: 'ice_open',
    ambientLight: { color: [70, 95, 140], intensity: 0.1 },
    vis: visSource(),
    fog: { color: FOG.color, start: FOG.start, end: FOG.end, maxDensity: FOG.max },
    world: [
      ...te.brushes,
      ...ma.brushes,
      ...sh.brushes,
      ...to.brushes,
      ...fo.brushes,
      ...fe.brushes,
      ...ga.brushes,
    ],
    entities: [
      ...te.entities,
      ...ma.entities,
      ...sh.entities,
      ...to.entities,
      ...fo.entities,
      ...fe.entities,
      ...ga.entities,
      ...shipEntities(),
      ...runEntities(),
      ...flow(),
      ...nodes(),
      ...enemies(),
      ...ambience(),
      ...lights(),
    ],
  };
}
