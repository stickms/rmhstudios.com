import { defineFeature } from '@/lib/core/feature';

/** Portal, test chambers 00 to 10. React's page is in `components/sp-game/`, the one in Rust in `web-rs/games/portal/`. */
export default defineFeature({
  id: 'portal',
  kind: 'game',
  basePath: '/portal',
  delivery: 'shell',
  routes: ['app/routes/portal.tsx'],
  // `c-tf2-hud` has the words of the controls that the TF2 pages share.
  namespaces: ['c-tf2-game', 'c-tf2-hud'],
  listed: true,
});
