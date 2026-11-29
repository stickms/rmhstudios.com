/**
 * h5_long_corridor — Chapter 5, "The Long Corridor" (plan H4.5; story.md). Ines stands at the engine
 * room door with Pavel just lost in a skip. The only way on is a corridor that loops: walk out of its
 * far end and the same corridor is there again, a different year. Five passes — 1971, 1984, 1997,
 * 2012, 2030 — each with one Tuner puzzle that needs the right thing moved to the right year. Odile's
 * radio reaches her from 2030 with gaps; on the fourth pass Ines hears her own voice on it, an hour
 * ahead, saying a line she will say herself on the last pass. Moving the final bulkhead into 1971
 * straightens the corridor and ends the chapter, toward the Drive room.
 *
 * HOW THE LOOP IS BUILT. Each pass is its own physical corridor (rows 384 apart in y), so nothing is
 * ever toggled solid and a checkpoint reload cannot desync collision (the H4.3 lesson). Corridor k
 * ends in a copy of the START of corridor k+1 (`slot` with `real = false`), so the geometry in
 * front of the player is identical on both sides of the `trigger_teleport`; the teleport keeps the
 * player's offset to a landmark and keeps angles and velocity (the engine's landmark mode), so it
 * is one frame to the next. The first thing in every corridor is an opaque slot (a door, a hatch, a
 * collapse, a bulkhead) at the same x, so what the player can see ahead of the seam is the same.
 *
 *   x →  -16   0 .. 256        256..272     272 ........... 704    704 .... 960  960..976
 *        back  seam A (year k)  slot (real)  body (year k)          seam B (year k+1)  slot copy
 *                                                                   hatch + 240 corridor, then the copy
 *   The teleport is at x 800, one landmark offset (-704) to x 96 of the next row.
 *
 * Source units (inches), Z up. Pure data: no DOM. Every number is a named constant.
 */
import {
  box,
  pointLight,
  v3,
  type BrushSource,
  type EntitySource,
  type LevelSource,
  type Vec3,
} from '../compiler';
import {
  bulkhead,
  corridor,
  eraMaterial,
  hatchway,
  join,
  layeredWall,
  place,
  SHIP,
  visOf,
  type Fragment,
} from './kit';

const NODRAW = 'harmonic/nodraw';
const HAZARD = 'harmonic/hazard_stripe';
const RUST = 'harmonic/steel_rust';
const CONCRETE = 'harmonic/concrete';
const WOOD = 'harmonic/wood_deck';
const ICE = 'harmonic/ice';
const GRATING = 'harmonic/grating';

// ─── layout constants ────────────────────────────────────────────────────────────────────────

/** The years of the five passes, in order, and the era (material pair) each is built with. */
export interface PassDef {
  year: number;
  era: '1971' | '2030';
  /** An extra fill light in the seam so each year reads from the same spot: colour and intensity. */
  tint: { color: [number, number, number]; intensity: number } | null;
}
export const PASSES: PassDef[] = [
  { year: 1971, era: '1971', tint: null },
  { year: 1984, era: '1971', tint: { color: [255, 170, 90], intensity: 0.55 } },
  { year: 1997, era: '2030', tint: { color: [170, 255, 190], intensity: 0.6 } },
  { year: 2012, era: '2030', tint: { color: [215, 225, 255], intensity: 0.5 } },
  { year: 2030, era: '2030', tint: { color: [90, 140, 255], intensity: 0.5 } },
];

/** Row pitch (the corridors never touch), x of the landmarks and the shared seam geometry. */
const ROW = 384;
const HALF_W = 32;
const H = SHIP.corridorHeight;
/** Seam A: a hatch frame (16) then a corridor; the slot sits right after. */
const SEAM_CORRIDOR = 240;
const SLOT_X = 16 + SEAM_CORRIDOR; // 256
const SLOT_LEN = 16;
const BODY_X0 = SLOT_X + SLOT_LEN; // 272
const BODY_X1 = 704;
/** Seam B starts where the body ends: a hatch, a corridor, then the next corridor's slot copy. */
const SEAM_B_X = BODY_X1;
/** One teleport offset: seam B x -> seam A x. */
export const LOOP_SHIFT = SEAM_B_X;
/** The loop trigger sits this far into seam B. */
const LOOP_AT = SEAM_B_X + 96;
const LOOP_DEPTH = 16;
const END_PLATE_X = SEAM_B_X + SLOT_X + SLOT_LEN; // 976

