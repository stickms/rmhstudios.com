/**
 * h2_listening — Chapter 2, "Listening Post" (plan H4.2; story.md). Night. Ines slips through a cut
 * in Meridian Recovery's perimeter fence, crosses the antenna array, takes a pulse pistol in the
 * container yard, listens to Commander Voss on the PA in the operations hut, finds Sana Kade in a
 * container cell and chooses how she leaves; the control mast shows the countdown to the next still
 * point (forty minutes). The chapter ends when Odile's last radio scene finishes.
 *
 *   x →  0     700    900─────────3700   3800──────5600    5800─6040   6400──6700
 *        start fence  the array           the yard           the cell    control
 *        (lane) (cut) masts in rows,      containers, ops    hut + Sana  mast room
 *                     cable runs, tower   hut, pistol
 *
 * Stealth or fight. Nobody patrols (the AI has no patrol); sentries stand at posts and look along a
 * fixed bearing, so the lane through the array keeps out of every view cone, the sniper tower
 * watches the yard approach (cover: masts, cable runs, the first containers) and the yard squads
 * look west down the lane. An alerted squad alerts only itself (plus a shot heard within the
 * hearing radius). Enemies: 10.
 *
 * The cell: two panels outside the grating door. The LEFT panel opens it (Sana walks out: flag
 * `sanaHelped` 1); the RIGHT panel takes the keys through the slot (flag stays 0). Either way the
 * `keys_given` relay opens the control mast room.
 *
 * Sana is the `ines` character model with a cooler tint (placeholder until a Sana model exists).
 * Source units (inches), Z up. Pure data: no DOM. Every number is a named constant.
 */
import type { Vec3 } from '../../tf2-game/core/vec';
import {
  box,
  prism,
  room,
  v3,
  type BrushSource,
  type EntitySource,
  type LevelSource,
} from '../compiler';
import { modelPath } from '../assets/models/info';

const SNOW = 'harmonic/snow';
const ICE = 'harmonic/ice';
const ROCK = 'harmonic/concrete';
const STEEL = 'harmonic/steel_plate';
const RUST = 'harmonic/steel_rust';
const OLD = 'harmonic/paint_white_1971';
const WOOD = 'harmonic/wood_deck';
const GRATING = 'harmonic/grating';
const GLASS = 'harmonic/glass';
const HAZARD = 'harmonic/hazard_stripe';
const NODRAW = 'harmonic/nodraw';

/** The world's extent. */
const WORLD = { min: v3(-1600, -2800, 0), max: v3(8600, 2800, 1500) };

/** Rows of masts (x) and the lane (y) through each row; even rows are offset from odd rows. */
const MAST_ROWS = [1100, 1700, 2300, 2900, 3500] as const;
const MAST_PITCH = 400;
const LANE_EVEN = -100;
const LANE_ODD = -300;
/** Cable runs (low cover) cross the field at these x, with a gap where the lane passes. */
const CABLE_RUN_X = [1400, 2600, 3200] as const;
const CABLE_RUN_HEIGHT = 48;
const CABLE_RUN_THICK = 24;

/** The sniper tower's platform. */
const TOWER = { x: 3300, y: 600, half: 70, base: 24, height: 160 };

