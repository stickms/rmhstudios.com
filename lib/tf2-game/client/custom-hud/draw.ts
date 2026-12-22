/**
 * What the game's own code draws over a HUD's panel files: the portraits of the match bar, the control
 * point icons, a swoop over the cart. `scene.ts` lays the panel files out with the editor's builder; a
 * `Drawing` adds to one of their panels, and `layerElement` makes an element of its own (`elements.ts`) for
 * what has no panel file or whose place the code computes. `Brush` makes the draw operations.
 */

import { activeEntries, propsOf, type Props } from '@/lib/tf2-hud/kv/props';
import type { KvNode } from '@/lib/tf2-hud/kv/types';
import { layoutRect, screenScale, type Rect, type Screen } from '@/lib/tf2-hud/layout/geometry';
import { imagePath, parseCached, substituteLabel } from '@/lib/tf2-hud/scene/build';
import type { DrawOp, HAlign, ImageOp, PanelNode, TextOp, VAlign } from '@/lib/tf2-hud/scene/types';
import { pickFont, resolveColor, type Rgba } from '@/lib/tf2-hud/scheme/scheme';
import { elementNode, type HudElement } from './elements';
import type { SceneSource } from './scene';

/** Draw operations with their own clip (screen pixels) and opacity (0–1). */
export interface Layer {
  ops: DrawOp[];
  clip?: Rect;
  alpha?: number;
}

/** Added to a panel of a file: over it and what is inside it, clipped to it. */
export interface Drawing {
  /** Everything the drawing reads: it is drawn again only when this changes. */
  key: string;
  /** Under this panel inside it (lower case), instead of over everything. */
  under?: string;
  layers: (at: Rect, brush: Brush) => Layer[];
}

export const TAN: Rgba = { r: 235, g: 226, b: 202, a: 255 };
export const BLACK: Rgba = { r: 0, g: 0, b: 0, a: 255 };
export const TEAM_FILL: Readonly<Record<number, Rgba>> = {
  0: { r: 124, g: 124, b: 124, a: 255 },
  2: { r: 184, g: 56, b: 59, a: 255 },
  3: { r: 88, g: 133, b: 162, a: 255 },
};

export const intersection = (a: Rect, b: Rect): Rect => {
  const x = Math.max(a.x, b.x);
  const y = Math.max(a.y, b.y);
  return { x, y, w: Math.max(0, Math.min(a.x + a.w, b.x + b.w) - x), h: Math.max(0, Math.min(a.y + a.h, b.y + b.h) - y) };
};

/** What a layer's operations cover inside its clip. */
function layerBounds(layer: Layer, clip: Rect): Rect | null {
  if (!layer.ops.length) return null;
  const x = Math.min(...layer.ops.map((o) => o.rect.x));
  const y = Math.min(...layer.ops.map((o) => o.rect.y));
  const r = Math.max(...layer.ops.map((o) => o.rect.x + o.rect.w));
  const b = Math.max(...layer.ops.map((o) => o.rect.y + o.rect.h));
  const seen = intersection({ x, y, w: r - x, h: b - y }, clip);
  return seen.w > 0 && seen.h > 0 ? seen : null;
}

/** `layers` as panels over `host`: clipped to `clip`, faded with it. */
export function layerNodes(host: PanelNode, layers: readonly Layer[], clip: Rect): PanelNode[] {
  return layers.flatMap((layer, i) => {
    const inside = layer.clip ? intersection(clip, layer.clip) : clip;
    const rect = layerBounds(layer, inside);
    if (!rect) return [];
    const alpha = (host.alpha ?? 1) * (layer.alpha ?? 1);
    return [
      {
        ...host,
        id: `${host.id}/${i}`,
        keyPath: [...host.keyPath, String(i)],
        control: 'Drawn',
        rect,
        isFrame: false,
        alpha: alpha < 1 ? alpha : undefined,
        parentId: host.id,
        clip: inside,
        command: undefined,
        ops: layer.ops,
      },
    ];
  });
}

