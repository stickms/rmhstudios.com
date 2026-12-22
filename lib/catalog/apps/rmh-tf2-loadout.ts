import type { AppInfo } from '../types';

const entry: AppInfo = {
  id: 'rmh-tf2-loadout',
  order: 56,
  title: 'TF2 Loadout Previewer',
  description: 'Dress every Team Fortress 2 class in weapons, cosmetics, paints and unusuals, and see it in 3D.',
  longDescription:
    'TF2 Loadout Previewer plans weapons, cosmetics, paints, unusual effects and taunts for every class from the game’s own item list, which refreshes itself when the game updates. Turn the model to check it from every side, save a loadout per class, and share your favourites in the TF2 Workshop.',
  href: '/tf2/loadout',
  isSteam: false,
  gradient: 'from-sky-500 via-blue-600 to-slate-700',
  iconName: 'Shirt',
  color: 'from-sky-500/20 to-slate-700/20 hover:border-sky-500/50',
  tags: ['TF2', 'Loadout', '3D', 'Beta'],
  imagePath: '/images/games/rmh-tf2-loadout.webp',
  bannerPath: '/images/games/banners/rmh-tf2-loadout.webp',
  logoPath: '/images/games/logos/rmh-tf2-loadout.webp',
  authGate: false,
};

export default entry;