/** Waypoints and boxes the test and the level share. */
export const H2 = {
  start: v3(60, 0, 1),
  fenceX: 700,
  /** The cut in the fence (y range). */
  cut: { y0: -300, y1: -200 },
  /** The array field's x range. */
  array: { from: 900, to: 3800 },
  prybar: v3(300, -240, 0),
  /** The relay shed in the array (a heated shelter), door on its north wall. */
  shed: { min: v3(1950, -640, 0), max: v3(2190, -440, 120), doorX: 2070 },
  heaterShed: v3(2150, -560, 0),
  pistol: v3(3960, -150, 0),
  pistolAmmo: v3(3990, -190, 0),
  /** The operations hut (south of the lane), door on its north wall. */
  ops: { min: v3(4680, -720, 0), max: v3(4920, -480, 120), doorX: 4800 },
  heaterOps: v3(4880, -600, 0),
  /** The cell container; its west wall carries the grating door and the two panels. */
  cell: { min: v3(5800, -110, 0), max: v3(6040, 110, 110) },
  cellDoor: { y0: -32, y1: 32, height: 96 },
  sana: v3(5890, 0, 0),
  panelOpen: v3(5760, -56, 28),
  panelSlot: v3(5760, 56, 28),
  /** The control mast room (door on its west wall). */
  mast: { min: v3(6400, -150, 0), max: v3(6700, 150, 120) },
  mastDoor: { y0: -48, y1: 48, height: 100 },
  heaterMast: v3(6660, 100, 0),
  screen: v3(6690, 0, 60),
  /** The critical path, in order. */
  path: [
    v3(60, 0, 1),
    v3(600, -250, 0),
    v3(780, -250, 0),
    v3(1000, -100, 0),
    v3(1100, LANE_EVEN, 0),
    v3(1400, -200, 0),
    v3(1700, LANE_ODD, 0),
    v3(2000, -200, 0),
    v3(2070, -340, 0),
    v3(2070, -540, 0),
    v3(2070, -340, 0),
    v3(2300, LANE_EVEN, 0),
    v3(2600, -200, 0),
    v3(2900, LANE_ODD, 0),
    v3(3200, -200, 0),
    v3(3500, LANE_EVEN, 0),
    v3(3860, -100, 0),
    v3(3960, -150, 0),
    v3(4400, -100, 0),
    v3(4800, -100, 0),
    v3(4800, -420, 0),
    v3(4800, -600, 0),
    v3(4800, -420, 0),
    v3(4800, -100, 0),
    v3(5500, -100, 0),
    v3(5700, 0, 0),
    v3(5700, 200, 0),
    v3(6200, 250, 0),
    v3(6330, 0, 0),
    v3(6600, 0, 0),
  ],
};

/** Night: dark blue-grey fog, thick enough that the masts stand as black columns against it. */
const FOG = { color: [22, 30, 44] as [number, number, number], start: 80, end: 2600, max: 0.96 };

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

function volume(name: string, min: Vec3, max: Vec3, outputs: string[], once = true): EntitySource {
  return {
    classname: once ? 'trigger_once' : 'trigger_multiple',
    keys: { targetname: name, spawnflags: '1', ...(once ? {} : { wait: '0.1' }) },
    brushes: [box(min, max, NODRAW)],
    outputs,
  };
}

