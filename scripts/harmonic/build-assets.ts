/**
 * Builds Harmonic's photographic material channel (H7.1, architecture.md §9.1).
 *
 *   pnpm exec tsx scripts/harmonic/build-assets.ts --out <dir> [--only harmonic/ice,harmonic/snow]
 *                                                   [--cache <dir>] [--publish] [--pin]
 *
 * Reads lib/harmonic-game/assets/photo/sources.json (CC0 sets pinned by URL + SHA-256), downloads
 * each file into a gitignored cache (`.cache/harmonic-assets/`), VERIFIES the hash (a mismatch
 * fails the build), runs every material's recipe and writes
 *   <out>/tex/<sha1>.webp   base (albedo × AO, 1024 px), normal (1024 px, OpenGL), roughness (512 px)
 *   <out>/photo/index.json  material name → MaterialInfo overrides (see photo/schema.ts)
 *   <out>/wanted.json       what `--publish` hands to scripts/tf2-assets/publish.ts
 * `--publish` uploads to object storage under `harmonic-game/` (S3_* env, or LOCAL_STORAGE_DIR).
 * `--pin` fills in (or refreshes) the SHA-256 of every source file that is missing or zeroed —
 * the one-time step when a source is added; review the diff before committing it.
 * Nothing binary is committed: sources are fetched at build time, outputs are content-addressed.
 */
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import JSZip from 'jszip';
import {
  buildIndex,
  buildMaterial,
  sha1Hex,
  sha256Hex,
  verifySha256,
  type BuiltMaterial,
  type SetImages,
} from '../../lib/harmonic-game/assets/photo/convert.server';
import {
  setsNeeded,
  sourcesSchema,
  type FileRef,
  type PhotoSet,
  type PhotoSources,
} from '../../lib/harmonic-game/assets/photo/schema';

const repo = path.resolve(import.meta.dirname, '../..');
const SOURCES = path.join(repo, 'lib/harmonic-game/assets/photo/sources.json');
const ZERO = '0'.repeat(64);

const args = process.argv.slice(2);
const flag = (name: string): string | undefined => {
  const i = args.indexOf(`--${name}`);
  return i >= 0 && args[i + 1] && !args[i + 1].startsWith('--') ? args[i + 1] : undefined;
};
const has = (name: string): boolean => args.includes(`--${name}`);

const cacheDir = path.resolve(flag('cache') ?? path.join(repo, '.cache/harmonic-assets'));

/** Download (once) into the cache; returns the bytes. */
async function download(url: string): Promise<Buffer> {
  mkdirSync(cacheDir, { recursive: true });
  const file = path.join(cacheDir, createHash('sha256').update(url).digest('hex'));
  if (existsSync(file) && statSync(file).size > 0) return readFileSync(file);
  process.stdout.write(`  GET ${url}\n`);
  const res = await fetch(url);
  if (!res.ok) throw new Error(`${url}: HTTP ${res.status}`);
  const buf = Buffer.from(await res.arrayBuffer());
  writeFileSync(file, buf);
  return buf;
}

const zips = new Map<string, Promise<JSZip>>();
async function readRef(ref: FileRef, verify: boolean): Promise<Buffer> {
  const raw = await download(ref.url);
  if (verify) verifySha256(ref.url, raw, ref.sha256);
  if (!ref.entry) return raw;
  let z = zips.get(ref.url);
  if (!z) {
    z = JSZip.loadAsync(raw);
    zips.set(ref.url, z);
  }
  const zip = await z;
  const name = Object.keys(zip.files).find((n) => n.endsWith(ref.entry!));
  if (!name) throw new Error(`${ref.url}: no entry ending in ${ref.entry}`);
  return Buffer.from(await zip.files[name].async('nodebuffer'));
}

