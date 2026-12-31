/**
 * The catalog's square app icons (1024x1024 WebP, rounded corners baked in) under `public/images/games/icons/`.
 * Client-safe plain data, like the rest of the catalog.
 *
 * Most catalog entries predate `iconPath`, so the icon a game or app has is found by its id here, and an entry's own
 * `iconPath` wins when it sets one. `lib/__tests__/catalog-icons.test.ts` keeps this list equal to the directory, so a
 * new icon file cannot go unused and a listed one cannot 404.
 */
export const CATALOG_ICON_IDS: ReadonlySet<string> = new Set([
  'altair',
  'csgo',
  'cursed-logic',
  'daily-puzzles',
  'dream-rift',
  'dunesday',
  'gabriels-horn',
  'half-life-2',
  'hearthworks',
  'house-always-wins',
  'industrial-messiah',
  'keelsong',
  'kowloon-knockout',
  'laundry-sort',
  'mjify',
  'neon-driftway',
  'nightrail',
  'portal',
  'rmexchange',
  'rmh-tf2',
  'rmh-tf2-hud',
  'rmh-tf2-loadout',
  'rmhbox',
  'rmhcalculator',
  'rmhcharacters',
  'rmhcode',
  'rmhconnections',
  'rmhdle',
  'rmhhomes',
  'rmhladder',
  'rmhmusic',
  'rmhstrategies',
  'rmhstudio',
  'rmhstudy',
  'rmhtube',
  'rmhtype',
  'signal-forge',
  'slice-it',
  'synapse-storm',
  'temple-of-joy',
  'vega',
  'velum2099',
  'versecraft',
  'void-breaker',
]);

/** The square icon for a catalog entry, or undefined when it has none (the slot then falls back to a letter glyph). */
export function catalogIconPath(entry: { id: string; iconPath?: string }): string | undefined {
  if (entry.iconPath) return entry.iconPath;
  return CATALOG_ICON_IDS.has(entry.id) ? `/images/games/icons/${entry.id}.webp` : undefined;
}
