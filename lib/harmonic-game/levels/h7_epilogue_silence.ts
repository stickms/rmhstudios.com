/**
 * h7_epilogue_silence — Chapter 7, ending 3 (plan H4.7; story.md "Silence"). The Drive stopped
 * mid-string and every still point collapsed. Ines wakes on the ice beside the wreck of the survey
 * plane, hours before chapter 1, in the same blizzard dawn, and walks the other way (west: the
 * array was east). No ship, no mast, no hum.
 *
 *   x →  -3800   -3200 (end)   -1150 (a line)   -196..560 the wreck (chapter 1's)   700 start
 *
 * The wreck is chapter 1's own geometry (`wreck()` from h1_whiteout, brushes only: its entities
 * are not used, so the hatch is simply open). Source units (inches), Z up. Pure data: no DOM.
 */
import {
  box,
  lightEnvironment,
  prism,
  room,
  v3,
  wedge,
  type BrushSource,
  type LevelSource,
} from '../compiler';
import { wreck } from './h1_whiteout';
import { ambient, closingChain, CLOSING_START, dialogue, hint, volume } from './h7_common';

const SNOW = 'harmonic/snow';
const ICE = 'harmonic/ice';
/** Drifts stay this far from the walking line. */
const LANE_CLEAR = 200;
const ROCK = 'harmonic/concrete';

export const H7S = {
  world: { min: v3(-3800, -1800, 0), max: v3(1000, 1800, 4200) },
  start: v3(700, -250, 1),
  /** Facing west, away from the wreck's door and the array. */
  yaw: 180,
  walkLine: -1150,
  endLine: -3150,
  path: [
    v3(700, -250, 0),
    v3(100, -300, 0),
    v3(-900, -260, 0),
    v3(-1700, -180, 0),
    v3(-3220, -100, 0),
  ],
};

/** The blizzard of chapter 1, a little thinner: the quiet is what changed. */
const FOG = {
  color: [226, 212, 208] as [number, number, number],
  start: 100,
  end: 3400,
  max: 0.93,
};

/** Deterministic scatter (a small LCG): the same ice every build. */
function rng(seed: number): () => number {
  let s = seed >>> 0;
  return () => {
    s = (Math.imul(s, 1664525) + 1013904223) >>> 0;
    return s / 4294967296;
  };
}

function ground(): BrushSource[] {
  const { min, max } = H7S.world;
  const out = room({
    min,
    max,
    wall: 16,
    material: SNOW,
    floorMaterial: SNOW,
    ceilingMaterial: SNOW,
  });
  out.push(box(v3(-3400, -500, 0), v3(400, 500, 1), ICE));
  // Drifts off the lane (|y| >= 190), none on the walking line.
  const r = rng(2030);
  const dirs = ['north', 'south', 'east', 'west'] as const;
  for (let i = 0; i < 40; i++) {
    const x = -3500 + r() * 4200;
    const side = r() < 0.5 ? -1 : 1;
    const w = 110 + r() * 240;
    const h = 20 + r() * 44;
    // Keep every drift clear of the lane (|y| < LANE_CLEAR), whichever way it grows.
    const y = side * (LANE_CLEAR + w + r() * 1300);
    if (x > -240 && x < 620 && Math.abs(y) < 600) continue;
    if (r() < 0.5) {
      const y0 = side < 0 ? y - w * 0.8 : y;
      out.push(wedge(v3(x, y0, 0), v3(x + w, y0 + w * 0.8, h), dirs[Math.floor(r() * 4)], SNOW));
    } else out.push(prism(v3(x, y, 0), w * 0.5, h, 5 + Math.floor(r() * 3), SNOW, r() * 72));
  }
  // A low cairn where she stops, off to one side.
  out.push(prism(v3(-3180, 140, 0), 40, 50, 6, ROCK));
  return out;
}

export function h7EpilogueSilenceSource(): LevelSource {
  const w = wreck();
  return {
    id: 'h7_epilogue_silence',
    title: 'Silence',
    exposure: 'shelter',
    exposureArea: 'ice_open',
    // The sun is low and behind her: long cold shadows, a warm edge on the wreck.
    ambientLight: { color: [150, 170, 200], intensity: 0.05 },
    grade: { exposure: 1.2 },
    fog: { color: FOG.color, start: FOG.start, end: FOG.end, maxDensity: FOG.max },
    world: [...ground(), ...w.brushes],
    entities: [
      { classname: 'info_player_start', origin: H7S.start, angles: v3(0, H7S.yaw, 0) },
      lightEnvironment({
        color: [255, 190, 140],
        intensity: 0.7,
        yaw: 0,
        elevation: 7,
        sky: [170, 188, 214],
        skyIntensity: 1.4,
        skyAbove: H7S.world.max.z - 40,
      }),
      ambient('gust', 'wind.gust'),
      {
        classname: 'logic_timer',
        keys: { UseRandomTime: '1', LowerRandomBound: '14', UpperRandomBound: '28' },
        outputs: ['OnTimer gust,PlaySound,,0,-1'],
      },
      {
        classname: 'logic_auto',
        outputs: ['OnMapSpawn wake_dialogue,Start,,2,1', 'OnMapSpawn hint_walk,ShowHint,,12,1'],
      },
      dialogue('wake_dialogue', 'ch7.silence.wake'),
      hint('hint_walk', 'ch7.hint.walk', 'Walk west.', 8),
      volume('walk_zone', v3(H7S.walkLine - 20, -300, 0), v3(H7S.walkLine + 20, 300, 160), [
        'OnStartTouch walk_dialogue,Start,,0.3,1',
      ]),
      dialogue('walk_dialogue', 'ch7.silence.walk'),
      volume('end_zone', v3(H7S.endLine - 20, -300, 0), v3(H7S.endLine + 20, 300, 160), [
        `OnStartTouch ${CLOSING_START},Start,,0.5,1`,
      ]),
      ...closingChain('silence', v3(H7S.endLine, 0, 40)),
    ],
  };
}
