/**
 * The kill feed (`HudDeathNotice`), laid out as `CHudBaseDeathNotice::Paint` does it: rows from the top, each
 * as wide as its words, against the right edge; the weapon's icon scaled to the line less two units, a glow
 * behind it for a crit; the light plate and light icons for the rows the local player is in.
 */

import type { DrawOp, PanelNode } from '@/lib/tf2-hud/scene/types';
import type { Rgba } from '@/lib/tf2-hud/scheme/scheme';
import { TF_TEAM_BLUE, TF_TEAM_RED } from '../../core/constants';
import type { HudKillEntry } from '../hud-state';
import { SKULL_ICON } from '../kill-icons';
import {
  colorOf,
  elementNode,
  fontFrom,
  iconNode,
  iconReady,
  layoutBlock,
  textAt,
  units,
  type ElementEnv,
  type HudElement,
} from './elements';
import { blockProps } from './block-props';
import { localize, SPECTATOR_FILE } from './menus';
import { deathIcon } from './mod-textures';

const LAYOUT: Record<string, string> = { xpos: 'r640', ypos: '18', wide: '628', tall: '468' };

export function feedText(raw: string | undefined, strings: ReadonlyMap<string, string>): string {
  if (!raw?.startsWith('#')) return raw ?? '';
  const token = raw.slice(1);
  return localize(strings, token, token);
}

/** What a row says, left to right. */
export function feedRow(
  k: HudKillEntry,
  strings: ReadonlyMap<string, string>,
): { killer: string; info: string; victim: string } {
  const killer = k.selfInflicted
    ? ''
    : (k.cappers?.join(', ') ?? [k.attacker?.name, k.assister?.name].filter(Boolean).join(' + '));
  const subject = k.subject === undefined ? undefined : feedText(k.subject, strings);
  return {
    // A suicide with an assister still names him, as the game's own string does ("" + " + name").
    killer: k.selfInflicted && k.assister ? ` + ${k.assister.name}` : killer,
    info: feedText(k.info, strings),
    victim: subject === undefined ? k.victim.name : k.victim.name ? `${subject} (${k.victim.name})` : subject,
  };
}

/** `TFViewport::GetDeathMessageStartHeight`: under the spectator GUI's bar while it is up. */
function startHeight(env: ElementEnv): number {
  const local = env.state.local;
  if (!local || (local.alive && local.team >= 2) || (env.state.freezecam && local.team >= 2)) return units(env, 2);
  const text = env.source.readText(SPECTATOR_FILE);
  const bar = text === undefined ? undefined : blockProps(text, env.source, 'topbar');
  return units(env, 2) + units(env, bar?.num('tall', 0) ?? 0);
}

export function killFeedElement(env: ElementEnv): HudElement | null {
  const feed = env.state.killfeed;
  if (!feed.length) return null;
  const { props, rect: panel } = layoutBlock(env, 'HudDeathNotice', LAYOUT);
  if (!props.bool('visible', true)) return null;
  const strings = env.source.strings;
  const icons = feed.map((k) => {
    const light = k.involvesLocal;
    const icon =
      k.deathIcon === undefined
        ? undefined
        : (deathIcon(env.icons, k.deathIcon, light) ?? deathIcon(env.icons, SKULL_ICON, light));
    return { icon, glow: k.crit === 2 && !k.object ? deathIcon(env.icons, 'crit', light) : undefined };
  });
  const yStart = startHeight(env);
  return {
    id: 'HudDeathNotice',
    key: [
      env.screen.w,
      env.screen.h,
      yStart,
      ...feed.map((k, i) => `${k.id}${iconReady(env, icons[i].icon)}${iconReady(env, icons[i].glow)}`),
    ].join('|'),
    z: props.num('zpos', 0),
    build() {
      const s = env.source.scheme;
      const white: Rgba = { r: 255, g: 255, b: 255, a: 255 };
      const blue = colorOf(s, props.get('teamblue'), { r: 153, g: 204, b: 255, a: 255 });
      const red = colorOf(s, props.get('teamred'), { r: 255, g: 64, b: 64, a: 255 });
      const mine = colorOf(s, props.get('localplayercolor'), { r: 65, g: 65, b: 65, a: 255 });
      const plate = colorOf(s, props.get('basebackgroundcolor'), { r: 46, g: 43, b: 42, a: 220 });
      const minePlate = colorOf(s, props.get('localbackgroundcolor'), { r: 245, g: 229, b: 196, a: 200 });
      const font = fontFrom(s, props.get('textfont') ?? 'Default', env.screen);
      const lineH = units(env, props.num('lineheight', 15));
      const spacing = units(env, props.num('linespacing', 4));
      const radius = units(env, props.num('cornerradius', 3));
      const margin = units(env, 10);
      const space = env.textWidth(' ', font);
      const wide = (text: string) => (text ? env.textWidth(text, font) + space : 0);
      const out: PanelNode[] = [];
      feed.forEach((k, i) => {
        const y = panel.y + yStart + (lineH + spacing) * i;
        if (y >= panel.y + panel.h) return;
        const words = feedRow(k, strings);
        const { icon, glow } = icons[i];
        const iconTall = lineH - units(env, 2);
        const scale = icon ? iconTall / icon.h : 0;
        const iconWide = icon ? Math.trunc(icon.w * scale) : 0;
        const iconStep = icon ? Math.trunc((icon.w + space) * scale) : 0;
        const killerW = wide(words.killer);
        const infoW = wide(words.info);
        const victimW = env.textWidth(words.victim, font) + space;
        const total = killerW + iconStep + infoW + victimW + margin * 2;
        const left = props.bool('rightjustify', true) ? panel.x + panel.w - total : panel.x;
        const color = (team: number) =>
          team === TF_TEAM_BLUE ? blue : team === TF_TEAM_RED ? red : k.involvesLocal ? mine : white;
        const infoColor = k.involvesLocal ? mine : white;
        const yText = y + Math.trunc((lineH - Math.round(font.px)) / 2);
        const ops: DrawOp[] = [
          {
            t: 'rect',
            rect: { x: left, y: y + 1, w: total, h: lineH - 2 },
            fill: k.involvesLocal ? minePlate : plate,
            radius,
          },
        ];
        const text = (x: number, words: string, c: Rgba) => {
          if (words) ops.push(textAt(x, yText, env.textWidth(words, font), words, font, c));
        };
        let x = left + margin;
        text(x, words.killer, color(k.selfInflicted ? (k.assister?.team ?? 0) : (k.attacker?.team ?? 0)));
        x += killerW;
        const id = `HudDeathNotice/${k.id}`;
        const iconRect = { x, y: y + Math.trunc((lineH - iconTall) / 2), w: iconWide, h: iconTall };
        x += iconStep;
        // A suicide's words come after the name, everything else's before it.
        text(k.selfInflicted ? x + victimW : x, words.info, infoColor);
        text(
          k.selfInflicted ? x : x + infoW,
          words.victim,
          color(k.subject !== undefined && !k.object ? 0 : k.victim.team),
        );
        out.push(elementNode(id, { x: left, y, w: total + 2, h: Math.max(lineH, Math.ceil(font.px) + 4) }, ops));
        for (const [name, art] of [
          ['glow', glow],
          ['icon', icon],
        ] as const) {
          const node = art && iconNode(env, `${id}/${name}`, art, iconRect);
          if (node) out.push(node);
        }
      });
      return out;
    },
  };
}
