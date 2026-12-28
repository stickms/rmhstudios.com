/**
 * Incrementally sync the heavy static asset dirs to the public Cloudflare R2
 * bucket that fronts cdn.rmhstudios.com — with the site's own S3 client, so it
 * needs no rclone / host tooling and no installed package. It runs in CI: the `assets` job in
 * .github/workflows/deploy.yml, before the deploy webhook is sent.
 *
 * These assets (game music, 3D models, sprite sheets) used to be served straight
 * off disk by Apache. They now live in R2; the app references them via
 * lib/storage/asset.ts → ${VITE_CDN_BASE_URL}/<path>. (Library books are NOT
 * synced here — they're app-managed uploads under library/; see ASSET_DIRS.)
 *
 * Incremental, like `rclone sync`: lists what's already in the bucket, uploads
 * only NEW or CHANGED files (compared by size + MD5/ETag), and deletes objects
 * that were removed from public/. A run with no local changes transfers
 * nothing, so it's cheap to call on every deploy.
 *
 * With STATIC_ASSET_VERSIONS (CI), each namespace goes under static/<content hash>/<dir>/ and, once every file of it
 * is in the bucket, gets a completion marker (static/<hash>/<dir>.complete.json, .github/scripts/asset-markers.mjs).
 * The marker is written last, only after a full pass over the namespace succeeded, so its presence means the whole
 * namespace is there for good (the keys are content-addressed and never deleted). deploy.yml's promoted path reads
 * the markers on the public CDN and skips this sync when every namespace of the release has one.
 *
 * Reads the same S3_* credentials the app uses (R2 is S3-compatible). CI passes them
 * from the repository secrets; to run it by hand:
 *   set -a; . .env; set +a; PUBLIC_DIR=./public node scripts/sync-static-assets-to-r2.mjs
 */
import { createHash } from 'node:crypto';
import { readdir, readFile } from 'node:fs/promises';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { createS3Client } from '../lib/storage/s3-client.server.ts';
import { assetMarkerBody, assetMarkerKey } from '../.github/scripts/asset-markers.mjs';
import { staticAssetVersions, parseAssetVersions } from './static-asset-versions.mjs';

