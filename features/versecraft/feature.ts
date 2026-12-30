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
  namespaces: ['c-versecraft'],
  listed: true,
});
