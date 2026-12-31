import { defineFeature } from '@/lib/core/feature';

/** Synapse Storm: a micro-challenge puzzle game with multiplayer lobbies, cloud saves and a leaderboard. */
export default defineFeature({
  id: 'synapse-storm',
  kind: 'game',
  basePath: '/synapse-storm',
  delivery: 'island',
  routes: [
    'features/synapse-storm/api/games.synapse-storm.leaderboard.server.ts',
    'features/synapse-storm/api/games.synapse-storm.matches.server.ts',
    'features/synapse-storm/api/games.synapse-storm.rivals.server.ts',
    'features/synapse-storm/api/games.synapse-storm.save.server.ts',
    'lib/game/api/games.synapse-storm.score.server.ts',
    'app/routes/synapse-storm.tsx',
  ],
  // The page in Rust says these itself, which React has from the parts it shares with the site.
  namespaces: [
    'c-synapse-storm',
    'synapse-matches',
    'synapse-rivals',
    'f-async-games',
    'game-assists',
    'c-game',
    'errors',
    'site',
  ],
  catalog: 'features/synapse-storm/catalog.ts',
});
