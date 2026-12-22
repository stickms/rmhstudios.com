/**
 * Everything the game's code paints on the HUD with no panel file of its own (elements.ts): the kill feed and
 * the chat, and here the notification strip (`NotificationPanel`), the centre print and the numbered menus.
 */

import { kvValue } from '@/lib/tf2-hud/kv/query';
import { layoutRect, screenScale, type Rect } from '@/lib/tf2-hud/layout/geometry';
import { parseCached } from '@/lib/tf2-hud/scene/build';
import type { DrawOp, PanelNode } from '@/lib/tf2-hud/scene/types';
import type { Rgba } from '@/lib/tf2-hud/scheme/scheme';
import { TF_TEAM_BLUE, TF_TEAM_RED } from '../../core/constants';
import type { HudNotification } from '../hud-state';
import { CHAT_FILE, CHAT_SCHEME_FILE, chatElement } from './chat';
import { colorOf, elementNode, fontFrom, iconNode, iconReady, layoutBlock, textAt, units, type ElementEnv, type HudElement } from './elements';
import { killFeedElement } from './kill-feed';
import { blockProps } from './block-props';
import { localize } from './menus';
import { MOD_TEXTURES_FILE } from './mod-textures';
import type { SceneSource } from './scene';
import { VIEW_FILES, viewElements } from './view-elements';
import { weaponElement } from './weapon-panel';

export { CHAT_SCHEME_FILE };

const NOTE_DIR = 'resource/ui/notifications/';
const NOTE_BASE = `${NOTE_DIR}base_notification.res`;
const FLAG_NOTES = ['your', 'enemy'].flatMap((who) => ['taken', 'dropped', 'returned', 'captured'].map((what) => `notify_${who}_flag_${what}`));
/** The prebuilt notifications (`HUD_NOTIFY_*`) this game sends, one file for each team. */
const NOTE_FILES = [...FLAG_NOTES, 'notify_touching_enemy_ctf_cap', 'notify_no_tele_with_flag', 'notify_no_invuln_with_flag'].flatMap((n) =>
  ['red', 'blue'].map((t) => `${NOTE_DIR}${n}_${t}.res`),
);

/** What the elements read, beside `hudlayout.res`. */
export const ELEMENT_FILES: readonly string[] = [...VIEW_FILES, MOD_TEXTURES_FILE, CHAT_SCHEME_FILE, CHAT_FILE, NOTE_BASE, ...NOTE_FILES];

/** `tf_hud_notification_duration`. */
export const NOTIFICATION_TIME = 3;
/** `scr_centertime`. */
export const CENTER_TIME = 2;
/** `m_flOpenCloseTime`: a closed menu fades for a second. */
const MENU_FADE = 1;

const TEAM_PLATE: Readonly<Record<number, string>> = {
  [TF_TEAM_RED]: 'materials/hud/score_panel_red_bg',
  [TF_TEAM_BLUE]: 'materials/hud/score_panel_blue_bg',
};
const BLACK_PLATE = 'materials/hud/notification_black';

