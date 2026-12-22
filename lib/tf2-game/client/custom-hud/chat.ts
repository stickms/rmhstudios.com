/**
 * The chat (`CBaseHudChat` with TF2's `CHudChat`): lines in the chat scheme's `ChatFont`, filling the
 * history from the top and scrolling once it is full; each line stays `hud_saytext_time` and fades out,
 * and opening the entry shows them all again over a black plate. The entry itself stays a real field
 * (tf2/Comms.tsx), placed by `chatLayout`.
 */

import { layoutRect, screenScale, type Rect } from '@/lib/tf2-hud/layout/geometry';
import type { DrawOp, FitFont, PanelNode } from '@/lib/tf2-hud/scene/types';
import type { Rgba } from '@/lib/tf2-hud/scheme/scheme';
import { propsFromMap } from '@/lib/tf2-hud/kv/props';
import { TF_TEAM_BLUE, TF_TEAM_RED } from '../../core/constants';
import type { HudChatLine } from '../hud-state';
import {
  boxRadius,
  colorOf,
  elementNode,
  fontFrom,
  layoutBlock,
  textAt,
  units,
  type ElementEnv,
  type HudElement,
} from './elements';
import { blockProps } from './block-props';
import { localize } from './menus';

export const CHAT_FILE = 'resource/ui/basechat.res';
export const CHAT_SCHEME_FILE = 'resource/chatscheme.res';

/** `hud_saytext_time`, `CHAT_HISTORY_IDLE_FADE_TIME`, `CHAT_HISTORY_FADE_TIME`, `CHAT_HISTORY_ALPHA`. */
export const CHAT_TIME = 12;
const LINE_FADE = 2.5;
const PLATE_FADE = 0.25;
const PLATE_ALPHA = 127;

/** `BaseChat.res`, for a HUD (or a bundled base) that has no copy. */
const BLOCKS: Readonly<Record<string, Record<string, string>>> = {
  hudchat: { xpos: '10', ypos: '275', wide: '280', tall: '120' },
  hudchathistory: { xpos: '10', ypos: '17', wide: '260', tall: '75' },
  chatinputline: { xpos: '10', ypos: '395', wide: '260', tall: '2' },
};

export interface ChatLayout {
  panel: Rect;
  history: Rect;
  input: Rect;
  font: FitFont;
}

/** Where the chat is, as `CBaseHudChat::OnTick` lays it out: the entry at the bottom, the history above it. */
export function chatLayout(env: Pick<ElementEnv, 'source' | 'screen' | 'chatScheme'>): ChatLayout {
  const text = env.source.readText(CHAT_FILE);
  const scale = screenScale(env.screen);
  const block = (name: string, parent: Rect) =>
    layoutRect({
      props: (text === undefined ? undefined : blockProps(text, env.source, name)) ?? propsFromMap(BLOCKS[name]),
      parent,
      scale,
    });
  const panel =
    text === undefined
      ? layoutBlock(env, 'HudChat', BLOCKS.hudchat).rect
      : block('hudchat', { x: 0, y: 0, w: env.screen.w, h: env.screen.h });
  const history = block('hudchathistory', panel);
  const input = block('chatinputline', panel);
  const lineH = Math.round(fontFrom(env.chatScheme, 'Default', env.screen).px) + 2;
  return {
    panel,
    history: { ...history, h: Math.max(lineH, Math.trunc(panel.h - lineH * 2.25) - (history.y - panel.y)) },
    input: { x: input.x, y: panel.y + Math.trunc(panel.h - lineH * 1.75), w: input.w, h: lineH },
    font: fontFrom(env.chatScheme, 'ChatFont', env.screen),
  };
}

type Tint = 'normal' | 'name';
type Run = readonly [text: string, tint: Tint];

/** A chat string's colour marks (`COLOR_NORMAL` 1, `COLOR_PLAYERNAME` 3) as runs, `%s1` and `%s2` filled in. */
function runsOf(format: string, name: string, text: string): Run[] {
  const out: Run[] = [];
  let tint: Tint = 'normal';
  let part = '';
  const flush = () => {
    if (part) out.push([part.replace(/%s([12])/g, (_, n) => (n === '1' ? name : text)), tint]);
    part = '';
  };
  for (const ch of format) {
    if (ch > '\u0008') {
      part += ch;
      continue;
    }
    flush();
    tint = ch === '\u0003' ? 'name' : 'normal';
  }
  flush();
  return out;
}

const FORMATS: Readonly<Record<string, string>> = {
  tf_chat_all: '\u0003%s1\u0001 :  %s2',
  tf_chat_alldead: '\u0001*DEAD* \u0003%s1\u0001 :  %s2',
  tf_chat_allspec: '\u0001*SPEC* \u0003%s1\u0001 :  %s2',
  tf_chat_team: '\u0001(TEAM) \u0003%s1\u0001 :  %s2',
  tf_chat_team_dead: '\u0001*DEAD*(TEAM) \u0003%s1\u0001 :  %s2',
  tf_chat_spec: '\u0001(Spectator) \u0003%s1\u0001 :  %s2',
};

export function chatRuns(l: HudChatLine, strings: ReadonlyMap<string, string>): Run[] {
  if (l.system) return [[l.text, 'normal']];
  if (l.voice)
    return [
      [`(${strings.get('voice') ?? 'Voice'}) ${l.name}`, 'name'],
      [`: ${localize(strings, l.voice, l.text)}`, 'normal'],
    ];
  const spectator = l.team < 2;
  const key = l.teamOnly
    ? spectator
      ? 'tf_chat_spec'
      : l.dead
        ? 'tf_chat_team_dead'
        : 'tf_chat_team'
    : spectator
      ? 'tf_chat_allspec'
      : l.dead
        ? 'tf_chat_alldead'
        : 'tf_chat_all';
  // A language file that lost its colour marks would draw one colour; ours keeps the name's.
  const own = strings.get(key);
  return runsOf(own && own.includes('\u0003') ? own : FORMATS[key], l.name, l.text);
}

