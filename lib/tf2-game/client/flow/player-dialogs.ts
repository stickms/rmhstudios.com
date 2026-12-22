/**
 * The three dialogs of the Esc menu that are about the other players: Mute Players and Report Player
 * (mute_player_dialog.cpp, report_player_dialog.cpp) and Vote Setup (hud_vote.cpp), each from its own file with
 * the match's players in its list. Their last button has nobody to tell here: a dialog does what TF2's does and
 * closes. Pure; tested in player-dialogs.test.ts.
 */

import { screenScale, type Rect } from '@/lib/tf2-hud/layout/geometry';
import { TEXT_KEY } from '@/lib/tf2-hud/scene/build';
import type { DrawOp, PanelNode, Scene } from '@/lib/tf2-hud/scene/types';
import { pickFont, resolveColor, type Rgba } from '@/lib/tf2-hud/scheme/scheme';
import { blockProps } from '../custom-hud/block-props';
import type { HudScoreRow } from '../hud-state';
import { at, newFill, text, type Common, type Fill, type Runtime } from './fill';

const MUTE_FILE = 'resource/muteplayerdialog.res';
const REPORT_FILE = 'resource/reportplayerdialog.res';
const VOTE_FILE = 'resource/ui/votehud.res';
export const PLAYER_DIALOG_FILES: readonly string[] = [MUTE_FILE, REPORT_FILE, VOTE_FILE];

type Words = readonly [token: string, words: string];

/** What they show of a player. */
export type DialogPlayer = Pick<HudScoreRow, 'id' | 'name' | 'team' | 'score' | 'bot' | 'isLocal'>;

export type PlayerView =
  | { kind: 'mute'; pick: number; muted: readonly number[] }
  | { kind: 'report'; pick: number; reason: number; drop?: boolean }
  /** `pick`: whom or what the vote is about; none until one is pressed, as in the game. */
  | { kind: 'vote'; issue: number; pick: number | null; reason: number; drop?: boolean };

/** The main menu's commands that open them. */
export const PLAYER_COMMANDS: Readonly<Record<string, PlayerView>> = {
  openmuteplayerdialog: { kind: 'mute', pick: 0, muted: [] },
  openreportplayerdialog: { kind: 'report', pick: 0, reason: 0 },
  callvote: { kind: 'vote', issue: 0, pick: null, reason: 0 },
};
export const isPlayerView = (v: { kind: string }): v is PlayerView => v.kind === 'mute' || v.kind === 'report' || v.kind === 'vote';

const REPORT_REASONS: readonly Words[] = [
  ['GameUI_ReportPlayer_Choose', 'Choose a reason'],
  ['GameUI_ReportPlayer_Cheating', 'Cheating'],
  ['GameUI_ReportPlayer_Idle', 'Idling'],
  ['GameUI_ReportPlayer_Harassment', 'Harassment'],
  ['GameUI_ReportPlayer_Griefing', 'Griefing'],
];
const KICK_REASONS: readonly Words[] = [
  ['TF_VoteKickReason_Other', 'No Reason Given'],
  ['TF_VoteKickReason_Cheating', 'Player is Cheating'],
  ['TF_VoteKickReason_Idle', 'Player is Idle'],
  ['TF_VoteKickReason_Scamming', 'Player is Scamming'],
];
/** The issues of a server with voting on, and what each is about. */
const ISSUES: readonly { words: Words; about?: 'player' | 'map' }[] = [
  { words: ['Vote_Kick', 'Kick'], about: 'player' },
  { words: ['Vote_RestartGame', 'Restart Game'] },
  { words: ['Vote_ChangeLevel', 'Change Map'], about: 'map' },
  { words: ['Vote_NextLevel', 'Next Map'], about: 'map' },
  { words: ['Vote_ScrambleTeams', 'Scramble Teams'] },
];
const MAPS = ['cp_badlands', 'cp_dustbowl', 'ctf_2fort', 'koth_harvest_final', 'koth_viaduct', 'pl_badwater', 'pl_upward'];

export const reasons = (view: PlayerView): readonly Words[] => (view.kind === 'report' ? REPORT_REASONS : view.kind === 'vote' ? KICK_REASONS : []);

