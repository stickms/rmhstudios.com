/**
 * `CIconPanel`: a panel whose `icon` names a rectangle of a sheet (`scripts/mod_textures.txt`), not a texture.
 * The scene builder knows only textures, so the panel is left empty and the icon is drawn over it. One the
 * list lacks keeps what the builder makes of it.
 */

import type { Rgba } from '@/lib/tf2-hud/scheme/scheme';
import { iconOp, iconsOf } from './building-panels';
import type { Drawing } from './draw';
import { MOD_TEXTURES_FILE, modTextures, type HudIcon } from './mod-textures';
import type { SceneSource } from './scene';

const WHITE: Rgba = { r: 255, g: 255, b: 255, a: 255 };
const EMPTY = { icon: '', image: '' } as const;

function iconOf(source: SceneSource | undefined, file: string, name: string): { icon: HudIcon; color?: string } | undefined {
  const ref = source && iconsOf(source, file).get(name.toLowerCase());
  const icon = source && ref?.icon && modTextures(source.readText(MOD_TEXTURES_FILE)).get(ref.icon);
  return icon ? { icon, color: ref?.color } : undefined;
}

export const iconOverride = (source: SceneSource | undefined, file: string, name: string) =>
  iconOf(source, file, name) ? EMPTY : undefined;

export function iconDrawing(source: SceneSource | undefined, file: string, name: string): Drawing | undefined {
  const own = iconOf(source, file, name);
  if (!own) return undefined;
  return {
    key: `${own.icon.path}${own.icon.x},${own.icon.y}${own.color ?? ''}`,
    layers: (at, brush) => {
      const tint = own.color ? brush.color(own.color, WHITE) : undefined;
      return [{ ops: [iconOp(own.icon, at, tint)], clip: at }];
    },
  };
}
