/**
 * A dialog of the engine's own (vgui `Frame`: the loading box, Achievements, Developer Commentary, the bug
 * reporter): laid out in pixels, whatever the screen's height, in the engine's scheme (sourcescheme.res)
 * instead of the HUD's, with the title `Frame::PaintBackground` writes. Pure; tested with the screens that
 * use it.
 */

import { buildScene, parseCached } from '@/lib/tf2-hud/scene/build';
import type { DrawOp, PanelNode, Scene } from '@/lib/tf2-hud/scene/types';
import { propsOf } from '@/lib/tf2-hud/kv/props';
import { pickFont, resolveColor, EMPTY_SCHEME, parseScheme, type Rgba, type Scheme } from '@/lib/tf2-hud/scheme/scheme';
import { baseContext } from '../custom-hud/menus';
import type { SceneSource } from '../custom-hud/scene';
import { emptyHudState } from '../hud-state';
import { text, type Common, type Runtime } from './flow-scene';
import { DIALOG_SCHEME_BASE, DIALOG_SCHEME_FILE } from './loading-files';

const merged = <T>(base: ReadonlyMap<string, T>, over: ReadonlyMap<string, T>) => new Map([...base, ...over]);
/** The engine's dialogs' own scheme: a HUD may bring one, on top of the base Valve's is written over. */
function dialogScheme(source: SceneSource): Scheme {
  const parse = (file: string) => {
    const src = source.readText(file);
    return src === undefined ? EMPTY_SCHEME : parseScheme(src, source.env);
  };
  const base = parse(DIALOG_SCHEME_BASE);
  const own = parse(DIALOG_SCHEME_FILE);
  return {
    colors: merged(base.colors, own.colors),
    colorNames: merged(base.colorNames, own.colorNames),
    base: merged(base.base, own.base),
    fonts: merged(base.fonts, own.fonts),
    fontNames: merged(base.fontNames, own.fontNames),
    borders: merged(base.borders, own.borders),
    customFontFiles: own.customFontFiles,
  };
}

export interface EngineDialog {
  title: readonly [token: string, words: string];
  /** Its corner on the screen for its size; absent: the middle. */
  place?: (w: number, h: number) => { x: number; y: number };
  /** What the code sets, by lower-case panel name. */
  set?: Readonly<Record<string, Runtime>>;
  /** More than the file says, over a panel (a progress bar's segments, a list's rows). */
  extra?: (node: PanelNode, color: (key: string) => Rgba, scheme: Scheme) => DrawOp[];
}

/** Null when there is no such file. */
export function buildEngineDialog(input: Common, file: string, dialog: EngineDialog): Scene | null {
  const { source, screen } = input;
  const src = source.readText(file);
  const frameNode = src === undefined ? undefined : parseCached(src).roots.find((r) => r.children)?.children?.find((c) => c.children);
  if (!frameNode) return null;
  const frameName = frameNode.key.text.toLowerCase();
  const frame = propsOf(frameNode, { env: source.env });
  const scheme = dialogScheme(source);
  const w = frame.num('wide', 380);
  const h = frame.num('tall', 112);
  const place = dialog.place?.(w, h) ?? { x: Math.round((screen.w - w) / 2), y: Math.round((screen.h - h) / 2) };
  // One unit to a pixel: the dialog is no part of the HUD's 480 lines.
  const ctx = baseContext({ state: emptyHudState(), source: { ...source, scheme }, screen: { w: screen.w, h: 480 }, file }, new Map());
  ctx.armedId = input.hover;
  ctx.overridesFor = (_file, path) => {
    const name = path[path.length - 1]?.toLowerCase() ?? '';
    return name === frameName
      ? {
          controlname: 'EditablePanel',
          xpos: String(Math.max(0, place.x)),
          ypos: String(Math.max(0, place.y)),
          border: 'FrameBorder',
          bgcolor_override: 'Frame.BgColor',
          title: '',
        }
      : dialog.set?.[name];
  };
  const scene = buildScene(ctx, [file]);
  const color = (key: string) => resolveColor(scheme, key) ?? { r: 255, g: 255, b: 255, a: 255 };
  const nodes = scene.nodes.map((n): PanelNode => {
    if (!n.shown) return n;
    const more = dialog.extra?.(n, color, scheme) ?? [];
    if (n.name.toLowerCase() === frameName) {
      const font = pickFont(scheme, scheme.base.get('frametitlebar.font') ?? 'DefaultLarge', 480);
      more.push({
        t: 'text',
        rect: { x: n.rect.x + (Number(scheme.base.get('frame.titletextinsetx')) || 28), y: n.rect.y + 9, w: w - 72, h: font?.px ?? 18 },
        text: text(source, ...dialog.title),
        color: color('FrameTitleBar.TextColor'),
        fontName: font?.def.name ?? 'Tahoma',
        px: font?.px ?? 18,
        weight: font?.def.weight ?? 400,
        italic: false,
        underline: false,
        outline: false,
        dropshadow: false,
        align: 'left',
        valign: 'top',
        wrap: false,
        insetX: 0,
        insetY: 0,
      });
    }
    return more.length ? { ...n, ops: [...n.ops, ...more] } : n;
  });
  return { ...scene, nodes };
}
