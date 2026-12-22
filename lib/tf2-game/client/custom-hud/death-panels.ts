/**
 * What the game's code sets on the freeze cam's panel (`CTFFreezePanel::FireGameEvent`, "show_freezepanel")
 * and on the spectator's bars (`CTFSpectatorGUI::UpdateReinforcements`, `UpdateKeyLabels`).
 */

import { pickFont } from '@/lib/tf2-hud/scheme/scheme';
import type { HudFreezeCam, HudState } from '../hud-state';
import type { BindingsSource } from './bindings';
import { blockProps } from './block-props';
import { localize, mapDisplayName } from './menus';

type Keys = Readonly<Record<string, string>>;
type Strings = ReadonlyMap<string, string>;

/** `CTFSpectatorGUI`: a new tip every ten seconds. */
export const TIP_TIME = 10;
/** How far up the freeze panel goes when a round has been won. */
const WON_RAISE = 50;

/** `UTIL_ReplaceKeyBindings`: `%changeclass%` becomes the key bound to it. */
export function withKeys(text: string, keys: Strings | null | undefined): string {
  return text.replace(
    /%([+\w ]+)%/g,
    (_, action: string) => keys?.get(action.replace(/^\+/, '').toLowerCase()) ?? '< not bound >',
  );
}

/** `pos` ("93", "c-52", "r270") moved by `by` units down or right. */
function moved(pos: string | undefined, by: number): string {
  const m = /^\s*([rc]?)(-?\d+(?:\.\d+)?)\s*$/i.exec(pos ?? '');
  if (!m) return pos ?? '0';
  return `${m[1]}${Number(m[2]) + (m[1].toLowerCase() === 'r' ? -by : by)}`;
}

/** The line over the killer's name. */
export function freezeText(fc: HudFreezeCam, strings: Strings): string {
  const late = fc.killerDead ? '_Dead' : '';
  if (fc.kind === 'object')
    return localize(
      strings,
      `FreezePanel_KillerObject${late}`,
      late ? 'You were killed by the %objectkiller% of the late' : 'You were killed by the %objectkiller% of',
    ).replace('%objectkiller%', localize(strings, 'TF_Object_Sentry', 'Sentry Gun'));
  return fc.nemesis
    ? localize(
        strings,
        `FreezePanel_Nemesis${late}`,
        late ? 'You were killed again by the late' : 'You were killed again by',
      )
    : localize(strings, `FreezePanel_Killer${late}`, late ? 'You were killed by the late' : 'You were killed by');
}

/** What the nemesis panel says, or null when it stays away. */
export function nemesisText(fc: HudFreezeCam, strings: Strings): string | null {
  if (fc.dominated) return fc.nemesis === false ? null : localize(strings, 'TF_NewNemesis', 'New Nemesis!');
  if (fc.revenge) return localize(strings, 'TF_GotRevenge', 'Revenge!');
  return fc.nemesis ? localize(strings, 'TF_FreezeNemesis', 'Nemesis') : null;
}

/** When the player comes back, in the game's words; null while nothing is said (`UpdateReinforcements`). */
export function respawnText(state: HudState, strings: Strings): string | null {
  const local = state.local;
  const m = state.match;
  if (!local || local.alive || local.team < 2) return null;
  if (m.roundState === 'stalemate')
    return m.mode === 'arena'
      ? localize(strings, 'TF_Arena_NoRespawning', 'No respawning in Arena Mode')
      : localize(strings, 'game_respawntime_stalemate', 'No respawning in Sudden Death');
  if (m.roundState === 'team_win')
    return localize(strings, 'game_respawntime_next_round', 'Respawn in: Wait for next round');
  if (local.respawnIn === null) return null;
  const wait = Math.trunc(local.respawnIn);
  if (wait <= 0) return localize(strings, 'game_respawntime_now', 'Prepare to respawn');
  return wait === 1
    ? localize(strings, 'game_respawntime_in_sec', 'Respawn in: 1 second')
    : localize(strings, 'game_respawntime_in_secs', 'Respawn in: %s1 seconds', wait);
}

/** `CTFTips::GetNextClassTip`: the class's tips in turn; before a class, every class's. */
export function classTip(state: HudState, strings: Strings, keys: Strings | null | undefined): string {
  const turn = Math.floor(state.now / TIP_TIME);
  const own = state.local?.desiredCls || state.local?.cls || 0;
  const cls = own || 1 + (turn % 9);
  const count = Number(strings.get(`tip_${cls}_count`)) || 0;
  if (!count) return '';
  return localize(
    strings,
    'Tip_Fmt',
    'Tip: %s1',
    withKeys(strings.get(`tip_${cls}_${1 + (turn % count)}`) ?? '', keys),
  );
}

export interface DeathBindings {
  gate(file: string, name: string): boolean | undefined;
  overrides(file: string, name: string): Keys | undefined;
}

