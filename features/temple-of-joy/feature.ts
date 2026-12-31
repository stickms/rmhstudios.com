import { defineFeature } from '@/lib/core/feature';

/**
 * Drawn by Rust (web-rs/games/temple-of-joy). Its TypeScript still lives in `lib/temple-of-joy` and `components/temple-of-joy`.
 */
export default defineFeature({
  id: 'temple-of-joy',
  kind: 'game',
  basePath: '/temple-of-joy',
  delivery: 'shell',
  routes: ['app/routes/temple-of-joy.tsx', 'app/routes/temple-of-joy/index.tsx'],
  namespaces: ['c-temple-of-joy', 'f-worlds'],
  listed: true,
});
