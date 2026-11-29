/**
 * Serves the bare harness page with a minimal Vite (no TanStack/Nitro): `@` aliases the repo root.
 *
 *   pnpm exec tsx scripts/harmonic/models-harness/serve.ts [port]
 */
import { createReadStream, existsSync, statSync } from 'node:fs';
import path from 'node:path';
import { createServer, type Plugin } from 'vite';

const port = Number(process.argv[2] ?? 7405);
const repo = path.resolve(import.meta.dirname, '../../..');

/**
 * `HARMONIC_ASSETS_DIR=<out of scripts/harmonic/build-assets.ts>` serves that directory at
 * `/api/harmonic-game/assets/` (what the site's route does from storage), so the harness shows
 * the photographic materials without Postgres. Unset: 404, and the game keeps its procedural set.
 */
const ASSET_PREFIX = '/api/harmonic-game/assets/';
const TYPES: Record<string, string> = { '.json': 'application/json', '.webp': 'image/webp' };
const harmonicAssets: Plugin = {
  name: 'harmonic-assets',
  configureServer(s) {
    const dir = process.env.HARMONIC_ASSETS_DIR ? path.resolve(process.env.HARMONIC_ASSETS_DIR) : null;
    s.middlewares.use((req, res, next) => {
      const url = (req.url ?? '').split('?')[0];
      if (!url.startsWith(ASSET_PREFIX)) return next();
      const rel = decodeURIComponent(url.slice(ASSET_PREFIX.length));
      const file = dir && /^(tex|photo)\/[a-z0-9_./-]+$/.test(rel) && !rel.includes('..') ? path.join(dir, rel) : null;
      if (!file || !existsSync(file) || !statSync(file).isFile()) {
        res.statusCode = 404;
        res.end('Not found');
        return;
      }
      res.setHeader('Content-Type', TYPES[path.extname(file)] ?? 'application/octet-stream');
      createReadStream(file).pipe(res);
    });
  },
};

const server = await createServer({
  plugins: [harmonicAssets],
  configFile: false,
  root: import.meta.dirname,
  resolve: { alias: { '@': repo } },
  // Some engine modules read process.env knobs (bots/nav); the browser has none.
  define: { 'process.env': '({})' },
  server: {
    port,
    host: '127.0.0.1',
    strictPort: true,
    fs: { allow: [repo, path.resolve(repo, 'node_modules')] },
  },
  optimizeDeps: { include: ['three'] },
  logLevel: 'warn',
});
await server.listen();
process.stdout.write(`harness on http://127.0.0.1:${port}/\n`);
