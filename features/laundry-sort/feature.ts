import { defineFeature } from '@/lib/core/feature';

/** Laundry Sort: a cloth-sim sorting arcade game with versus lobbies and a leaderboard. */
export default defineFeature({
  id: 'laundry-sort',
  kind: 'game',
  basePath: '/laundry-sort',
  delivery: 'island',
  routes: [
    'features/laundry-sort/api/laundry-sort.leaderboard.server.ts',
    'features/laundry-sort/api/laundry-sort.score.server.ts',
    'app/routes/laundry-sort.tsx',
  ],
  // The round's assists, seeded runs and the daily basket have words of their own.
  namespaces: ['c-laundry-sort', 'driftway-laundry-assists', 'game-assists', 'f-arcade', 'f-party', 'c-ui'],
  catalog: 'features/laundry-sort/catalog.ts',
});
