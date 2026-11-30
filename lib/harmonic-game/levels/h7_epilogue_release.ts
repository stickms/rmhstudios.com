/**
 * h7_epilogue_release — Chapter 7, ending 2 (plan H4.7; story.md "Release"). A grey 1971 morning at
 * Port Calder on the White Sea. The string has finished its jump: the Saint Ilse lies at the quay
 * with its crew alive, and Ines stands beside a young Pavel. She walks to the harbour office,
 * where the register is open on the desk; Odile's last log (a text, no radio) finds her name in it.
 *
 *   x →  -1800 sea   -300..0 hull   0 quay edge   60 start   500 quay ends   684..980 office   1100+ sheds
 *
 * The quay runs along Y and the ship lies against it (the chapter 1 hull, grounded in the sea,
 * painted as it was). The "sea" is a flat dark slab (no water volume); a nodraw wall keeps the
 * player on the quay. Source units (inches), Z up. Pure data: no DOM.
 */
import {
  box,
  lightEnvironment,
  pointLight,
  prism,
  room,
  v3,
  wedge,
  type BrushSource,
  type EntitySource,
  type LevelSource,
} from '../compiler';
import { shipBrushes } from './h1_whiteout';
import {
  ambient,
  closingChain,
  CLOSING_START,
  dialogue,
  hint,
  model,
  NODRAW,
  panel,
  volume,
} from './h7_common';

const CONCRETE = 'harmonic/concrete';
const WOOD = 'harmonic/wood_deck';
const STEEL = 'harmonic/steel_plate';
const FRAME = 'harmonic/steel_rust';
const WHITE = 'harmonic/paint_white_1971';
const GREEN = 'harmonic/enamel_green_1971';
const WARM = 'harmonic/lamp_warm';

export const H7R = {
  world: { min: v3(-1800, -1800, -300), max: v3(2400, 1800, 4200) },
  start: v3(60, -120, 1),
  ship: { x: -150, y0: -1000, y1: 600, z0: -140, deck: 170 },
  quayEdge: 0,
  /** Young Pavel, beside the start. */
  pavel: v3(96, -190, 0),
  office: { min: v3(700, -160, 0), max: v3(980, 160, 150) },
  ledger: v3(920, 0, 38),
  path: [v3(60, -120, 0), v3(400, -60, 0), v3(660, 0, 0), v3(800, 0, 0), v3(880, 0, 0)],
};

const FOG = { color: [172, 178, 186] as [number, number, number], start: 300, end: 3200, max: 0.9 };
const CREW = [
  [60, -520, 80],
  [90, -600, 200],
  [40, -380, 20],
  [70, 120, 160],
] as const;
const CREW_COLOR = '150 160 175';
const PAVEL_COLOR = '176 150 112';
const SANA_COLOR = '140 170 205';
const VOSS_COLOR = '120 130 100';

/** A prop with an invisible footprint so the player cannot walk through it. */
function solid(
  name: string,
  x: number,
  y: number,
  yaw: number,
  half: number,
  h: number,
): { e: EntitySource; b: BrushSource } {
  return {
    e: model(name, x, y, 0, yaw),
    b: box(v3(x - half, y - half, 0), v3(x + half, y + half, h), NODRAW),
  };
}

