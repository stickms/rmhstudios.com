/**
 * What Hearthworks in Rust takes from the TypeScript game as data (`pnpm games:tables hearthworks`): each entry is
 * written to `data/<name>.json`. A list keeps the order of the TypeScript's ids: the Rust enums count the same way.
 * The menu's drawings and the icons are what React draws, as markup.
 */
import { createElement, type FunctionComponent } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import {
  ChevronRight,
  CookingPot,
  Cog,
  Coins,
  Cloud,
  Crosshair,
  Droplet,
  Droplets,
  Factory,
  Flame,
  Footprints,
  Hammer,
  Hand,
  Handshake,
  Heart,
  House,
  Landmark,
  LogOut,
  Map as MapIcon,
  Menu,
  MousePointer2,
  RotateCcw,
  Route,
  Shirt,
  Smile,
  Sprout,
  Store,
  Trash2,
  Trees,
  Users,
  UsersRound,
  Waves,
  Wheat,
  Wind,
  Zap,
} from 'lucide-react';
import { MenuBackdrop, MenuFront, MenuStage } from '@/features/hearthworks/ui/MenuArt';
import { PROCEDURAL_MODELS } from '@/features/hearthworks/engine/art/models';
import { PALETTE } from '@/features/hearthworks/engine/art/palette';
import { SKIN_LOOKS } from '@/features/hearthworks/engine/skins/looks';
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

const draw = (of: FunctionComponent) => renderToStaticMarkup(createElement(of));

/** An icon by the name the Rust has for it: what is inside its `svg`, and its classes. */
const ICONS = {
  ChevronRight,
  CookingPot,
  Cog,
  Coins,
  Cloud,
  Crosshair,
  Droplet,
  Droplets,
  Factory,
  Flame,
  Footprints,
  Hammer,
  Hand,
  Handshake,
  Heart,
  House,
  Landmark,
  LogOut,
  Map: MapIcon,
  Menu,
  MousePointer2,
  RotateCcw,
  Route,
  Shirt,
  Smile,
  Sprout,
  Store,
  Trash2,
  Trees,
  Users,
  UsersRound,
  Waves,
  Wheat,
  Wind,
  Zap,
};
const icons = Object.fromEntries(
  Object.entries(ICONS).map(([name, icon]) => {
    const svg = renderToStaticMarkup(createElement(icon));
    const [, classes, inner] = /class="([^"]*)"[^>]*>(.*)<\/svg>$/.exec(svg)!;
    return [name, [classes, inner]];
  }),
);

export default {
  icons,
  palette: PALETTE,
  models: Object.fromEntries(Object.entries(PROCEDURAL_MODELS).map(([id, spec]) => [id, spec.parts])),
  looks: SKIN_IDS.map((id) => ({ id, ...SKIN_LOOKS[id] })),
  art: {
    backdrop: draw(MenuBackdrop),
    stage: draw(MenuStage),
    front: draw(MenuFront),
  },
  buildings: listed(BUILDING_IDS, BUILDINGS),
  crops: listed(CROP_IDS, CROPS),
  items: listed(ITEM_IDS, ITEMS),
  recipes: Object.entries(RECIPES).map(([id, recipe]) => ({
    id,
    ...recipe,
    inputs: pairs(recipe.inputs),
  })),
  weapons: listed(WEAPON_IDS, WEAPONS),
  officers: listed(OFFICER_KINDS, OFFICERS),
  zones: listed(ZONE_IDS, ZONES),
  utilities: listed(UTILITY_IDS, UTILITIES),
  events: listed(CITY_EVENT_IDS, CITY_EVENTS),
  milestones: MILESTONES,
  skins: listed(SKIN_IDS, SKINS),
};
