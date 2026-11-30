/**
 * h7_harmonic — Chapter 7, "Harmonic" (plan H4.7; story.md "Endings"). The Drive room after Voss's
 * defeat: the Drive standing in the middle of the floor, old Lind at its console, Sana beside it.
 * Lind says what each choice costs; three panels (`panel_anchor`, `panel_release`, `panel_silence`)
 * each run a short sequence and then `harmonic_ending Choose <ending>`, which saves and routes to
 * the epilogue level. Flags only change lines: all three panels are always there.
 *
 *     x →  0        120            330      356   420          640 (Drive core)         960
 *          door     player start   Lind     panels             rings, dais              wall
 *
 * Source units (inches), Z up. Pure data: no DOM. Every number is a named constant.
 */
import {
  box,
  lightEnvironment,
  pointLight,
  prism,
  room,
  v3,
  type BrushSource,
  type EntitySource,
  type LevelSource,
} from '../compiler';
import { ambient, dialogue, hint, model, panel, relay, volume } from './h7_common';

const PAINT = 'harmonic/paint_white_2030';
const BAND = 'harmonic/enamel_green_2030';
const DECK = 'harmonic/linoleum_2030';
const FRAME = 'harmonic/steel_rust';
const STEEL = 'harmonic/steel_plate';
const GRATE = 'harmonic/grating';
const COLD = 'harmonic/lamp_cold';
const WARM = 'harmonic/lamp_warm';
const HAZARD = 'harmonic/hazard_stripe';

/** The room interior and the places the level and its test share. */
export const H7 = {
  room: { min: v3(0, -360, 0), max: v3(960, 360, 300) },
  start: v3(120, 0, 1),
  core: v3(660, 0, 0),
  /** Panels, left to right as the player faces the Drive (+x). */
  panels: [
    { ending: 'silence', y: 150 },
    { ending: 'release', y: 0 },
    { ending: 'anchor', y: -150 },
  ] as const,
  /** Where the player stands at a panel. */
  at: (y: number) => v3(320, y, 0),
  panelX: 356,
  lind: v3(300, -215, 0),
  sana: v3(300, 215, 0),
};

/** The beat between the press and the level change (seconds): glow, flicker, the Tuner, the line. */
const SEQUENCE = { tunerHintAt: 1.0, lineAt: 2.0, chooseAfterLine: 1.5, hintSeconds: 5 };
/** Flicker timeline (seconds after the press): the ship's light stutters, on/off pairs. */
const FLICKER_S = [0.3, 0.5, 0.8, 0.95, 1.3, 1.4] as const;

/** The lit face of each panel: cold for the present, warm for 1971, hazard stripes for the stop. */
const PANEL_GLOW = { anchor: COLD, release: WARM, silence: HAZARD } as const;

function shell(): BrushSource[] {
  const { min, max } = H7.room;
  const out = room({
    min,
    max,
    wall: 16,
    material: PAINT,
    floorMaterial: DECK,
    ceilingMaterial: PAINT,
    doors: [{ wall: 'west', at: 0, width: 64, height: 96 }],
  });
  // The green band and the ribs along the long walls; pipes under the ceiling.
  for (const [y0, y1] of [
    [min.y, min.y + 3],
    [max.y - 3, max.y],
  ] as const)
    out.push(box(v3(min.x, y0, 0), v3(max.x, y1, 40), BAND));
  for (let x = 160; x < max.x; x += 160) {
    out.push(box(v3(x, min.y, 0), v3(x + 12, min.y + 10, max.z), FRAME));
    out.push(box(v3(x, max.y - 10, 0), v3(x + 12, max.y, max.z), FRAME));
  }
  out.push(box(v3(min.x, min.y + 16, max.z - 24), v3(max.x, min.y + 28, max.z - 12), FRAME));
  out.push(box(v3(min.x, max.y - 28, max.z - 24), v3(max.x, max.y - 16, max.z - 12), FRAME));
  return out;
}

/** The Drive: a dais, a column of machinery, three rings that glow cold while it runs. */
function drive(): BrushSource[] {
  const c = H7.core;
  const out: BrushSource[] = [
    prism(v3(c.x, c.y, 0), 230, 14, 12, GRATE),
    prism(v3(c.x, c.y, 14), 170, 10, 12, HAZARD),
    prism(v3(c.x, c.y, 24), 84, 276, 10, STEEL),
    prism(v3(c.x, c.y, 24), 100, 20, 10, FRAME),
    prism(v3(c.x, c.y, 250), 100, 20, 10, FRAME),
  ];
  // Four stays to the ceiling and the lamp brackets round the dais.
  for (const [dx, dy] of [
    [150, 0],
    [-150, 0],
    [0, 150],
    [0, -150],
  ] as const)
    out.push(box(v3(c.x + dx - 6, c.y + dy - 6, 14), v3(c.x + dx + 6, c.y + dy + 6, 284), FRAME));
  return out;
}

