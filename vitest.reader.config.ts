/**
 * The book reader's browser suite: `pnpm test:reader`.
 *
 * Opens an EPUB in Chromium and compares the pages the reader draws with what the browser shows. Separate from the main
 * suite because it needs a browser. Point `CHROME_PATH` at a Chromium you already have, as for the epic suite
 * (scripts/epic/browser.ts). Without a browser it fails at launch, not skips. Gated by .github/workflows/reader-tests.yml.
 */
import { defineConfig } from 'vitest/config';

export default defineConfig({
  test: {
    environment: 'node',
    include: ['testing/reader-e2e/**/*.test.ts'],
    testTimeout: 60_000,
  },
});
