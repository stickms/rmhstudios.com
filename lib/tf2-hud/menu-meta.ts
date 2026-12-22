/**
 * Meta for the `/tf2` menu. The menu is a page and not a catalog title: the game, the HUD editor and the loadout
 * previewer are each listed on their own, so `appRouteHead()` has no entry to read this from.
 */
export const TF2_MENU_META = {
  title: 'Team Fortress 2: the game, HUD editor and loadouts | RMH Studios',
  description: 'Play Team Fortress 2 in your browser, edit a HUD with a live preview, or preview a loadout in 3D.',
  path: '/tf2',
} as const;