function harbour(): { brushes: BrushSource[]; entities: EntitySource[] } {
  const { min, max } = H7R.world;
  const brushes = room({
    min,
    max,
    wall: 16,
    material: CONCRETE,
    floorMaterial: CONCRETE,
    ceilingMaterial: CONCRETE,
  });
  brushes.push(
    // The quay: planks, then paved ground. A dark flat sea beyond the edge, a kerb, an unseen wall.
    box(v3(0, min.y, min.z), v3(500, max.y, 0), WOOD),
    box(v3(500, min.y, min.z), v3(max.x, max.y, 0), CONCRETE),
    box(v3(min.x, min.y, min.z), v3(0, max.y, -40), STEEL),
    box(v3(-6, min.y, 0), v3(0, max.y, 12), FRAME),
    box(v3(-24, min.y, 0), v3(-6, max.y, 160), NODRAW),
  );
  const entities: EntitySource[] = [];
  // Bollards and lamp posts along the edge.
  for (let y = -1500; y <= 1500; y += 300) {
    brushes.push(prism(v3(24, y + 40, 0), 9, 26, 8, FRAME));
    entities.push(model('lamp_post', 44, y, 0, 0));
  }
  // Crates and drums on the planks, a crane near the stern.
  const props = [
    solid('crate', 220, -420, 20, 18, 32),
    solid('crate', 220, -380, 80, 18, 32),
    solid('crate', 260, -400, 10, 18, 32),
    solid('oil_drum', 360, 300, 0, 12, 36),
    solid('oil_drum', 390, 320, 40, 12, 36),
    solid('crate', 300, 520, 70, 18, 32),
  ];
  brushes.push(
    ...props.map((p) => p.b),
    box(v3(300, 700, 0), v3(324, 724, 520), FRAME),
    box(v3(180, 700, 496), v3(420, 724, 520), FRAME),
    box(v3(180, 706, 420), v3(190, 718, 500), STEEL),
    // Sheds: concrete boxes under pitched roofs, doors cut as dark recesses.
    box(v3(1100, -700, 0), v3(1600, -250, 220), CONCRETE),
    wedge(v3(1100, -700, 220), v3(1600, -250, 300), 'east', FRAME),
    box(v3(1100, 250, 0), v3(1600, 700, 200), CONCRETE),
    wedge(v3(1100, 250, 200), v3(1600, 700, 270), 'east', FRAME),
    box(v3(1094, -520, 0), v3(1100, -430, 110), WARM),
    box(v3(1094, 430, 0), v3(1100, 520, 110), STEEL),
    box(v3(1800, -300, 0), v3(2000, 300, 260), CONCRETE),
  );
  entities.push(...props.map((p) => p.e));
  return { brushes, entities };
}

function office(): { brushes: BrushSource[]; entities: EntitySource[] } {
  const { min, max } = H7R.office;
  const brushes = room({
    min,
    max,
    wall: 16,
    material: WOOD,
    floorMaterial: WOOD,
    ceilingMaterial: GREEN,
    doors: [{ wall: 'west', at: 0, width: 80, height: 100 }],
  });
  brushes.push(
    // The harbour master's desk, a filing cabinet, and warm windows on the west wall.
    box(v3(890, -60, 0), v3(960, 60, 34), WOOD),
    box(v3(950, 100, 0), v3(976, 156, 90), STEEL),
    box(v3(682, -140, 70), v3(684, -80, 112), WARM),
    box(v3(682, 80, 70), v3(684, 140, 112), WARM),
  );
  const l = H7R.ledger;
  return {
    brushes,
    entities: [
      volume('office_zone', v3(700, -70, 0), v3(790, 70, 110), [
        'OnStartTouch office_dialogue,Start,,0.3,1',
        'OnStartTouch hint_ledger,ShowHint,,2,1',
      ]),
      dialogue('office_dialogue', 'ch7.release.office'),
      hint('hint_ledger', 'ch7.hint.ledger', 'Read the register.'),
      panel(
        'ledger',
        v3(l.x - 14, l.y - 18, l.z - 4),
        v3(l.x + 14, l.y + 18, l.z + 2),
        WHITE,
        ['OnPressed hint_ledger,HideHint,,0,1', 'OnPressed log_dialogue,Start,,0,1'],
        true,
      ),
      dialogue('log_dialogue', 'ch7.release.log', [`OnFinished ${CLOSING_START},Start,,2,1`]),
    ],
  };
}

