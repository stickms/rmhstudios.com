import { downloadPath } from '@/lib/games/downloads';

/** The games with worlds that players host in turn, by the id they also sign in with (lib/auth/oauth-clients.ts). An invite says which one it is for. */
export const WORLD_GAMES = {
  'industrial-messiah': {
    name: 'Industrial Messiah',
    /** Where a player gets it: the newest version for their system, or its page on a phone. */
    get: downloadPath('industrial-messiah'),
    /** Beside the world's name on the picture of an invite, about square. */
    art: '/images/worlds/industrial-messiah.webp',
  },
} as const;
export type WorldGame = keyof typeof WORLD_GAMES;
