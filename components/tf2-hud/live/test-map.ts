/** Which map a HUD test opens: `itemtest`, TF2's own test map, where it is published; else a small one that is. */

import { fetchGameJson } from '@/lib/tf2-game/assets/urls';
import type { MapIndex } from '@/lib/tf2-game/assets/map-manifest';
import { TF2_MAPS, TF2_TEST_MAPS } from '@/lib/tf2-game/data/maps';

/** Tried in order: the test map, then the lightest downloads. */
const PREFERRED: readonly string[] = [...TF2_TEST_MAPS.map((m) => m.name), 'ctf_turbine', 'koth_viaduct'];

/** The published TF2 maps, the preferred first; [] when the list cannot be read. */
export async function publishedTestMaps(): Promise<string[]> {
  const index = await fetchGameJson<MapIndex>('maps/index.json').catch(() => null);
  const has = new Set(Object.keys(index?.maps ?? {}));
  const all = [...new Set([...PREFERRED, ...TF2_MAPS.map((m) => m.name)])];
  return all.filter((m) => has.has(m));
}
