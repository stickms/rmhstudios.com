/** Every file the live mode's screens read beyond the in-game HUD, loaded with a live HUD (custom-hud/renderer.ts). */

import { GAME_MENU_FILES } from '../menus/game-menu';
import { FLOW_FILES } from './flow-scene';
import { LOADING_FILES } from './loading-files';
import { MAIN_MENU_FILES } from './main-menu';
import { MENU_SCREEN_FILES } from './menu-screens';

export const LIVE_FILES: readonly string[] = [...FLOW_FILES, ...GAME_MENU_FILES, ...MAIN_MENU_FILES, ...LOADING_FILES, ...MENU_SCREEN_FILES];
