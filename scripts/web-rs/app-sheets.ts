/**
 * The stylesheets of the pages that are drawn outside the site's frame (web-rs/crates/{ladder,homes,cars}), in the order
 * React links them. Each entry is a built sheet's name and a string only that one of its namesakes holds. A page's
 * `route` names its entry here.
 */
export type Sheet = [name: string, holds: string];

const TIER: Sheet = ['app-tier', ''];
const SHARED: Sheet = ['index', '.vibe-app{'];

export const HOMES_SHEETS: Sheet[] = [TIER, ['homes', '@font-face'], ['homes', '.hm-root']];
export const LADDER_SHEETS: Sheet[] = [TIER, ['rmhladder', '@font-face'], ['rmhladder', '.lx-root']];
export const CARS_SHEETS: Sheet[] = [TIER, ['rmh-cars', '@font-face'], ['venture-fx', ''], ['rmh-cars', '.rmhc-root']];

export const APP_SHEETS: Record<string, Sheet[]> = {
  // Each page: the layout's sheets, its own, then what is shared.
  '/homes/': [...HOMES_SHEETS, SHARED],
  '/rmhladder/': [...LADDER_SHEETS, ['index', '.lxp-board'], SHARED],
  '/rmh-cars/ride': [...CARS_SHEETS, ['ride', ''], SHARED, ['anchored-menu', ''], ['maplibre', '']],
};