function people(): EntitySource[] {
  const p = H7R.pavel;
  const out: EntitySource[] = [
    model('ines', p.x, p.y, 0, 120, { rendercolor: PAVEL_COLOR }),
    ...CREW.map(([x, y, yaw]) => model('ines', x, y, 0, yaw, { rendercolor: CREW_COLOR })),
    // Sana and Voss came across with the ship, if they were spared / helped (flags at spawn).
    model('ines', 64, -60, 0, 300, {
      targetname: 'fig_sana',
      rendercolor: SANA_COLOR,
      StartDisabled: '1',
    }),
    model('ines', 44, 300, 0, 180, {
      targetname: 'fig_voss',
      rendercolor: VOSS_COLOR,
      StartDisabled: '1',
    }),
    {
      classname: 'harmonic_flag',
      keys: { targetname: 'flag_fig_sana', flag: 'sanaHelped' },
      outputs: ['OnTrue fig_sana,Enable,,0,1'],
    },
    {
      classname: 'harmonic_flag',
      keys: { targetname: 'flag_fig_voss', flag: 'vossSpared' },
      outputs: ['OnTrue fig_voss,Enable,,0,1'],
    },
  ];
  return out;
}

function lights(): EntitySource[] {
  const out: EntitySource[] = [
    lightEnvironment({
      color: [200, 208, 218],
      intensity: 0.22,
      yaw: 330,
      elevation: 30,
      sky: [164, 174, 188],
      skyIntensity: 1.5,
      skyAbove: H7R.world.max.z - 40,
    }),
  ];
  for (let y = -1500; y <= 1500; y += 300)
    out.push(
      pointLight({
        origin: v3(60, y, 150),
        color: [255, 200, 130],
        intensity: 1.1,
        radius: 340,
        falloff: 90,
        bounce: 0.3,
        size: 6,
      }),
    );
  const o = H7R.office;
  out.push(
    pointLight({
      origin: v3((o.min.x + o.max.x) / 2, 0, 120),
      color: [255, 214, 150],
      intensity: 1.3,
      radius: 420,
      falloff: 120,
      bounce: 0.4,
      size: 8,
    }),
    pointLight({
      origin: v3(660, 0, 90),
      color: [255, 200, 130],
      intensity: 0.7,
      radius: 300,
      falloff: 100,
      bounce: 0.3,
    }),
  );
  return out;
}

export function h7EpilogueReleaseSource(): LevelSource {
  const h = harbour();
  const o = office();
  const { x, y0, y1, z0, deck } = H7R.ship;
  return {
    id: 'h7_epilogue_release',
    title: 'Release',
    exposure: 'shelter',
    exposureArea: 'ice_open',
    ambientLight: { color: [150, 160, 176], intensity: 0.1 },
    grade: { exposure: 1.3 },
    fog: { color: FOG.color, start: FOG.start, end: FOG.end, maxDensity: FOG.max },
    world: [
      ...h.brushes,
      ...o.brushes,
      ...shipBrushes({ x, y0, y1, hull: STEEL, trim: WHITE, z0, deck }),
    ],
    entities: [
      { classname: 'info_player_start', origin: H7R.start, angles: v3(0, 0, 0) },
      ...h.entities,
      ...o.entities,
      ...people(),
      ...lights(),
      ambient('gulls', 'wind.gust'),
      {
        classname: 'logic_timer',
        keys: { UseRandomTime: '1', LowerRandomBound: '8', UpperRandomBound: '16' },
        outputs: ['OnTimer gulls,PlaySound,,0,-1'],
      },
      {
        classname: 'logic_auto',
        outputs: [
          'OnMapSpawn pavel_dialogue,Start,,2,1',
          'OnMapSpawn flag_fig_sana,Test,,0,1',
          'OnMapSpawn flag_fig_voss,Test,,0,1',
        ],
      },
      dialogue('pavel_dialogue', 'ch7.release.pavel', ['OnFinished ledger,Unlock,,0.5,1']),
      ...closingChain('release', v3(900, 0, 60)),
    ],
  };
}
