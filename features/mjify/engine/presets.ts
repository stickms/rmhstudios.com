/** The five built-in presets: site game art solved onto Marlon Jack at build time (scripts/mjify/build-presets.ts). */
import altairBin from '../assets/presets/altair.bin?url';
import altairPng from '../assets/presets/altair.png?url';
import cursedLogicBin from '../assets/presets/cursed-logic.bin?url';
import cursedLogicPng from '../assets/presets/cursed-logic.png?url';
import dreamRiftBin from '../assets/presets/dream-rift.bin?url';
import dreamRiftPng from '../assets/presets/dream-rift.png?url';
import hearthworksBin from '../assets/presets/hearthworks.bin?url';
import hearthworksPng from '../assets/presets/hearthworks.png?url';
import nightrailBin from '../assets/presets/nightrail.bin?url';
import nightrailPng from '../assets/presets/nightrail.png?url';
import { decodeAssignments, loadImageUrl } from './image';
import type { BuiltinPresetRef, Preset } from './types';

const SIDE = 128;

export const BUILTIN_PRESETS: readonly BuiltinPresetRef[] = [
  { id: 'altair', name: 'Altair', sourceUrl: altairPng, assignmentsUrl: altairBin },
  { id: 'hearthworks', name: 'Hearthworks', sourceUrl: hearthworksPng, assignmentsUrl: hearthworksBin },
  { id: 'nightrail', name: 'Nightrail', sourceUrl: nightrailPng, assignmentsUrl: nightrailBin },
  { id: 'dream-rift', name: 'Dream Rift', sourceUrl: dreamRiftPng, assignmentsUrl: dreamRiftBin },
  { id: 'cursed-logic', name: 'Cursed Logic', sourceUrl: cursedLogicPng, assignmentsUrl: cursedLogicBin },
];

export async function loadBuiltinPreset(ref: BuiltinPresetRef): Promise<Preset> {
  const [image, response] = await Promise.all([loadImageUrl(ref.sourceUrl), fetch(ref.assignmentsUrl)]);
  if (!response.ok) throw new Error(`preset ${ref.id}: assignments unavailable`);
  const assignments = decodeAssignments(new Uint8Array(await response.arrayBuffer()));
  if (image.width !== SIDE || image.height !== SIDE || assignments.length !== SIDE * SIDE) {
    throw new Error(`preset ${ref.id}: unexpected size`);
  }
  return { id: ref.id, name: ref.name, side: SIDE, source: image.data, assignments, builtin: true };
}