async function pin(): Promise<void> {
  const raw = JSON.parse(readFileSync(SOURCES, 'utf8')) as {
    sets: Record<string, Record<string, FileRef | undefined>>;
  };
  for (const [key, set] of Object.entries(raw.sets)) {
    for (const slot of ['diffuse', 'normal', 'rough', 'ao'] as const) {
      const ref = set[slot];
      if (!ref) continue;
      try {
        const bytes = await download(ref.url);
        if (ref.entry) await readRef({ ...ref, sha256: sha256Hex(bytes) }, false);
        if (!ref.sha256 || ref.sha256 === ZERO) ref.sha256 = sha256Hex(bytes);
        process.stdout.write(`pinned ${key} ${slot} ${ref.sha256}\n`);
      } catch (e) {
        if (slot === 'rough' || slot === 'ao') {
          process.stdout.write(`dropping optional ${key} ${slot}: ${(e as Error).message}\n`);
          delete set[slot];
        } else throw e;
      }
    }
  }
  writeFileSync(SOURCES, JSON.stringify(raw, null, 2) + '\n');
}

async function loadSet(set: PhotoSet): Promise<SetImages> {
  return {
    diffuse: await readRef(set.diffuse, true),
    normal: await readRef(set.normal, true),
    normalConvention: set.normal.convention,
    rough: set.rough ? await readRef(set.rough, true) : undefined,
    ao: set.ao ? await readRef(set.ao, true) : undefined,
  };
}

const kb = (n: number): string => `${(n / 1024).toFixed(0)} KB`;

async function main(): Promise<void> {
  if (has('pin')) {
    await pin();
    return;
  }
  const sources: PhotoSources = sourcesSchema.parse(JSON.parse(readFileSync(SOURCES, 'utf8')));
  const out = path.resolve(flag('out') ?? path.join(repo, '.cache/harmonic-assets-out'));
  const only = flag('only')?.split(',').map((s) => s.trim());
  const names = Object.keys(sources.materials).filter((n) => !only || only.includes(n));
  if (!names.length) throw new Error('no materials selected');

  const needed = new Set(names.flatMap((n) => setsNeeded(sources.materials[n])));
  const loaded: Record<string, SetImages> = {};
  const labels: Record<string, string> = {};
  for (const key of needed) {
    const set = sources.sets[key];
    if (!set) throw new Error(`sources.json: unknown set "${key}"`);
    labels[key] = key;
    loaded[key] = await loadSet(set);
  }

  mkdirSync(path.join(out, 'tex'), { recursive: true });
  mkdirSync(path.join(out, 'photo'), { recursive: true });
  const built: BuiltMaterial[] = [];
  let total = 0;
  for (const name of names) {
    const b = await buildMaterial(name, sources.materials[name], loaded, { labels });
    built.push(b);
    for (const t of [b.texture, b.normal, b.rough]) writeFileSync(path.join(out, t.file), t.bytes);
    const size = b.texture.bytes.length + b.normal.bytes.length + b.rough.bytes.length;
    total += size;
    process.stdout.write(
      `${name.padEnd(26)} base ${kb(b.texture.bytes.length).padStart(7)} (${b.texture.w}px)  normal ${kb(b.normal.bytes.length).padStart(7)} (${b.normal.w}px)  rough ${kb(b.rough.bytes.length).padStart(7)} (${b.rough.w}px)  ← ${b.entry.source}\n`,
    );
  }
  const index = buildIndex(built);
  const indexJson = JSON.stringify(index);
  writeFileSync(path.join(out, 'photo/index.json'), indexJson);
  const wanted: Record<string, { src: string }> = { 'photo/index.json': { src: sha1Hex(Buffer.from(indexJson)) } };
  for (const b of built) for (const t of [b.texture, b.normal, b.rough]) wanted[t.file] = { src: t.id };
  writeFileSync(path.join(out, 'wanted.json'), JSON.stringify(wanted));
  process.stdout.write(`${names.length} materials, ${Object.keys(wanted).length - 1} textures, ${kb(total)} total → ${out}\n`);

  if (has('publish')) {
    execFileSync(
      'pnpm',
      [
        'exec', 'tsx', 'scripts/tf2-assets/publish.ts', 'push',
        '--dir', out,
        '--prefix', 'harmonic-game/',
        '--state-key', 'harmonic-game/photo/_state.json',
        '--build', wanted['photo/index.json'].src,
        '--builder', '1',
        '--index', 'photo/index.json',
      ],
      { cwd: repo, stdio: 'inherit' },
    );
  }
}

main().then(
  () => process.exit(0),
  (e) => {
    console.error(e);
    process.exit(1);
  },
);
