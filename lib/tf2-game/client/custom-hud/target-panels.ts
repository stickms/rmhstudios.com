/**
 * The target IDs (SDK tf_hud_target_id.cpp): the one under the crosshair, the second one for whom a Medic
 * heals (or who heals the player), and the health icon over the head of the player looked at. All three read
 * `targetid.res` / `healthiconpanel.res`; the code sizes them to their text and picks what they show.
 */

import { HUD_LAYOUT_FILE } from '@/lib/tf2-hud/scene/build';
import { blockProps } from './block-props';
import { localize } from './menus';
import { fileProps } from './item-meter-panels';
import type { HealthReading } from './player-panels';
import type { HudBuildingKind, HudState, HudTarget } from '../hud-state';
import type { Props } from '@/lib/tf2-hud/kv/props';
import type { SceneSource } from './scene';

const ui = (name: string) => `resource/ui/${name}.res`;
/** `CMainTargetID`: whoever is under the crosshair. */
export const TARGET_FILE = ui('targetid');
/** `CSecondaryTargetID`, read from the same file (scene.ts `realFile`). */
export const TARGET2_FILE = ui('csecondarytargetid');
/** `CFloatingHealthIcon`. */
export const HEAD_FILE = ui('healthiconpanel');

const CLASS_TOKEN: Readonly<Record<number, readonly [string, string]>> = {
  1: ['TF_Class_Name_Scout', 'Scout'],
  2: ['TF_Class_Name_Sniper', 'Sniper'],
  3: ['TF_Class_Name_Soldier', 'Soldier'],
  4: ['TF_Class_Name_Demoman', 'Demoman'],
  5: ['TF_Class_Name_Medic', 'Medic'],
  6: ['TF_Class_Name_HWGuy', 'Heavy'],
  7: ['TF_Class_Name_Pyro', 'Pyro'],
  8: ['TF_Class_Name_Spy', 'Spy'],
  9: ['TF_Class_Name_Engineer', 'Engineer'],
};

const OBJECT_TOKEN: Readonly<Record<HudBuildingKind, readonly [string, string]>> = {
  sentry: ['TF_Object_Sentry', 'Sentry Gun'],
  dispenser: ['TF_Object_Dispenser', 'Dispenser'],
  entrance: ['TF_Object_Tele', 'Teleporter'],
  exit: ['TF_Object_Tele', 'Teleporter'],
};

/** The first line: the name, "Healing: " before a patient's, or what a building is and whose. */
export function targetName(target: HudTarget, strings: ReadonlyMap<string, string>): string {
  const o = target.object;
  if (o) {
    const [token, words] = OBJECT_TOKEN[o.kind];
    const what = localize(strings, token, words);
    if (o.kind === 'entrance' || o.kind === 'exit') {
      const mode =
        o.kind === 'entrance'
          ? localize(strings, 'TF_Teleporter_Mode_Entrance', 'Entrance')
          : localize(strings, 'TF_Teleporter_Mode_Exit', 'Exit');
      return localize(strings, 'TF_playerid_object_mode', '%s1 %s3 built by %s2', what, target.name, mode);
    }
    return localize(strings, 'TF_playerid_object', '%s1 built by %s2', what, target.name);
  }
  const before =
    target.heals === 'target'
      ? localize(strings, 'TF_playerid_healtarget', 'Healing: ')
      : target.heals === 'healer'
        ? localize(strings, 'TF_playerid_healer', 'Healer: ')
        : '';
  return localize(strings, 'TF_playerid_sameteam', '%s1%s2', before, target.name);
}

/** The data line (`GetTargetIDDataString`): a Medic's charge, a friendly Spy's disguise, a building's upgrade. */
export function targetData(target: HudTarget, strings: ReadonlyMap<string, string>): string {
  const o = target.object;
  if (o) {
    // A sentry's model shows its level, so its line does not.
    const level = o.kind !== 'sentry';
    if (o.level >= 3) return level ? localize(strings, 'TF_playerid_object_level', '( Level %s1 )', o.level) : '';
    const metal = `${o.upgradeMetal} / ${o.upgradeMetalRequired}`;
    return level
      ? localize(strings, 'TF_playerid_object_upgrading_level', '( Level %s1 ) Upgrade Progress: %s2', o.level, metal)
      : localize(strings, 'TF_playerid_object_upgrading', 'Upgrade Progress: %s1', metal);
  }
  if (target.uber !== null)
    return localize(strings, 'TF_playerid_mediccharge', 'ÜberCharge: %s1%', Math.round(target.uber * 100));
  const d = target.disguisedAs;
  const cls = d && CLASS_TOKEN[d.cls];
  if (!d || !cls) return '';
  return localize(
    strings,
    'TF_playerid_friendlyspy_disguise',
    'Disguised as %s1 %s2',
    d.enemy ? localize(strings, 'TF_enemy', 'enemy') : localize(strings, 'TF_friendly', 'friendly'),
    localize(strings, cls[0], cls[1]),
  );
}

export interface TargetSource {
  source: SceneSource;
  measure?: (text: string, font: string | undefined) => number;
  screen?: { w: number; h: number };
}

/** Without a canvas to measure on (tests): about half an em per letter at the target ID's size. */
const roughWidth = (text: string) => text.length * 5;

type Overrides = Readonly<Record<string, Readonly<Record<string, string>>>>;

