#!/usr/bin/env node
/**
 * Bundles the Node services into dist-server/, each with a Prisma client of its own size.
 *
 * Every service used to load the one generated client, which holds every model (~345 MB of RSS), although the socket hub
 * reaches about 60 of them and rmhbox about a dozen. A slim service is built in two passes:
 *
 *   1. bundle it, and read from the output which models it can reach (scripts/prisma/schema-slice.mjs);
 *   2. generate a client with only those models, and bundle it again with `@prisma/client` resolved to that client.
 *
 * So there is no list of models to keep in step: a handler that starts using a table gets it in the next build.
 * Types are not affected: `tsc` and `tsx watch` use the one full client.
 *
 * `jobs` reaches two thirds of the models, so it keeps the shared client, as an external package.
 *
 * Usage: node scripts/build-servers.mjs [outdir]   (default: dist-server)
 */
import { spawn } from 'node:child_process';
import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { build } from 'esbuild';
import { modelsReachedBy, parseSchema, readSchema, sliceSchema } from './prisma/schema-slice.mjs';

const ROOT = fileURLToPath(new URL('../', import.meta.url));
const CLIENTS_DIR = join(ROOT, '.cache', 'prisma-clients');

export const SLIM_SERVICES = ['socket-server', 'rmhbox', 'rmhtube', 'ladder-worker', 'medschools-worker'];
/** Entries that share the full client, or have no database at all. */
export const PLAIN_ENTRIES = ['server/jobs/index.ts', 'features/slice-it/engine/beatmap/stft.worker.ts'];

/** @type {import('esbuild').BuildOptions} */
const shared = {
  absWorkingDir: ROOT,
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
};

const require = createRequire(import.meta.url);
// The packages the generated client requires are siblings of @prisma/client in pnpm's store, not of dist-server, so
// they are bundled with it.
const clientRequire = createRequire(require.resolve('@prisma/client/package.json'));

/** @returns {import('esbuild').Plugin} */
function slimClient(/** @type {string} */ clientDir) {
  return {
    name: 'slim-prisma-client',
    setup(b) {
      b.onResolve({ filter: /^@prisma\/client$/ }, () => ({ path: join(clientDir, 'index.js') }));
      b.onResolve({ filter: /^@prisma\/client-/ }, ({ path }) => ({ path: clientRequire.resolve(path) }));
    },
  };
}

/** @returns {Promise<void>} */
function generate(/** @type {string} */ schemaFile) {
  return new Promise((done, fail) => {
    const cli = join(dirname(require.resolve('prisma/package.json')), 'build', 'index.js');
    const child = spawn(process.execPath, [cli, 'generate', '--schema', schemaFile, '--no-hints'], { cwd: ROOT });
    let log = '';
    child.stdout.on('data', (chunk) => (log += chunk));
    child.stderr.on('data', (chunk) => (log += chunk));
    child.on('error', fail);
    child.on('close', (code) => (code === 0 ? done() : fail(new Error(`prisma generate failed for ${schemaFile}\n${log}`))));
  });
}

async function buildSlim(
  /** @type {string} */ service,
  /** @type {string} */ outdir,
  /** @type {import('./prisma/schema-slice.mjs').Schema} */ schema,
) {
  const entryPoints = [`server/${service}/index.ts`];
  const probe = await build({ ...shared, entryPoints, outdir, write: false });
  const keep = modelsReachedBy(probe.outputFiles.map((file) => file.text).join('\n'), schema);
  if (keep.size === 0) throw new Error(`${service}: no Prisma model found in its bundle`);

  const dir = join(CLIENTS_DIR, service);
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(dir, { recursive: true });
  // Generated to a path of its own instead of into node_modules; otherwise the repository's own generator block.
  const header = schema.header.replace(/^(generator \w+ \{)/m, `$1\n  output = ${JSON.stringify(join(dir, 'client'))}`);
  const schemaFile = join(dir, 'schema.prisma');
  writeFileSync(schemaFile, sliceSchema(schema, { keep, header }));
  await generate(schemaFile);
  await build({ ...shared, entryPoints, outdir, plugins: [slimClient(join(dir, 'client'))] });
  process.stdout.write(`${service}: Prisma client with ${keep.size} of ${schema.models.size} models\n`);
}

export async function buildServers(/** @type {string} */ outdir) {
  const schema = parseSchema(readSchema(join(ROOT, 'prisma', 'schema')));
  await Promise.all([
    build({ ...shared, entryPoints: PLAIN_ENTRIES, outdir }),
    ...SLIM_SERVICES.map((service) => buildSlim(service, outdir, schema)),
  ]);
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  await buildServers(resolve(process.argv[2] ?? join(ROOT, 'dist-server')));
}
