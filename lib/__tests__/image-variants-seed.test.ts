/**
 * The image build seeds `public/images/_variants/` with the previous build's files (Dockerfile `variants-seed`), so
 * scripts/gen-image-variants.ts encodes only new or changed masters: a cold encode of every master was 388 s of the
 * image build whenever any file under public/images changed. Two things have to hold for that to be safe, because
 * whatever is in `_variants/` after the run is copied into the image and served `immutable` for a year:
 *
 *  - `--prune` leaves exactly the files the fresh manifest names. A seed carries the variants of masters that were
 *    since edited, renamed or deleted; without the prune they would ship in every later image and the seed would
 *    only grow.
 *  - a seeded file is trusted only by name (the name carries the master's content hash), so a seeded run re-encodes
 *    nothing it already has, and an empty file (an interrupted write) is encoded again rather than shipped.
 *
 * Runs the real script in a scratch directory (it works from `process.cwd()`), on one small generated master.
 */
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, relative } from 'node:path';
import sharp from 'sharp';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';

const ROOT = process.cwd();
const SCRIPT = join(ROOT, 'scripts', 'gen-image-variants.ts');
const TSX = join(ROOT, 'node_modules', '.bin', 'tsx');

let dir: string;
const variants = () => join(dir, 'public', 'images', '_variants');

function run(...args: string[]): string {
  const result = spawnSync(TSX, [SCRIPT, ...args], {
    cwd: dir,
    encoding: 'utf8',
    env: { ...process.env, IMAGE_VARIANTS_CONCURRENCY: '2' },
  });
  expect(result.status, result.stderr).toBe(0);
  return result.stdout;
}

function files(): string[] {
  const out: string[] = [];
  const walk = (d: string) => {
    for (const e of readdirSync(d, { withFileTypes: true })) {
      if (e.isDirectory()) walk(join(d, e.name));
      else out.push(relative(variants(), join(d, e.name)));
    }
  };
  if (existsSync(variants())) walk(variants());
  return out.sort();
}

function dirs(): string[] {
  const out: string[] = [];
  const walk = (d: string) => {
    for (const e of readdirSync(d, { withFileTypes: true })) {
      if (!e.isDirectory()) continue;
      out.push(relative(variants(), join(d, e.name)));
      walk(join(d, e.name));
    }
  };
  walk(variants());
  return out.sort();
}

beforeAll(async () => {
  dir = mkdtempSync(join(tmpdir(), 'image-variants-seed-'));
  mkdirSync(join(dir, 'public', 'images', 'games'), { recursive: true });
  // 500 px wide: the 160, 320 and 480 rungs, in both formats.
  await sharp({ create: { width: 500, height: 20, channels: 3, background: { r: 200, g: 40, b: 90 } } })
    .png()
    .toFile(join(dir, 'public', 'images', 'games', 'art.png'));
});

afterAll(() => rmSync(dir, { recursive: true, force: true }));

describe('gen-image-variants seeded runs', () => {
  let cold: string[];

  it('a cold run writes both formats at every rung below the master width', () => {
    const out = run('--prune');
    expect(out).toMatch(/6 written, 0 up to date, 0 pruned/);
    cold = files();
    expect(cold).toHaveLength(6);
    for (const w of [160, 320, 480])
      for (const f of ['avif', 'webp'])
        expect(
          cold.some((p) => p.endsWith(`-${w}.${f}`)),
          `${w}.${f}`,
        ).toBe(true);
  });

  it('a run seeded with that output encodes nothing', () => {
    expect(run('--prune')).toMatch(/0 written, 6 up to date, 0 pruned/);
    expect(files()).toEqual(cold);
  });

  it('--prune removes orphans a seed carries (and the directories they leave empty), keeping only the manifest set', () => {
    mkdirSync(join(variants(), 'gone', 'deeper'), { recursive: true });
    writeFileSync(join(variants(), 'gone', 'deeper', 'old-deadbeef-320.webp'), 'x');
    writeFileSync(join(variants(), 'games', 'art-00000000-320.avif'), 'x'); // the master's previous hash
    writeFileSync(join(variants(), 'games', 'art-stray.txt'), 'x');
    expect(run('--prune')).toMatch(/0 written, 6 up to date, 3 pruned/);
    expect(files()).toEqual(cold);
    expect(dirs()).toEqual(['games']);
  });

  it('without --prune, files the manifest does not name are left alone (a local run keeps other branches)', () => {
    writeFileSync(join(variants(), 'games', 'art-00000000-320.avif'), 'x');
    expect(run()).toMatch(/0 written, 6 up to date ·/);
    expect(files()).toEqual([...cold, 'games/art-00000000-320.avif'].sort());
    run('--prune');
    expect(files()).toEqual(cold);
  });

  it('an empty seeded file is encoded again, not trusted', () => {
    const victim = join(
      variants(),
      cold.find((p) => p.endsWith('-352.webp'))!,
    );
    writeFileSync(victim, '');
    expect(run('--prune')).toMatch(/1 written, 5 up to date, 0 pruned/);
    expect(statSync(victim).size).toBeGreaterThan(0);
  });

  it('--check never prunes', () => {
    writeFileSync(join(variants(), 'games', 'art-00000000-320.avif'), 'x');
    spawnSync(TSX, [SCRIPT, '--check', '--prune'], { cwd: dir, encoding: 'utf8' });
    expect(existsSync(join(variants(), 'games', 'art-00000000-320.avif'))).toBe(true);
  });
});
