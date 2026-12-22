/**
 * The class on the class menu (`CTFClassMenu::LoadItems`): the body in the menu's team, everything its
 * loadout wears, and the one weapon the menu has it hold. The loadout is the one the match gives it: this
 * device's draft for the class, or stock.
 */

import type { Catalog, LoadoutEntry, LoadoutSlots, TfClass } from '../../../tf2-loadout/catalog-types';
import { bodygroupsOf, merge } from '../../../tf2-loadout/bodygroups';
import { hasDraft, loadDraft } from '../../../tf2-loadout/local-drafts';
import { stanceClipFor } from '../../../tf2-loadout/use-anims';
import { stockLoadout, withSupportedOptions } from '../../../tf2-loadout/rules';
import type { PanelPlayer } from '../../render/panels/panel-stage';
import { GAME_COSMETIC_KEYS } from '../../sim/items/loadout';

/** `g_iLegacyClassSelectWeaponSlots`: the primary, but for these. */
const HELD: Partial<Record<TfClass, HeldSlot>> = { medic: 'secondary', engineer: 'melee', spy: 'melee' };

/** `class_select.vcd`'s sequence, which ends in the pose the class keeps (the body's own clip). */
const introOf = (cls: TfClass): string => (cls === 'soldier' ? 'selectionmenu_anim0l' : 'selectionmenu_anim01');

export const RANDOM_CLASS_MODEL = 'models/class_menu/random_class_icon.mdl';

export function classPlayer(cls: TfClass, team: number, catalog: Catalog | null): PanelPlayer {
  const slots: LoadoutSlots = !catalog
    ? {}
    : hasDraft(cls)
      ? withSupportedOptions(catalog, loadDraft(cls))
      : stockLoadout(catalog, cls);
  const { stance: _, ...player } = dressed(cls, team, catalog, slots, HELD[cls] ?? 'primary');
  return { ...player, intro: introOf(cls) };
}

/** The class on its loadout page (`CClassLoadoutPanel::UpdateModelPanels`), holding what is in `held`. */
export function loadoutPlayer(cls: TfClass, team: number, catalog: Catalog, slots: LoadoutSlots, held: HeldSlot): PanelPlayer {
  const { stance, ...player } = dressed(cls, team, catalog, slots, held);
  return { ...player, pose: stance ? stanceClipFor([`stand_${stance}`], cls, stance) : null };
}

type HeldSlot = 'primary' | 'secondary' | 'melee';

function dressed(cls: TfClass, team: number, catalog: Catalog | null, slots: LoadoutSlots, held: HeldSlot) {
  const worn = GAME_COSMETIC_KEYS.map((k) => slots[k]).filter((e): e is LoadoutEntry => !!e);
  const key = ([held, 'primary', 'secondary', 'melee'] as const).find((k) => slots[k]);
  const weapon = key && slots[key];
  const itemOf = (e: LoadoutEntry) => catalog?.items.find((i) => i.id === e.item);
  return {
    cls,
    team,
    items: weapon ? [...worn, weapon] : worn,
    bodygroups: merge(worn.map((e) => bodygroupsOf(itemOf(e), e.style))),
    stance: weapon ? (itemOf(weapon)?.as ?? key) : undefined,
  };
}
