/**
 * h7_epilogue_anchor — Chapter 7, ending 1 (plan H4.7; story.md "Anchor"). A pale overcast day on the
 * ice. The ship has been pulled fully into 2030: it sits on the ice, a wreck in fresh paint. Ines
 * climbs the gangway, meets the last of the crew, who resolve into one moment each and are gone,
 * and finds Pavel's watch on the rail. The Trust's trucks come in across the ice behind her.
 *
 *     x → 4000     5200 → 8300 (convoy)    8700 start       8950 ramp 9750        9900 (hull) 10050
 *
 * Reuses the chapter 1 ship geometry (`shipBrushes`) with fresh white over bare steel, grounded.
 * Source units (inches), Z up. Pure data: no DOM.
 */
import {
  box,
  lightEnvironment,
  pointLight,
  ramp,
  room,
  v3,
  type BrushSource,
  type EntitySource,
  type LevelSource,
} from '../compiler';
import { shipBrushes } from './h1_whiteout';
import {
  closingChain,
  CLOSING_START,
  dialogue,
  hint,
  model,
  panel,
  relay,
  volume,
} from './h7_common';

const SNOW = 'harmonic/snow';
const STEEL = 'harmonic/steel_plate';
const FRAME = 'harmonic/steel_rust';
const FRESH = 'harmonic/paint_white_1971';
const WARM = 'harmonic/lamp_warm';

export const H7A = {
  world: { min: v3(4000, -1800, 0), max: v3(11000, 1800, 4400) },
  start: v3(8700, 0, 1),
  ship: { x: 9900, y0: -1000, y1: 600, deck: 330 },
  ramp: { from: 8950, to: 9750, halfWidth: 64 },
  /** The deck landing and the watch on its crate. */
  landing: v3(9800, 0, 330),
  watch: v3(10000, 150, 352),
  /** The path the test walks. */
  path: [v3(8700, 0, 0), v3(8950, 0, 0), v3(9400, 0, 160), v3(9740, 0, 330), v3(9900, 100, 330)],
};

/** Fog: pale and thin: the ship reads across the whole ice. */
const FOG = {
  color: [214, 222, 232] as [number, number, number],
  start: 900,
  end: 4000,
  max: 0.95,
};
/** Convoy: headlamp stages from far west toward the ramp, one every STEP seconds. */
const CONVOY = { x0: 4800, step: 380, stages: 9, y: -120, every: 3, begin: 6 };
const WORKERS_AT = [
  [8470, -240],
  [8520, -180],
  [8560, -270],
] as const;
const ECHOES = [
  { name: 'echo_pavel', x: 9970, y: 150, yaw: 180 },
  { name: 'echo_crew1', x: 9880, y: -300, yaw: 90 },
  { name: 'echo_crew2', x: 9960, y: -380, yaw: 200 },
] as const;
const ECHO_COLOR = '196 208 226';
const WORKER_COLOR = '226 124 58';

function ground(): BrushSource[] {
  const { min, max } = H7A.world;
  const out = room({
    min,
    max,
    wall: 16,
    material: SNOW,
    floorMaterial: SNOW,
    ceilingMaterial: SNOW,
  });
  // The gangway: a long ramp from the ice up to the deck, with a rail either side.
  const { from, to, halfWidth: hw } = H7A.ramp;
  out.push(ramp(v3(from, -hw, 0), v3(to, hw, H7A.ship.deck), 'east', STEEL));
  return out;
}

function shipParts(): BrushSource[] {
  const { x, y0, y1, deck } = H7A.ship;
  const out = shipBrushes({ x, y0, y1, hull: FRESH, trim: FRESH, z0: 0, deck });
  // Fresh paint, new rail posts: a long rail on the east and north edges of the deck, and a crate.
  out.push(
    box(v3(10042, -420, deck), v3(10048, 260, deck + 34), FRESH),
    box(v3(9756, -420, deck), v3(9762, -140, deck + 34), FRESH),
    box(v3(9756, 140, deck), v3(9762, 260, deck + 34), FRESH),
    box(v3(9980, 130, deck), v3(10020, 170, deck + 22), FRAME),
  );
  return out;
}

