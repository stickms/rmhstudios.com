/**
 * Is every static-asset namespace a release's client bundle names already complete on the CDN?
 *
 * scripts/sync-static-assets-to-r2.mjs publishes public/{music,models,sprites} under static/<content hash>/<dir>/ and,
 * once every file of a namespace is uploaded (or was already there), writes that namespace's completion marker
 * (assetMarkerKey). The keys are content-addressed and never deleted, so a namespace whose marker exists is complete
 * for good: the same hash is the same files.
 *
 * deploy.yml uses this on a promoted push, where the versions come from the promoted web image's
 * `io.rmh.static-asset-versions` label (promotion.mjs outputs them): `probe` in `changes` decides whether the `assets`
 * job must run the full sync, and `recheck` in release-promoted checks again right before the trigger. Both read the
 * PUBLIC CDN (no secret): a marker the CDN serves also proves the bucket the sync wrote to is the one the CDN serves,
 * which is what the full path's "Verify the CDN serves what was published" step checks.
 *
 * For `probe` any doubt is "not published": no versions, a malformed value, a network error, a non-200 answer, or a
 * body that does not name the namespace. It never fails: the full sync is the fallback.
 * `recheck` runs only after `probe` saw every marker, when the `assets` job was skipped and so cannot run the sync as
 * a fallback. The keys are immutable, so it fails (exit 1) only on a DEFINITE miss: a 404 or 410, a marker that names
 * another namespace, or versions or a CDN base it cannot use. A timeout, a network error, a 403 (a Cloudflare
 * challenge for the runner's address), a 5xx or a body that is not JSON (a challenge page) is inconclusive: it warns
 * and passes, as the `assets` job's own CDN check treats them.
 *
 * Usage: node .github/scripts/asset-markers.mjs probe|recheck
 * Env:   CDN_BASE (vars.PROD_VITE_CDN_BASE_URL) · STATIC_ASSET_VERSIONS (JSON {dir: 64-hex hash})
 */
import { appendFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

/** The namespaces the client bundle can name (scripts/static-asset-versions.mjs STATIC_ASSET_DIRS). */
export const ASSET_DIRS = ['music', 'models', 'sprites'];

/** The marker's key: beside its namespace's directory, never inside it, so no public/ file can collide with it. */
export function assetMarkerKey(hash, dir) {
  return `static/${hash}/${dir}.complete.json`;
}

/** What a marker holds. `files` is informational. */
export function assetMarkerBody(hash, dir, files) {
  return { complete: true, dir, hash, files };
}

/**
 * The versions as [dir, hash] pairs, or null when the value is not exactly what the image build writes: a JSON object
 * of known directories to 64-hex hashes, with at least one entry.
 */
export function parseVersions(value) {
  let versions;
  try {
    versions = JSON.parse(value ?? '');
  } catch {
    return null;
  }
  if (!versions || typeof versions !== 'object' || Array.isArray(versions)) return null;
  const entries = Object.entries(versions);
  if (!entries.length) return null;
  for (const [dir, hash] of entries) if (!ASSET_DIRS.includes(dir) || typeof hash !== 'string' || !/^[a-f0-9]{64}$/.test(hash)) return null;
  return entries;
}

/**
 * Checks every namespace's marker on the CDN. Never throws.
 * `complete`: every marker proven. `missing`: at least one DEFINITELY absent or wrong (404/410, a marker naming another
 * namespace, or unusable versions or base); a namespace neither proven nor missing is inconclusive.
 * @returns {Promise<{ complete: boolean, missing: boolean, lines: string[] }>}
 */
export async function checkMarkers(cdnBase, versionsJson, fetchImpl = fetch) {
  const entries = parseVersions(versionsJson);
  if (!entries) return { complete: false, missing: true, lines: [`no usable static asset versions (${JSON.stringify(versionsJson ?? '')})`] };
  let base;
  try {
    base = new URL(cdnBase ?? '');
    if (base.protocol !== 'https:' && base.protocol !== 'http:') throw new Error('not http');
  } catch {
    return { complete: false, missing: true, lines: [`no usable CDN base URL (${JSON.stringify(cdnBase ?? '')})`] };
  }
  const lines = [];
  let complete = true;
  let missing = false;
  await Promise.all(
    entries.map(async ([dir, hash]) => {
      const url = `${String(cdnBase).replace(/\/+$/, '')}/${assetMarkerKey(hash, dir)}`;
      /** @type {'complete' | 'missing' | 'inconclusive'} */
      let verdict = 'inconclusive';
      let detail;
      try {
        const response = await fetchImpl(url, { signal: AbortSignal.timeout(15_000), headers: { Accept: 'application/json' } });
        detail = `HTTP ${response.status}`;
        if (response.status === 404 || response.status === 410) verdict = 'missing';
        else if (response.status === 200) {
          let body;
          try {
            body = JSON.parse(await response.text());
          } catch {
            detail += ', but the body is not JSON (a challenge page?)';
          }
          if (body !== undefined) {
            verdict = body?.complete === true && body.dir === dir && body.hash === hash ? 'complete' : 'missing';
            if (verdict === 'missing') detail += ', but the marker names another namespace';
          }
        }
      } catch (error) {
        detail = error instanceof Error ? error.message : String(error);
      }
      if (verdict !== 'complete') complete = false;
      if (verdict === 'missing') missing = true;
      const label = { complete: 'complete', missing: 'missing', inconclusive: 'not proven' }[verdict];
      lines.push(`${dir}: ${label} (${detail})  ${url}`);
    }),
  );
  return { complete, missing, lines: lines.sort() };
}

if (process.argv[1] && pathToFileURL(resolve(process.argv[1])).href === import.meta.url) {
  const mode = process.argv[2];
  if (mode !== 'probe' && mode !== 'recheck') {
    process.stderr.write('Usage: asset-markers.mjs probe|recheck\n');
    process.exit(2);
  }
  const { complete, missing, lines } = await checkMarkers(process.env.CDN_BASE, process.env.STATIC_ASSET_VERSIONS);
  for (const line of lines) process.stdout.write(`${line}\n`);
  if (process.env.GITHUB_OUTPUT) appendFileSync(process.env.GITHUB_OUTPUT, `published=${complete}\n`);
  if (complete) process.stdout.write('Every namespace is complete on the CDN: no sync is needed.\n');
  else if (mode === 'probe') process.stdout.write('Not every namespace is proven complete: the assets job runs the full sync.\n');
  else if (missing) {
    process.stdout.write('::error::A static asset namespace this release needs is missing on the CDN. Nothing shipped.\n');
    process.exitCode = 1;
  } else
    process.stdout.write(
      '::warning::The CDN did not answer the marker recheck conclusively (a timeout, a challenge or a 5xx); the probe in `changes` saw every marker, and the keys never change, so the release goes ahead.\n',
    );
}
