import { defineFeature } from '@/lib/core/feature';

/**
 * Drawn by Rust (web-rs/games/versecraft). Its TypeScript still lives in `lib/versecraft` and `components/versecraft`.
 */
export default defineFeature({
  id: 'versecraft',
  kind: 'game',
  basePath: '/versecraft',
  delivery: 'shell',
  routes: ['app/routes/versecraft.tsx', 'app/routes/versecraft/index.tsx'],
  // What the seed gallery's share and report dialogs say is in the site's shared ones. The game's own namespace is
  // last: a key two of them have (`loading`) then reads as this game says it where they are read as one.
  namespaces: ['f-async-games', 'workshop-reports', 'c-moderation', 'my-reports', 'c-ui', 'c-versecraft'],
  listed: true,
});