function exposure(name: string, min: Vec3, max: Vec3, hintkey: string, hint: string): EntitySource {
  return {
    classname: 'trigger_harmonic_exposure',
    keys: { targetname: name, mode: 'shelter', area: 'camp_interior', hint, hintkey },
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

/** Deterministic scatter (a small LCG): same level every build. */
function rng(seed: number): () => number {
  let s = seed >>> 0;
  return () => {
    s = (Math.imul(s, 1664525) + 1013904223) >>> 0;
    return s / 4294967296;
  };
}

// ─── terrain ─────────────────────────────────────────────────────────────────────────────────

/** Banked snow off the lanes: low humps that break the flat horizon, none near the path. */
function drifts(): BrushSource[] {
  const r = rng(2030);
  const out: BrushSource[] = [];
  for (let i = 0; i < 90; i++) {
    const x = -1400 + r() * 9600;
    const y = (r() < 0.5 ? -1 : 1) * (900 + r() * 1700);
    const w = 160 + r() * 280;
    const h = 24 + r() * 50;
    out.push(prism(v3(x, y, 0), w * 0.5, h, 5 + Math.floor(r() * 3), SNOW, r() * 72));
  }
  return out;
}

function terrain(): BrushSource[] {
  const { min, max } = WORLD;
  return [
    ...room({
      min,
      max,
      wall: 16,
      material: SNOW,
      floorMaterial: ICE,
      // Snow far above the fog end: it fogs to the night colour (the `sky` material is not fogged).
      ceilingMaterial: SNOW,
    }),
    // Trampled, scoured ice along the lane and under the yard.
    box(v3(3800, -760, 0), v3(5700, 460, 1), ROCK),
    ...drifts(),
  ];
}

// ─── the fence ───────────────────────────────────────────────────────────────────────────────

function fence(): { brushes: BrushSource[]; entities: EntitySource[] } {
  const fx = H2.fenceX;
  const { min, max } = WORLD;
  const { y0, y1 } = H2.cut;
  const brushes: BrushSource[] = [
    box(v3(fx, min.y, 0), v3(fx + 4, y0, 130), GRATING),
    box(v3(fx, y1, 0), v3(fx + 4, max.y, 130), GRATING),
    box(v3(fx - 2, min.y, 128), v3(fx + 6, y0, 134), STEEL),
    box(v3(fx - 2, y1, 128), v3(fx + 6, max.y, 134), STEEL),
    // Posts either side of the cut, and the peeled-back panel folded flat on the ice.
    box(v3(fx - 6, y0 - 12, 0), v3(fx + 10, y0, 150), HAZARD),
    box(v3(fx - 6, y1, 0), v3(fx + 10, y1 + 12, 150), HAZARD),
    box(v3(fx + 10, y0 - 70, 0), v3(fx + 40, y0 - 10, 8), GRATING),
  ];
  const entities: EntitySource[] = [];
  for (let y = -1400; y <= 1400; y += 350) {
    if (Math.abs(y + 250) < 120) continue;
    entities.push(model('lamp_post', fx - 40, y, 0, 0));
  }
  return { brushes, entities };
}

// ─── the array ───────────────────────────────────────────────────────────────────────────────

/** Mast positions: row i at x, y stepping by MAST_PITCH (odd rows offset by half a pitch). */
function mastPositions(): Array<[number, number]> {
  const out: Array<[number, number]> = [];
  MAST_ROWS.forEach((x, row) => {
    const offset = row % 2 === 0 ? -300 : -100;
    for (let k = -4; k <= 4; k++) {
      const y = offset + k * MAST_PITCH;
      if (Math.abs(y) > 1300) continue;
      out.push([x, y]);
    }
  });
  return out;
}

function array(): { brushes: BrushSource[]; entities: EntitySource[] } {
  const brushes: BrushSource[] = [];
  const entities: EntitySource[] = [];
  for (const [x, y] of mastPositions()) {
    const m = solidProp('antenna_mast', x, y, 0, 0, [9, 9], 228);
    entities.push(m.entity);
    brushes.push(m.collide);
  }
  // Cable runs: low raised ducts across the field with a gap on the lane (cover for crouching).
  const gap = { y0: -420, y1: -20 };
  for (const x of CABLE_RUN_X) {
    const x0 = x - CABLE_RUN_THICK / 2;
    const x1 = x + CABLE_RUN_THICK / 2;
    brushes.push(
      box(v3(x0, -1500, 0), v3(x1, gap.y0, CABLE_RUN_HEIGHT), ROCK),
      box(v3(x0, gap.y1, 0), v3(x1, 1500, CABLE_RUN_HEIGHT), ROCK),
    );
  }
  // The relay shed: a heated shelter off the lane (door on the north wall).
  const { shed } = H2;
  brushes.push(
    ...room({
      min: shed.min,
      max: shed.max,
      wall: 16,
      material: STEEL,
      floorMaterial: STEEL,
      ceilingMaterial: STEEL,
      doors: [{ wall: 'north', at: shed.doorX, width: 96, height: 96 }],
    }),
    box(
      v3(H2.heaterShed.x - 12, H2.heaterShed.y - 16, 0),
      v3(H2.heaterShed.x + 12, H2.heaterShed.y + 16, 43),
      NODRAW,
    ),
  );
  entities.push(
    exposure(
      'cold_shed',
      shed.min,
      shed.max,
      'harmonic:hint_ch2_shed',
      'A relay shed. The heater works.',
    ),
    {
      classname: 'harmonic_heater',
      origin: H2.heaterShed,
      angles: v3(0, 180, 0),
      keys: { targetname: 'shed_heater', radius: '200' },
    },
    model('crate', 2000, -600, 0, 20),
    model('oil_drum', 1990, -470, 0, 0),
  );
  // Floodlights along the lane (a pale pool of light on the ice under each).
  for (let x = 1000; x <= 3800; x += 400) {
    for (const side of [-1, 1]) {
      const y = side * 620 + (side < 0 ? -80 : 0);
      entities.push(model('lamp_post', x + 100, y, 0, side < 0 ? 90 : 270));
    }
  }
  // Big lattice masts behind the rows: tall silhouettes against the night.
  for (const [x, y] of [
    [1300, 1250],
    [2100, -1250],
    [2700, 1250],
    [3400, -1250],
    [4200, 1100],
    [1000, -1250],
    [1800, 1200],
    [2500, -1200],
    [3100, 1250],
    [3700, 1100],
    [4600, 1250],
    [5300, 1100],
    [4900, -1250],
    [5800, -1200],
  ] as const) {
    brushes.push(
      prism(v3(x, y, 0), 14, 760, 6, STEEL),
      box(v3(x - 60, y - 3, 560), v3(x + 60, y + 3, 566), STEEL),
      box(v3(x - 40, y - 3, 420), v3(x + 40, y + 3, 426), STEEL),
      box(v3(x - 3, y - 60, 640), v3(x + 3, y + 60, 646), STEEL),
    );
  }
  // The sniper tower: four legs, a solid pillar under the platform and a parapet.
  const t = TOWER;
  brushes.push(
    box(
      v3(t.x - t.half, t.y - t.half, t.height - 8),
      v3(t.x + t.half, t.y + t.half, t.height),
      RUST,
    ),
    box(v3(t.x - 20, t.y - 20, 0), v3(t.x + 20, t.y + 20, t.height - 8), RUST),
    box(
      v3(t.x - t.half, t.y - t.half, t.height),
      v3(t.x - t.half + 6, t.y + t.half, t.height + 36),
      STEEL,
    ),
    box(
      v3(t.x + t.half - 6, t.y - t.half, t.height),
      v3(t.x + t.half, t.y + t.half, t.height + 36),
      STEEL,
    ),
    box(
      v3(t.x - t.half, t.y + t.half - 6, t.height),
      v3(t.x + t.half, t.y + t.half, t.height + 36),
      STEEL,
    ),
  );
  return { brushes, entities };
}

// ─── the container yard ──────────────────────────────────────────────────────────────────────

/** One container: a 240 x 96 steel box (x along its length), optionally stacked. */
function container(x0: number, y0: number, mat: string, stacked = false): BrushSource[] {
  const out: BrushSource[] = [box(v3(x0, y0, 0), v3(x0 + 240, y0 + 96, 100), mat)];
  if (stacked)
    out.push(box(v3(x0 + 20, y0, 100), v3(x0 + 220, y0 + 96, 200), mat === RUST ? STEEL : RUST));
  // A hazard stripe along the top edge so the silhouette reads as a container.
  out.push(box(v3(x0, y0 - 2, 90), v3(x0 + 240, y0, 96), HAZARD));
  return out;
}

function yard(): { brushes: BrushSource[]; entities: EntitySource[] } {
  const brushes: BrushSource[] = [
    // The yard wall: closes the lane's sightline from the array. The gate is a gap on the lane.
    box(v3(3800, -760, 0), v3(3824, -150, 180), RUST),
    box(v3(3800, -30, 0), v3(3824, 460, 180), RUST),
    box(v3(3796, -154, 0), v3(3828, -150, 200), HAZARD),
    box(v3(3796, -30, 0), v3(3828, -26, 200), HAZARD),
    box(v3(3800, -150, 120), v3(3824, -30, 140), HAZARD),
    // Containers either side of the lane (y -260..60 stays open): cover for a fight.
    ...container(4100, 150, STEEL),
    ...container(4100, -420, RUST),
    ...container(4500, 60, RUST, true),
    ...container(4500, -356, STEEL),
    ...container(4960, 150, STEEL),
    ...container(4960, -356, RUST, true),
    ...container(5250, 60, STEEL),
    ...container(5250, -356, RUST),
    ...container(4300, 360, STEEL),
    ...container(4760, 360, RUST),
  ];
  const entities: EntitySource[] = [
    // The yard gate: two lamps and a hazard-striped lintel post on each side.
    model('lamp_post', 3850, -330, 0, 90),
    model('lamp_post', 3850, 130, 0, 270),
    { classname: 'harmonic_weapon_pulse', origin: H2.pistol },
    { classname: 'harmonic_ammo_pulse', origin: H2.pistolAmmo, keys: { amount: '12' } },
    { classname: 'harmonic_ammo_pulse', origin: v3(4120, -240, 0), keys: { amount: '12' } },
    model('crate', 3940, -190, 0, 15),
    model('oil_drum', 4060, -60, 0, 0),
    model('oil_drum', 4520, 10, 0, 30),
    model('oil_drum', 5150, -250, 0, 0),
  ];
  const lampsX = [4000, 4400, 4800, 5200];
  for (const x of lampsX) {
    entities.push(model('lamp_post', x, 300, 0, 270));
  }
  return { brushes, entities };
}

// ─── the operations hut ──────────────────────────────────────────────────────────────────────

function ops(): { brushes: BrushSource[]; entities: EntitySource[] } {
  const { ops: o } = H2;
  const brushes: BrushSource[] = [
    ...room({
      min: o.min,
      max: o.max,
      wall: 16,
      material: OLD,
      floorMaterial: WOOD,
      ceilingMaterial: OLD,
      doors: [{ wall: 'north', at: o.doorX, width: 96, height: 96 }],
    }),
    // A map table and a radio desk against the south wall.
    box(v3(4730, -704, 0), v3(4880, -660, 30), WOOD),
    box(v3(4700, -520, 0), v3(4730, -490, 40), WOOD),
    box(
      v3(H2.heaterOps.x - 12, H2.heaterOps.y - 16, 0),
      v3(H2.heaterOps.x + 12, H2.heaterOps.y + 16, 43),
      NODRAW,
    ),
  ];
  return {
    brushes,
    entities: [
      exposure(
        'cold_ops',
        o.min,
        o.max,
        'harmonic:hint_ch2_ops',
        'Operations hut. Warm. The radio is on.',
      ),
      {
        classname: 'harmonic_heater',
        origin: H2.heaterOps,
        angles: v3(0, 180, 0),
        keys: { targetname: 'ops_heater', radius: '200' },
      },
      model('locker', 4700, -690, 0, 0),
      model('crate', 4900, -700, 0, 40),
      dialogue('ops_dialogue', 'ch2.ops'),
      volume('ops_zone', v3(4740, -660, 0), v3(4860, -520, 100), [
        'OnStartTouch ops_dialogue,Start,,0.4,1',
      ]),
    ],
  };
}

// ─── the cell ────────────────────────────────────────────────────────────────────────────────

/** A usable wall panel: a short post with a button face (use to press, no travel). */
function panel(name: string, at: Vec3, material: string, outputs: string[]): EntitySource {
  return {
    classname: 'func_button',
    keys: { targetname: name, spawnflags: '1024', wait: '-1', speed: '60', lip: '6' },
    brushes: [
      box(v3(at.x - 8, at.y - 12, at.z - 20), v3(at.x + 8, at.y + 12, at.z + 24), material),
    ],
    outputs,
  };
}

function cell(): { brushes: BrushSource[]; entities: EntitySource[] } {
  const { cell: c, cellDoor: d } = H2;
  const brushes: BrushSource[] = [
    ...room({
      min: c.min,
      max: c.max,
      wall: 12,
      material: RUST,
      floorMaterial: STEEL,
      ceilingMaterial: RUST,
      doors: [{ wall: 'west', at: 0, width: d.y1 - d.y0, height: d.height }],
    }),
    // Posts either side of the door, so the two panels have something to sit against.
    box(v3(5768, -74, 0), v3(5790, -38, 64), STEEL),
    box(v3(5768, 38, 0), v3(5790, 74, 64), STEEL),
    // A bunk along the north wall, and a rolled mat.
    box(v3(5900, 70, 0), v3(6030, 100, 24), WOOD),
  ];
  const door: EntitySource = {
    classname: 'func_brush',
    keys: { targetname: 'cell_door' },
    brushes: [
      box(v3(c.min.x + 4, d.y0, 0), v3(c.min.x + 8, d.y1, d.height), GLASS),
      // Bars across the pane.
      ...[-24, -8, 8, 24].map((y) =>
        box(v3(c.min.x, y - 2, 0), v3(c.min.x + 12, y + 2, d.height), STEEL),
      ),
    ],
  };
  return {
    brushes,
    entities: [
      door,
      {
        classname: 'prop_dynamic',
        origin: H2.sana,
        angles: v3(0, 180, 0),
        keys: { targetname: 'sana', model: modelPath('ines'), rendercolor: '140 170 205' },
      },
      // A guards' heater in front of the cell: the panels are warm to stand at.
      {
        classname: 'harmonic_heater',
        origin: v3(5690, -100, 0),
        angles: v3(0, 90, 0),
        keys: { targetname: 'cell_heater', radius: '220' },
      },
      exposure(
        'cold_cell',
        c.min,
        c.max,
        'harmonic:hint_ch2_cell',
        'A container cell. Closed to the wind.',
      ),
      // The two panels: left of the door opens it, right takes the keys through the slot.
      panel('panel_open', H2.panelOpen, ICE, ['OnPressed choice_open,Trigger,,0,1']),
      panel('panel_slot', H2.panelSlot, HAZARD, ['OnPressed choice_slot,Trigger,,0,1']),
      hint(
        'hint_choice',
        'ch2.hint.choice',
        'Left panel: open the cell. Right panel: take the keys.',
      ),
      dialogue('sana_dialogue', 'ch2.sana', ['OnFinished hint_choice,ShowHint,,0.3,1']),
      volume('sana_zone', v3(5560, -150, 0), v3(5700, 150, 110), [
        'OnStartTouch sana_dialogue,Start,,0.4,1',
      ]),
      // The choice: each relay fires once and disables the other.
      {
        classname: 'logic_relay',
        keys: { targetname: 'choice_open' },
        outputs: [
          'OnTrigger choice_slot,Disable,,0,1',
          'OnTrigger hint_choice,HideHint,,0,1',
          'OnTrigger flag_sana,Set,sanaHelped 1,0,1',
          'OnTrigger helped_dialogue,Start,,0.2,1',
          'OnTrigger cell_door,Disable,,0.4,1',
          'OnTrigger keys_given,Trigger,,3,1',
          'OnTrigger sana,Kill,,9,1',
        ],
      },
      {
        classname: 'logic_relay',
        keys: { targetname: 'choice_slot' },
        outputs: [
          'OnTrigger choice_open,Disable,,0,1',
          'OnTrigger hint_choice,HideHint,,0,1',
          'OnTrigger left_dialogue,Start,,0.2,1',
          'OnTrigger keys_given,Trigger,,3,1',
        ],
      },
      dialogue('helped_dialogue', 'ch2.helped'),
      dialogue('left_dialogue', 'ch2.left'),
      { classname: 'harmonic_flag', keys: { targetname: 'flag_sana', flag: 'sanaHelped' } },
      {
        classname: 'logic_relay',
        keys: { targetname: 'keys_given' },
        outputs: ['OnTrigger mast_door,Disable,,0,1', 'OnTrigger hint_keys,ShowHint,,0,1'],
      },
      hint('hint_keys', 'ch2.hint.keys', 'You have the tuning keys. The control mast is open.', 8),
    ],
  };
}

// ─── the control mast ────────────────────────────────────────────────────────────────────────

function controlMast(): { brushes: BrushSource[]; entities: EntitySource[] } {
  const { mast: m, mastDoor: d } = H2;
  const brushes: BrushSource[] = [
    ...room({
      min: m.min,
      max: m.max,
      wall: 16,
      material: OLD,
      floorMaterial: STEEL,
      ceilingMaterial: OLD,
      doors: [{ wall: 'west', at: 0, width: d.y1 - d.y0, height: d.height }],
    }),
    // The countdown screen: a pale slab on the east wall, a desk below it.
    box(v3(6676, -70, 40), v3(6684, 70, 100), ICE),
    box(v3(6620, -80, 0), v3(6676, 80, 30), STEEL),
    box(
      v3(H2.heaterMast.x - 12, H2.heaterMast.y - 16, 0),
      v3(H2.heaterMast.x + 12, H2.heaterMast.y + 16, 43),
      NODRAW,
    ),
    // The control mast itself: a tall lattice tower on the roof's north side.
    prism(v3(6550, 260, 0), 36, 900, 6, STEEL),
    box(v3(6490, 257, 700), v3(6610, 263, 708), STEEL),
    box(v3(6500, 257, 520), v3(6600, 263, 528), STEEL),
    box(v3(6547, 200, 800), v3(6553, 320, 808), STEEL),
  ];
  const doorBrush: EntitySource = {
    classname: 'func_brush',
    keys: { targetname: 'mast_door' },
    brushes: [box(v3(m.min.x, d.y0, 0), v3(m.min.x + 16, d.y1, d.height), HAZARD)],
  };
  return {
    brushes,
    entities: [
      doorBrush,
      exposure(
        'cold_mast',
        m.min,
        m.max,
        'harmonic:hint_ch2_mast',
        'The control mast. Warm and quiet.',
      ),
      {
        classname: 'harmonic_heater',
        origin: H2.heaterMast,
        angles: v3(0, 180, 0),
        keys: { targetname: 'mast_heater', radius: '200' },
      },
      model('locker', 6420, -130, 0, 0),
      model('crate', 6420, 130, 0, 30),
      hint('hint_count', 'ch2.hint.count', 'Next still point in 40:00.', 0),
      dialogue('mast_dialogue', 'ch2.mast', ['OnFinished chapter_end,End,,3,1']),
      volume('mast_zone', v3(6500, -100, 0), v3(6580, 100, 110), [
        'OnStartTouch mast_dialogue,Start,,0.4,1',
        'OnStartTouch hint_count,ShowHint,,0.2,1',
      ]),
      {
        classname: 'harmonic_chapter_end',
        origin: v3(6550, 0, 40),
        keys: { targetname: 'chapter_end' },
      },
    ],
  };
}

// ─── enemies ─────────────────────────────────────────────────────────────────────────────────

/** Every NPC's `OnAlert` plays Voss's alert line once. */
function npc(
  classname: 'npc_meridian_trooper' | 'npc_meridian_shield' | 'npc_meridian_sniper',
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
    keys: { targetname: name, squad },
    outputs: ['OnAlert alert_dialogue,Start,,0.5,-1'],
  };
}

/** The roster: names are `<kind>_<squad letter><n>`. Ten in all. */
export const H2_ENEMIES = [
  { name: 'trooper_a1', squad: 'alpha' },
  { name: 'trooper_a2', squad: 'alpha' },
  { name: 'trooper_b1', squad: 'bravo' },
  { name: 'shield_b1', squad: 'bravo' },
  { name: 'sniper_t1', squad: 'tower' },
  { name: 'trooper_c1', squad: 'charlie' },
  { name: 'trooper_c2', squad: 'charlie' },
  { name: 'shield_d1', squad: 'delta' },
  { name: 'trooper_d1', squad: 'delta' },
  { name: 'trooper_e1', squad: 'echo' },
] as const;

function enemies(): EntitySource[] {
  return [
    // Alpha: two sentries north of the lane, looking north (away from it).
    npc('npc_meridian_trooper', 'trooper_a1', 'alpha', 1500, 420, 0, 90),
    npc('npc_meridian_trooper', 'trooper_a2', 'alpha', 1560, 360, 0, 90),
    // Bravo: a trooper and a shield-bearer by the second cable run, looking north.
    npc('npc_meridian_trooper', 'trooper_b1', 'bravo', 2650, 520, 0, 90),
    npc('npc_meridian_shield', 'shield_b1', 'bravo', 2720, 470, 0, 90),
    // The tower: the sniper watches east, over the yard approach.
    npc('npc_meridian_sniper', 'sniper_t1', 'tower', TOWER.x, TOWER.y, TOWER.height + 1, 0),
    // Charlie: two troopers in the yard looking west down the lane.
    npc('npc_meridian_trooper', 'trooper_c1', 'charlie', 4560, 250, 0, 180),
    npc('npc_meridian_trooper', 'trooper_c2', 'charlie', 4700, -250, 0, 180),
    // Delta: shield and trooper at the east end of the yard.
    npc('npc_meridian_shield', 'shield_d1', 'delta', 5150, 0, 0, 180),
    npc('npc_meridian_trooper', 'trooper_d1', 'delta', 5220, 220, 0, 180),
    // Echo: the cell guard, east of the hut, watching the hall.
    npc('npc_meridian_trooper', 'trooper_e1', 'echo', 5650, 260, 0, 180),
  ];
}

/** The nav lattice: nodes between the mast rows and across the yard (links are validated). */
function nodes(): EntitySource[] {
  const out: EntitySource[] = [];
  const ys = [-750, -450, -150, 150, 450, 750];
  for (let x = 1250; x <= 3650; x += 300)
    for (const y of ys) out.push({ classname: 'info_node', origin: v3(x, y, 0) });
  for (let x = 3950; x <= 5750; x += 200)
    for (const y of [-500, -200, 0, 200, 500])
      out.push({ classname: 'info_node', origin: v3(x, y, 0) });
  return out;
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

export function h2ListeningSource(): LevelSource {
  const fe = fence();
  const ar = array();
  const ya = yard();
  const op = ops();
  const ce = cell();
  const ma = controlMast();
  return {
    id: 'h2_listening',
    title: 'Listening Post',
    exposure: 'outdoor',
    exposureArea: 'ice_open',
    fog: { color: FOG.color, start: FOG.start, end: FOG.end, maxDensity: FOG.max },
    world: [
      ...terrain(),
      ...fe.brushes,
      ...ar.brushes,
      ...ya.brushes,
      ...op.brushes,
      ...ce.brushes,
      ...ma.brushes,
    ],
    entities: [
      { classname: 'info_player_start', origin: H2.start, angles: v3(0, 0, 0) },
      { classname: 'harmonic_weapon_prybar', origin: H2.prybar },
      ...fe.entities,
      dialogue('fence_dialogue', 'ch2.fence'),
      { classname: 'logic_auto', outputs: ['OnMapSpawn fence_dialogue,Start,,2,1'] },
      dialogue('array_dialogue', 'ch2.array'),
      volume('array_zone', v3(940, -160, 0), v3(1040, 20, 110), [
        'OnStartTouch array_dialogue,Start,,0.4,1',
      ]),
      ...ar.entities,
      dialogue('yard_dialogue', 'ch2.yard'),
      volume('yard_zone', v3(3930, -200, 0), v3(4010, -100, 110), [
        'OnStartTouch yard_dialogue,Start,,0.6,1',
      ]),
      ...ya.entities,
      ...op.entities,
      dialogue('alert_dialogue', 'ch2.alert'),
      ...nodes(),
      ...enemies(),
      ...ce.entities,
      ...ma.entities,
      ...ambience(),
    ],
  };
}