/** Where the last row's corridor is straight: bulkhead slot, then a 1971 stretch to the exit hatch. */
const FINAL = {
  hatchX: 720,
  tailLen: 160,
  endPlateX: 720 + 16 + 160,
  zone: { x0: 770, x1: 880 },
};

const Y = (pass: number): number => (pass - 1) * ROW;

/** Waypoints and boxes the test and the level share. */
export const H5 = {
  /** Player start (row 1, x 96, facing east). */
  start: v3(96, Y(1), 1),
  rows: [1, 2, 3, 4, 5].map(Y),
  slotX: SLOT_X,
  loopAt: LOOP_AT,
  loopShift: LOOP_SHIFT,
  bodyX0: BODY_X0,
  bodyX1: BODY_X1,
  /** Pickups at the start of row 1 (chapters start empty). */
  gear: v3(160, Y(1), 0),
  pit: { x0: 336, x1: 624 },
  chorusAt: v3(520, Y(3), 0),
  chorusGateX: 640,
  grateX: 560,
  final: FINAL,
};

/** Every I/O name a test needs, by pass number (1-based). */
export const H5_NAMES = {
  door1: 'door1',
  door2: 'door2',
  door3: 'door3',
  bridge: 'bridge2',
  rubble: 'rubble4',
  grate: 'grate4_present',
  bulkhead: 'bulk5_present',
  chorus: 'chorus3',
  chorusGate: 'chorus_gate',
  year: 'year',
  exitHatch: 'exit_hatch',
};

// ─── small helpers ───────────────────────────────────────────────────────────────────────────