/** What a press does: the next state, null when the dialog closes, undefined for a command of nobody's. */
export function playerStep(view: PlayerView, command: string): PlayerView | null | undefined {
  const [verb = '', raw = ''] = command.split(' ');
  const n = Number(raw) || 0;
  if (command === 'back' && 'drop' in view && view.drop) return { ...view, drop: false };
  if (command === 'back' || command === 'close') return null;
  if (verb === '_player') return { ...view, pick: n };
  if (view.kind === 'mute') {
    if (command !== 'mute') return undefined;
    return { ...view, muted: view.muted.includes(view.pick) ? view.muted.filter((i) => i !== view.pick) : [...view.muted, view.pick] };
  }
  if (verb === '_reason_open') return { ...view, drop: !view.drop };
  if (verb === '_reason') return { ...view, drop: false, reason: n };
  if (view.kind === 'report') return command === 'report' ? (view.reason ? null : view) : undefined;
  if (verb === '_issue') return { kind: 'vote', issue: n, pick: null, reason: 0 };
  return command === 'callvote' ? (canCall(view) ? null : view) : undefined;
}
const canCall = (v: PlayerView & { kind: 'vote' }) => !ISSUES[v.issue]?.about || v.pick !== null;

/** Whom the dialog lists: not oneself; to kick, only one's own team. */
export function listed(view: PlayerView, players: readonly DialogPlayer[]): readonly DialogPlayer[] {
  const me = players.find((p) => p.isLocal);
  return players.filter((p) => !p.isLocal && (view.kind !== 'vote' || !me || p.team === me.team));
}

const SAMPLES: readonly DialogPlayer[] = [
  { id: 1, name: 'Saxton Hale', team: 2, score: 14, bot: false, isLocal: false },
  { id: 2, name: 'Archimedes!', team: 3, score: 11, bot: false, isLocal: false },
];

interface Row {
  cells: readonly { words: string; x: number; w: number; center?: boolean; color?: Rgba }[];
  command?: string;
  on?: boolean;
}

/** A list's rows as panels of their own, so each can be pressed: the head, then the items. */
function rows(input: Common, list: PanelNode, look: { font: string; head: string; headColor: Rgba; tall: number }, head: Row, items: readonly Row[]): PanelNode[] {
  const { scheme } = input.source;
  const color = (key: string) => resolveColor(scheme, key) ?? { r: 255, g: 255, b: 255, a: 255 };
  const { x, y, w, h } = list.rect;
  return [head, ...items]
    .filter((_, i) => (i + 1) * look.tall <= h)
    .map((row, i): PanelNode => {
      const rect: Rect = { x, y: y + i * look.tall, w, h: look.tall };
      const id = `${list.id}~row${i}`;
      const lit = row.on || (!!row.command && input.hover === id);
      const def = pickFont(scheme, i ? look.font : look.head, input.screen.h) ?? pickFont(scheme, 'Default', input.screen.h);
      const ops: DrawOp[] = lit ? [{ t: 'rect', rect, fill: color(row.on ? 'ListPanel.SelectedBgColor' : 'SectionedListPanel.OutOfFocusSelectedBgColor'), radius: 0 }] : [];
      for (const c of row.cells)
        ops.push({
          t: 'text',
          rect: { x: x + c.x, y: rect.y, w: c.w, h: rect.h },
          text: c.words,
          color: i ? (row.on ? color('ListPanel.SelectedTextColor') : (c.color ?? color('TanLight'))) : look.headColor,
          fontName: def?.def.name ?? 'Tahoma',
          px: def?.px ?? 16,
          weight: def?.def.weight ?? 400,
          italic: false,
          underline: false,
          outline: false,
          dropshadow: false,
          align: c.center ? 'center' : 'left',
          valign: 'middle',
          wrap: false,
          insetX: 0,
          insetY: 0,
        });
      return { ...list, id, name: `Row${i}`, control: 'Label', rect, ops, command: row.command, z: list.z + 1, parentId: list.id };
    });
}

/** A button that is not enabled. */
const OFF: Runtime = { command: '', fgcolor_override: '52 48 45 255', defaultfgcolor_override: '52 48 45 255' };
const TEAMS: Readonly<Record<number, string>> = { 2: 'TeamRed', 3: 'TeamBlue' };

