/**
 * HUD elements the game's code paints itself, with no panel file: the kill feed (`HudDeathNotice`), the chat
 * (`HudChat`), the voice menu (`HudMenu`). Their place, colours and fonts still come from the HUD —
 * `scripts/hudlayout.res` and the schemes — so they are built here from the same source as the panels
 * (scene.ts) and painted with them, on the one canvas.
 *
 * An element is a key and a builder: `InGameScene` calls `build` only when the key changes.
 */

import type { ImageStore } from '@/lib/tf2-hud/assets/images';
import type { AnimSnapshot } from '@/lib/tf2-hud/anim/style';
import { propsFromMap, type Props } from '@/lib/tf2-hud/kv/props';
import { layoutRect, screenScale, type Rect, type Screen } from '@/lib/tf2-hud/layout/geometry';
import { HUD_LAYOUT_FILE } from '@/lib/tf2-hud/scene/build';
import type { DrawOp, FitFont, PanelNode, TextOp } from '@/lib/tf2-hud/scene/types';
import { pickFont, resolveColor, type Rgba, type Scheme } from '@/lib/tf2-hud/scheme/scheme';
import type { HudState } from '../hud-state';
import type { HudIcon } from './mod-textures';
import { blockProps } from './block-props';
import type { SceneSource } from './scene';

/** What is open over the game, which the HUD state does not hold (it is the page's). */
export interface HudUi {
  /** The scoreboard is up: it locks every HUD element out (`LockRenderGroup("global")`). */
  scores: boolean;
  /** The chat's entry is open. */
  chat: 'all' | 'team' | null;
  /** A numbered menu (`CHudMenu`), the voice menus: its lines, 1 on, with Cancel on 0 after them. */
  menu: readonly HudMenuLine[] | null;
  /** The key bound to each action, as TF2 writes it (`MOUSE1`); null on touch. */
  keys?: ReadonlyMap<string, string> | null;
  /** The player's settings for what is drawn over the view; none where nothing is played (previews). */
  view?: { crosshair: { style: string; color: string; scale: number } | null; damageNumbers: boolean };
  /** The PDA menu that is up (null on touch, where the page has buttons for it). */
  pda?: HudPda | null;
}

export interface HudPda {
  kind: 'build' | 'destroy' | 'disguise';
  /** The team a Spy's disguises are shown for. */
  team: number;
}

/** The game's `#Token` (without the `#`) and the words for a HUD whose language files lack it. */
export interface HudMenuLine {
  token: string;
  text: string;
}

/** When the page's parts last opened and closed (HUD clock), for their fades. */
export interface HudUiTimes {
  chatOpened: number;
  chatClosed: number;
  menuClosed: number;
  /** The menu that is fading out. */
  lastMenu: readonly HudMenuLine[] | null;
}

export const NO_TIMES: HudUiTimes = { chatOpened: -1e9, chatClosed: -1e9, menuClosed: -1e9, lastMenu: null };

export const NO_UI: HudUi = { scores: false, chat: null, menu: null };

export interface HudElement {
  id: string;
  /** Everything `build` reads: the element is built again only when it changes. */
  key: string;
  z: number;
  /** Moves clear of the touch controls, as the panel files do. */
  clear?: boolean;
  build: () => PanelNode[];
}

export interface ElementEnv {
  state: HudState;
  ui: HudUi;
  uiAt: HudUiTimes;
  source: SceneSource;
  /** The chat's own scheme (`resource/chatscheme.res`). */
  chatScheme: Scheme;
  icons: ReadonlyMap<string, HudIcon>;
  screen: Screen;
  /** A text's width in screen pixels, as the painter lays it out. */
  textWidth: (text: string, font: FitFont) => number;
  images: Pick<ImageStore, 'get'> | null;
  anim: AnimSnapshot;
  /** Still motion: fades are left out. */
  still: boolean;
}

