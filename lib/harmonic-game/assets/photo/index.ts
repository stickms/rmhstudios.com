/**
 * Client-safe side of the photographic material channel (H7.1): where it lives, how its index
 * overlays the procedural material table, and which texture files it owns. No DOM, no Node.
 */
import type { MaterialInfo, MaterialLookup } from '../../compiler/materials';
import { normalizeHarmonicMaterial } from '../../compiler/materials';
import { gameAssetUrl } from '../../../tf2-game/assets/urls';
import type { PhotoIndex } from './schema';

export * from './schema';

/** `/api/harmonic-game/assets/<path>` — the channel route (app/routes/api/harmonic-game/assets/$.ts). */
export const harmonicAssetUrl = (path: string): string => gameAssetUrl(path, 'harmonic');

/** The channel's index, relative to the channel root. */
export const PHOTO_INDEX_PATH = 'photo/index.json';

/**
 * `base` with every material the index lists replaced by its photographic maps. Name, surface
 * property, translucency, nodraw and sky stay the procedural table's; a material the index does
 * not list is the base's, untouched.
 */
export function photoMaterialLookup(base: MaterialLookup, index: PhotoIndex): MaterialLookup {
  const cache = new Map<string, MaterialInfo>();
  return (raw) => {
    const name = normalizeHarmonicMaterial(raw);
    const hit = cache.get(name);
    if (hit) return hit;
    const info = base(name);
    const e = index.materials[name];
    const out: MaterialInfo =
      e && !info.nodraw && !info.sky
        ? {
            ...info,
            color: e.color,
            texture: e.texture,
            normal: e.normal,
            ...(e.rough ? { rough: e.rough } : {}),
            unitsPerRepeat: e.unitsPerRepeat,
            ...(e.envmask !== undefined ? { envmask: e.envmask } : {}),
            source: e.source,
          }
        : info;
    cache.set(name, out);
    return out;
  };
}

/** `tex/<id>.webp` → the channel URL, for every texture the index references. */
export function photoTextureUrls(index: PhotoIndex): Record<string, string> {
  const out: Record<string, string> = {};
  for (const e of Object.values(index.materials)) {
    for (const t of [e.texture, e.normal, e.rough]) {
      if (t) out[`tex/${t.id}.webp`] = harmonicAssetUrl(`tex/${t.id}.webp`);
    }
  }
  return out;
}