/** The dialog's file and what its code sets on it. */
export function fillPlayers(input: Common, view: PlayerView): { file: string; fill: Fill; combo?: string } {
  const { source } = input;
  const fill = newFill();
  if (view.kind === 'vote') {
    const kick = ISSUES[view.issue]?.about === 'player';
    fill.set.set(at(VOTE_FILE, 'VoteSetupDialog'), { controlname: 'EditablePanel' });
    // The file's first block stands for its frame: here the frame is the screen, with none of that block's own.
    fill.gate.set(at(VOTE_FILE, 'VotePassed'), true);
    fill.set.set(at(VOTE_FILE, 'VotePassed'), { controlname: 'EditablePanel', xpos: '0', ypos: '0', wide: 'f0', tall: '480', border: '' });
    for (const name of ['VoteActive', 'CallVoteFailed', 'VoteFailed', 'PassedIcon', 'PassedTitle', 'PassedResult']) fill.gate.set(at(VOTE_FILE, name), false);
    fill.gate.set(at(VOTE_FILE, 'ComboBox'), kick);
    fill.vars.set('combo_label', kick ? text(source, 'TF_VoteKickReason', 'Kick Reason:') : '');
    fill.set.set(at(VOTE_FILE, 'ComboBox'), { [TEXT_KEY]: text(source, ...(KICK_REASONS[view.reason] ?? KICK_REASONS[0])), command: '_reason_open' });
    fill.set.set(at(VOTE_FILE, 'CallVoteButton'), canCall(view) ? {} : OFF);
    fill.set.set(at(VOTE_FILE, 'Button1'), { labeltext: text(source, 'GameUI_Close', 'Close') });
    return { file: VOTE_FILE, fill, combo: 'combobox' };
  }
  const mute = view.kind === 'mute';
  const file = mute ? MUTE_FILE : REPORT_FILE;
  fill.set.set(at(file, mute ? 'MutePlayerDialog' : 'ReportPlayerDialog'), {
    controlname: 'EditablePanel',
    border: 'FrameBorder',
    bgcolor_override: 'Frame.BgColor',
  });
  if (mute) fill.set.set(at(file, 'MuteButton'), { labeltext: view.muted.includes(view.pick) ? text(source, 'GameUI_UnmuteIngameVoice', 'Unmute in-game voice') : text(source, 'GameUI_MuteIngameVoice', 'Mute in-game voice') });
  else {
    fill.set.set(at(file, 'ReportButton'), { labeltext: text(source, 'GameUI_ReportPlayer', 'Report Player'), ...(view.reason ? {} : OFF) });
    fill.set.set(at(file, 'ReasonBox'), { [TEXT_KEY]: text(source, ...(REPORT_REASONS[view.reason] ?? REPORT_REASONS[0])), command: '_reason_open' });
  }
  return { file, fill, combo: mute ? undefined : 'reasonbox' };
}

