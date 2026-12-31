import { defineFeature } from '@/lib/core/feature';

/**
 * RMH Studio: the browser DAW. Its code is still in `components/studio` and `lib/studio`; the Rust page
 * (`web-rs/games/studio`) is made from this manifest.
 */
export default defineFeature({
  id: 'studio',
  kind: 'app',
  basePath: '/studio',
  delivery: 'shell',
  routes: ['app/routes/studio.tsx', 'app/routes/studio/index.tsx'],
  namespaces: [
    'r-studio',
    'c-studio',
    'studio-editing',
    'studio-export',
    'studio-history',
    'studio-projects',
    'studio-record',
    'studio-share',
    'f-creative',
    'c-moderation',
    'c-ui',
    'my-reports',
  ],
  listed: true,
});
