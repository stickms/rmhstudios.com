import { defineFeature } from '@/lib/core/feature';

/** Half-Life 2, the demo's two maps. React's page is in `components/sp-game/`, the one in Rust in `web-rs/games/half-life-2/`. */
export default defineFeature({
  id: 'half-life-2',
  kind: 'game',
  basePath: '/half-life-2',
  delivery: 'shell',
  routes: ['app/routes/half-life-2.tsx'],
  // `c-tf2-hud` has the words of the controls that the TF2 pages share.
  namespaces: ['c-tf2-game', 'c-tf2-hud'],
  listed: true,
});
