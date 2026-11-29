/**
 * dev_enemies — the enemy test arena (plan H2.2). The player starts at the west end (x 96) facing
 * east with weapons and ammo on the floor beside them. Two low cover walls (x 560 and x 880) each
 * leave a gap on the centre line; a squad of three troopers and a shield-bearer holds the east
 * half; a sniper sits on a raised perch at the far east. `info_node`s form a lattice (the cover
 * nodes are the ones east of each wall segment).
 *
 *   y ↑
 *  768 ┌──────────────────────────────────────────────────────┐
 *      │ P→  coil      ║ wall1      ║ wall2    T(1000,560)    │
 *  384 │     pulse   ──╫── gap ─────╫── gap  S(800) T(1040,384)│  perch (sniper, z 96)
 *      │                ║            ║         T(1000,208)     │
 *    0 └──────────────────────────────────────────────────────┘ x → 1600
 *
 * Source units (inches), Z up. Pure data: no DOM.
 */
import { box, room, v3, type EntitySource, type LevelSource } from '../compiler';

const CONCRETE = 'harmonic/concrete';
const WHITE_OLD = 'harmonic/paint_white_1971';
const STEEL = 'harmonic/steel_plate';

const COVER_HEIGHT = 96;
const NODE_XS = [200, 400, 500, 650, 760, 960, 1100, 1300];
const NODE_YS = [80, 240, 384, 528, 688];

function pickup(classname: string, x: number, y: number): EntitySource {
  return { classname, origin: v3(x, y, 0) };
}

function npc(
  classname: string,
  name: string,
  x: number,
  y: number,
  z = 0,
  yaw = 180,
  squad = 'alpha',
): EntitySource {
  return {
    classname,
    origin: v3(x, y, z),
    angles: v3(0, yaw, 0),
    keys: { targetname: name, squad },
  };
}

export function devEnemiesSource(): LevelSource {
  const nodes: EntitySource[] = [];
  for (const x of NODE_XS)
    for (const y of NODE_YS) nodes.push({ classname: 'info_node', origin: v3(x, y, 0) });
  return {
    id: 'dev_enemies',
    title: 'Dev enemies',
    world: [
      ...room({
        min: v3(0, 0, 0),
        max: v3(1600, 768, 256),
        material: WHITE_OLD,
        floorMaterial: CONCRETE,
      }),
      // Cover walls: two segments each, a gap on the centre line.
      box(v3(560, 160, 0), v3(592, 352, COVER_HEIGHT), STEEL),
      box(v3(560, 416, 0), v3(592, 608, COVER_HEIGHT), STEEL),
      box(v3(880, 120, 0), v3(912, 300, COVER_HEIGHT), STEEL),
      box(v3(880, 468, 0), v3(912, 648, COVER_HEIGHT), STEEL),
      // The sniper's perch.
      box(v3(1400, 320, 0), v3(1560, 448, 96), STEEL),
    ],
    entities: [
      { classname: 'info_player_start', origin: v3(96, 384, 1), angles: v3(0, 0, 0) },
      pickup('harmonic_weapon_coil', 150, 300),
      pickup('harmonic_weapon_pulse', 150, 468),
      pickup('harmonic_ammo_coil', 150, 200),
      pickup('harmonic_ammo_coil', 150, 568),
      pickup('harmonic_ammo_pulse', 220, 468),
      ...nodes,
      npc('npc_meridian_trooper', 'trooper_a', 1000, 560),
      npc('npc_meridian_trooper', 'trooper_b', 1040, 384),
      npc('npc_meridian_trooper', 'trooper_c', 1000, 208),
      npc('npc_meridian_shield', 'shield_a', 800, 384),
      npc('npc_meridian_sniper', 'sniper_a', 1500, 384, 97, 180, 'perch'),
    ],
  };
}
