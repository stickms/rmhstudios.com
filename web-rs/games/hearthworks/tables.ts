/**
 * What Hearthworks in Rust takes from the TypeScript game as data (`pnpm games:tables hearthworks`): each entry is
 * written to `data/<name>.json`. A list keeps the order of the TypeScript's ids: the Rust enums count the same way.
 */
import { BUILDINGS, BUILDING_IDS } from '@/features/hearthworks/engine/content/buildings';
import {
  CITY_EVENTS,
  CITY_EVENT_IDS,
  MILESTONES,
  UTILITIES,
  UTILITY_IDS,
  ZONES,
  ZONE_IDS,
} from '@/features/hearthworks/engine/content/city';
import { CROPS, CROP_IDS } from '@/features/hearthworks/engine/content/crops';
import { ITEMS, ITEM_IDS } from '@/features/hearthworks/engine/content/items';
import { RECIPES } from '@/features/hearthworks/engine/content/recipes';
import { OFFICERS, OFFICER_KINDS, WEAPONS, WEAPON_IDS } from '@/features/hearthworks/engine/content/weapons';
import { SKINS, SKIN_IDS } from '@/features/hearthworks/engine/skins/catalog';

const listed = <K extends string>(ids: readonly K[], of: Record<K, object>) => ids.map((id) => ({ id, ...of[id] }));
const pairs = (of: Partial<Record<string, number>>) => Object.entries(of);

export default {
  buildings: listed(BUILDING_IDS, BUILDINGS),
  crops: listed(CROP_IDS, CROPS),
  items: listed(ITEM_IDS, ITEMS),
  recipes: Object.entries(RECIPES).map(([id, recipe]) => ({ id, ...recipe, inputs: pairs(recipe.inputs) })),
  weapons: listed(WEAPON_IDS, WEAPONS),
  officers: listed(OFFICER_KINDS, OFFICERS),
  zones: listed(ZONE_IDS, ZONES),
  utilities: listed(UTILITY_IDS, UTILITIES),
  events: listed(CITY_EVENT_IDS, CITY_EVENTS),
  milestones: MILESTONES,
  skins: listed(SKIN_IDS, SKINS),
};
