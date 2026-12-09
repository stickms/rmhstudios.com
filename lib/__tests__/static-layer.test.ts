/**
 * scripts/docker/static-layer.mjs builds the image's static layer from public/ alone (Dockerfile `public-static`), so
 * the layer is a cache hit when the art did not change. The layer must still be exactly what the Vite/Nitro build
 * would have shipped, so two things are pinned here:
 *   - `stage` compresses with the installed Nitro's own compressPublicAssets, with the options vite.config.ts gives
 *     Nitro, and prunes what the image prunes.
 *   - `compareSums` (the image build's `verify` gate) reports every difference: a missing file, an extra file and a
 *     file with other bytes. A gate that passes on a difference would ship a layer that disagrees with the build.
 */
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { gunzipSync } from 'node:zlib';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { compareSums, NITRO_COMPRESSION, PRUNED, stage, sums } from '../../scripts/docker/static-layer.mjs';

const NITRO_BUILD_MODULE = resolve('node_modules/nitro/dist/_build/common.mjs');
let root: string;

function put(rel: string, data: string | Buffer) {
  mkdirSync(dirname(join(root, 'pub', rel)), { recursive: true });
  writeFileSync(join(root, 'pub', rel), data);
}

beforeEach(() => {
  root = mkdtempSync(join(tmpdir(), 'static-layer-'));
});
afterEach(() => {
  rmSync(root, { recursive: true, force: true });
});

describe('static-layer stage', () => {
  it('compresses as Nitro does with the site options, prunes what the image prunes, and writes the sums', async () => {
    const big = 'body { color: red; }\n'.repeat(200);
    put('styles/big.css', big);
    put('small.txt', 'tiny');
    put('fonts/face.woff2', Buffer.alloc(4096, 7));
    put('maps/app.js.map', '{"version":3}'.padEnd(4096, ' '));
    for (const dir of PRUNED) put(`${dir}/x.bin`, 'pruned');

    const sumsFile = join(root, 'static.sha256');
    await stage(join(root, 'pub'), sumsFile, NITRO_BUILD_MODULE);

    expect(gunzipSync(readFileSync(join(root, 'pub/styles/big.css.gz'))).toString()).toBe(big);
    expect(existsSync(join(root, 'pub/small.txt.gz')), 'under 1 KB: Nitro skips it').toBe(false);
    expect(existsSync(join(root, 'pub/fonts/face.woff2.gz')), 'woff2 is not compressible').toBe(false);
    expect(existsSync(join(root, 'pub/maps/app.js.map.gz')), 'Nitro never compresses maps').toBe(false);
    expect(existsSync(join(root, 'pub/styles/big.css.br')), 'brotli is off in vite.config.ts').toBe(false);
    for (const dir of PRUNED) expect(existsSync(join(root, 'pub', dir))).toBe(false);

    const written = readFileSync(sumsFile, 'utf8');
    expect(written).toBe(sums(join(root, 'pub')));
    expect(written.trim().split('\n').map((l) => l.slice(66))).toEqual([
      'fonts/face.woff2',
      'maps/app.js.map',
      'small.txt',
      'styles/big.css',
      'styles/big.css.gz',
    ]);
  });

  it('uses the compression options vite.config.ts gives Nitro', () => {
    const config = readFileSync('vite.config.ts', 'utf8');
    const m = /compressPublicAssets:\s*(\{[^}]*\}|true|false)/.exec(config);
    expect(m, 'vite.config.ts no longer sets nitro compressPublicAssets inline; update static-layer.mjs').toBeTruthy();
    const options = m![1].replace(/\s+/g, '');
    expect(options).toBe(`{gzip:${NITRO_COMPRESSION.gzip},brotli:${NITRO_COMPRESSION.brotli}}`);
  });

  it('fails loudly when the Nitro module no longer exports compressPublicAssets', async () => {
    put('a.txt', 'a');
    const fake = join(root, 'fake-nitro.mjs');
    writeFileSync(fake, 'export const somethingElse = 1;\n');
    await expect(stage(join(root, 'pub'), join(root, 's'), fake)).rejects.toThrow(/no longer exports compressPublicAssets/);
  });
});

describe('static-layer compareSums', () => {
  const line = (hash: string, path: string) => `${hash.repeat(64).slice(0, 64)}  ${path}`;
  const text = (...lines: string[]) => lines.join('\n') + '\n';

  it('is empty when the trees are equal', () => {
    const t = text(line('a', 'x.png'), line('b', 'dir/y with space.css'));
    expect(compareSums(t, t)).toEqual([]);
  });

  it('reports missing, extra and changed files', () => {
    const expected = text(line('a', 'kept.png'), line('b', 'changed.css'), line('c', 'only-layer.svg'));
    const actual = text(line('a', 'kept.png'), line('d', 'changed.css'), line('e', 'only-build.svg'));
    expect(compareSums(expected, actual).sort()).toEqual([
      'different bytes: changed.css',
      "only in the build's static set: only-build.svg",
      'only in the static layer: only-layer.svg',
    ]);
  });

  it('reads the format sums() writes', () => {
    put('a/b.txt', 'one');
    put('c.txt', 'two');
    const before = sums(join(root, 'pub'));
    writeFileSync(join(root, 'pub/c.txt'), 'three');
    expect(compareSums(before, sums(join(root, 'pub')))).toEqual(['different bytes: c.txt']);
  });
});