function lights(): EntitySource[] {
  const { watch } = H7A;
  return [
    lightEnvironment({
      color: [232, 238, 246],
      intensity: 0.7,
      yaw: 190,
      elevation: 36,
      sky: [206, 220, 238],
      skyIntensity: 1.8,
      skyAbove: H7A.world.max.z - 40,
    }),
    pointLight({
      origin: v3(watch.x, watch.y, watch.z + 30),
      color: [255, 200, 130],
      intensity: 0.9,
      radius: 200,
      falloff: 60,
      bounce: 0.3,
      size: 4,
    }),
  ];
}

function convoy(): EntitySource[] {
  const out: EntitySource[] = [];
  const lamp = (x: number): BrushSource[] =>
    [-26, 26].map((dy) =>
      box(v3(x - 10, CONVOY.y + dy - 10, 30), v3(x + 10, CONVOY.y + dy + 10, 50), WARM),
    );
  const outputs: string[] = [];
  for (let i = 0; i < CONVOY.stages; i++) {
    const x = CONVOY.x0 + i * CONVOY.step;
    out.push({
      classname: 'func_brush',
      keys: { targetname: `convoy_${i}`, solidity: '1', StartDisabled: '1' },
      brushes: lamp(x),
    });
    const t = CONVOY.begin + i * CONVOY.every;
    outputs.push(`OnTrigger convoy_${i},Enable,,${t},1`);
    // The lights keep moving: each stage hands over to the next, the last one stays.
    if (i < CONVOY.stages - 1) outputs.push(`OnTrigger convoy_${i},Disable,,${t + CONVOY.every},1`);
  }
  const arrive = CONVOY.begin + CONVOY.stages * CONVOY.every;
  WORKERS_AT.forEach((_, i) => outputs.push(`OnTrigger worker_${i},Enable,,${arrive + i},1`));
  out.push(relay('convoy', outputs));
  WORKERS_AT.forEach(([x, y], i) =>
    out.push(
      model('ines', x, y, 0, 0, {
        targetname: `worker_${i}`,
        rendercolor: WORKER_COLOR,
        StartDisabled: '1',
      }),
    ),
  );
  return out;
}

export function h7EpilogueAnchorSource(): LevelSource {
  const { landing, watch } = H7A;
  const echoes: EntitySource[] = ECHOES.map((e) =>
    model('ines', e.x, e.y, H7A.ship.deck, e.yaw, { targetname: e.name, rendercolor: ECHO_COLOR }),
  );
  return {
    id: 'h7_epilogue_anchor',
    title: 'Anchor',
    exposure: 'shelter',
    exposureArea: 'ice_open',
    ambientLight: { color: [170, 186, 210], intensity: 0.12 },
    grade: { exposure: 1.25 },
    fog: { color: FOG.color, start: FOG.start, end: FOG.end, maxDensity: FOG.max },
    world: [...ground(), ...shipParts()],
    entities: [
      { classname: 'info_player_start', origin: H7A.start, angles: v3(0, 0, 0) },
      ...lights(),
      ...echoes,
      ...convoy(),
      // Scenes: Odile on the radio as the lamps come in, the crew on the deck, the watch.
      {
        classname: 'logic_auto',
        outputs: ['OnMapSpawn convoy,Trigger,,0,1', 'OnMapSpawn arrive_dialogue,Start,,3,1'],
      },
      dialogue('arrive_dialogue', 'ch7.anchor.arrive'),
      volume('deck_zone', v3(9760, -80, 330), v3(9840, 80, 460), [
        'OnStartTouch deck_dialogue,Start,,0.4,1',
      ]),
      dialogue('deck_dialogue', 'ch7.anchor.deck', [
        'OnFinished echoes_fade,Trigger,,0.8,1',
        'OnFinished hint_watch,ShowHint,,1.5,1',
        'OnFinished watch,Unlock,,1.5,1',
      ]),
      relay(
        'echoes_fade',
        ECHOES.map((e, i) => `OnTrigger ${e.name},Disable,,${i * 0.6},1`),
      ),
      hint('hint_watch', 'ch7.hint.watch', 'Take the watch from the rail.', 0),
      panel(
        'watch',
        v3(watch.x - 8, watch.y - 8, watch.z),
        v3(watch.x + 8, watch.y + 8, watch.z + 6),
        WARM,
        ['OnPressed hint_watch,HideHint,,0,1', 'OnPressed watch_dialogue,Start,,0,1'],
        true,
      ),
      dialogue('watch_dialogue', 'ch7.anchor.watch', [`OnFinished ${CLOSING_START},Start,,1.5,1`]),
      ...closingChain('anchor', v3(landing.x, landing.y, landing.z + 40)),
    ],
  };
}
