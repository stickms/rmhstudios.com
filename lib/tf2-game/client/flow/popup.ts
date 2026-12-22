/** A menu that drops from a button or a drop-down's box (`vgui::Menu`), as a file made for the scene. Pure. */

import { screenScale, type Rect } from '@/lib/tf2-hud/layout/geometry';
import { pickFont } from '@/lib/tf2-hud/scheme/scheme';
import type { Common } from './fill';

export const POPUP_FILE = 'resource/ui/_rmh_dropped_menu.res';
const quoted = (s: string) => `"${s.replace(/["\\\r\n]/g, ' ')}"`;

export interface PopupItem {
  label: string;
  command: string;
}

interface PopupLook {
  font?: string;
  /** One row's height, in the file's units. */
  row?: number;
  /** As wide as the box it drops from, against its left edge. */
  under?: boolean;
}

/** The menu's panels: at the button it was opened from, kept on the screen. */
export function popupFile({ source, screen }: Common, items: readonly PopupItem[], from: Rect, look: PopupLook = {}): string {
  const { font = 'HudFontMediumSecondary', row = 22, under = false } = look;
  const scale = screenScale(screen);
  const px = pickFont(source.scheme, font, screen.h)?.px ?? 24;
  // No text is measured here: a letter of these fonts is about half as wide as it is tall.
  const words = Math.ceil((Math.max(...items.map((i) => i.label.length)) * px * 0.5) / scale) + 20;
  const wide = under ? Math.max(words, from.w / scale) : words;
  const tall = items.length * row + 8;
  const x = Math.min(under ? from.x : from.x + from.w / 2, screen.w - wide * scale) / scale;
  const y = Math.min(from.y + from.h, screen.h - tall * scale) / scale;
  const rows = items.map(
    (item, i) => `"Item${i}" { "ControlName" "CExButton" "fieldName" "Item${i}" "xpos" "4" "ypos" "${4 + i * row}" "zpos" "2"
      "wide" "${wide - 8}" "tall" "${row}" "visible" "1" "enabled" "1" "labelText" ${quoted(item.label)} "command" "${item.command}"
      "font" "${font}" "textAlignment" "west" "textinsetx" "6" "border_default" "" "border_armed" ""
      "defaultFgColor_override" "Menu.TextColor" "defaultBgColor_override" "Menu.BgColor"
      "armedFgColor_override" "Menu.ArmedTextColor" "armedBgColor_override" "Menu.ArmedBgColor" }`,
  );
  return `"${POPUP_FILE}" { "RmhMenuPopup" { "ControlName" "EditablePanel" "fieldName" "RmhMenuPopup" "xpos" "${x}" "ypos" "${y}" "zpos" "30000"
    "wide" "${wide}" "tall" "${tall}" "visible" "1" "enabled" "1" "paintbackground" "1" "border" "NotificationDefault"
    ${rows.join('\n')} } }`;
}
