/**
 * What the round tells the player in passing: his team's goal at its start (`CHudTeamGoal`), sudden death
 * (`CHudStalemate`), and in Arena who is left (`CHudArenaPlayerCount`) and the last seconds before the point
 * opens (`CHudArenaCapPointCountdown`).
 */

import { TF_TEAM_BLUE, TF_TEAM_RED } from '../../core/constants';
import { localize } from './menus';
import { looksDead } from './moments';
import { shown, ui, type HudPart, type Overrides, type PartContext } from './part';

export const GOAL_FILE = ui('hudteamgoal');
export const STALEMATE_FILE = ui('hudstalemate');
export const ARENA_COUNT_FILE = ui('hudarenaplayercount');
export const ARENA_CAP_FILE = ui('hudarenacappointcountdown');
export const NOTICE_FILES: readonly string[] = [GOAL_FILE, STALEMATE_FILE, ARENA_COUNT_FILE, ARENA_CAP_FILE];

const NOTICE_SECONDS = 15;
/** `TEAM_ROLE_*`: none, defenders, attackers. */
const ROLE_ICON: readonly string[] = ['../hud/hud_icon_capture', '../hud/hud_icon_defend', '../hud/hud_icon_attack'];
const WINREASON_TIMELIMIT = 6;

const up = (now: number, at: number | null): boolean => at !== null && now - at < NOTICE_SECONDS;

export function teamGoal({ state, moments, strings }: PartContext): HudPart {
  const { local, match: m } = state;
  const goals = m.goals;
  const goal = local?.team === TF_TEAM_RED ? goals?.red : local?.team === TF_TEAM_BLUE ? goals?.blue : '';
  if (!goals || !goal || !local?.alive || !up(state.now, moments.goalAt)) return {};
  const role = local.team === TF_TEAM_RED ? goals.redRole : goals.blueRole;
  const words = goal.startsWith('#') ? localize(strings, goal.slice(1), goal.slice(1)) : goal;
  return {
    files: [GOAL_FILE],
    // The line over the goal is for a change of sides; without it the goal moves up into its place.
    gate: (file, name) => (file === GOAL_FILE && name === 'switchlabel' ? false : undefined),
    overrides(file, name): Overrides | undefined {
      if (file !== GOAL_FILE) return undefined;
      if (name === 'goallabel') return { labeltext: words, ypos: '25' };
      if (name === 'goalimage') return { image: ROLE_ICON[role] ?? ROLE_ICON[0] };
      return undefined;
    },
  };
}

export function stalemate({ state, moments, strings }: PartContext): HudPart {
  if (!up(state.now, moments.stalemateAt)) return {};
  const limit = state.match.stalemateReason === WINREASON_TIMELIMIT;
  const reason = limit
    ? localize(strings, 'TF_suddendeath_limit', 'Map time limit reached. No more spawning, so make this count.')
    : localize(strings, 'TF_suddendeath_timer', "You've run out of time. Watch your back and finish 'em off. No more spawning.");
  return {
    files: [STALEMATE_FILE],
    overrides(file, name): Overrides | undefined {
      if (file !== STALEMATE_FILE) return undefined;
      // hudlayout.res starts it hidden; the code shows it.
      if (name === 'hudstalemate') return shown(true);
      if (name === 'stalematelabel') return { labeltext: localize(strings, 'TF_suddendeath', 'SUDDEN DEATH!') };
      if (name === 'reasonlabel') return { labeltext: reason };
      return undefined;
    },
  };
}

export function arena({ state }: PartContext): HudPart {
  const m = state.match;
  if (m.mode !== 'arena' || !state.local) return {};
  const counts = !m.waiting && m.roundState !== 'preround' && !state.freezecam;
  const left = m.roundState === 'stalemate' && m.arenaCapIn ? Math.ceil(m.arenaCapIn) : 0;
  const alive = (team: number) => String(state.scoreboard.filter((r) => r.team === team && !looksDead(r)).length);
  return {
    files: [...(counts ? [ARENA_COUNT_FILE] : []), ...(left >= 1 && left <= 5 ? [ARENA_CAP_FILE] : [])],
    vars: new Map([
      ['red_alive', alive(TF_TEAM_RED)],
      ['blue_alive', alive(TF_TEAM_BLUE)],
      ['capturetime', String(left)],
    ]),
  };
}
