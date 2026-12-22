import type { AppInfo } from '../types';

/**
 * One of the three titles RMH TF2 Hub was split into (2026-12-22), with `rmh-tf2-loadout` and the game `rmh-tf2`. It
 * keeps the hub's id, so the playtime, collections and favorites members already have stay with it.
 */
const entry: AppInfo = {
  id: 'rmh-tf2-hud',
  order: 55,
  title: 'TF2 HUD Editor',
  description: 'Edit a custom Team Fortress 2 HUD with a live preview, then download it ready to install.',
  longDescription:
    'TF2 HUD Editor starts from the TF2 default HUD, a community HUD or an uploaded zip, then lets you edit every .res file with a code editor and a visual inspector while a resolution-accurate canvas shows where each panel lands. Test any page with adjustable health, ammo, class and round state, validate fonts, colours and textures, run the game live with your HUD on it, and download a ready-to-install zip. Share finished HUDs in the TF2 Workshop.',
  href: '/tf2/hud-editor',
  isSteam: false,
  gradient: 'from-orange-500 via-amber-600 to-red-700',
  iconName: 'LayoutDashboard',
  color: 'from-orange-500/20 to-red-700/20 hover:border-orange-500/50',
  tags: ['TF2', 'HUD', 'Editor', 'Beta'],
  imagePath: '/images/games/rmh-tf2-hud.webp',
  bannerPath: '/images/games/banners/rmh-tf2-hud.webp',
  logoPath: '/images/games/logos/rmh-tf2-hud.webp',
  authGate: false,
};

export default entry;
