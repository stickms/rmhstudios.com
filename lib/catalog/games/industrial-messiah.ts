import type { GameInfo } from '@/lib/catalog/types';

const entry: GameInfo = {
  id: 'industrial-messiah',
  order: 7,
  title: 'Industrial Messiah',
  description: 'Industrialize paradise, alone or with up to eight. Gather manna, build the factory, ride the serpents.',
  longDescription:
    'The industrialization of paradise, for one to eight players. Gather manna by hand, then drive a harvester, then build the factory that does it for you. Lay golden tracks and send chariots of fire along them. Earn the serpents’ trust or fight them, and hold off four great houses and a plague now and then. The land lives or withers with what you do to it. Friends join your world with a link or a code, and when you leave, the next one keeps it running. It is a game to download, for Windows, macOS and Linux.',
  href: '/games/industrial-messiah',
  downloads: ['windows', 'mac', 'linux'],
  status: 'Beta',
  isSteam: false,
  gradient: 'from-pink-500 to-amber-400',
  iconName: 'Sunrise',
  color: 'from-pink-500/20 to-amber-400/20 hover:border-pink-500/50',
  tags: ['Factory', 'Co-op', 'Multiplayer', 'Open World', '3D'],
  imagePath: '/images/games/industrial-messiah.webp',
  bannerPath: '/images/games/banners/industrial-messiah.webp',
  logoPath: '/images/games/logos/industrial-messiah.webp',
  authGate: false,
};

export default entry;
