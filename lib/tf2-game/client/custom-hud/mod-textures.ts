/**
 * `scripts/mod_textures.txt`: the HUD's icon names → a rectangle in a texture sheet (`CHud::LoadHudTextures`).
 *
 * The kill feed's weapons come in two kinds, dark-on-clear (`d_`) and light (`dneg_`, for the rows the local
 * player is in): `TextureFileRefs` names the key each kind's sheet is under and the prefix its icons get, so
 * one block becomes `d_minigun` and `dneg_minigun`. Icons drawn from a font are left out.
 */

import { kvChild, kvChildren, kvValue } from '@/lib/tf2-hud/kv/query';
import { parseCached } from '@/lib/tf2-hud/scene/build';

export const MOD_TEXTURES_FILE = 'scripts/mod_textures.txt';

export interface HudIcon {
  /** Extension-less project path of the sheet, as `ImageStore` takes it. */
  path: string;
  x: number;
  y: number;
  w: number;
  h: number;
}

const DEFAULT_REFS: readonly (readonly [string, string])[] = [
  ['dfile', 'd_'],
  ['dnegfile', 'dneg_'],
];

const cache = new Map<string, ReadonlyMap<string, HudIcon>>();

export function modTextures(text: string | undefined): ReadonlyMap<string, HudIcon> {
  if (text === undefined) return new Map();
  const hit = cache.get(text);
  if (hit) return hit;
  const out = new Map<string, HudIcon>();
  const root = parseCached(text).roots.find((n) => n.children);
  const refs = root && kvChild(root, 'TextureFileRefs');
  const prefixes: [string, string][] = refs
    ? kvChildren(refs).map((r) => [r.key.text.toLowerCase(), (kvValue(r, 'prefix') ?? '').toLowerCase()])
    : DEFAULT_REFS.map(([k, p]) => [k, p]);
  const data = root && kvChild(root, 'TextureData');
  for (const e of data ? kvChildren(data) : []) {
    if (!e.children) continue;
    const num = (k: string) => Number(kvValue(e, k) ?? 0) || 0;
    const at = { x: num('x'), y: num('y'), w: num('width'), h: num('height') };
    if (at.w <= 0 || at.h <= 0) continue;
    const name = e.key.text.toLowerCase();
    for (const [key, prefix] of [['file', ''] as [string, string], ...prefixes]) {
      const file = kvValue(e, key);
      if (file && !out.has(prefix + name))
        out.set(prefix + name, { path: `materials/${file.replace(/\\/g, '/').toLowerCase()}`, ...at });
    }
  }
  cache.set(text, out);
  if (cache.size > 4) cache.delete(cache.keys().next().value as string);
  return out;
}

/** `CHudBaseDeathNotice::GetIcon`: the light version of a `d_` icon when asked for and there is one. */
export function deathIcon(icons: ReadonlyMap<string, HudIcon>, name: string, inverted: boolean): HudIcon | undefined {
  return (inverted ? icons.get(`dneg_${name}`) : undefined) ?? icons.get(`d_${name}`) ?? icons.get(name);
}
