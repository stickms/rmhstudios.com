/**
 * dev_tuner — the Tuner's puzzle room (plan H2.5). A hall 1024 x 384 that the player crosses west
 * to east, starting in the PAST (1971) with a Tuner on the floor in front of them:
 *
 *   1. DOOR   x 320..336  a 1971 door that exists only in the past (`harmonic_tunable`, layer past).
 *                         Shift it into the present and it is gone for the player.
 *   2. BRIDGE x 400..560  a 128-deep pit crossed by a 2030 crate that exists only in the present
 *                         (`harmonic_tunable`, layer present). Shift it into the past to walk it.
 *   3. HATCH  x 800..816  a gate hatch (a plain `func_brush` with `tunable 1`, layer past) blocking
 *                         the last doorway. Shift it away.
 *
 *   y ↑          N
 *  384 ┌────────┬──────────┬──────────┬──────────┐
 *      │ start  │ door     │ pit      │ hatch    │  x →  1024; goal beyond x 880
 *    0 └────────┴──────────┴──────────┴──────────┘
 *
 * A button on the west wall toggles the player's layer (so the ghost can be photographed from the
 * present). Source units (inches), Z up. Pure data: no DOM.
 */
import { box, room, v3, type BrushSource, type EntitySource, type LevelSource } from '../compiler';

const CONCRETE = 'harmonic/concrete';
const STEEL = 'harmonic/steel_plate';
const OLD = 'harmonic/paint_white_1971';
const NEW = 'harmonic/paint_white_2030';
const CRATE = 'harmonic/hazard_stripe';
const HAZARD = 'harmonic/hazard_stripe';

export const DEV_TUNER = {
  doorX: [320, 336] as const,
  bridgeX: [400, 560] as const,
  hatchX: [800, 816] as const,
  /** Doorway y range shared by the door and the hatch gate. */
  gapY: [160, 224] as const,
  pitFloor: -128,
  /** The player reaches the goal past this x. */
  goalX: 880,
  start: v3(96, 192, 1),
  tunerAt: v3(150, 192, 0),
};

const { doorX, bridgeX, hatchX, gapY, pitFloor } = DEV_TUNER;

function world(): BrushSource[] {
  const out: BrushSource[] = [];
  out.push(
    ...room({
      min: v3(0, 0, pitFloor),
      max: v3(1024, 384, 160),
      material: OLD,
      floorMaterial: STEEL,
      ceilingMaterial: NEW,
    }),
  );
  // Walking floor at z=0, with the pit between the bridge's ends.
  out.push(
    box(v3(0, 0, pitFloor), v3(bridgeX[0], 384, 0), CONCRETE),
    box(v3(bridgeX[1], 0, pitFloor), v3(1024, 384, 0), CONCRETE),
  );
  // Dividers with a doorway each (above the doorway stays closed).
  for (const [x0, x1] of [doorX, hatchX]) {
    out.push(
      box(v3(x0, 0, 0), v3(x1, gapY[0], 160), OLD),
      box(v3(x0, gapY[1], 0), v3(x1, 384, 160), OLD),
      box(v3(x0, gapY[0], 112), v3(x1, gapY[1], 160), OLD),
    );
  }
  return out;
}

function entities(): EntitySource[] {
  return [
    { classname: 'info_player_start', origin: DEV_TUNER.start, angles: v3(0, 0, 0) },
    { classname: 'harmonic_weapon_tuner', origin: DEV_TUNER.tunerAt },
    {
      // A present-only dummy for the pull API (an NPC stand-in in the player's other layer).
      classname: 'harmonic_target',
      origin: v3(240, 60, 0),
      keys: { targetname: 'dummy' },
      layer: 'present',
    },
    {
      classname: 'harmonic_tunable',
      keys: { targetname: 'door' },
      layer: 'past',
      brushes: [box(v3(doorX[0], gapY[0], 0), v3(doorX[1], gapY[1], 112), STEEL)],
    },
    {
      classname: 'harmonic_tunable',
      keys: { targetname: 'bridge' },
      layer: 'present',
      brushes: [box(v3(bridgeX[0], 112, -16), v3(bridgeX[1], 272, 0), CRATE)],
    },
    {
      classname: 'func_brush',
      keys: { targetname: 'hatch', tunable: '1' },
      layer: 'past',
      brushes: [box(v3(hatchX[0], gapY[0], 0), v3(hatchX[1], gapY[1], 96), STEEL)],
    },
    {
      // A wall button beside the start: toggles the player's layer.
      classname: 'func_button',
      keys: {
        targetname: 'phase_button',
        movedir: '0 180 0',
        speed: '40',
        wait: '1',
        spawnflags: '1024',
      },
      brushes: [box(v3(0, 176, 40), v3(6, 192, 56), HAZARD)],
      outputs: ['OnPressed harmonic_phase,Toggle,,0,-1'],
    },
  ];
}

export function devTunerSource(): LevelSource {
  return {
    id: 'dev_tuner',
    title: 'Dev tuner',
    startLayer: 'past',
    world: world(),
    entities: entities(),
  };
}
