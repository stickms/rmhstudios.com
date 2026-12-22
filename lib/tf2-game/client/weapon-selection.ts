/**
 * Choosing a weapon with `hud_fastswitch 0`, TF2's default (SDK weapon_selection.cpp, tf_hud_weaponselection.cpp):
 * a slot key or the wheel opens the row of weapons and moves through it, the fire button takes the one that is
 * marked (and does not fire), and it closes by itself. After a change of class the row runs through once.
 */

import { TF_CLASS_ENGINEER, TF_CLASS_SPY } from '../core/constants';
import type { HudWeaponSelection, HudWeaponSlot } from './hud-state';

/** `SELECTION_TIMEOUT_THRESHOLD` + `SELECTION_FADEOUT_TIME`: only then does it close. */
export const SELECTION_SECONDS = 5.5;
/** `tf_weapon_select_demo_start_delay`, `tf_weapon_select_demo_time`. */
const DEMO_DELAY = 1;
const DEMO_SECONDS = 0.5;

/** The slot after the disguise kit is a Spy's watch, the one after the PDAs the Engineer's toolbox: neither is in the row. */
const HIDDEN: Readonly<Record<number, number>> = { [TF_CLASS_SPY]: 4, [TF_CLASS_ENGINEER]: 5 };

/** `VisibleInWeaponSelection`, in slot order. */
export const selectable = (slots: readonly HudWeaponSlot[], cls: number): HudWeaponSlot[] =>
  slots.filter((s) => s.slot < (HIDDEN[cls] ?? 6)).sort((a, b) => a.slot - b.slot);

export type SelectionPress = { slot: number } | { step: 1 | -1 };

export class WeaponSelection {
  private open = false;
  private selected = -1;
  private at = 0;
  private cls = -1;
  private demo: { at: number; index: number } | null = null;

  /** The row is up and waits for the fire button. */
  get isOpen(): boolean {
    return this.open;
  }

  /** A slot key (0-based) or a turn of the wheel. Returns the sound it makes. */
  press(p: SelectionPress, weapons: readonly HudWeaponSlot[], now: number): string | null {
    if (!weapons.length) return null;
    this.at = now;
    if ('slot' in p) {
      // CTFWeaponSelection passes over what cannot be used: GetNextActivePos asks CanBeSelectedInHUD.
      const w = weapons.find((x) => x.slot === p.slot && !x.empty);
      if (w) this.mark(w.slot);
    } else {
      const from = this.open ? this.selected : (weapons.find((x) => x.active)?.slot ?? -1);
      const next =
        p.step > 0 ? (weapons.find((x) => x.slot > from) ?? weapons[0]) : (weapons.findLast((x) => x.slot < from) ?? weapons[weapons.length - 1]);
      this.mark(next.slot);
    }
    return 'Player.WeaponSelectionMoveSlot';
  }

  private mark(slot: number): void {
    this.open = true;
    this.selected = slot;
    this.demo = null;
  }

  /** Fire: the 1-based slot to switch to (0 for one that cannot be used now), and its sound. */
  confirm(weapons: readonly HudWeaponSlot[]): { select: number; sound: string | null } {
    const w = weapons.find((x) => x.slot === this.selected);
    if (w?.empty) return { select: 0, sound: 'Player.DenyWeaponSelection' };
    this.close();
    return w ? { select: w.slot + 1, sound: 'Player.WeaponSelected' } : { select: 0, sound: null };
  }

  close(): void {
    this.open = false;
    this.selected = -1;
  }

  /** What to draw at `now`, or null. */
  update(alive: boolean, cls: number, weapons: readonly HudWeaponSlot[], now: number): HudWeaponSelection | null {
    if (cls !== this.cls) {
      if (this.cls !== -1 && cls > 0) this.demo = { at: now + DEMO_DELAY, index: 0 };
      this.cls = cls;
      this.close();
    }
    if (!alive || !weapons.length || (this.open && now - this.at > SELECTION_SECONDS)) this.close();
    if (this.demo && now >= this.demo.at) {
      const i = Math.floor((now - this.demo.at) / DEMO_SECONDS);
      if (i >= weapons.length) this.demo = null;
      else if (alive) return { selected: weapons[i].slot, weapons: [...weapons], demo: true };
    }
    return this.open ? { selected: this.selected, weapons: [...weapons], demo: false } : null;
  }
}
