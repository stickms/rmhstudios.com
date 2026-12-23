import { defineFeature } from '@/lib/core/feature';

/**
 * Keelsong: co-op survival on a dried-up sea floor. Up to eight divers cut salt, fly mothwings and stay ahead of the
 * keelback. The World runs on the games hub (`server/`), or in the tab when playing alone.
 */
export default defineFeature({
  id: 'keelsong',
  kind: 'game',
  basePath: '/keelsong',
  delivery: 'island',
  routes: ['app/routes/keelsong.tsx'],
  namespaces: ['c-keelsong'],
  catalog: 'features/keelsong/catalog.ts',
  listed: true,
});
