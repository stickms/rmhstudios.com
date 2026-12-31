/** The files of the game's own HUD, some with holes in them, and a scene as both languages say it. */
import type { Scene } from '@/lib/tf2-hud/scene/types';
import { PC_ENV } from '@/lib/tf2-hud/scheme/cond';
import { parseScheme } from '@/lib/tf2-hud/scheme/scheme';
import type { Rect } from '@/lib/tf2-hud/layout/geometry';
import { base } from '../../tf2-hud/compare/base';
import type { Dice } from './dice';

export { base };
export const scheme = parseScheme(base('resource/clientscheme.res')!, PC_ENV);
export type Files = Record<string, string | null>;

/** Reads what a case has of its own, null for a file that is not there, and then the game's. */
export const reader = (files: Files) => (path: string) => (path in files ? (files[path] ?? undefined) : base(path));

export const SCREENS = [
  [1280, 720],
  [640, 480],
  [1920, 1080],
  [3440, 1440],
  [390, 844],
  [1024, 640],
] as const;
export const screen = (d: Dice) => {
  const [w, h] = d.pick(SCREENS);
  return { w, h };
};

/** Where in the file a panel is written is told in other units there, and is `tf2-hud`'s to compare. */
export const plain = (scene: Scene, places: readonly Rect[] = []) => ({
  ...scene,
  nodes: scene.nodes.map(({ source: _, ...node }) => ({
    ...node,
    ops: node.ops.map((op) => (op.t === 'image' ? { ...op, native: op.native || undefined } : op)),
  })),
  places,
});

/** Pairs of keys and values, a few of them under a condition. */
export const line = (d: Dice, key: string, value: string) =>
  `"${key}" "${value}"${d.chance(0.05) ? ` ${d.pick(['[$X360]', '[$WIN32]', '[!$OSX]'])}` : ''}`;
export const block = (key: string, inside: string[]) => `"${key}" { ${inside.join(' ')} }`;
export const some = <T>(d: Dice, from: readonly T[], share: number): T[] => from.filter(() => d.chance(share));
export const holed = (d: Dice, text: string) => {
  let out = text;
  for (let i = d.upTo(3); i >= 0; i--) {
    const at = d.upTo(out.length + 1);
    out = out.slice(0, at) + d.pick(['{', '}', '"', '//', ' x ', '']) + out.slice(at + d.upTo(9));
  }
  return out;
};