// Docker's --env-file passes values literally, INCLUDING surrounding quotes
// (unlike a shell, which strips them). Strip one matching pair so a quoted
// env file (S3_REGION="auto") doesn't yield the literal '"auto"'. Also trim a
// trailing slash + bucket segment some people paste from the R2 "S3 API" field
// — the endpoint must be the bare account host; the client adds the bucket.
const clean = (v) => (v == null ? v : v.trim().replace(/^(['"])([\s\S]*)\1$/, '$2'));

// Dirs that moved off the Apache self-hosted CDN into R2.
//
// NOTE: "library" is deliberately EXCLUDED. The library is no longer a set of
// bundled disk files — books are user/admin uploads written straight to R2 by the
// app at library/<id>.pdf (+ library/covers/<id>.jpg). This sync deletes any
// object under a managed prefix that isn't on local disk, so including "library"
// would wipe every uploaded book on each deploy. The library/ prefix is owned by
// the app, not mirrored from public/.
const ASSET_DIRS = ['music', 'models', 'sprites'];

// How many uploads to run at once (first full sync is large; later runs tiny).
const CONCURRENCY = 12;

const CONTENT_TYPES = {
  '.png': 'image/png',
  '.jpg': 'image/jpeg',
  '.jpeg': 'image/jpeg',
  '.webp': 'image/webp',
  '.gif': 'image/gif',
  '.svg': 'image/svg+xml',
  '.mp3': 'audio/mpeg',
  '.wav': 'audio/wav',
  '.ogg': 'audio/ogg',
  '.pdf': 'application/pdf',
  '.glb': 'model/gltf-binary',
  '.gltf': 'model/gltf+json',
  '.json': 'application/json',
  '.txt': 'text/plain; charset=utf-8',
  '.woff': 'font/woff',
  '.woff2': 'font/woff2',
};
const contentType = (file) =>
  CONTENT_TYPES[path.extname(file).toLowerCase()] || 'application/octet-stream';

async function* walk(dir) {
  let entries;
  try {
    entries = await readdir(dir, { withFileTypes: true });
  } catch {
    return; // missing dir — nothing to sync
  }
  for (const entry of entries) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) yield* walk(full);
    else if (entry.isFile()) yield full;
  }
}

const md5 = (buf) => createHash('md5').update(buf).digest('hex');

/** Run tasks with a bounded concurrency pool. */
async function pool(items, limit, worker) {
  const queue = [...items];
  const runners = Array.from({ length: Math.min(limit, queue.length) }, async () => {
    while (queue.length) await worker(queue.shift());
  });
  await Promise.all(runners);
}

/**
 * Mirrors public/{music,models,sprites} into the bucket. `client` needs `list`, `put` and `deleteMany` of `lib/storage/s3-client.server.ts`.
 * `versions` (parsed STATIC_ASSET_VERSIONS) makes each namespace content-addressed and ends it with its completion
 * marker; a failed upload throws before that namespace's marker is written. Returns the counts.
 * @param {{
 *   client: Pick<import('../lib/storage/s3-client.server').S3Client, 'list' | 'put' | 'deleteMany'>,
 *   publicDir: string,
 *   versions?: Record<string, string> | null,
 *   gc?: boolean,
 *   log?: (line: string) => void,
 * }} options
 */
export async function syncStaticAssets({ client, publicDir, versions = null, gc = false, log = console.log }) {
  const versioned = versions !== null;
  // Long-lived, content-addressed media: cache hard at the edge. Matches the
  // Cache-Control the old Apache vhost set for public/.
  const cacheControl = versioned
    ? 'public, max-age=31536000, immutable'
    : 'public, max-age=86400, stale-while-revalidate=604800';

  let uploaded = 0;
  let deleted = 0;
  let unchanged = 0;
  let markers = 0;

  for (const dir of ASSET_DIRS) {
    if (versioned && !versions[dir]) continue;
    const prefix = versioned ? `static/${versions[dir]}/${dir}/` : `${dir}/`;
    const root = path.join(publicDir, dir);
    const remote = new Map((await client.list(prefix)).map((object) => [object.key, object]));
    const localKeys = new Set();

    // Collect local files first so we know the full key set for this dir.
    const files = [];
    for await (const file of walk(root)) files.push(file);

    await pool(files, CONCURRENCY, async (file) => {
      const relative = path.relative(publicDir, file).split(path.sep).join('/');
      const key = versioned ? `static/${versions[dir]}/${relative}` : relative;
      localKeys.add(key);
      const body = await readFile(file);
      const existing = remote.get(key);
      if (existing && existing.size === body.length && existing.etag === md5(body)) {
        unchanged++;
        return;
      }
      await client.put(key, body, { 'content-type': contentType(file), 'cache-control': cacheControl });
      uploaded++;
      log(`[r2-sync] ↑ ${key}`);
    });

    // Every file of this namespace is in the bucket now (the pool above throws on any failed upload): record it, last.
    if (versioned) {
      const marker = assetMarkerKey(versions[dir], dir);
      await client.put(marker, JSON.stringify(assetMarkerBody(versions[dir], dir, files.length)), {
        'content-type': 'application/json',
        'cache-control': cacheControl,
      });
      markers++;
      log(`[r2-sync] ✓ ${marker} (${files.length} files)`);
    }

    // Delete objects that no longer exist locally (makes the bucket mirror disk).
    // Previous versions remain available to old tabs and rollback images.
    // Deletion is a separate maintenance operation after the retention window.
    const stale = gc && !versioned ? [...remote.keys()].filter((k) => !localKeys.has(k)) : [];
    for (let i = 0; i < stale.length; i += 1000) {
      const batch = stale.slice(i, i + 1000);
      await client.deleteMany(batch);
      deleted += batch.length;
      for (const k of batch) log(`[r2-sync] ✗ ${k}`);
    }
  }

  log(`[r2-sync] done — uploaded ${uploaded}, deleted ${deleted}, unchanged ${unchanged}, markers ${markers}.`);
  return { uploaded, deleted, unchanged, markers };
}

async function main() {
  // The R2 dashboard's "S3 API" field includes the bucket (…cloudflarestorage.com
  // /rmh-media), but the client wants the bare account host — it adds
  // the bucket itself. Normalize to origin so a pasted-with-bucket value works.
  let endpoint = clean(process.env.S3_ENDPOINT);
  if (endpoint) {
    try {
      endpoint = new URL(endpoint).origin;
    } catch {
      /* malformed — leave as-is so the client throws a clear error */
    }
  }
  const accessKeyId = clean(process.env.S3_ACCESS_KEY_ID);
  const secretAccessKey = clean(process.env.S3_SECRET_ACCESS_KEY);
  const bucket = clean(process.env.S3_BUCKET);
  const forcePathStyle = clean(process.env.S3_FORCE_PATH_STYLE);

  if (!endpoint || !accessKeyId || !secretAccessKey || !bucket) {
    if (process.env.STATIC_ASSET_VERSIONS)
      throw new Error('S3 credentials are required to publish candidate assets');
    console.log(
      '[r2-sync] S3_* not fully configured (need S3_ENDPOINT / S3_ACCESS_KEY_ID / ' +
        'S3_SECRET_ACCESS_KEY / S3_BUCKET) — skipping static asset sync.',
    );
    return;
  }

  // Resolve relative to the repo's public/ dir (the checkout CI runs in). The app image
  // deliberately omits these heavy dirs; they are served from R2.
  const publicDir = path.resolve(process.env.PUBLIC_DIR || 'public');
  const versions = process.env.STATIC_ASSET_VERSIONS ? parseAssetVersions(process.env.STATIC_ASSET_VERSIONS) : null;
  if (versions && JSON.stringify(staticAssetVersions(publicDir)) !== JSON.stringify(versions)) {
    throw new Error('Host assets do not match the candidate image; refusing publication');
  }

  const client = createS3Client({
    endpoint,
    region: clean(process.env.S3_REGION) || 'auto',
    bucket,
    // R2 uses virtual-hosted-style addressing (set S3_FORCE_PATH_STYLE=false).
    pathStyle: forcePathStyle ? forcePathStyle !== 'false' : false,
    accessKeyId,
    secretAccessKey,
  });
  await syncStaticAssets({ client, publicDir, versions, gc: process.env.STATIC_ASSET_GC === '1' });
}

if (process.argv[1] && pathToFileURL(path.resolve(process.argv[1])).href === import.meta.url) {
  await main();
}
