#!/usr/bin/env node
/**
 * Bundles the Node services into dist-server/.
 *
 * Installed packages stay outside the bundle and load from node_modules; the application's own code goes in. The
 * database schema is that kind of code, so a service carries it once, in its own file, and pays for the tables' SQL only
 * when it first asks for them (lib/db/query).
 *
 * Usage: node scripts/build-servers.mjs [outdir]   (default: dist-server)
 */
import { join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { build } from 'esbuild';

const ROOT = fileURLToPath(new URL('../', import.meta.url));

export const SERVICES = [
  'socket-server',
  'rmhbox',
  'rmhtube',
  'ladder-worker',
  'medschools-worker',
  'jobs',
  'crossing',
];
export const ENTRY_POINTS = [
  ...SERVICES.map((service) => `server/${service}/index.ts`),
  'features/slice-it/engine/beatmap/stft.worker.ts',
];

export async function buildServers(/** @type {string} */ outdir) {
  await build({
    absWorkingDir: ROOT,
    entryPoints: ENTRY_POINTS,
    outdir,
    bundle: true,
    platform: 'node',
    target: 'node26',
    format: 'cjs',
    outbase: '.',
    outExtension: { '.js': '.cjs' },
    packages: 'external',
    treeShaking: true,
    tsconfig: 'tsconfig.server.json',
    logLevel: 'warning',
  });
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  await buildServers(resolve(process.argv[2] ?? join(ROOT, 'dist-server')));
}