/** Idle glow of the Drive: thin lit rings round the column (a never-solid `func_brush`). */
function glowRings(name: string, material: string, startDisabled: boolean, r = 112): EntitySource {
  const c = H7.core;
  return {
    classname: 'func_brush',
    keys: { targetname: name, solidity: '1', ...(startDisabled ? { StartDisabled: '1' } : {}) },
    brushes: [96, 150, 204].map((z) => prism(v3(c.x, c.y, z), r, 6, 10, material)),
  };
}

function console_(): { brushes: BrushSource[]; entities: EntitySource[] } {
  const brushes: BrushSource[] = [
    // The long console body, behind the three panels, with a hazard-edged lip.
    box(v3(H7.panelX + 16, -230, 0), v3(H7.panelX + 80, 230, 44), STEEL),
    box(v3(H7.panelX + 16, -230, 44), v3(H7.panelX + 80, 230, 52), FRAME),
    box(v3(H7.panelX + 4, -230, 0), v3(H7.panelX + 16, 230, 8), HAZARD),
    // A rear gauge board with lit strips.
    box(v3(H7.panelX + 80, -230, 0), v3(H7.panelX + 96, 230, 120), STEEL),
  ];
  const entities: EntitySource[] = [];
  for (const p of H7.panels) {
    const name = `panel_${p.ending}`;
    const others = H7.panels.filter((o) => o.ending !== p.ending);
    entities.push(
      panel(
        name,
        v3(H7.panelX - 10, p.y - 28, 30),
        v3(H7.panelX + 16, p.y + 28, 50),
        PANEL_GLOW[p.ending],
        [
          `OnPressed seq_${p.ending},Trigger,,0,1`,
          ...others.map((o) => `OnPressed panel_${o.ending},Lock,,0,1`),
        ],
        true,
      ),
    );
    // A small lit strip above each panel marks its colour; the hint zone names it.
    brushes.push(box(v3(H7.panelX + 16, p.y - 36, 46), v3(H7.panelX + 22, p.y + 36, 54), STEEL));
    entities.push(
      volume(
        `zone_${p.ending}`,
        v3(236, p.y - 70, 0),
        v3(H7.panelX - 4, p.y + 70, 120),
        [
          `OnStartTouch hint_${p.ending},ShowHint,,0,-1`,
          `OnEndTouch hint_${p.ending},HideHint,,0,-1`,
        ],
        false,
      ),
    );
  }
  entities.push(
    hint('hint_anchor', 'ch7.hint.anchor', 'Anchor: pull the ship into 2030.'),
    hint('hint_release', 'ch7.hint.release', 'Release: let the string finish. 1971.'),
    hint('hint_silence', 'ch7.hint.silence', 'Silence: stop the Drive. Everything goes with it.'),
  );
  return { brushes, entities };
}

/** The sequence per choice: the Drive's light, the stutter, the Tuner, Lind's line, then the choice. */
function sequences(): EntitySource[] {
  const out: EntitySource[] = [
    hint(
      'hint_tuner',
      'ch7.hint.tuner',
      "The Tuner hums against your hip, on the Drive's note.",
      SEQUENCE.hintSeconds,
    ),
    ambient('seq_groan', 'ship.groan'),
    ambient('seq_tuner', 'tuner.charge_ready'),
    { classname: 'harmonic_ending', keys: { targetname: 'ending' } },
    glowRings('glow_cold', COLD, true, 124),
    glowRings('glow_warm', WARM, true, 124),
    glowRings('glow_idle', COLD, false),
  ];
  for (const p of H7.panels) {
    const e = p.ending;
    const flicker = FLICKER_S.map(
      (t, i) => `OnTrigger glow_idle,${i % 2 === 0 ? 'Disable' : 'Enable'},,${t},1`,
    );
    const common = [
      'OnTrigger seq_groan,PlaySound,,0,1',
      `OnTrigger hint_${e},HideHint,,0,1`,
      `OnTrigger seq_tuner,PlaySound,,${SEQUENCE.tunerHintAt},1`,
      `OnTrigger hint_tuner,ShowHint,,${SEQUENCE.tunerHintAt},1`,
      `OnTrigger seq_${e}_dialogue,Start,,${SEQUENCE.lineAt},1`,
    ];
    const per =
      e === 'anchor'
        ? ['OnTrigger glow_cold,Enable,,0.4,1']
        : e === 'release'
          ? ['OnTrigger glow_warm,Enable,,0.4,1', ...flicker]
          : // Silence: the Drive's light stutters and goes out.
            [...flicker, 'OnTrigger glow_idle,Disable,,1.6,1'];
    out.push(
      relay(`seq_${e}`, [...common, ...per]),
      dialogue(`seq_${e}_dialogue`, `ch7.seq.${e}`, [
        `OnFinished ending,Choose,${e},${SEQUENCE.chooseAfterLine},1`,
      ]),
    );
  }
  return out;
}

