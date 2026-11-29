/**
 * dev_touch — the phone / touch test room (plan H5.3). One small hall with all four weapons and both
 * ammo types on the floor in a row, so a touch check can fill the 4-slot picker (`setpos` over each
 * pickup), switch between prybar, pulse, coil and Tuner, and look at the button set of each.
 *
 *   y ↑
 *  384 ┌──────────────────────────────────┐
 *      │  ammo_pulse ammo_coil            │
 *  192 │ P→  prybar  pulse  coil  tuner   │
 *    0 └──────────────────────────────────┘ x → 512
 *
 * Source units (inches), Z up. Pure data: no DOM.
 */
import { room, v3, type EntitySource, type LevelSource } from '../compiler';

const CONCRETE = 'harmonic/concrete';
const WHITE_OLD = 'harmonic/paint_white_1971';

/** Where each pickup lies (x, y), shared with the touch check script. */
export const DEV_TOUCH = {
  start: v3(48, 192, 1),
  prybar: [140, 192],
  pulse: [220, 192],
  coil: [300, 192],
  tuner: [380, 192],
} as const;

function pickup(classname: string, x: number, y: number): EntitySource {
  return { classname, origin: v3(x, y, 0) };
}

export function devTouchSource(): LevelSource {
  return {
    id: 'dev_touch',
    title: 'Dev touch',
    world: [
      ...room({
        min: v3(0, 0, 0),
        max: v3(512, 384, 192),
        material: WHITE_OLD,
        floorMaterial: CONCRETE,
      }),
    ],
    entities: [
      { classname: 'info_player_start', origin: DEV_TOUCH.start, angles: v3(0, 0, 0) },
      pickup('harmonic_weapon_prybar', ...DEV_TOUCH.prybar),
      pickup('harmonic_weapon_pulse', ...DEV_TOUCH.pulse),
      pickup('harmonic_weapon_coil', ...DEV_TOUCH.coil),
      pickup('harmonic_weapon_tuner', ...DEV_TOUCH.tuner),
      pickup('harmonic_ammo_pulse', 220, 100),
      pickup('harmonic_ammo_coil', 300, 100),
    ],
  };
}
