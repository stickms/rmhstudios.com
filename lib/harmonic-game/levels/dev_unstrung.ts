/**
 * dev_unstrung — the Unstrung's test corridor (plan H2.3): a 1971-style ship corridor 1500 x 320,
 * the player starting in the PAST at the west end facing east, with the Tuner and a pulse pistol
 * on the floor beside them. East of the start: a layered bulkhead (a 1971 hatch wall that exists
 * only in the past, a 2030 plate that exists only in the present), then a drifter (x 600), a
 * stutter (x 1000) and a chorus of three (x 1300), plus a steady (never flickering) drifter and
 * chorus at x 560 for the Tuner and the cameras. Everything starts in the past layer, so the
 * player meets them in their own layer and sees them flicker out and back.
 *
 *   y ↑
 *  320 ┌───────────────────────────────────────────────────┐
 *      │ P→ tuner     ▒ past/present     D        S      C  │
 *    0 └───────────────────────────────────────────────────┘ x → 1500
 *
 * Source units (inches), Z up. Pure data: no DOM.
 */
import { box, room, v3, type EntitySource, type LevelSource } from '../compiler';

const OLD = 'harmonic/paint_white_1971';
const NEW = 'harmonic/paint_white_2030';
const STEEL = 'harmonic/steel_plate';
const CONCRETE = 'harmonic/concrete';

export const DEV_UNSTRUNG = {
  size: { x: 1500, y: 320, z: 160 },
  start: v3(96, 160, 1),
  drifterAt: v3(600, 160, 0),
  stutterAt: v3(1000, 160, 0),
  chorusAt: v3(1300, 160, 0),
};

const NODE_XS = [160, 320, 480, 640, 800, 960, 1120, 1280, 1420];
const NODE_YS = [80, 160, 240];

function unstrung(
  classname: string,
  name: string,
  at: ReturnType<typeof v3>,
  extra: Record<string, string> = {},
): EntitySource {
  return {
    classname,
    origin: at,
    angles: v3(0, 180, 0),
    layer: 'past',
    keys: { targetname: name, ...extra },
  };
}

export function devUnstrungSource(): LevelSource {
  const nodes: EntitySource[] = [];
  for (const x of NODE_XS)
    for (const y of NODE_YS) nodes.push({ classname: 'info_node', origin: v3(x, y, 0) });
  const { size } = DEV_UNSTRUNG;
  return {
    id: 'dev_unstrung',
    title: 'Dev unstrung',
    startLayer: 'past',
    world: [
      ...room({
        min: v3(0, 0, 0),
        max: v3(size.x, size.y, size.z),
        material: OLD,
        floorMaterial: CONCRETE,
        ceilingMaterial: NEW,
      }),
      // Layered bulkhead pair with a doorway each: the past hatch wall and the 2030 plate.
      box(v3(380, 0, 0), v3(396, 110, size.z), STEEL, { layer: 'past' }),
      box(v3(380, 210, 0), v3(396, 320, size.z), STEEL, { layer: 'past' }),
      box(v3(420, 0, 0), v3(436, 110, size.z), NEW, { layer: 'present' }),
      box(v3(420, 210, 0), v3(436, 320, size.z), NEW, { layer: 'present' }),
      // A low 1971 locker row along the north wall for the eye.
      box(v3(700, 296, 0), v3(900, 320, 72), STEEL),
    ],
    entities: [
      { classname: 'info_player_start', origin: DEV_UNSTRUNG.start, angles: v3(0, 0, 0) },
      { classname: 'harmonic_weapon_tuner', origin: v3(150, 120, 0) },
      { classname: 'harmonic_weapon_pulse', origin: v3(150, 200, 0) },
      { classname: 'harmonic_ammo_pulse', origin: v3(200, 200, 0) },
      { classname: 'harmonic_ammo_pulse', origin: v3(200, 120, 0) },
      ...nodes,
      unstrung('npc_unstrung_drifter', 'drifter', DEV_UNSTRUNG.drifterAt, { startasleep: '1' }),
      unstrung('npc_unstrung_stutter', 'stutter', DEV_UNSTRUNG.stutterAt, { startasleep: '1' }),
      unstrung('npc_unstrung_chorus', 'chorus', DEV_UNSTRUNG.chorusAt, {
        startasleep: '1',
        count: '3',
      }),
      // Steady ones never flicker: a fixed pair for the Tuner and the cameras.
      unstrung('npc_unstrung_drifter', 'drifter_steady', v3(560, 80, 0), {
        startasleep: '1',
        steady: '1',
      }),
      unstrung('npc_unstrung_chorus', 'chorus_steady', v3(560, 240, 0), {
        startasleep: '1',
        steady: '1',
        count: '3',
      }),
    ],
  };
}