/**
 * `CTargetID::PerformLayout`: the panel is as wide as the longer of its two lines (and the health cross, which
 * only a building has here: a player's floats over his head), and centred. `hudlayout.res` gives only the
 * height, so the frame stays and what is inside it is centred in it.
 */
function layoutOf(target: HudTarget, element: string, strings: ReadonlyMap<string, string>, src: TargetSource): Overrides {
  const { source, measure = roughWidth, screen } = src;
  const text = source.readText(TARGET_FILE) ?? '';
  const prop = (name: string) => blockProps(text, source, name);
  const layout = blockProps(source.readText(HUD_LAYOUT_FILE) ?? '', source, element);
  // XRES: units of the width, on a screen the panels measure by its height.
  const xres = screen ? (screen.w * 480) / (640 * screen.h) : 1;
  const name = targetName(target, strings);
  const data = targetData(target, strings);
  const healthW = target.object ? (prop('SpectatorGUIHealth')?.num('wide', 32) ?? 32) : 0;
  const lines = Math.max(
    measure(name, prop('TargetNameLabel')?.get('font')),
    data ? measure(data, prop('TargetDataLabel')?.get('font')) : 0,
  );
  const wide = Math.ceil(15 * xres + healthW + lines);
  const left = Math.round(((layout?.num('wide', 252) ?? 252) - wide) / 2);
  const tall = layout?.num('tall', 35) ?? 35;
  const labelX = String(left + Math.round(8 * xres) + healthW);
  const team = target.team === 3 ? 'blu' : 'red';
  const bg = prop('TargetIDBG');
  // CTFImagePanel::SetBGTeam: the target's team picks the picture, not the player's.
  const image = bg?.get(target.team === 3 ? 'teambg_3' : 'teambg_2') ?? `../hud/color_panel_${team}`;
  return {
    targetidbg: {
      xpos: String(left),
      wide: String(wide),
      tall: String(tall),
      image,
      teambg_2: image,
      teambg_3: image,
      // tf_hud_target_id_alpha.
      alpha: '100',
    },
    spectatorguihealth: { xpos: String(left + (prop('SpectatorGUIHealth')?.num('xpos', 3) ?? 3)), visible: '1' },
    targetnamelabel: { xpos: labelX, labeltext: name },
    targetdatalabel: { xpos: labelX, labeltext: data },
  };
}

export function targetBindings(state: HudState, strings: ReadonlyMap<string, string>, src: TargetSource | undefined) {
  const main = state.target ?? null;
  const second = state.target2 ?? null;
  const of = (file: string): HudTarget | null | undefined =>
    file === TARGET_FILE || file === HEAD_FILE ? main : file === TARGET2_FILE ? second : undefined;
  const boxes: Record<string, Overrides | null> = {};
  const box = (file: string): Overrides | null => {
    if (!(file in boxes)) {
      const t = of(file);
      boxes[file] = t && src ? layoutOf(t, file === TARGET_FILE ? 'CMainTargetID' : 'CSecondaryTargetID', strings, src) : null;
    }
    return boxes[file];
  };
  return {
    /** The files up now. */
    files: [...(second ? [TARGET2_FILE] : []), ...(main ? [TARGET_FILE] : []), ...(main?.head ? [HEAD_FILE] : [])],
    /** Whose health a health panel in one of these files shows. */
    health(host: string): { h: HealthReading; block: Props | undefined } | undefined {
      const t = of(host);
      if (!t) return undefined;
      return {
        h: {
          health: t.health,
          maxHealth: t.maxHealth,
          maxBuffed: t.maxBuffed ?? Math.floor((t.maxHealth * 1.5) / 5) * 5,
          building: !!t.object,
        },
        block: src && fileProps(src.source, host === HEAD_FILE ? HEAD_FILE : TARGET_FILE, 'SpectatorGUIHealth'),
      };
    },
    gate(file: string, n: string): boolean | undefined {
      const t = of(file);
      if (t === undefined) return undefined;
      if (file === HEAD_FILE) return n === 'healthicon' || n === 'spectatorguihealth' ? !!t?.head : undefined;
      // The element itself, then its parts: no avatar, ammo, streak or move prompt.
      if (n.startsWith('targetidbg_spec')) return false;
      if (n === 'ammoicon' || n === 'killstreakicon' || n === 'moveablesubpanel' || n === 'avatarimage') return false;
      if (n === 'spectatorguihealth') return !!t?.object;
      if (n === 'cmaintargetid' || n === 'csecondarytargetid' || n.startsWith('target')) return !!t;
      return undefined;
    },
    overrides(file: string, n: string): Readonly<Record<string, string>> | undefined {
      if (file === HEAD_FILE) {
        const head = main?.head;
        if (n !== 'healthicon' || !head || !src) return undefined;
        const { w, h } = src.screen ?? { w: 853, h: 480 };
        const p = fileProps(src.source, HEAD_FILE, 'HealthIcon');
        const [wide, tall] = [p?.num('wide', 32) ?? 32, p?.num('tall', 32) ?? 32];
        // Whole pixels: a panel's place is one, and a still target keeps the canvas still.
        const at = (v: number) => String((Math.trunc(v) * 480) / h);
        return { xpos: at(head.x * w - (wide * h) / 960), ypos: at(head.y * h - (tall * h) / 480) };
      }
      return box(file)?.[n];
    },
  };
}
