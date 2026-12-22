/**
 * The card at the end of a round (`CTFWinPanel`, `winpanel.res`): who won and why, whoever made the winning
 * capture, the scores ticking up two seconds in, and the winning team's three best players of the round.
 */

import {
  TF_CLASS_DEMOMAN,
  TF_CLASS_ENGINEER,
  TF_CLASS_HEAVYWEAPONS,
  TF_CLASS_MEDIC,
  TF_CLASS_PYRO,
  TF_CLASS_SCOUT,
  TF_CLASS_SNIPER,
  TF_CLASS_SOLDIER,
  TF_CLASS_SPY,
  TF_TEAM_BLUE,
  TF_TEAM_RED,
} from '../../core/constants';
import type { HudState, HudWinPanel } from '../hud-state';
import { shownScores } from './match-bar';
import { localize } from './menus';
import { ui, type HudPart, type Overrides, type PartContext } from './part';

export const WIN_FILE = ui('winpanel');

/** `COLOR_RED`, `COLOR_BLUE` (`g_PR->GetTeamColor`). */
const NAME_COLOUR: Readonly<Record<number, string>> = { [TF_TEAM_RED]: '255 64 64 255', [TF_TEAM_BLUE]: '153 204 255 255' };
const CLASS_NAME: Readonly<Record<number, readonly [string, string]>> = {
  [TF_CLASS_SCOUT]: ['TF_Class_Name_Scout', 'Scout'],
  [TF_CLASS_SNIPER]: ['TF_Class_Name_Sniper', 'Sniper'],
  [TF_CLASS_SOLDIER]: ['TF_Class_Name_Soldier', 'Soldier'],
  [TF_CLASS_DEMOMAN]: ['TF_Class_Name_Demoman', 'Demoman'],
  [TF_CLASS_MEDIC]: ['TF_Class_Name_Medic', 'Medic'],
  [TF_CLASS_HEAVYWEAPONS]: ['TF_Class_Name_HWGuy', 'Heavy'],
  [TF_CLASS_PYRO]: ['TF_Class_Name_Pyro', 'Pyro'],
  [TF_CLASS_SPY]: ['TF_Class_Name_Spy', 'Spy'],
  [TF_CLASS_ENGINEER]: ['TF_Class_Name_Engineer', 'Engineer'],
};

const REASON_POINTS = 1;
const REASON_DEAD = 2;
const REASON_FLAGS = 3;
const REASON_DEFENDED = 4;
const REASON_STALEMATE = 5;
/** `WINREASON_*` → token and words. */
const REASON: Readonly<Record<number, readonly [string, string]>> = {
  [REASON_POINTS]: ['Winreason_AllPointsCaptured', '%s1 captured all control points'],
  [REASON_DEAD]: ['Winreason_OpponentsDead', '%s1 killed all opponents during sudden death'],
  [REASON_FLAGS]: ['Winreason_FlagCaptureLimit', '%s1 captured the enemy intelligence %s2 times'],
  [REASON_DEFENDED]: ['Winreason_DefendedUntilTimeLimit', '%s1 successfully defended until time ran out'],
  [REASON_STALEMATE]: ['Winreason_Stalemate', "You're all losers"],
  6: ['Winreason_TimeLimit', '%s1 had more points when the time limit was reached'],
  7: ['Winreason_WinLimit', '%s1 had more points when the win limit was reached'],
  8: ['Winreason_WinDiffLimit', '%s1 was ahead by the required difference to win'],
};

const teamName = (strings: ReadonlyMap<string, string>, team: number): string =>
  team === TF_TEAM_BLUE ? localize(strings, 'TF_BlueTeam_Name', 'BLU') : localize(strings, 'TF_RedTeam_Name', 'RED');

interface WinWords {
  title: string;
  /** The title goes in the smaller label: only a part of the map was won. */
  advancing: boolean;
  reason: string;
  details: string;
  top: string;
}