/** Runs broken into rows no wider than `width`, at spaces where there is one. */
export function wrapRuns(runs: readonly Run[], width: number, measure: (s: string) => number): Run[][] {
  const rows: Run[][] = [[]];
  let x = 0;
  const put = (text: string, tint: Tint) => {
    const row = rows[rows.length - 1];
    const last = row[row.length - 1];
    if (last && last[1] === tint) row[row.length - 1] = [last[0] + text, tint];
    else row.push([text, tint]);
  };
  for (const [text, tint] of runs) {
    for (const piece of text.split(/(\n|\s+)/)) {
      if (!piece) continue;
      if (piece === '\n') {
        rows.push([]);
        x = 0;
        continue;
      }
      let w = measure(piece);
      if (x + w > width && x > 0 && piece.trim()) {
        rows.push([]);
        x = 0;
      }
      if (w <= width || !piece.trim()) {
        put(piece, tint);
        x += w;
        continue;
      }
      // One word wider than the box: broken where it stops fitting.
      let part = '';
      for (const ch of piece) {
        if (part && measure(part + ch) > width) {
          put(part, tint);
          rows.push([]);
          part = '';
        }
        part += ch;
      }
      put(part, tint);
      w = measure(part);
      x = w;
    }
  }
  return rows;
}

/** A line's opacity: full for its time, then gone in `LINE_FADE`; closing the entry gives old lines a last look. */
export function lineAlpha(env: Pick<ElementEnv, 'ui' | 'uiAt' | 'still' | 'state'>, l: HudChatLine): number {
  if (env.ui.chat) return 1;
  const { now } = env.state;
  let end = l.at + CHAT_TIME;
  if (env.uiAt.chatClosed > end) end = env.uiAt.chatClosed + PLATE_FADE;
  if (now <= end) return 1;
  if (env.still) return 0;
  return Math.max(0, Math.ceil((1 - (now - end) / LINE_FADE) * 16) / 16);
}

export function chatElement(env: ElementEnv): HudElement | null {
  const { ui, uiAt, state } = env;
  const open = ui.chat !== null;
  const turn = Math.min(1, Math.max(0, (state.now - (open ? uiAt.chatOpened : uiAt.chatClosed)) / PLATE_FADE));
  const steps = env.still ? 1 : Math.ceil(turn * 8) / 8;
  const plate = Math.round(PLATE_ALPHA * (open ? steps : 1 - steps));
  const alphas = state.chat.map((l) => lineAlpha(env, l));
  if (!plate && !alphas.some((a) => a > 0)) return null;
  const box = chatLayout(env);
  return {
    id: 'HudChat',
    key: [env.screen.w, env.screen.h, plate, ...state.chat.map((l, i) => `${l.id}:${alphas[i]}`)].join('|'),
    z: -30,
    build() {
      const s = env.chatScheme;
      const out: PanelNode[] = [];
      if (plate) {
        const white = colorOf(s, 'DullWhite', { r: 142, g: 142, b: 142, a: 255 });
        const ops: DrawOp[] = [
          { t: 'rect', rect: box.panel, fill: { ...white, a: plate }, radius: boxRadius(env.screen) },
          { t: 'rect', rect: box.history, fill: { r: 0, g: 0, b: 0, a: plate }, radius: 0 },
        ];
        out.push(elementNode('HudChat/plate', box.panel, ops));
      }
      const normal = colorOf(s, 'TFColors.ChatTextYellow', { r: 251, g: 235, b: 202, a: 255 });
      const red = colorOf(s, 'TFColors.ChatTextRed', { r: 255, g: 63, b: 63, a: 255 });
      const blue = colorOf(s, 'TFColors.ChatTextBlue', { r: 153, g: 204, b: 255, a: 255 });
      const nameColor = (team: number): Rgba =>
        team === TF_TEAM_RED ? red : team === TF_TEAM_BLUE ? blue : { r: 204, g: 204, b: 204, a: 255 };
      const left = units(env, 3);
      const top = units(env, 1);
      const step = Math.round(box.font.px) + top;
      const fits = Math.max(1, Math.floor((box.history.h - top) / step));
      const measure = (t: string) => env.textWidth(t, box.font);
      const rows: { runs: Run[]; alpha: number; team: number }[] = [];
      // Only what can still be on the panel is broken into rows: the newest lines, faded ones included.
      for (let i = state.chat.length - 1; i >= 0 && rows.length < fits; i--) {
        const l = state.chat[i];
        rows.unshift(
          ...wrapRuns(chatRuns(l, env.source.strings), box.history.w - left, measure).map((runs) => ({
            runs,
            alpha: alphas[i],
            team: l.team,
          })),
        );
      }
      rows.slice(-fits).forEach((row, i) => {
        if (row.alpha <= 0) return;
        const y = box.history.y + top + i * step;
        let x = box.history.x + left;
        const ops: DrawOp[] = [];
        for (const [text, tint] of row.runs) {
          const w = measure(text);
          ops.push(textAt(x, y, w, text, box.font, tint === 'name' ? nameColor(row.team) : normal));
          x += w;
        }
        const h = Math.ceil(box.font.px) + 4;
        out.push(
          elementNode(
            `HudChat/${i}`,
            { x: box.history.x, y, w: box.history.w + 4, h },
            ops,
            row.alpha < 1 ? { alpha: row.alpha } : {},
          ),
        );
      });
      return out;
    },
  };
}