/** Virtual units → whole pixels (`GetProportionalScaledValue`, `YRES`). */
export const units = (env: Pick<ElementEnv, 'screen'>, n: number): number => Math.trunc(n * screenScale(env.screen));

export function fontFrom(scheme: Scheme, name: string | undefined, screen: Screen): FitFont {
  const f = pickFont(scheme, name, screen.h);
  return {
    fontName: f?.def.name ?? 'Verdana',
    px: f?.px ?? 12,
    weight: f?.def.weight ?? 400,
    italic: f?.def.italic ?? false,
    underline: f?.def.underline ?? false,
    outline: f?.def.outline ?? false,
    dropshadow: f?.def.dropshadow ?? false,
  };
}

/** An element's block in `hudlayout.res` with its rectangle on screen; `fallback` for a HUD whose file lacks it. */
export function layoutBlock(env: Pick<ElementEnv, 'source' | 'screen'>, name: string, fallback: Record<string, string>): { props: Props; rect: Rect } {
  const text = env.source.readText(HUD_LAYOUT_FILE);
  const own = text === undefined ? undefined : blockProps(text, env.source, name);
  const props = own ?? propsFromMap(fallback);
  return {
    props,
    rect: layoutRect({ props, parent: { x: 0, y: 0, w: env.screen.w, h: env.screen.h }, scale: screenScale(env.screen) }),
  };
}

/** The corners of a panel with `PaintBackgroundType` 2 (`Panel::DrawBox`). */
export const boxRadius = (screen: Screen): number => Math.max(8, Math.trunc(Math.trunc(8 * screenScale(screen)) / 2));

export const colorOf = (scheme: Scheme, raw: string | undefined, fallback: Rgba): Rgba => resolveColor(scheme, raw) ?? fallback;

/** One painted piece of an element. `rect` must cover everything `ops` draw (the painter repaints by it). */
export function elementNode(id: string, rect: Rect, ops: DrawOp[], more: Partial<PanelNode> = {}): PanelNode {
  return {
    id,
    file: HUD_LAYOUT_FILE,
    keyPath: ['Resource/HudLayout.res', id.split('/')[0]],
    name: id.split('/')[0],
    control: 'HudElement',
    rect,
    z: 0,
    visible: true,
    shown: true,
    isFrame: false,
    parentId: null,
    source: { start: 0, end: 0 },
    ops,
    ...more,
  };
}

/** Text drawn at a point, as `surface()->DrawUnicodeString` does: `width` is its measured width. */
export function textAt(x: number, y: number, width: number, text: string, font: FitFont, color: Rgba): TextOp {
  return {
    t: 'text',
    rect: { x, y, w: width + 2, h: Math.ceil(font.px) + 4 },
    text,
    color,
    ...font,
    align: 'left',
    valign: 'top',
    wrap: false,
    insetX: 0,
    insetY: 0,
  };
}

/**
 * An icon from its sheet, scaled to `rect`: the whole sheet drawn so that the icon lands there, clipped to it.
 * Null while the sheet is loading (its size says how far the rest of it reaches) or when it is missing.
 */
export function iconNode(env: Pick<ElementEnv, 'images'>, id: string, icon: HudIcon, rect: Rect): PanelNode | null {
  const sheet = env.images?.get(icon.path);
  if (!sheet) return null;
  const sx = rect.w / icon.w;
  const sy = rect.h / icon.h;
  return elementNode(
    id,
    rect,
    [
      {
        t: 'image',
        rect: { x: rect.x - icon.x * sx, y: rect.y - icon.y * sy, w: sheet.width * sx, h: sheet.height * sy },
        path: icon.path,
      },
    ],
    { clip: rect },
  );
}

/** Whether a sheet is there to draw, for an element's key. */
export const iconReady = (env: Pick<ElementEnv, 'images'>, icon: HudIcon | undefined): string => (icon && env.images?.get(icon.path) ? icon.path : '');