/** The scene: Lind, then Sana's line, then Voss's, then the options, then the panels unlock. */
function scene(): EntitySource[] {
  return [
    { classname: 'logic_auto', outputs: ['OnMapSpawn console_dialogue,Start,,2,1'] },
    dialogue('console_dialogue', 'ch7.console', ['OnFinished flag_sana,Test,,0.6,1']),
    {
      classname: 'harmonic_flag',
      keys: { targetname: 'flag_sana', flag: 'sanaHelped' },
      outputs: ['OnTrue sana_yes_dialogue,Start,,0,1', 'OnFalse sana_no_dialogue,Start,,0,1'],
    },
    dialogue('sana_yes_dialogue', 'ch7.sana_yes', ['OnFinished flag_voss,Test,,0.6,1']),
    dialogue('sana_no_dialogue', 'ch7.sana_no', ['OnFinished flag_voss,Test,,0.6,1']),
    {
      classname: 'harmonic_flag',
      keys: { targetname: 'flag_voss', flag: 'vossSpared' },
      outputs: ['OnTrue voss_yes_dialogue,Start,,0,1', 'OnFalse voss_no_dialogue,Start,,0,1'],
    },
    dialogue('voss_yes_dialogue', 'ch7.voss_yes', ['OnFinished options_dialogue,Start,,0.8,1']),
    dialogue('voss_no_dialogue', 'ch7.voss_no', ['OnFinished options_dialogue,Start,,0.8,1']),
    dialogue('options_dialogue', 'ch7.options', ['OnFinished unlock,Trigger,,0.3,1']),
    relay(
      'unlock',
      H7.panels.map((p) => `OnTrigger panel_${p.ending},Unlock,,0,1`),
    ),
  ];
}

function lights(): EntitySource[] {
  const c = H7.core;
  return [
    lightEnvironment({
      intensity: 0,
      sky: [120, 140, 170],
      skyIntensity: 0.1,
      yaw: 0,
      elevation: 60,
    }),
    // The Drive's cold glow on its column, and a warmer lamp at the console.
    pointLight({
      origin: v3(c.x, c.y, 150),
      color: [190, 214, 255],
      intensity: 2.4,
      radius: 700,
      falloff: 150,
      bounce: 0.35,
      size: 14,
    }),
    pointLight({
      origin: v3(c.x - 140, c.y, 60),
      color: [190, 210, 250],
      intensity: 1.0,
      radius: 500,
      falloff: 140,
      bounce: 0.3,
    }),
    pointLight({
      origin: v3(H7.panelX - 20, 0, 160),
      color: [255, 214, 160],
      intensity: 2.4,
      radius: 640,
      falloff: 160,
      bounce: 0.4,
      size: 10,
    }),
    pointLight({
      origin: v3(150, -200, 250),
      color: [210, 224, 255],
      intensity: 1.8,
      radius: 700,
      falloff: 260,
      bounce: 0.3,
    }),
    pointLight({
      origin: v3(150, 200, 250),
      color: [210, 224, 255],
      intensity: 1.8,
      radius: 700,
      falloff: 260,
      bounce: 0.3,
    }),
    pointLight({
      origin: v3(840, 0, 250),
      color: [170, 200, 255],
      intensity: 1.4,
      radius: 600,
      falloff: 240,
      bounce: 0.3,
    }),
  ];
}

export function h7HarmonicSource(): LevelSource {
  const con = console_();
  return {
    id: 'h7_harmonic',
    title: 'Harmonic',
    exposure: 'shelter',
    exposureArea: 'ship_deep',
    ambientLight: { color: [150, 170, 210], intensity: 0.15 },
    grade: { exposure: 0.95 },
    world: [...shell(), ...drive(), ...con.brushes],
    entities: [
      { classname: 'info_player_start', origin: H7.start, angles: v3(0, 0, 0) },
      model('lind_old', H7.lind.x, H7.lind.y, 0, 25),
      // Sana has no model of her own yet: the player's, tinted (as in chapter 2).
      model('ines', H7.sana.x, H7.sana.y, 0, 335, { rendercolor: '140 170 205' }),
      ...con.entities,
      ...sequences(),
      ...scene(),
      ...lights(),
    ],
  };
}
