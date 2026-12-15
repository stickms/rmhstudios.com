import { defineFeature } from '@/lib/core/feature';

/**
 * RMH Deadlock: a tracker for the RMH Stack's Deadlock games, with public player lookups and a daily AI briefing.
 * A full-screen app with no catalog card (`listed: false`); the `jobs` worker syncs the stack every 15 minutes
 * (`engine/sync.server.ts`). Guide: features/deadlock/CLAUDE.md.
 */
export default defineFeature({
  id: 'deadlock',
  kind: 'app',
  basePath: '/deadlock',
  delivery: 'shell',
  routes: [
    'app/routes/deadlock.tsx',
    'app/routes/deadlock/index.tsx',
    'app/routes/deadlock/stack.tsx',
    'app/routes/deadlock/player.$accountId.tsx',
    'app/routes/deadlock/match.$matchId.tsx',
    'app/routes/deadlock/heroes.index.tsx',
    'app/routes/deadlock/heroes.$heroId.tsx',
    'app/routes/deadlock/items.tsx',
    'app/routes/deadlock/builds.tsx',
    'app/routes/deadlock/leaderboard.tsx',
    'app/routes/deadlock/patches.tsx',
    'features/deadlock/api/deadlock.stack.server.ts',
    'features/deadlock/api/deadlock.assets.server.ts',
    'features/deadlock/api/deadlock.img.server.ts',
    'features/deadlock/api/deadlock.lookup.server.ts',
    'features/deadlock/api/deadlock.players.$accountId.server.ts',
    'features/deadlock/api/deadlock.players.$accountId.matches.server.ts',
    'features/deadlock/api/deadlock.matches.$matchId.server.ts',
    'features/deadlock/api/deadlock.members.server.ts',
    'features/deadlock/api/deadlock.members.$accountId.server.ts',
    'features/deadlock/api/deadlock.members.$accountId.sync.server.ts',
    'features/deadlock/api/deadlock.stack.order.server.ts',
    'features/deadlock/api/deadlock.settings.server.ts',
    'features/deadlock/api/deadlock.briefing.server.ts',
    'features/deadlock/api/deadlock.heroes.server.ts',
    'features/deadlock/api/deadlock.heroes.$heroId.server.ts',
    'features/deadlock/api/deadlock.items.server.ts',
    'features/deadlock/api/deadlock.builds.server.ts',
    'features/deadlock/api/deadlock.leaderboard.server.ts',
    'features/deadlock/api/deadlock.patches.server.ts',
  ],
  namespaces: ['deadlock'],
  listed: false,
});
