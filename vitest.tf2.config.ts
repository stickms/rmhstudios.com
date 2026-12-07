/**
 * The Source-engine port's suite — `pnpm test:tf2`.
 *
 * Separate from the main suite because the main suite is scoped to what breaks
 * money, user data, privacy, auth or a deploy (docs/testing.md), and these
 * tests are about how the game plays: movement against the SDK's numbers,
 * weapon damage, map logic, the network protocol. Tests that need real game
 * files read a Steam install from `TF2_ROOT` and skip without one; CI runs
 * the rest in .github/workflows/tf2-game-tests.yml.
 */
import { workspaceAliases } from './vitest.aliases.mjs';
import { defineConfig, type ViteUserConfig } from 'vitest/config';
import { ENGINE_TESTS_FROM_MAIN_SUITE } from './vitest.engine-tests.mjs';
import { I18N_RUNTIME_ALIASES } from './i18n-runtime-aliases.mjs';

// Annotated so the emitted declaration imports vitest/config, whose augmentation of Vite's config adds `test`:
// lib/__tests__/tsconfig-projects.test.ts reads `test.include` through it.
const config: ViteUserConfig = defineConfig({
  test: {
    environment: 'node',
    include: [
      'lib/tf2-game/**/*.test.ts',
      'scripts/tf2-game/**/*.test.ts',
      'server/socket-server/tf2/**/*.test.ts',
      // The single-player layer (Half-Life 2 demo, Portal: First Slice) on the same engine.
      'lib/sp-game/**/*.test.ts',
      // Counter-Strike: Global Offensive (de_dust2) on the same engine.
      'lib/csgo-game/**/*.test.ts',
      // The HUD editor's and the loadout's model: the rest of the engine project
      // (tsconfig.engine.json). Their server-side tests stay in the main suite.
      ...ENGINE_TESTS_FROM_MAIN_SUITE,
    ],
    testTimeout: 60_000,
    pool: 'threads',
  },
  resolve: { alias: { ...I18N_RUNTIME_ALIASES, ...workspaceAliases } },
});

export default config;
