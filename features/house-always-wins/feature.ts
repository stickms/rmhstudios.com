import { defineFeature } from '@/lib/core/feature';

/**
 * House Always Wins: a casino metroidvania. Its code is still under `lib/house-always-wins/` and
 * `components/house-always-wins/`; Rust draws it from `web-rs/games/house-always-wins/`.
 */
export default defineFeature({
  id: 'house-always-wins',
  kind: 'game',
  basePath: '/house-always-wins',
  delivery: 'shell',
  routes: ['app/routes/house-always-wins.tsx'],
  // `haw-saves` and `f-worlds` are the save and New Game+ words; `c-ui` those of a confirmation.
  namespaces: ['c-house-always-wins', 'haw-saves', 'f-worlds', 'c-ui'],
  catalog: 'features/house-always-wins/catalog.ts',
  listed: true,
});