const volume = (
  name: string,
  min: Vec3,
  max: Vec3,
  outputs: string[],
  classname: 'trigger_once' | 'trigger_multiple' = 'trigger_once',
): EntitySource => ({
  classname,
  keys: {
    targetname: name,
    spawnflags: '1',
    ...(classname === 'trigger_multiple' ? { wait: '0.1' } : {}),
  },
  brushes: [box(min, max, NODRAW)],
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

const dialogue = (name: string, script: string, outputs: string[] = []): EntitySource => ({
  classname: 'harmonic_dialogue',
  keys: { targetname: name, script },
  outputs,
});

const hint = (name: string, key: string, text: string, duration = 5): EntitySource => ({
  classname: 'harmonic_hint',
  keys: { targetname: name, hintkey: key, hinttext: text, duration: String(duration) },
});

// ─── the year plaque and the per-year dressing (seam A, so it also shows in the copy) ─────────

/** Seven-segment digits: which of a b c d e f g are lit. */
const SEGMENTS: Record<string, string> = {
  '0': 'abcdef',
  '1': 'bc',
  '2': 'abged',
  '3': 'abgcd',
  '4': 'fgbc',
  '5': 'afgcd',
  '6': 'afgedc',
  '7': 'abc',
  '8': 'abcdefg',
  '9': 'abcdfg',
};
const DIGIT = { w: 8, h: 14, t: 2, pitch: 12, x0: 64, z0: 58, wallY: HALF_W };

/** A year stencilled on the north wall in an unlit material: readable in the dark. */
function plaque(year: number, era: '1971' | '2030'): BrushSource[] {
  const out: BrushSource[] = [];
  // 1971 ink is dark enamel on cream paint (unlit warm glass washes out); 2030 stays a cold unlit glow.
  const mat = era === '1971' ? eraMaterial('enamel', era) : eraMaterial('lamp', era);
  const { w, h, t, pitch, x0, z0, wallY } = DIGIT;
  const half = Math.floor(h / 2);
  [...String(year)].forEach((ch, i) => {
    const x = x0 + i * pitch;
    const seg = (s: string, ax: number, az: number, bx: number, bz: number): void => {
      if (SEGMENTS[ch].includes(s))
        out.push(box(v3(x + ax, wallY - t, z0 + az), v3(x + bx, wallY, z0 + bz), mat));
    };
    seg('a', 0, h - t, w, h);
    seg('g', 0, half - 1, w, half + 1);
    seg('d', 0, 0, w, t);
    seg('f', 0, half, t, h);
    seg('b', w - t, half, w, h);
    seg('e', 0, 0, t, half);
    seg('c', w - t, 0, w, half);
  });
  return out;
}

/** What each year adds to the walls of the seam, so the passes read apart from one spot. */
function dressing(pass: number, era: '1971' | '2030'): BrushSource[] {
  const south = -HALF_W;
  const out: BrushSource[] = [];
  const x0 = 140;
  if (pass === 2) {
    // 1984: a cork notice board with two pinned sheets, and a stencilled hazard band low on the wall.
    out.push(
      box(v3(x0, south, 48), v3(x0 + 40, south + 2, 80), WOOD),
      box(v3(x0 + 4, south + 2, 56), v3(x0 + 16, south + 3, 72), eraMaterial('wall', era)),
      box(v3(x0 + 22, south + 2, 52), v3(x0 + 34, south + 3, 66), eraMaterial('wall', era)),
      box(v3(16, south, 40), v3(SLOT_X, south + 1, 44), HAZARD),
    );
  } else if (pass === 3) {
    // 1997: a green safety stripe along both walls and a ceiling-mounted sign box.
    out.push(
      box(v3(16, south, 56), v3(SLOT_X, south + 1, 60), eraMaterial('band', era)),
      box(v3(16, HALF_W - 1, 56), v3(SLOT_X, HALF_W, 60), eraMaterial('band', era)),
      box(v3(x0, -12, H - 12), v3(x0 + 40, 12, H - 6), eraMaterial('steel', era)),
    );
  } else if (pass === 4) {
    // 2012: water stains: rust runs down from the pipes and a drip pan on the deck.
    for (const x of [30, 86, 150, 210])
      out.push(box(v3(x, south, 20), v3(x + 10, south + 1, H - 20), RUST));
    out.push(box(v3(x0, -16, 0), v3(x0 + 32, 16, 3), RUST));
  } else if (pass === 5) {
    // 2030: frost on the walls and a sheet of ice on the deck.
    for (const x of [24, 80, 120, 170, 222])
      out.push(box(v3(x, south, 30), v3(x + 20, south + 2, 70), ICE));
    out.push(box(v3(x0 - 20, -20, 0), v3(x0 + 40, 20, 2), ICE));
  }
  return out;
}

/** The seam as a fragment of corridor `pass` (its own year), in local coordinates x 0..256. */
function seam(pass: number, name: string): Fragment {
  const p = PASSES[pass - 1];
  const parts: Fragment[] = [
    place(hatchway({ door: 'open', era: p.era, name: `${name}_hatch` }), v3(0, 0, 0)),
    place(
      corridor({ length: SEAM_CORRIDOR, era: p.era, name: `${name}_cor`, fittings: pass !== 1 }),
      v3(16, 0, 0),
    ),
  ];
  const extra: BrushSource[] = [...plaque(p.year, p.era), ...dressing(pass, p.era)];
  const lights: EntitySource[] = p.tint
    ? [
        pointLight({
          origin: v3(128, 0, H - 20),
          color: p.tint.color,
          intensity: p.tint.intensity,
          radius: 260,
          falloff: 100,
          bounce: 0.2,
          size: 10,
        }),
      ]
    : [];
  parts.push({ brushes: extra, entities: lights });
  return join(...parts);
}

// ─── slots: the first opaque thing in each pass ──────────────────────────────────────────────

const leafBox = (): BrushSource =>
  box(v3(4, -24, SHIP.coaming), v3(12, 24, SHIP.openingHeight), eraMaterial('steel', '1971'));

/** The collapse of pass 4: rubble filling the cross-section, floor to ceiling, x 0..16 of the slot. */
function rubbleBrushes(): BrushSource[] {
  return [
    box(v3(0, -HALF_W, 0), v3(16, HALF_W, 52), CONCRETE),
    box(v3(2, -HALF_W, 52), v3(14, HALF_W, 80), RUST),
    box(v3(0, -HALF_W, 80), v3(16, HALF_W, H), CONCRETE),
    box(v3(-4, -22, 44), v3(0, 14, 62), CONCRETE),
    box(v3(16, -10, 40), v3(20, 22, 58), RUST),
  ];
}

/**
 * The slot of corridor `pass` at local x 0..16, as a fragment with its own `name` prefix.
 * `real` is the one the player works; the copy is the same shape, static, so the view matches.
 */
function slot(pass: number, real: boolean): Fragment {
  const p = PASSES[pass - 1];
  const tag = real ? '' : '_copy';
  if (pass === 1) {
    const frame = hatchway({ door: 'open', era: p.era, name: `frame1${tag}` });
    const leaf: Fragment = real
      ? {
          brushes: [],
          entities: [
            {
              classname: 'harmonic_tunable',
              keys: { targetname: H5_NAMES.door1 },
              layer: 'present',
              brushes: [leafBox()],
            },
          ],
        }
      : { brushes: [{ ...leafBox(), layer: 'present' }], entities: [] };
    return join(frame, leaf);
  }
  if (pass === 2 || pass === 3) {
    const name = pass === 2 ? H5_NAMES.door2 : H5_NAMES.door3;
    return hatchway({ door: real ? 'func_door' : 'closed', era: p.era, name: `${name}${tag}` });
  }
  if (pass === 4) {
    const frame = corridor({
      length: 16,
      era: p.era,
      ribEvery: 0,
      lampEvery: 0,
      fittings: false,
      name: `slot4${tag}`,
    });
    const rubble: Fragment = real
      ? {
          brushes: [],
          entities: [
            {
              classname: 'harmonic_tunable',
              keys: { targetname: H5_NAMES.rubble },
              layer: 'present',
              brushes: rubbleBrushes(),
            },
          ],
        }
      : {
          brushes: rubbleBrushes().map((b) => ({ ...b, layer: 'present' as const })),
          entities: [],
        };
    return join(frame, rubble);
  }
  // 5: the corridor's own bulkhead, a 2030 plate that is not there in 1971.
  return layeredWall({
    past: 'open',
    present: 'solid',
    tunable: real,
    name: real ? 'bulk5' : 'bulk5_copy',
    era: p.era,
  });
}

// ─── the rows ────────────────────────────────────────────────────────────────────────────────

/** The pit of pass 2 (a hand-built chamber), x from `H5.pit.x0` to `x1` in row 2. */
function pit(): Fragment {
  const { x0, x1 } = H5.pit;
  const era = PASSES[1].era;
  const depth = 112;
  const T = SHIP.wall;
  const band = eraMaterial('band', era);
  const wall = eraMaterial('wall', era);
  const brushes: BrushSource[] = [
    // side walls from the pit floor to the ceiling, the lower band green like the corridor's
    box(v3(x0, HALF_W, -depth), v3(x1, HALF_W + T, SHIP.bandHeight), band),
    box(v3(x0, HALF_W, SHIP.bandHeight), v3(x1, HALF_W + T, H), wall),
    box(v3(x0, -HALF_W - T, -depth), v3(x1, -HALF_W, SHIP.bandHeight), band),
    box(v3(x0, -HALF_W - T, SHIP.bandHeight), v3(x1, -HALF_W, H), wall),
    box(v3(x0, -HALF_W - T, H), v3(x1, HALF_W + T, H + T), eraMaterial('ceiling', era)),
    box(v3(x0, -HALF_W - T, -depth - T), v3(x1, HALF_W + T, -depth), RUST),
    // the grating that stood here once, rusted to a stub at each lip
    box(v3(x0, -HALF_W, -8), v3(x0 + 12, HALF_W, 0), GRATING),
    box(v3(x1 - 12, -HALF_W, -8), v3(x1, HALF_W, 0), GRATING),
  ];
  const entities: EntitySource[] = [
    {
      // The catwalk of 1971: it is in the other year until the Tuner brings it here.
      classname: 'harmonic_tunable',
      keys: { targetname: H5_NAMES.bridge },
      layer: 'past',
      brushes: [box(v3(x0, -24, -6), v3(x1, 24, 0), HAZARD)],
    },
    pointLight({
      origin: v3((x0 + x1) / 2, 0, H - 14),
      color: [255, 214, 160],
      intensity: 0.6,
      radius: 300,
      falloff: 110,
      bounce: 0.3,
      size: 8,
    }),
    // The string returns whoever falls: calm, no damage.
    {
      classname: 'trigger_teleport',
      keys: { targetname: 'pit_catch', target: 'pit_back', spawnflags: '1' },
      brushes: [box(v3(x0, -HALF_W, -depth), v3(x1, HALF_W, -depth + 48), NODRAW)],
      outputs: ['OnStartTouch hint_pit,ShowHint,,0,-1'],
    },
    {
      classname: 'info_teleport_destination',
      origin: v3(x0 - 24, 0, 1),
      keys: { targetname: 'pit_back' },
      angles: v3(0, 0, 0),
    },
  ];
  return {
    brushes,
    entities,
    zones: [{ name: 'pit2', min: v3(x0, -HALF_W - T, -depth - T), max: v3(x1, HALF_W + T, H + T) }],
  };
}

/** The tail of the last pass: a straight 1971 corridor past the bulkhead to the exit hatch. */
function finalTail(): Fragment {
  const era = '1971';
  return join(
    place(
      corridor({ length: FINAL.hatchX - BODY_X0, era, name: 'straight', doors: [] }),
      v3(BODY_X0, 0, 0),
    ),
    place(hatchway({ door: 'func_door', era, name: H5_NAMES.exitHatch }), v3(FINAL.hatchX, 0, 0)),
    place(corridor({ length: FINAL.tailLen, era, name: 'last' }), v3(FINAL.hatchX + 16, 0, 0)),
    place(bulkhead({ era, name: 'last_end' }), v3(FINAL.endPlateX, 0, 0)),
  );
}

/** One pass's corridor, in local coordinates (row origin at y = 0). */
function row(pass: number): Fragment {
  const p = PASSES[pass - 1];
  const parts: Fragment[] = [];
  // the back wall: row 1 is the shut engine room door, the rest a plate
  parts.push(
    place(
      bulkhead({
        era: p.era,
        name: `back${pass}`,
        ...(pass === 1 ? { door: 'closed' as const } : {}),
      }),
      v3(-16, 0, 0),
    ),
  );
  parts.push(seam(pass, `s${pass}a`));
  parts.push(place(slot(pass, true), v3(SLOT_X, 0, 0)));

  const body = (len: number, at: number, name: string): Fragment =>
    place(corridor({ length: len, era: p.era, name, fittings: true }), v3(at, 0, 0));
  if (pass === 5) {
    parts.push(finalTail());
    return join(...parts);
  }
  if (pass === 2) {
    const { x0, x1 } = H5.pit;
    parts.push(body(x0 - BODY_X0, BODY_X0, 'b2a'), pit(), body(BODY_X1 - x1, x1, 'b2b'));
  } else if (pass === 3) {
    parts.push(
      body(H5.chorusGateX - BODY_X0, BODY_X0, 'b3a'),
      place(
        hatchway({ door: 'func_door', era: p.era, name: H5_NAMES.chorusGate }),
        v3(H5.chorusGateX, 0, 0),
      ),
      body(BODY_X1 - H5.chorusGateX - 16, H5.chorusGateX + 16, 'b3b'),
    );
  } else if (pass === 4) {
    parts.push(
      body(H5.grateX - BODY_X0, BODY_X0, 'b4a'),
      place(
        layeredWall({ past: 'open', present: 'grate', tunable: true, name: 'grate4', era: p.era }),
        v3(H5.grateX, 0, 0),
      ),
      body(BODY_X1 - H5.grateX - 16, H5.grateX + 16, 'b4b'),
    );
  } else {
    parts.push(body(BODY_X1 - BODY_X0, BODY_X0, 'b1'));
  }
  // seam B: the next corridor's start, hatch + corridor + slot copy, closed by a plate
  const next = pass + 1;
  const np = PASSES[next - 1];
  parts.push(
    place(seam(next, `s${next}b`), v3(SEAM_B_X, 0, 0)),
    place(slot(next, false), v3(SEAM_B_X + SLOT_X, 0, 0)),
    place(bulkhead({ era: np.era, name: `end${pass}` }), v3(END_PLATE_X, 0, 0)),
  );
  return join(...parts);
}

// ─── entities: nodes, pickups, the loop teleports ────────────────────────────────────────────

function pickups(): EntitySource[] {
  const g = H5.gear;
  return [
    { classname: 'harmonic_weapon_tuner', origin: v3(g.x, g.y - 14, 0) },
    { classname: 'harmonic_weapon_pulse', origin: v3(g.x + 28, g.y - 14, 0) },
    { classname: 'harmonic_weapon_coil', origin: v3(g.x + 28, g.y + 14, 0) },
    { classname: 'harmonic_ammo_pulse', origin: v3(g.x + 56, g.y - 14, 0) },
    { classname: 'harmonic_ammo_pulse', origin: v3(g.x + 56, g.y + 14, 0) },
    { classname: 'harmonic_ammo_coil', origin: v3(g.x + 84, g.y, 0) },
  ];
}

/** The loops: pass k's teleport sends the player to pass k+1's start, keeping the offset. */
function loops(): EntitySource[] {
  const out: EntitySource[] = [];
  for (let k = 1; k <= 4; k++) {
    const next = k + 1;
    out.push(
      {
        classname: 'trigger_teleport',
        keys: {
          targetname: `loop_${k}`,
          target: `dest_${next}`,
          landmark: `lm_${k}`,
          spawnflags: '1',
        },
        brushes: [
          box(v3(LOOP_AT, Y(k) - HALF_W, 0), v3(LOOP_AT + LOOP_DEPTH, Y(k) + HALF_W, H), NODRAW),
        ],
        outputs: [`OnStartTouch pass_${next},Trigger,,0,1`],
      },
      { classname: 'info_landmark', origin: v3(LOOP_AT, Y(k), 0), keys: { targetname: `lm_${k}` } },
      {
        classname: 'info_teleport_destination',
        origin: v3(LOOP_AT - LOOP_SHIFT, Y(next), 0),
        keys: { targetname: `dest_${next}` },
        angles: v3(0, 0, 0),
      },
    );
  }
  return out;
}

/** Nodes for the Chorus in pass 3's body. */
function nodes(): EntitySource[] {
  const out: EntitySource[] = [];
  for (let x = BODY_X0 + 16; x < H5.chorusGateX; x += 48)
    for (const dy of [-14, 0, 14])
      out.push({ classname: 'info_node', origin: v3(x, Y(3) + dy, 0) });
  return out;
}

// ─── the story flow ──────────────────────────────────────────────────────────────────────────

function flow(): EntitySource[] {
  const out: EntitySource[] = [
    { classname: 'info_player_start', origin: H5.start, angles: v3(0, 0, 0) },
    // The year, as a counter any I/O can read; pass 1 sets it at spawn.
    { classname: 'math_counter', keys: { targetname: H5_NAMES.year, startvalue: '1971' } },
    { classname: 'logic_auto', outputs: ['OnMapSpawn pass_1,Trigger,,0,1'] },
  ];
  // pass_N: the year, the year hint, and the pass's radio scene
  for (let n = 1; n <= 5; n++) {
    const y = PASSES[n - 1].year;
    const outs = [
      `OnTrigger year,SetValue,${y},0,-1`,
      `OnTrigger hint_year_${n},ShowHint,,0.3,-1`,
      `OnTrigger dlg_pass${n},Start,,${n === 1 ? 3 : 2.5},-1`,
    ];
    out.push(relay(`pass_${n}`, outs));
    out.push(hint(`hint_year_${n}`, `harmonic:ch5.year.${y}`, String(y), 4));
  }
  const scripts: Array<[string, string, string[]]> = [
    ['dlg_pass1', 'ch5.start', ['OnFinished hint_tuner,ShowHint,,1,1']],
    ['dlg_pass2', 'ch5.pass2', []],
    ['dlg_pass3', 'ch5.pass3', []],
    ['dlg_pass4', 'ch5.voice', []],
    ['dlg_pass5', 'ch5.pass5', []],
  ];
  for (const [name, script, outputs] of scripts) out.push(dialogue(name, script, outputs));
  // hints for the puzzles
  out.push(
    hint(
      'hint_tuner',
      'harmonic:ch5.hint.tuner',
      'Aim the Tuner at the door and press fire to shift it into the other year.',
      7,
    ),
    hint(
      'hint_listen',
      'harmonic:ch5.hint.listen',
      'Listen with the Tuner to see what is in the other year.',
      6,
    ),
    hint('hint_pit', 'harmonic:ch5.hint.pit', 'The floor is not in this year.', 5),
    hint(
      'hint_rubble',
      'harmonic:ch5.hint.rubble',
      'Shift the collapse into another year, one piece at a time.',
      6,
    ),
    hint('hint_bulkhead', 'harmonic:ch5.hint.bulkhead', 'Shift the bulkhead into 1971.', 6),
  );

  // doors of passes 2 and 3 open when the player comes near
  for (const [n, name] of [
    [2, H5_NAMES.door2],
    [3, H5_NAMES.door3],
  ] as const)
    out.push(
      volume(
        `near_door${n}`,
        v3(SLOT_X - 70, Y(n) - HALF_W, 0),
        v3(SLOT_X - 20, Y(n) + HALF_W, H),
        [`OnStartTouch ${name},Open,,0,-1`],
      ),
    );

  // pass-specific puzzle hints
  out.push(
    volume('zone_listen2', v3(300, Y(2) - HALF_W, 0), v3(H5.pit.x0 - 24, Y(2) + HALF_W, H), [
      'OnStartTouch hint_listen,ShowHint,,0,-1',
    ]),
    volume('zone_rubble', v3(SLOT_X - 90, Y(4) - HALF_W, 0), v3(SLOT_X - 40, Y(4) + HALF_W, H), [
      'OnStartTouch hint_rubble,ShowHint,,0,-1',
    ]),
    volume('zone_bulkhead', v3(SLOT_X - 90, Y(5) - HALF_W, 0), v3(SLOT_X - 40, Y(5) + HALF_W, H), [
      'OnStartTouch hint_bulkhead,ShowHint,,0,-1',
    ]),
  );

  // the Chorus (pass 3): wakes in the body, its real body opens the gate
  out.push(
    {
      classname: 'npc_unstrung_chorus',
      origin: H5.chorusAt,
      angles: v3(0, 180, 0),
      layer: 'present',
      keys: { targetname: H5_NAMES.chorus, startasleep: '1', count: '3', health: '60' },
      outputs: [
        `OnDeath ${H5_NAMES.chorusGate},Open,,1,-1`,
        'OnDeath dlg_chorus_done,Start,,1.5,-1',
      ],
    },
    volume('chorus_wake', v3(BODY_X0 + 40, Y(3) - HALF_W, 0), v3(BODY_X0 + 90, Y(3) + HALF_W, H), [
      `OnStartTouch ${H5_NAMES.chorus},Wake,,0,-1`,
      'OnStartTouch hint_listen,ShowHint,,2,-1',
    ]),
    dialogue('dlg_chorus_done', 'ch5.chorus_done'),
    { classname: 'harmonic_ammo_pulse', origin: v3(BODY_X0 + 20, Y(3) - 20, 0) },
    { classname: 'harmonic_ammo_pulse', origin: v3(BODY_X0 + 20, Y(3) + 20, 0) },
  );

  // the end: passing the bulkhead straightens the corridor
  out.push(
    volume(
      'straighten_zone',
      v3(BODY_X0 + 40, Y(5) - HALF_W, 0),
      v3(BODY_X0 + 56, Y(5) + HALF_W, H),
      ['OnStartTouch dlg_straighten,Start,,0,1', 'OnStartTouch straighten,Trigger,,0,1'],
    ),
    dialogue('dlg_straighten', 'ch5.straighten'),
    relay('straighten', [`OnTrigger ${H5_NAMES.exitHatch},Open,,3,-1`]),
    volume('end_zone', v3(FINAL.zone.x0, Y(5) - HALF_W, 0), v3(FINAL.zone.x1, Y(5) + HALF_W, H), [
      'OnStartTouch dlg_end,Start,,0,1',
    ]),
    dialogue('dlg_end', 'ch5.end', ['OnFinished chapter_end,End,,2,1']),
    {
      classname: 'harmonic_chapter_end',
      origin: v3(FINAL.zone.x1, Y(5), 40),
      keys: { targetname: 'chapter_end' },
    },
  );
  return out;
}

// ─── the level ───────────────────────────────────────────────────────────────────────────────

/** The whole level as a placed fragment (rows stacked in y). */
function fragment(): Fragment {
  const rows = [1, 2, 3, 4, 5].map((k) => place(row(k), v3(0, Y(k), 0)));
  return join(...rows);
}

export function h5LongCorridorSource(): LevelSource {
  const f = fragment();
  return {
    id: 'h5_long_corridor',
    title: 'The Long Corridor',
    startLayer: 'present',
    exposure: 'shelter',
    ambientLight: { color: [150, 160, 176], intensity: 0.22 },
    vis: visOf(f, { hops: 3 }),
    world: f.brushes,
    entities: [...f.entities, ...flow(), ...pickups(), ...loops(), ...nodes()],
  };
}