/** A notification's words, icon and plate: the message's own, or its prebuilt file's. */
function noteParts(n: HudNotification, source: Pick<SceneSource, 'readText' | 'strings'>): { text: string; icon: string; plate: string } {
  const side = n.team === TF_TEAM_BLUE ? 'blue' : 'red';
  const file = n.file ? parseCached(source.readText(`${NOTE_DIR}${n.file}_${side}.res`) ?? '').roots.find((r) => r.children) : undefined;
  const of = (panel: string, key: string) => {
    const block = file?.children?.find((c) => c.key.text.toLowerCase() === panel);
    return block && kvValue(block, key);
  };
  const raw = of('notification_label', 'labelText') ?? n.text ?? '';
  const image = of('notification_background', 'image')?.replace(/^\.\.\/hud\//i, 'materials/hud/').toLowerCase();
  return {
    text: raw.startsWith('#') ? localize(source.strings, raw.slice(1), n.fallback ?? raw.slice(1)) : raw,
    icon: (of('notification_icon', 'icon') ?? n.icon ?? '').toLowerCase(),
    plate: image ?? TEAM_PLATE[n.team ?? 0] ?? BLACK_PLATE,
  };
}

/** A notification in words, for a screen reader. */
export const notificationText = (n: HudNotification, source: Pick<SceneSource, 'readText' | 'strings'>): string => noteParts(n, source).text;

/** `CHudNotificationPanel`: the strip fits its words, centred in its panel (`PerformLayout`). */
function notificationElement(env: ElementEnv): HudElement | null {
  const n = env.state.notification;
  if (!n || env.state.now - n.at >= NOTIFICATION_TIME || env.source.minmode) return null;
  const { props, rect: panel } = layoutBlock(env, 'NotificationPanel', { xpos: 'c-320', ypos: '300', wide: '640', tall: '100' });
  const parts = noteParts(n, env.source);
  const icon = env.icons.get(parts.icon);
  return {
    id: 'NotificationPanel',
    key: [n.id, env.screen.w, env.screen.h, iconReady(env, icon)].join('|'),
    z: props.num('zpos', 0),
    build() {
      const base = env.source.readText(NOTE_BASE);
      const at = (name: string, fallback: Rect): Rect => {
        const p = base === undefined ? undefined : blockProps(base, env.source, name);
        return p
          ? layoutRect({ props: p, parent: panel, scale: screenScale(env.screen) })
          : { x: panel.x + units(env, fallback.x), y: panel.y + units(env, fallback.y), w: units(env, fallback.w), h: units(env, fallback.h) };
      };
      const label = base === undefined ? undefined : blockProps(base, env.source, 'Notification_Label');
      const font = fontFrom(env.source.scheme, label?.get('font') ?? 'Default', env.screen);
      const color = colorOf(env.source.scheme, label?.get('fgcolor') ?? 'Label.TextColor', { r: 235, g: 226, b: 202, a: 255 });
      const plate = at('Notification_Background', { x: 0, y: 0, w: 140, h: 44 });
      const iconAt = at('Notification_Icon', { x: 7, y: 9, w: 20, h: 20 });
      const labelAt = at('Notification_Label', { x: 30, y: 9, w: 200, h: 20 });
      // XRES: horizontal units.
      const xres = (v: number) => (v * env.screen.w) / 640;
      const wide = env.textWidth(parts.text, font);
      const end = xres(8) + xres(3) * (wide / 184);
      const total = Math.trunc(end + iconAt.w + xres(5) + wide + end);
      const left = Math.trunc(panel.x + (panel.w - total) / 2);
      const ops: DrawOp[] = [
        { t: 'image', rect: { x: left, y: plate.y, w: total, h: plate.h }, path: parts.plate },
        textAt(Math.trunc(left + end + iconAt.w + xres(5)), labelAt.y + Math.trunc((labelAt.h - Math.round(font.px)) / 2), wide, parts.text, font, color),
      ];
      const node = icon && iconNode(env, 'NotificationPanel/icon', icon, { ...iconAt, x: Math.trunc(left + end) });
      const box: Rect = { x: left, y: plate.y, w: total, h: Math.max(plate.h, labelAt.y + labelAt.h - plate.y) };
      return [elementNode('NotificationPanel/plate', box, ops), ...(node ? [node] : [])];
    },
  };
}

/** `CCenterStringLabel`: one message in the middle of the screen's upper half, for two seconds. */
function centerElement(env: ElementEnv): HudElement | null {
  const m = env.state.center.filter((c) => c.kind === 'center').pop();
  if (!m || env.state.now - m.at >= CENTER_TIME) return null;
  return {
    id: 'CenterPrint',
    key: [m.id, env.screen.w, env.screen.h].join('|'),
    z: 0,
    build() {
      const font = fontFrom(env.source.scheme, 'Trebuchet24', env.screen);
      const lineH = Math.round(font.px);
      const lines = localize(env.source.strings, m.text.replace(/^#/, ''), m.text).split('\n');
      const box = Math.trunc(env.screen.h * 0.3);
      const top = Math.trunc(env.screen.h * 0.35 - box / 2) + Math.trunc((box - lines.length * lineH) / 2);
      return lines.map((text, i) => {
        const w = env.textWidth(text, font);
        const x = Math.trunc((env.screen.w - w) / 2);
        const y = top + i * lineH;
        return elementNode(`CenterPrint/${i}`, { x, y, w: w + 4, h: lineH + 4 }, [textAt(x, y, w, text, font, { r: 255, g: 255, b: 255, a: 255 })]);
      });
    },
  };
}

const faded = (c: Rgba, by: number): Rgba => ({ ...c, a: Math.round(c.a * by) });

/** `CHudMenu`: numbered lines on a black plate, down the left edge at half height; fades out for a second. */
function menuElement(env: ElementEnv): HudElement | null {
  const { menu } = env.ui;
  const items = menu ?? env.uiAt.lastMenu;
  if (!items?.length) return null;
  const lines = items.map((l, i) => `${i === items.length - 1 ? 0 : i + 1}. ${localize(env.source.strings, l.token, l.text)}`);
  const since = env.state.now - env.uiAt.menuClosed;
  const alpha = menu ? 1 : env.still || since >= MENU_FADE || since < 0 ? 0 : Math.ceil((1 - since / MENU_FADE) * 10) / 10;
  if (alpha <= 0) return null;
  const { props } = layoutBlock(env, 'HudMenu', { wide: '640', tall: '480', zpos: '1' });
  return {
    id: 'HudMenu',
    key: [alpha, env.screen.w, env.screen.h, ...lines].join('|'),
    z: props.num('zpos', 1),
    build(): PanelNode[] {
      const s = env.source.scheme;
      const font = fontFrom(s, props.get('itemfont') ?? 'Default', env.screen);
      const plate = colorOf(s, props.get('menuboxcolor') ?? 'MenuBoxBg', { r: 0, g: 0, b: 0, a: 100 });
      const color = colorOf(s, props.get('itemcolor') ?? 'ItemColor', { r: 255, g: 167, b: 42, a: 200 });
      // `CHudMenu::Paint` counts in pixels: 20 from the edge, 10 around the lines.
      const lineH = Math.round(font.px);
      const wide = Math.max(...lines.map((l) => env.textWidth(l, font))) + 20;
      const tall = lines.length * lineH + 20;
      const y = Math.trunc((env.screen.h - tall) / 2);
      const box: Rect = { x: 10, y: y - 10, w: wide, h: tall };
      const ops: DrawOp[] = [{ t: 'rect', rect: box, fill: faded(plate, alpha), radius: 8 }];
      lines.forEach((l, i) => ops.push(textAt(20, y + i * lineH, env.textWidth(l, font), l, font, faded(color, alpha))));
      return [elementNode('HudMenu/lines', box, ops)];
    },
  };
}

export function hudElements(env: ElementEnv): HudElement[] {
  return [...viewElements(env), weaponElement(env), chatElement(env), killFeedElement(env), notificationElement(env), centerElement(env), menuElement(env)].filter((e) => e !== null);
}
