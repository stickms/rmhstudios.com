/**
 * Loads Harmonic's photographic material index (H7.1) before a level compiles. Missing index
 * (404, offline, malformed, tests) → `null`, and the client behaves exactly as before: the
 * procedural materials and texture cache.
 */
import { fetchGameJson } from '../../tf2-game/assets/urls';
import { HARMONIC_MATERIAL_LOOKUP } from '../assets';
import {
  PHOTO_INDEX_PATH,
  photoIndexSchema,
  photoMaterialLookup,
  photoTextureUrls,
  type PhotoIndex,
} from '../assets/photo';
import type { MaterialLookup } from '../compiler/materials';

export type PhotoIndexFetcher = () => Promise<unknown>;

const defaultFetch: PhotoIndexFetcher = () => fetchGameJson<unknown>(PHOTO_INDEX_PATH, 'harmonic');

/** The validated index, or null. Never throws. `fetchGameJson` caches a successful fetch per page. */
export async function loadPhotoIndex(fetchIndex: PhotoIndexFetcher = defaultFetch): Promise<PhotoIndex | null> {
  try {
    const raw = await fetchIndex();
    if (!raw) return null;
    const parsed = photoIndexSchema.safeParse(raw);
    return parsed.success && Object.keys(parsed.data.materials).length ? parsed.data : null;
  } catch {
    return null;
  }
}

/** What a level compiles with and textures from: the photo overlay when there is an index. */
export interface PhotoMaterials {
  lookup: MaterialLookup;
  /** `tex/<id>.webp` → URL for the photo textures (empty without an index). */
  textureUrls: Record<string, string>;
}

export function photoMaterials(index: PhotoIndex | null, base: MaterialLookup = HARMONIC_MATERIAL_LOOKUP): PhotoMaterials {
  if (!index) return { lookup: base, textureUrls: {} };
  return { lookup: photoMaterialLookup(base, index), textureUrls: photoTextureUrls(index) };
}
