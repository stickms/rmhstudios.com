/**
 * Harmonic's touch layout: which on-screen buttons exist for the weapon in hand, what each is called
 * and where it sits. Pure data (no React, no DOM): `HarmonicGameUi` turns it into the shared
 * `TouchOverlay`'s button list (components/tf2-game/touch/TouchOverlay.tsx, its `buttons` prop).
 *
 * The weapon rules mirror sim/weapons.ts: the coil's secondary is aim; the Tuner's primary shifts and
 * its secondary listens (and it neither fires nor reloads); the prybar and pulse have no secondary;
 * the prybar has no reload. With nothing drawn only jump, crouch and use remain.
 *
 * Offsets are px at touch scale 1 from the bottom-right: the thumb cluster reaches
 * `TOUCH_CLUSTER_HEIGHT` up and `TOUCH_CLUSTER_WIDTH` in from the right edge.
 */
import type { HeldAction, ImpulseAction } from '@/lib/tf2-game/client/input/actions';
import { WEAPONS, WEAPON_IDS, type WeaponId } from '../sim/weapon-table';

export type TouchLabel =
  'fire' | 'shift' | 'aim' | 'listen' | 'reload' | 'jump' | 'crouch' | 'use' | 'next' | 'prev';

export interface HarmonicTouchButton {
  id: string;
  /** Names the button (aria label, and the text when `textLabel`); the UI maps it to a translated string. */
  label: TouchLabel;
  /** Shown as text on the button instead of an icon (the Tuner's "Shift"). */
  textLabel?: boolean;
  hold?: HeldAction;
  impulse?: ImpulseAction;
  /** Drags on it also turn the view. */
  look?: boolean;
  right: number;
  bottom: number;
  size: number;
}

/** The thumb cluster's extent (px at scale 1): subtitles and hints ride above `HEIGHT`. */
export const TOUCH_CLUSTER_HEIGHT = 216;
export const TOUCH_CLUSTER_WIDTH = 296;

/** The weapon in a 1-based slot, or null. */
export function weaponInSlot(slot: number): WeaponId | null {
  return WEAPON_IDS.find((id) => WEAPONS[id].slot === slot) ?? null;
}

/** What the buttons of a weapon do: whether it has each control, and what the fire button says. */
export function weaponControls(id: WeaponId | null): {
  fire: 'fire' | 'shift' | null;
  secondary: 'aim' | 'listen' | null;
  reload: boolean;
} {
  switch (id) {
    case 'tuner':
      return { fire: 'shift', secondary: 'listen', reload: false };
    case 'coil':
      return { fire: 'fire', secondary: 'aim', reload: true };
    case 'pulse':
      return { fire: 'fire', secondary: null, reload: true };
    case 'prybar':
      return { fire: 'fire', secondary: null, reload: false };
    default:
      return { fire: null, secondary: null, reload: false };
  }
}

/** The buttons of the thumb cluster for the active slot (0 = nothing drawn). */
export function touchButtons(
  activeSlot: number,
  ownedSlots: readonly number[],
): HarmonicTouchButton[] {
  const c = weaponControls(weaponInSlot(activeSlot));
  const out: HarmonicTouchButton[] = [];
  if (c.fire) {
    out.push({
      id: 'fire',
      label: c.fire,
      textLabel: c.fire === 'shift',
      hold: 'attack',
      look: true,
      right: 24,
      bottom: 110,
      size: 76,
    });
  }
  if (c.secondary) {
    out.push({
      id: 'secondary',
      label: c.secondary,
      hold: 'attack2',
      right: 112,
      bottom: 150,
      size: 58,
    });
  }
  if (c.reload)
    out.push({ id: 'reload', label: 'reload', hold: 'reload', right: 184, bottom: 36, size: 48 });
  out.push(
    { id: 'jump', label: 'jump', hold: 'jump', right: 24, bottom: 28, size: 66 },
    { id: 'duck', label: 'crouch', hold: 'duck', right: 104, bottom: 28, size: 58 },
    { id: 'use', label: 'use', hold: 'use', right: 184, bottom: 98, size: 50 },
  );
  if (ownedSlots.length > 1) {
    out.push(
      { id: 'next', label: 'next', impulse: 'invnext', right: 184, bottom: 160, size: 46 },
      { id: 'prev', label: 'prev', impulse: 'invprev', right: 240, bottom: 130, size: 46 },
    );
  }
  return out;
}

/** The picker's entries: every owned slot (0-based `slot`, as the shared overlay expects) and its weapon. */
export function touchSlots(ownedSlots: readonly number[]): { slot: number; id: WeaponId }[] {
  const out: { slot: number; id: WeaponId }[] = [];
  for (const s of ownedSlots) {
    const id = weaponInSlot(s);
    if (id) out.push({ slot: s - 1, id });
  }
  return out;
}
