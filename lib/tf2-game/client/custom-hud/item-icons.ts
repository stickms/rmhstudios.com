/**
 * The items' inventory pictures, as textures of the HUD. The game renders the item's model or this picture in a
 * `CItemModelPanel`; the HUD's own files never name them, so they are fetched from the loadout's icons when a
 * panel first asks. An item without one is drawn by its name alone.
 */

import { fetchFile } from '@/lib/core/fetch-file';
import { syncedIconUrl } from '@/lib/tf2-loadout/catalog-types';

const PREFIX = 'materials/rmh/items/';

export const itemIconPath = (defindex: number): string => `${PREFIX}${defindex}`;

const bytes = new Map<string, Uint8Array>();

/** The picture's bytes under the texture store's own name for it (`<path>.png`; the store reads the type from the bytes). */
export const itemIconBytes = (path: string): Uint8Array | undefined => bytes.get(path);

/** Fetches those of `paths` that are item pictures; returns the others. */
export async function ensureItemIcons(paths: readonly string[]): Promise<string[]> {
  const others: string[] = [];
  await Promise.all(
    paths.map(async (path) => {
      if (!path.startsWith(PREFIX)) {
        others.push(path);
        return;
      }
      const id = /^(\d+)\.png$/.exec(path.slice(PREFIX.length))?.[1];
      if (!id || bytes.has(path)) return;
      try {
        const res = await fetchFile(syncedIconUrl(id));
        if (res.ok) bytes.set(path, new Uint8Array(await res.arrayBuffer()));
      } catch {
        // Offline: the name is enough.
      }
    }),
  );
  return others;
}
