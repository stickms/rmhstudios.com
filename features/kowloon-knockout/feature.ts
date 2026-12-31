import { defineFeature } from '@/lib/core/feature';

/**
 * Kowloon Knockout: a 3D boxing game, alone and online. Its code is still under `lib/kowloon-knockout/` and
 * `components/kowloon-knockout/`. Its Rust port is `web-rs/games/kowloon-knockout/`, which does not answer the page
 * yet: it has no `page.json` until the arena can be drawn.
 */
export default defineFeature({
  id: 'kowloon-knockout',
  kind: 'game',
  basePath: '/kowloon-knockout',
  delivery: 'shell',
  routes: ['app/routes/kowloon-knockout.tsx', 'app/routes/kowloon-knockout/index.tsx'],
  // `f-action` has the training room's words.
  namespaces: ['c-kowloon-knockout', 'f-action'],
  catalog: 'features/kowloon-knockout/catalog.ts',
  listed: true,
});
