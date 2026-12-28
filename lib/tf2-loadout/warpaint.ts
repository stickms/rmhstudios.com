/**
 * War paints: a kit's pattern script, the textures it reads, and which paint an equipped weapon shows. The
 * compositor that turns a script into a texture is warpaint-compose.ts, which only the worker loads.
 */

import type { CatalogItem, LoadoutEntry } from './catalog-types';
import type { CatalogIndex } from './use-catalog';

export type Range = [number, number];

export interface TexParams {
  /** rotation, degrees */
  r?: Range;
  /** translate u, v (fractions of the texture) */
  u?: Range;
  v?: Range;
  /** scale_uv: how many times the pattern repeats across the weapon's texture */
  s?: Range;
  /** adjust_black, adjust_offset (0-255), adjust_gamma */
  b?: Range;
  o?: Range;
  g?: Range;
}

export type PaintNode =
  ['t', string, string | 0, TexParams] | ['m' | 'a', ...PaintNode[]] | ['l', ...PaintNode[]] | ['s', string, number[]];

export interface KitScript {
  v: 1;
  /** One tree per wear level, 1 (Factory New) to 5 (Battle Scarred). */
  w: (PaintNode | null)[];
}

/** The texture paths a wear level reads, so they can be loaded before the (synchronous) composite. */
export function texturesOf(node: PaintNode | null, into = new Set<string>()): Set<string> {
  if (!node) return into;
  if (node[0] === 't') {
    into.add(node[1]);
    if (node[2]) into.add(node[2]);
  } else if (node[0] === 's') {
    into.add(node[1]);
  } else {
    for (const child of node.slice(1) as PaintNode[]) texturesOf(child, into);
  }
  return into;
}

/** A small, fast, seedable generator (mulberry32). */
export function rng(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** The paint kits' file layout on the model routes. */
export const kitUrl = (script: string): string =>
  `/api/tf2-loadout/paintkits/kits/${encodeURIComponent(script.toLowerCase())}.json`;
export const kitTextureUrl = (path: string): string =>
  `/api/tf2-loadout/paintkits/tex/${path.split('/').map(encodeURIComponent).join('/')}.webp`;

/** A war paint on a weapon: the kit's pattern script, its wear level and seed. */
export interface WarPaint {
  script: string;
  wear: number;
  seed: number;
}

/**
 * The kit an equipped weapon is painted with: a decorated weapon's own (fixed), else the one the player
 * picked for a weapon that takes war paints.
 */
export const kitOf = (item: Pick<CatalogItem, 'sk'> | undefined, entry: LoadoutEntry) =>
  item?.sk ? item.sk.kit : entry.kit;

/** The war paint an equipped weapon shows, if it has a kit that exists for that weapon. */
export function warPaintOf(idx: Pick<CatalogIndex, 'item' | 'kit'>, entry: LoadoutEntry): WarPaint | undefined {
  const item = idx.item(entry.item);
  const kit = kitOf(item, entry);
  if (kit === undefined) return undefined;
  const script = item?.wk ? idx.kit(kit)?.w[item.wk] : undefined;
  return script
    ? {
        script,
        wear: entry.wear ?? 1,
        seed: entry.seed ?? 0,
      }
    : undefined;
}
