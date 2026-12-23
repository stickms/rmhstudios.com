import type { GameInfo } from '@/lib/catalog/types';

const entry: GameInfo = {
  id: 'keelsong',
  order: 205,
  title: 'Keelsong',
  description: 'Co-op survival on a dried-up sea floor. Cut singing salt, fly mothwings and outrun the keelback.',
  longDescription:
    'The sea dried up and left its salt singing, and something under the sand listens. Alone or in a crew of up to eight, walk or fly out from a stranded ship, cut glowing salt by hand or set the rake to work, and get home before the keelback finds you by the noise you make. Creep to stay quiet, ring a bell-buoy to draw it away, shelter on the coral when a glass squall crosses, and spend what you bank on a quieter cutter, a deeper flask and storm wings. Four hundred salt lights the great lantern.',
  href: '/keelsong',
  status: 'Beta',
  isSteam: false,
  gradient: 'from-teal-600 to-rose-400',
  iconName: 'Shell',
  color: 'from-teal-600/20 to-rose-400/20 hover:border-teal-500/50',
  tags: ['Survival', 'Co-op', 'Multiplayer', '3D'],
  imagePath: '/images/games/keelsong.webp',
  bannerPath: '/images/games/banners/keelsong.webp',
  logoPath: '/images/games/logos/keelsong.webp',
  authGate: false,
};

export default entry;
