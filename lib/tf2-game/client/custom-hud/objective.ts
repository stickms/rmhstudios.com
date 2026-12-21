/**
 * The round timer and the flag panel, drawn from the HUD's files.
 *
 * The timer is `ObjectiveStatusTimePanel` of `hudmatchstatus.res` (its time), which loads
 * `hudobjectivetimepanel.res` into itself (background, ring, the setup and overtime tags) — SDK
 * `CTFHudTimeStatus`. The flags are `hudobjectiveflagpanel.res` (`CTFHudFlagObjectives`), whose two
 * `CTFFlagStatus` panels each load `flagstatus.res`: a compass towards the flag, the briefcase, its state.
 * In Mann vs. Machine the same panel shows the bomb while a wave runs, and there is no round timer.
 */

import { ANGLE_KEY, RING_KEY, type SceneEmbed } from '@/lib/tf2-hud/scene/build';
import { TF_TEAM_BLUE, TF_TEAM_RED } from '../../core/constants';
import { formatClock, type HudFlag, type HudFlagStatus, type HudState } from '../hud-state';

const ui = (name: string) => `resource/ui/${name}.res`;

export const TIMER_FILE = ui('hudmatchstatus');
export const FLAG_FILE = ui('hudobjectiveflagpanel');
const TIME_PANEL_FILE = ui('hudobjectivetimepanel');
const FLAG_STATUS_FILE = ui('flagstatus');
/** Files the two load into their panels. */
export const OBJECTIVE_EMBEDDED_FILES: readonly string[] = [TIME_PANEL_FILE, FLAG_STATUS_FILE];

const TIME_PANEL = 'objectivestatustimepanel';
const on = (yes: boolean) => ({ visible: yes ? '1' : '0' });

export interface TimerBindings {
  embeds: (file: string, name: string) => readonly SceneEmbed[] | undefined;
  gate: (file: string, name: string) => boolean | undefined;
  text: (file: string, name: string) => string | undefined;
}

/** The round timer, or null where TF2 shows none: King of the Hill has its own two clocks. */
export function timerBindings(state: HudState): TimerBindings | null {
  const { timer, mode } = state.match;
  if (!timer || mode === 'koth' || state.mvm || state.freezecam) return null;
  const left = timer.length > 0 ? Math.min(1, Math.ceil(timer.remaining) / timer.length) : 1;
  const team = state.local?.team === TF_TEAM_RED ? 'red' : 'blue';
  const embed: SceneEmbed = {
    file: TIME_PANEL_FILE,
    panels: {
      timepanelbg: { image: `../hud/objectives_timepanel_${team}_bg` },
      timepanelprogressbar: { [RING_KEY]: left.toFixed(3) },
      setuplabel: on(timer.setup),
      setupbg: on(timer.setup),
      overtimelabel: on(timer.overtime),
      overtimebg: on(timer.overtime),
    },
  };
  return {
    embeds: (file, name) => (file === TIMER_FILE && name === TIME_PANEL ? [embed] : undefined),
    // The rest of the file is the match HUD of Valve's own servers: rounds, team portraits, the doors.
    gate(file, name) {
      if (file !== TIMER_FILE || name === 'timepanelvalue' || name === 'hudmatchstatus') return undefined;
      return name === TIME_PANEL;
    },
    text: (file, name) => (file === TIMER_FILE && name === 'timepanelvalue' ? formatClock(timer.remaining) : undefined),
  };
}

export interface FlagBindings {
  conditions: ReadonlySet<string>;
  vars: ReadonlyMap<string, string>;
  embeds: (file: string, name: string) => readonly SceneEmbed[] | undefined;
  gate: (file: string, name: string) => boolean | undefined;
}

const STATUS_ICON: Readonly<Record<HudFlagStatus, string>> = {
  home: 'home',
  stolen: 'moving',
  dropped: 'dropped',
};

const flagStatus = (panels: SceneEmbed['panels']): readonly SceneEmbed[] => [{ file: FLAG_STATUS_FILE, panels }];

/** The flags' panel, or null when there is nothing for it to show. */
export function flagBindings(state: HudState): FlagBindings | null {
  if (state.freezecam) return null;
  const { mvm, match: m } = state;
  if (mvm) {
    if (mvm.phase !== 'wave' && mvm.phase !== 'tank') return null;
    const bomb = flagStatus({
      arrow: { image: '../hud/objectives_flagpanel_compass_grey', [ANGLE_KEY]: String(mvm.bombBearing ?? 0) },
      briefcase: { image: '../hud/bomb_carried' },
    });
    return {
      conditions: new Set(['if_hybrid_single', 'if_mvm']),
      vars: new Map(),
      embeds: (file, name) => (file === FLAG_FILE && name === 'blueflag' ? bomb : undefined),
      gate: (file, name) => (file === FLAG_FILE && name === 'redflag' ? false : undefined),
    };
  }
  if (m.mode !== 'ctf' || m.flags.length === 0) return null;
  const of = (team: number) => m.flags.find((f) => f.team === team);
  const status = (f: HudFlag, team: 'red' | 'blue') =>
    flagStatus({
      arrow: { image: `../hud/objectives_flagpanel_compass_${team}`, [ANGLE_KEY]: String(f.bearing ?? 0) },
      statusicon: { image: `../hud/objectives_flagpanel_ico_flag_${STATUS_ICON[f.status]}` },
    });
  const blue = of(TF_TEAM_BLUE);
  const red = of(TF_TEAM_RED);
  const embeds = { blueflag: blue && status(blue, 'blue'), redflag: red && status(red, 'red') };
  const isFlag = (name: string): name is keyof typeof embeds => name in embeds;
  return {
    conditions: new Set(blue && red ? [] : ['if_hybrid_single']),
    vars: new Map([
      ['bluescore', String(m.blueFlagCaps)],
      ['redscore', String(m.redFlagCaps)],
      ['rounds', String(m.flagCapLimit)],
    ]),
    embeds: (file, name) => (file === FLAG_FILE && isFlag(name) ? embeds[name] : undefined),
    gate: (file, name) => (file === FLAG_FILE && isFlag(name) ? !!embeds[name] : undefined),
  };
}
