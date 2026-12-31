import { defineFeature } from '@/lib/core/feature';

/**
 * Neon Driftway: a first-person 3D road. Its code is still under `lib/neon-driftway/` and `components/neon-driftway/`;
 * its Rust version is `web-rs/games/neon-driftway/`, which draws no page until its 3D scene is built.
 */
export default defineFeature({
  id: 'neon-driftway',
  kind: 'game',
  basePath: '/neon-driftway',
  delivery: 'shell',
  routes: [
    'lib/neon-driftway/api/neon-driftway.leaderboard.server.ts',
    'lib/neon-driftway/api/neon-driftway.livery.server.ts',
    'lib/game/api/neon-driftway.score.server.ts',
    'app/routes/neon-driftway.tsx',
  ],
  // `f-action` has the livery editor's words, `c-game` those of a new best.
  namespaces: [
    'c-neon-driftway',
    'driftway-laundry-assists',
    'friend-ghosts',
    'f-action',
    'c-game',
    'game-assists',
    'shared',
  ],
  catalog: 'features/neon-driftway/catalog.ts',
  listed: true,
});
