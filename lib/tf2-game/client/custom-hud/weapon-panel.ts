/**
 * `CHudWeaponSelection` in buckets (tf_hud_weaponselection.cpp): the weapons down the right edge, the marked one
 * larger and on the team's colour, each a `CItemModelPanel` with its picture, its name and the number of its key.
 */

import type { Rect } from '@/lib/tf2-hud/layout/geometry';
import type { DrawOp, PanelNode } from '@/lib/tf2-hud/scene/types';
import { borderOf, type Rgba } from '@/lib/tf2-hud/scheme/scheme';
import { TF_TEAM_BLUE } from '../../core/constants';
import type { HudWeaponSlot } from '../hud-state';
import { colorOf, elementNode, fontFrom, layoutBlock, textAt, units, type ElementEnv, type HudElement } from './elements';
import { itemIconPath } from './item-icons';
import { localize } from './menus';

const RED: Rgba = { r: 255, g: 0, b: 0, a: 255 };
const TAN: Rgba = { r: 251, g: 235, b: 202, a: 255 };

/** `ComputeSlotLayout`: `sizes` in virtual units, the result in pixels. */
export function slotLayout(
  count: number,
  marked: number,
  screen: { w: number; h: number },
  sizes: { small: [number, number]; large: [number, number]; gap: number; margin: number },
): Rect[] {
  const gap = sizes.gap;
  const total = Math.trunc((count - 1) * (sizes.small[1] + gap) + sizes.large[1]);
  let y = Math.trunc((screen.h - total) / 2);
  const right = Math.trunc(screen.w - gap - sizes.margin);
  return Array.from({ length: count }, (_, i) => {
    const [w, h] = i === marked ? sizes.large : sizes.small;
    const at: Rect = { x: Math.trunc(right - (w + gap)), y, w: Math.trunc(w), h: Math.trunc(h) };
    y = Math.trunc(y + h + gap);
    return at;
  });
}

export function weaponElement(env: ElementEnv): HudElement | null {
  const sel = env.state.weaponSelection;
  const local = env.state.local;
  if (!sel || !local?.alive || !sel.weapons.length) return null;
  const { props } = layoutBlock(env, 'HudWeaponSelection', {});
  const u = (key: string, fallback: number) => units(env, props.num(key.toLowerCase(), fallback));
  const marked = sel.weapons.findIndex((w) => w.slot === sel.selected);
  const icons = sel.weapons.map((w) => !!env.images?.get(itemIconPath(w.defindex)));
  const blue = local.team === TF_TEAM_BLUE;
  return {
    id: 'HudWeaponSelection',
    key: [
      ...sel.weapons.map((w, i) => `${w.slot}:${w.defindex}:${w.name}:${!!w.empty}:${icons[i]}`),
      marked,
      sel.demo,
      blue,
      env.screen.w,
      env.screen.h,
    ].join('|'),
    z: props.num('zpos', 0),
    clear: true,
    build() {
      const places = slotLayout(sel.weapons.length, marked, env.screen, {
        small: [u('SmallBoxWide', 72), u('SmallBoxTall', 54)],
        large: [u('LargeBoxWide', 110), u('LargeBoxTall', 77)],
        gap: u('BoxGap', 4),
        margin: u('RightMargin', 0),
      });
      const number = fontFrom(env.source.scheme, props.get('numberfont') ?? 'HudSelectionText', env.screen);
      const numberColor = colorOf(env.source.scheme, props.get('numbercolor') ?? 'SelectionNumberFg', TAN);
      const xres = (n: number) => (n * env.screen.w) / 640;
      const yres = (n: number) => (n * env.screen.h) / 480;
      return sel.weapons.map((w: HudWeaponSlot, i): PanelNode => {
        const at = places[i];
        const on = i === marked;
        const ops: DrawOp[] = [];
        const border = borderOf(env.source.scheme, on ? (blue ? 'TFFatLineBorderBlueBG' : 'TFFatLineBorderRedBG') : 'TFFatLineBorder');
        if (border?.image)
          ops.push({
            t: 'image',
            rect: at,
            path: `materials/${border.image.name.replace(/^\.\.\//, '')}`.toLowerCase(),
            nine: {
              src: border.image.srcCorner,
              draw: [units(env, border.image.drawCorner[0]), units(env, border.image.drawCorner[1])],
            },
          });
        if (icons[i]) {
          const side = at.h;
          ops.push({
            t: 'image',
            rect: { x: at.x + Math.trunc((at.w - side) / 2), y: at.y + units(env, 5) - Math.trunc(units(env, 5) / 2), w: side, h: side },
            path: itemIconPath(w.defindex),
          });
        }
        ops.push(...nameOps(env, w.name, at));
        if (on && w.empty) {
          const text = localize(env.source.strings, 'TF_OUT_OF_AMMO', 'OUT OF AMMO');
          const font = fontFrom(env.source.scheme, props.get('textfont') ?? 'HudSelectionText', env.screen);
          const wide = env.textWidth(text, font);
          ops.push(textAt(Math.trunc(at.x + at.w / 2 - wide / 2), at.y + u('ErrorYPos', 48), wide, text, font, RED));
        }
        if (!sel.demo) {
          const text = String(w.slot + 1);
          const x = on ? at.x + at.w - xres(5) : at.x + u('SmallBoxWide', 72) - xres(5);
          ops.push(
            textAt(
              Math.trunc(x - u('SelectionNumberXPos', 12)),
              Math.trunc(at.y + yres(5) + u('SelectionNumberYPos', 4)),
              env.textWidth(text, number),
              text,
              number,
              numberColor,
            ),
          );
        }
        return elementNode(`HudWeaponSelection/${w.slot}`, at, ops, { clip: at });
      });
    },
  };
}

/** `CItemModelPanel::ResizeLabels` and `PerformLayout`: the largest of three fonts the name fits in, above the bottom edge. */
function nameOps(env: ElementEnv, name: string, at: Rect): DrawOp[] {
  if (!name) return [];
  // ATTRIB_LABEL_INDENT: XRES( 5 ) each side.
  const room = at.w - Math.trunc((5 * env.screen.w) / 640) * 2;
  const fonts = ['ItemFontNameLarge', 'ItemFontNameSmall', 'ItemFontNameSmallest'].map((f) => fontFrom(env.source.scheme, f, env.screen));
  const font = fonts.find((f) => env.textWidth(name, f) <= room) ?? fonts[fonts.length - 1];
  const lines: string[] = [];
  for (const word of name.split(' ')) {
    const last = lines[lines.length - 1];
    const joined = last === undefined ? word : `${last} ${word}`;
    if (last !== undefined && env.textWidth(joined, font) <= room) lines[lines.length - 1] = joined;
    else lines.push(word);
  }
  const tall = Math.round(font.px);
  const top = at.y + at.h - lines.length * tall - Math.trunc((8 * env.screen.h) / 480);
  return lines.map((line, i) => {
    const wide = env.textWidth(line, font);
    return textAt(Math.trunc(at.x + (at.w - wide) / 2), top + i * tall, wide, line, font, TAN);
  });
}
