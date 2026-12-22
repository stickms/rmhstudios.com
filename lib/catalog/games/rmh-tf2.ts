import type { GameInfo } from '../types';

const entry: GameInfo = {
  id: 'rmh-tf2',
  order: 220,
  title: 'Team Fortress 2',
  description: 'Team Fortress 2 in your browser: all nine classes, online or offline against bots.',
  longDescription:
    'Team Fortress 2 on a clean-room browser engine. Join a server or host your own room with bots on the games hub, or practise offline against bots that run on your own machine, with every class, the stock arsenal and the classic maps. Keyboard and mouse, gamepad or touch.',
  href: '/tf2/play',
  status: 'Beta',
  isSteam: false,
  gradient: 'from-red-600 to-blue-700',
  iconName: 'Crosshair',
  color: 'from-red-600/20 to-blue-700/20 hover:border-red-600/50',
  tags: ['Valve', 'FPS', 'Multiplayer', 'Beta'],
  imagePath: '/images/games/rmh-tf2.webp',
  bannerPath: '/images/games/banners/rmh-tf2.webp',
  logoPath: '/images/games/logos/rmh-tf2.webp',
  authGate: false,
};

export default entry;
