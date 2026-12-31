/** The lists of lib/tf2-loadout that Rust takes as data (`pnpm games:tables tf2-loadout`). */
import { QUALITIES, QUALITY_COLOR, RARITIES, TF_CLASSES } from '@/lib/tf2-loadout/catalog-types';
import { WEAR_NAMES } from '@/lib/tf2-loadout/fx';
import { KILLSTREAKERS, SHEENS } from '@/lib/tf2-loadout/killstreak';
import { MODEL_BUILDER_VERSION } from '@/lib/tf2-loadout/model-sync';
import { RARITY_STYLE } from '@/lib/tf2-loadout/rarity';
import { STOCK_ITEMS } from '@/lib/tf2-loadout/rules';

export default {
  lists: {
    stock: TF_CLASSES.map((cls) => STOCK_ITEMS[cls]),
    qualities: QUALITIES.map((quality) => QUALITY_COLOR[quality]),
    rarities: RARITIES.map((rarity) => RARITY_STYLE[rarity]),
    sheens: SHEENS,
    streakers: KILLSTREAKERS,
    wear: WEAR_NAMES,
    builder: MODEL_BUILDER_VERSION,
  },
};