export function winWords(state: HudState, win: HudWinPanel, strings: ReadonlyMap<string, string>): WinWords {
  const say = (token: string, fallback: string, ...args: (string | number)[]) => localize(strings, token, fallback, ...args);
  const complete = win.roundComplete !== false;
  const name = win.team ? teamName(strings, win.team) : '';
  const [token, words] = complete
    ? ['Winpanel_TeamWins', '%s1 %s2 WINS!']
    : win.reason === REASON_DEFENDED
      ? ['Winpanel_TeamDefends', '%s1 %s2 DEFENDS!']
      : ['Winpanel_TeamAdvances', '%s1 %s2 SEIZES AREA'];
  const left = win.roundsRemaining ?? 0;
  const m = state.match;
  let [reason, reasonWords] = REASON[win.reason] ?? ['', ''];
  if (win.reason === REASON_POINTS && m.payloads.length > 1 && left === 0) [reason, reasonWords] = ['Winreason_PayloadRace', '%s1 won the payload race'];
  if (win.reason === REASON_FLAGS && m.flagCapLimit === 1)
    [reason, reasonWords] = ['Winreason_FlagCaptureLimit_One', '%s1 captured the enemy intelligence %s2 time'];
  if (win.reason === REASON_DEAD && m.mode === 'arena') [reason, reasonWords] = ['Winreason_Arena', '%s1 killed all opponents'];
  let details = '';
  if (!complete && win.reason !== REASON_STALEMATE)
    details = left === 1 ? say('Winpanel_CapturePointRemaining', '%s1 more area to win', left) : say('Winpanel_CapturePointsRemaining', '%s1 more areas to win', left);
  else if ((win.reason === REASON_POINTS || win.reason === REASON_FLAGS) && win.cappers?.length)
    details = say('Winpanel_WinningCapture', 'Winning capture: %s1', win.cappers.join(', '));
  return {
    title: win.team ? say(token, words, name, say('Winpanel_Team1', 'TEAM')) : say('Winpanel_Stalemate', 'STALEMATE!'),
    advancing: !complete,
    reason: reason ? say(reason, reasonWords, name, m.flagCapLimit) : '',
    details,
    top:
      win.team === TF_TEAM_BLUE
        ? say('Winpanel_BlueMVPs', 'BLU Team MVPs:')
        : win.team === TF_TEAM_RED
          ? say('Winpanel_RedMVPs', 'RED Team MVPs:')
          : say('Winpanel_TopPlayers', 'Top Players:'),
  };
}

export function winPanel({ state, strings }: PartContext): HudPart {
  const win = state.match.win;
  if (!win) return {};
  const words = winWords(state, win, strings);
  const scores = shownScores(state);
  const border = win.team === TF_TEAM_RED ? 'TFFatLineBorderRedBG' : win.team === TF_TEAM_BLUE ? 'TFFatLineBorderBlueBG' : 'TFFatLineBorder';
  return {
    files: [WIN_FILE],
    vars: new Map([
      ['winningteamlabel', words.advancing ? '' : words.title],
      ['advancingteamlabel', words.advancing ? words.title : ''],
      ['winreasonlabel', words.reason],
      ['detailslabel', words.details],
      ['topplayerslabel', words.top],
      ['redteamname', teamName(strings, TF_TEAM_RED)],
      ['blueteamname', teamName(strings, TF_TEAM_BLUE)],
      ['redteamscore', String(scores.red)],
      ['blueteamscore', String(scores.blue)],
    ]),
    gate(file, name) {
      if (file !== WIN_FILE) return undefined;
      if (name === 'teamscorespanel') return !words.advancing;
      const row = /^player(\d)(badge)?/.exec(name);
      if (row) return !row[2] && Number(row[1]) <= win.top.length;
      // Nobody's kill streak is counted here; its headings stand, as in the game when there is none.
      if (/^killstreakplayer\d/.test(name)) return false;
      // The captains' portraits belong to tournaments.
      if (/^(?:red|blue)leaderavatar/.test(name)) return false;
      return undefined;
    },
    overrides(file, name): Overrides | undefined {
      if (file !== WIN_FILE) return undefined;
      if (name === 'winpanelbgborder') return { border };
      if (name === 'bluescorebg') return { border: 'TFFatLineBorderBlueBG' };
      if (name === 'redscorebg') return { border: 'TFFatLineBorderRedBG' };
      const row = /^player(\d)(name|class|score)$/.exec(name);
      const p = row && win.top[Number(row[1]) - 1];
      if (!row || !p) return undefined;
      const [token, fallback] = CLASS_NAME[p.cls] ?? ['', ''];
      const text = row[2] === 'name' ? p.name : row[2] === 'score' ? String(p.score) : token && localize(strings, token, fallback);
      return { labeltext: text, fgcolor: NAME_COLOUR[p.team] ?? NAME_COLOUR[TF_TEAM_RED], fgcolor_override: NAME_COLOUR[p.team] ?? NAME_COLOUR[TF_TEAM_RED] };
    },
  };
}