/** An element of its own on the whole screen; `key` is everything `layers` reads. */
export function layerElement(id: string, z: number, key: string, brush: Brush, layers: (screen: Rect) => Layer[]): HudElement {
  const all: Rect = { x: 0, y: 0, w: brush.screen.w, h: brush.screen.h };
  return { id, z, key, clear: true, build: () => layerNodes(elementNode(id, all, [], { z }), layers(all), all) };
}

/** `RemapVal`, and `RemapValClamped` with `clamp`. */
export const remap = (v: number, a: number, b: number, c: number, d: number, clamp = false): number => {
  const t = a === b ? (v >= b ? 1 : 0) : (v - a) / (b - a);
  return c + (d - c) * (clamp ? Math.max(0, Math.min(1, t)) : t);
};

/** The block of a panel file under `path` (names under its top block), its keys as the engine reads them. */
export function propsAt(source: Pick<SceneSource, 'readText' | 'env' | 'minmode'>, file: string, ...path: string[]): Props | undefined {
  const text = source.readText(file);
  if (text === undefined) return undefined;
  let node: KvNode | undefined = parseCached(text).roots.find((n) => n.children);
  for (const name of path) {
    const want = name.toLowerCase();
    node = node && activeEntries(node, source.env).find((e) => e.children && e.key.text.toLowerCase() === want);
  }
  return node?.children ? propsOf(node, { env: source.env, minmode: source.minmode }) : undefined;
}

export interface TextStyle {
  font?: string;
  color?: Rgba;
  align?: HAlign;
  valign?: VAlign;
  /** `centerwrap`. */
  wrap?: boolean;
}

/** Makes the draw operations, in the HUD's scheme and at its scale. */
export class Brush {
  readonly scale: number;

  constructor(
    readonly source: SceneSource,
    readonly screen: Screen,
  ) {
    this.scale = screenScale(screen);
  }

  /** Virtual units → whole pixels, truncated toward zero (`GetProportionalScaledValue`). */
  px(v: number): number {
    return Math.trunc(v * this.scale + Math.sign(v) * 1e-9);
  }

  /** Where a block sits in its parent. */
  place(props: Props, parent: Rect): Rect {
    const r = layoutRect({ props, parent, scale: this.scale });
    return { x: parent.x + r.x, y: parent.y + r.y, w: r.w, h: r.h };
  }

  fill(rect: Rect, color: Rgba, radius = 0): DrawOp {
    return { t: 'rect', rect, fill: color, radius };
  }

  /** `raw` is rooted at `materials/vgui/`, as in a panel file (`../hud/…`). */
  image(raw: string, rect: Rect, extra: Partial<ImageOp> = {}): ImageOp {
    return { t: 'image', rect, path: imagePath(raw), ...extra };
  }

  /** A scheme colour by name, or `r g b a`. */
  color(name: string | undefined, fallback: Rgba = TAN): Rgba {
    return resolveColor(this.source.scheme, name) ?? fallback;
  }

  text(rect: Rect, words: string, style: TextStyle = {}): TextOp {
    const font = pickFont(this.source.scheme, style.font, this.screen.h);
    return {
      t: 'text',
      rect,
      text: words,
      color: style.color ?? TAN,
      fontName: font?.def.name ?? 'Verdana',
      px: font?.px ?? 12 * this.scale,
      weight: font?.def.weight ?? 400,
      italic: font?.def.italic ?? false,
      underline: font?.def.underline ?? false,
      outline: font?.def.outline ?? false,
      dropshadow: font?.def.dropshadow ?? false,
      align: style.align ?? 'center',
      valign: style.valign ?? 'middle',
      wrap: !!style.wrap,
      ...(style.wrap ? { centerWrap: true } : {}),
      insetX: 0,
      insetY: 0,
    };
  }

  /** `#Token` in the game's words. */
  words(raw: string, vars: ReadonlyMap<string, string> = NO_VARS): string {
    return substituteLabel(raw, vars, this.source.strings);
  }
}

const NO_VARS: ReadonlyMap<string, string> = new Map();
