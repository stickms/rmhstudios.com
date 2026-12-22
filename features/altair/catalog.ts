import type { GameInfo } from '@/lib/catalog/types';

const entry: GameInfo = {
  id: 'altair',
  order: 20,
  title: 'Altair',
  description: 'Survive the swarm on a deep-space mining rig, with weapons that fire themselves.',
  longDescription:
    'A top-down auto-battler set on Outpost 13, a reality-glitched mining station overrun by "Echoes." Your weapons fire on their own; you move, collect experience and choose one of three upgrades at each level. Evolve weapons with the right items, beat the bosses, and spend the coins you bring back on permanent upgrades. Eight classes, 20-minute runs or 10-minute Double Time, solo or online with up to four players.',
  href: '/altair',
  isSteam: false,
  gradient: 'from-(--neon-purple) to-(--neon-pink)',
  iconName: 'Brain',
  color: 'from-cyan-500/20 to-blue-600/20 hover:border-cyan-500/50',
  tags: ['Action', 'Roguelike', 'Multiplayer'],
  imagePath: '/images/games/altair.webp',
  bannerPath: '/images/games/banners/altair.webp',
  logoPath: '/images/games/logos/altair.webp',
  authGate: true,
};

export default entry;
