/**
 * The menus of the PDAs, up for as long as one is in the hand (SDK tf_hud_menu_engy_build.cpp,
 * tf_hud_menu_engy_destroy.cpp, tf_hud_menu_spy_disguise.cpp): what the Engineer can build or tear down, and
 * the nine classes a Spy can pass for. Each choice is a panel file of its own, loaded into a slot of the menu.
 */

import type { SceneEmbed } from '@/lib/tf2-hud/scene/build';
import { OBJECT_INFO } from '../../data/buildings';
import type { HudBuildingKind, HudState } from '../hud-state';
import type { HudPda } from './elements';

const dir = (name: string) => `resource/ui/${name}.res`;
export const BUILD_FILE = dir('build_menu/hudmenuengybuild');
export const DESTROY_FILE = dir('destroy_menu/hudmenuengydestroy');
export const DISGUISE_MENU_FILE = dir('disguise_menu/hudmenuspydisguise');

const SLOTS: readonly { kind: HudBuildingKind; file: string; cost: number }[] = [
  { kind: 'sentry', file: 'sentry', cost: OBJECT_INFO.OBJ_SENTRYGUN.cost },
  { kind: 'dispenser', file: 'dispenser', cost: OBJECT_INFO.OBJ_DISPENSER.cost },
  { kind: 'entrance', file: 'tele_entrance', cost: OBJECT_INFO.OBJ_TELEPORTER.cost },
  { kind: 'exit', file: 'tele_exit', cost: OBJECT_INFO.OBJ_TELEPORTER.cost },
];
const CLASSES = ['scout', 'soldier', 'pyro', 'demoman', 'heavy', 'engineer', 'medic', 'sniper', 'spy'] as const;
const BUILD_STATES = ['active', 'already_built', 'cant_afford', 'unavailable'] as const;

/** Every file the menus read (fetched with the HUD, so the first one does not wait). */
export const PDA_FILES: readonly string[] = [
  BUILD_FILE,
  DESTROY_FILE,
  DISGUISE_MENU_FILE,
  ...SLOTS.flatMap((s) => BUILD_STATES.map((st) => dir(`build_menu/${s.file}_${st}`))),
  ...SLOTS.flatMap((s) => ['active', 'inactive'].map((st) => dir(`destroy_menu/${s.file}_${st}`))),
  ...CLASSES.flatMap((c) => ['red', 'blue'].map((t) => dir(`disguise_menu/${c}_${t}`))),
];

const FILE_OF: Readonly<Record<HudPda['kind'], string>> = { build: BUILD_FILE, destroy: DESTROY_FILE, disguise: DISGUISE_MENU_FILE };

/** The menu's file, when it is on screen. */
export const pdaFile = (state: HudState, pda: HudPda | null | undefined): string | null =>
  pda && state.local?.alive && !state.local.conditions.taunting ? FILE_OF[pda.kind] : null;

export function pdaBindings(state: HudState, pda: HudPda | null | undefined, keys: ReadonlyMap<string, string> | null | undefined) {
  const file = pdaFile(state, pda);
  const engineer = state.local?.engineer;
  const metal = engineer?.metal ?? 0;

  const buildState = (i: number): (typeof BUILD_STATES)[number] => {
    const s = SLOTS[i];
    if (!s) return 'unavailable';
    return engineer?.[s.kind].exists ? 'already_built' : metal < s.cost ? 'cant_afford' : 'active';
  };

  return {
    gate(f: string, n: string): boolean | undefined {
      if (f !== file || !pda) return undefined;
      if (n.startsWith('hudmenu')) return true;
      const slot = /^(active|already_built|cant_afford|unavailable|inactive)_item_(\d)$/.exec(n);
      if (slot) {
        const i = Number(slot[2]) - 1;
        if (pda.kind === 'build') return slot[1] === buildState(i);
        return slot[1] === (SLOTS[i] && engineer?.[SLOTS[i].kind].exists ? 'active' : 'inactive');
      }
      const cls = /^class_item_(red|blue)_\d$/.exec(n);
      if (cls) return cls[1] === (pda.team === 3 ? 'blue' : 'red');
      // The three-key menu's numbers (tf_simple_disguise_menu).
      if (/^number(bg|label)\d$/.test(n)) return false;
      return undefined;
    },
    embeds(f: string, n: string): readonly SceneEmbed[] | undefined {
      if (f !== file || !pda) return undefined;
      const slot = /^(active|already_built|cant_afford|unavailable|inactive)_item_(\d)$/.exec(n);
      if (slot) {
        const s = SLOTS[Number(slot[2]) - 1];
        // The destroy menu's "unavailable" is the training's; its files are the inactive ones.
        if (!s || (pda.kind === 'destroy' && slot[1] === 'unavailable')) return undefined;
        return [
          {
            file: dir(`${pda.kind}_menu/${s.file}_${slot[1]}`),
            vars: { metal: String(s.cost) },
            panels: { numberlabel: { labeltext: slot[2] } },
          },
        ];
      }
      const cls = /^class_item_(red|blue)_(\d)$/.exec(n);
      const name = cls && CLASSES[Number(cls[2]) - 1];
      return name ? [{ file: dir(`disguise_menu/${name}_${cls[1]}`) }] : undefined;
    },
    vars(f: string): ReadonlyMap<string, string> | undefined {
      if (f !== file) return undefined;
      const key = (action: string, none = '< not bound >') => keys?.get(action) ?? none;
      return new Map([
        ['lastinv', key('lastinv')],
        ['disguiseteam', key('disguiseteam', '-')],
        ['reload', key('reload', '< Reload >')],
      ]);
    },
  };
}