export function deathBindings(state: HudState, strings: Strings, src?: BindingsSource): DeathBindings {
  const fc = state.freezecam;
  const local = state.local;
  const keys = src?.keys;
  const block = (file: string, name: string) => src && blockProps(src.source.readText(file) ?? '', src.source, name);

  /** `ShowNemesisPanel`: the panel grows to its words, its right side staying where it is. */
  const nemesis = (file: string, name: string, text: string): Keys | undefined => {
    const label = block(file, 'NemesisLabel');
    if (!src?.measure || !label) return name === 'nemesislabel' ? { labeltext: text } : undefined;
    const font = pickFont(src.source.scheme, label.get('font'), 480);
    const dx = Math.ceil(src.measure(text, label.get('font'))) - label.num('wide', 0);
    const dy = font ? Math.ceil(font.px) - label.num('tall', 0) : 0;
    const own = block(file, name);
    const at = (dir: 'xpos' | 'ypos', by: number) => moved(own?.get(dir) ?? '0', by);
    const grown = { wide: String((own?.num('wide', 0) ?? 0) + dx), tall: String((own?.num('tall', 0) ?? 0) + dy) };
    if (name === 'nemesissubpanel') return { ypos: at('ypos', -dy), tall: grown.tall };
    if (name === 'nemesisicon') return { xpos: at('xpos', -dx), ypos: at('ypos', -dy) };
    if (name === 'nemesispanelbg') return { xpos: at('xpos', -dx), ypos: at('ypos', -dy), ...grown };
    if (name === 'nemesislabel') return { labeltext: text, xpos: at('xpos', -dx), ypos: at('ypos', -dy), ...grown };
    return undefined;
  };

  return {
    gate(file, n) {
      if (file.endsWith('/freezepanel_basic.res')) {
        if (n === 'nemesissubpanel') return !!fc && nemesisText(fc, strings) !== null;
        // No key takes a screenshot here (the game hides it unbound), and no player has a Steam avatar.
        if (n === 'screenshotpanel' || n === 'itempanel' || n === 'avatarimage') return false;
        if (n === 'freezepanelhealth') return !!fc;
      }
      if (file.endsWith('/spectator.res')) {
        if (n === 'buybacklabel' || n === 'itempanel') return false;
        if (n === 'reinforcementslabel') return respawnText(state, strings) !== null;
        // `mp_forcecamera 1`, the default: only spectators change the camera's mode.
        if (n.startsWith('switchcammode') && (local?.team ?? 0) >= 2) return false;
        // Without a keyboard the hints name no keys, as on a Steam Controller.
        if (!keys && /^(switchcammode|cycletarget(fwd|rev))keylabel$/.test(n)) return false;
      }
      return undefined;
    },
    overrides(file, n) {
      if (file.endsWith('/freezepanel_basic.res') && fc) {
        if (n === 'freezepanelbg')
          return { image: fc.killerTeam === 3 ? '../hud/color_panel_blu' : '../hud/color_panel_red' };
        if (n === 'freezelabel') return { labeltext: freezeText(fc, strings) };
        if (n === 'freezelabelkiller') {
          const x = block(file, 'AvatarImage')?.get('xpos');
          return x === undefined ? undefined : { xpos: x };
        }
        if (n === 'freezepanelbase' && fc.raised)
          return { ypos: moved(block(file, 'FreezePanelBase')?.get('ypos'), -WON_RAISE) };
        if (n.startsWith('nemesis')) {
          const text = nemesisText(fc, strings);
          return text === null ? undefined : nemesis(file, n, text);
        }
      }
      if (file.endsWith('/spectator.res')) {
        const said = (token: string, fallback: string) => ({
          labeltext: withKeys(localize(strings, token, fallback), keys),
        });
        if (n === 'reinforcementslabel') {
          const text = respawnText(state, strings);
          return text === null ? undefined : { labeltext: text };
        }
        if (n === 'maplabel')
          return { labeltext: localize(strings, 'Spec_Map', 'Map: %s1', mapDisplayName(state.match.map)) };
        if (n === 'tiplabel') return { labeltext: classTip(state, strings, keys) };
        if (n === 'classorteamlabel') {
          const team = (local?.team ?? 0) < 2;
          if (!keys)
            return {
              labeltext: team
                ? localize(strings, 'TF_Spectator_ChangeTeam_NoKey', 'Change Team')
                : localize(strings, 'TF_Spectator_ChangeClass_NoKey', 'Change Class'),
            };
          return team
            ? said('TF_Spectator_ChangeTeam', 'Press [ %changeteam% ] to Change Team')
            : said('TF_Spectator_ChangeClass', 'Press [ %changeclass% ] to Change Class');
        }
        if (n === 'switchcammodekeylabel') return said('TF_Spectator_SwitchCamModeKey', '[%jump%]');
        if (n === 'cycletargetfwdkeylabel') return said('TF_Spectator_CycleTargetFwdKey', '[%attack%]');
        if (n === 'cycletargetrevkeylabel') return said('TF_Spectator_CycleTargetRevKey', '[%attack2%]');
      }
      return undefined;
    },
  };
}