/** Its lists, and the title `Frame` writes, over the scene of its file. */
export function withPlayers(input: Common, view: PlayerView, scene: Scene, players: readonly DialogPlayer[] | undefined): Scene {
  const { source, screen } = input;
  const scale = screenScale(screen);
  const color = (key: string, d = 'TanLight') => resolveColor(source.scheme, key) ?? resolveColor(source.scheme, d) ?? { r: 235, g: 226, b: 202, a: 255 };
  const node = (name: string) => scene.nodes.find((n) => n.shown && n.name.toLowerCase() === name);
  const others = listed(view, players ?? SAMPLES);
  const over: PanelNode[] = [];
  let title: DrawOp | undefined;
  if (view.kind === 'vote') {
    const issues = node('votesetuplist');
    const about = node('voteparameterlist');
    const look = blockProps(source.readText(VOTE_FILE) ?? '', source, 'VoteSetupDialog');
    const style = {
      font: look?.get('issue_font') ?? 'ItemFontNameSmall',
      head: look?.get('header_font') ?? 'ItemFontNameLarge',
      headColor: color(look?.get('header_fgcolor') ?? 'Orange'),
      tall: (blockProps(source.readText(VOTE_FILE) ?? '', source, 'VoteSetupList')?.num('linespacing', 16) ?? 16) * scale,
    };
    const own = color(look?.get('issue_fgcolor') ?? 'TanLight');
    if (issues) {
      const w = (look?.num('issue_width', 180) ?? 180) * scale;
      over.push(
        ...rows(input, issues, style, { cells: [{ words: text(source, 'TF_Vote_Column_Issue', 'Vote Issue'), x: 0, w, center: true }] },
          ISSUES.map((issue, i) => ({ cells: [{ words: text(source, ...issue.words), x: 0, w, center: true, color: own }], command: `_issue ${i}`, on: i === view.issue }))),
      );
    }
    if (about) {
      const x = 21 * scale;
      const w = about.rect.w - x * 2;
      const kind = ISSUES[view.issue]?.about;
      const names = kind === 'player' ? others.map((p) => p.name) : kind === 'map' ? MAPS : [];
      over.push(
        ...rows(input, about, style, { cells: [{ words: text(source, 'TF_Vote_Column_Name', 'Vote Target'), x, w }] },
          names.map((words, i) => ({ cells: [{ words, x, w, color: own }], command: `_player ${i}`, on: i === view.pick }))),
      );
    }
  } else {
    const list = node('playerlist');
    const mute = view.kind === 'mute';
    const name = mute ? 'MutePlayerDialog' : 'ReportPlayerDialog';
    const props = blockProps(source.readText(mute ? MUTE_FILE : REPORT_FILE) ?? '', source, name);
    const n = (key: string, d: number) => (props?.num(key, d) ?? d) * scale;
    if (list) {
      const start = n('medal_width', 20) + n('avatar_width', 65);
      const [score, time, status] = [n('score_width', 50), n('time_width', 75), mute ? n('status_width', 125) : 0];
      const wide = list.rect.w - start - score - time - status;
      const cols = [start, start + wide, start + wide + score, start + wide + score + time];
      const cells = (words: readonly string[], c?: Rgba) =>
        words.map((w, i) => ({ words: w, x: cols[i], w: [wide, score, time, status][i], color: c })).filter((c_) => c_.words);
      over.push(
        ...rows(
          input,
          list,
          { font: 'Default', head: 'Default', headColor: color('ListPanel.TextColor', 'Orange'), tall: 20 * scale },
          { cells: cells([text(source, 'TF_Scoreboard_Name', 'Name'), text(source, 'TF_Scoreboard_Score', 'Score'), text(source, 'TF_Connected', 'Connected')]) },
          others.map((p, i) => ({
            cells: cells([p.name, String(p.score), p.bot ? text(source, 'TF_Scoreboard_Bot', 'BOT') : '12:34', mute && view.muted.includes(i) ? text(source, 'TF_Muted', 'Muted') : ''], color(TEAMS[p.team] ?? 'TanLight')),
            command: `_player ${i}`,
            on: i === view.pick,
          })),
        ),
      );
    }
    const font = pickFont(source.scheme, source.scheme.base.get('frametitlebar.font') ?? 'DefaultLarge', screen.h);
    const words = mute ? text(source, 'TF_MutePlayerCaps', 'MUTE PLAYER') : text(source, 'GameUI_ReportPlayerCaps', 'REPORT PLAYER');
    const frame = scene.nodes.find((x) => x.shown && x.isFrame);
    if (frame)
      title = {
        t: 'text',
        rect: { x: frame.rect.x + 28 * scale, y: frame.rect.y + 9 * scale, w: frame.rect.w - 56 * scale, h: 24 * scale },
        text: words,
        color: color('FrameTitleBar.TextColor', 'Orange'),
        fontName: font?.def.name ?? 'TF2 Build',
        px: font?.px ?? 24,
        weight: font?.def.weight ?? 500,
        italic: false,
        underline: false,
        outline: false,
        dropshadow: false,
        align: 'left',
        valign: 'top',
        wrap: false,
        insetX: 0,
        insetY: 0,
      };
    return { ...scene, nodes: [...scene.nodes.map((x) => (x === frame && title ? { ...x, ops: [...x.ops, title] } : x)), ...over] };
  }
  return { ...scene, nodes: [...scene.nodes, ...over] };
}
