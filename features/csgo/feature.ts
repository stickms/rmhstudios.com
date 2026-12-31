import { defineFeature } from '@/lib/core/feature';

/**
 * Counter-Strike: Global Offensive on Dust II, offline against bots or in a room that a player hosts. The React page is
 * components/csgo-game over lib/csgo-game, the Rust one web-rs/games/csgo over web-rs/crates/cs-client. Its card is
 * still in lib/catalog/games/csgo.ts.
 */
export default defineFeature({
  id: 'csgo',
  kind: 'game',
  basePath: '/csgo',
  delivery: 'shell',
  routes: ['app/routes/csgo.tsx'],
  namespaces: ['c-tf2-game', 'c-tf2-hud'],
  listed: true,
});
